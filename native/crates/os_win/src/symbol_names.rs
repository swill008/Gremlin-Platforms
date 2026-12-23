// SPDX-License-Identifier: GPL-3.0-only

//! Frame names from the program's symbol files (13 S154).
//!
//! `program.stacks` samples each thread as text frames (`stall_report`); a frame of a module
//! without exports, or before its first export, is only `module+0xoffset`. [`name_frames`]
//! names those frames through dbghelp when the module and its matching .pdb are in one folder
//! ([`name_beside_exe`]: the exe's own), the same way `tools/resolve_freeze.py` does offline:
//! the module file is loaded with `SymLoadModuleExW`, the address looked up with
//! `SymFromAddrW` and its source line with `SymGetLineFromAddrW64`. A named frame keeps its
//! text and gets the function and line after it, as the script prints them:
//! `gremlin_app.exe+0x1a2b  gremlin_app::shell::run+0x2b (E:\src\run.rs:120)`.
//!
//! Only files are read. The dbghelp session is keyed by a private value, not this process, so
//! no process memory is read and the program's other dbghelp users keep their own session; the
//! search path is the one folder (the path the exe records for its .pdb is ignored), so nothing
//! is downloaded and no build folder is read; a .pdb of another build is refused
//! (`SYMOPT_EXACT_SYMBOLS`) and that module's frames stay as they are. dbghelp is
//! single-threaded: a naming holds `stall_report`'s walk lock from start to end and puts
//! dbghelp's process-wide options back before it lets go. Nothing is done while a thread is
//! stopped: the frames are named after the sample.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::{
    SymCleanup, SymDia, SymFromAddrW, SymGetLineFromAddrW64, SymGetModuleInfoW64, SymGetOptions,
    SymInitializeW, SymLoadModuleExW, SymPdb, SymSetOptions, IMAGEHLP_LINEW64, IMAGEHLP_MODULEW64,
    SYMBOL_INFOW, SYMOPT_EXACT_SYMBOLS, SYMOPT_FAIL_CRITICAL_ERRORS, SYMOPT_IGNORE_CVREC,
    SYMOPT_LOAD_LINES, SYMOPT_NO_PROMPTS, SYMOPT_UNDNAME,
};

use gremlin_core::sync::lock;

use crate::stall_report::WALK_LOCK;

/// The key the dbghelp session is opened with: unique and not a process handle, so dbghelp
/// reads no process (the script's `FAKE_PROCESS` does the same).
const SESSION_KEY: usize = 0x5354_4B53;
/// Where the session's first module is loaded; each next one [`BASE_STEP`] higher.
const FIRST_BASE: u64 = 0x1000_0000;
const BASE_STEP: u64 = 0x1000_0000;
/// The longest function name read, in characters (the script's `NAME_CHARS`).
const NAME_CHARS: usize = 1024;
/// dbghelp's options while it names: plain function names, source lines, only the .pdb of the
/// same build, the .pdb looked for in the folder only, and never a box.
const OPTIONS: u32 = SYMOPT_UNDNAME
    | SYMOPT_LOAD_LINES
    | SYMOPT_EXACT_SYMBOLS
    | SYMOPT_IGNORE_CVREC
    | SYMOPT_FAIL_CRITICAL_ERRORS
    | SYMOPT_NO_PROMPTS;

/// The module file name and offset of a frame that is only `module+0xoffset`; None for any
/// other frame: one that carries a name (`module!export+0xoff`, or a frame named here), a bare
/// address (`0x7ff6...`), or a module name that is not a plain `.exe` or `.dll` file name.
pub fn module_offset(frame: &str) -> Option<(&str, u64)> {
    let (module, hex) = frame.split_once("+0x")?;
    let lower = module.to_ascii_lowercase();
    let file = lower.len() > 4 && (lower.ends_with(".exe") || lower.ends_with(".dll"));
    if !file || module.contains(['!', '+', '\\', '/', ':']) || module.trim() != module {
        return None;
    }
    if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let offset = u64::from_str_radix(hex, 16).ok()?;
    Some((module, offset))
}

/// The name part of a frame as `tools/resolve_freeze.py` prints it: `function+0xdisplacement`,
/// then ` (file:line)` when the source line is known.
pub fn symbol_text(function: &str, displacement: u64, place: Option<(&str, u32)>) -> String {
    let mut text = format!("{function}+0x{displacement:x}");
    if let Some((file, line)) = place {
        text.push_str(&format!(" ({file}:{line})"));
    }
    text
}

/// A frame with its name after it, two spaces apart (the script's form).
pub fn named_frame(frame: &str, name: &str) -> String {
    format!("{frame}  {name}")
}

/// [`name_frames`] with the exe's own folder, where a batch build puts the program's .pdb files
/// beside it (`tools/deploy_batch.py`).
pub fn name_beside_exe(frames: &[&str]) -> Vec<Option<String>> {
    let exe = std::env::current_exe().ok();
    match exe.as_deref().and_then(Path::parent) {
        Some(folder) => name_frames(folder, frames),
        None => vec![None; frames.len()],
    }
}

/// One entry per frame, in order: the frame named ([`named_frame`]) when it is a
/// `module+0xoffset` of a module in `folder` whose matching .pdb is there too; None otherwise.
/// dbghelp is not started when no frame can be named (no such module, or no .pdb in the
/// folder).
pub fn name_frames(folder: &Path, frames: &[&str]) -> Vec<Option<String>> {
    let mut names: Vec<Option<String>> = vec![None; frames.len()];
    let wanted: Vec<(usize, &str, u64)> = frames
        .iter()
        .enumerate()
        .filter_map(|(i, frame)| module_offset(frame).map(|(module, offset)| (i, module, offset)))
        .filter(|(_, module, _)| folder.join(module).is_file())
        .collect();
    if wanted.is_empty() || !has_pdb(folder) {
        return names;
    }
    // Held until the session below is closed (locals drop in reverse order).
    let _walk = lock(&WALK_LOCK);
    let Some(mut session) = Session::open(folder) else {
        return names;
    };
    for (i, module, offset) in wanted {
        names[i] = session
            .name(module, offset)
            .map(|name| named_frame(frames[i], &name));
    }
    names
}

/// Whether the folder holds any .pdb file.
fn has_pdb(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdb"))
        })
    })
}

/// `SYMBOL_INFOW` with room for [`NAME_CHARS`] characters of name after it.
#[repr(C)]
struct SymbolBuffer {
    info: SYMBOL_INFOW,
    _rest: [u16; NAME_CHARS],
}

/// One open dbghelp session over one folder; closed, and dbghelp's options put back, on drop.
/// Made and dropped only while the walk lock is held.
struct Session {
    key: HANDLE,
    folder: PathBuf,
    old_options: u32,
    /// Module file name (lower case) -> where it was loaded; None when its .pdb is not there or
    /// is of another build.
    bases: HashMap<String, Option<u64>>,
    next_base: u64,
}

impl Session {
    fn open(folder: &Path) -> Option<Session> {
        let key = HANDLE(SESSION_KEY as *mut c_void);
        // SAFETY: the walk lock is held, so no other dbghelp call runs; the options are put
        // back in `drop` (or below when the session does not open).
        let old_options = unsafe { SymGetOptions() };
        // SAFETY: as above.
        unsafe { SymSetOptions(OPTIONS) };
        // SAFETY: the key is used by no other session; the search path lives for the call.
        if unsafe { SymInitializeW(key, &HSTRING::from(folder), false) }.is_err() {
            // SAFETY: as above.
            unsafe { SymSetOptions(old_options) };
            return None;
        }
        Some(Session {
            key,
            folder: folder.to_path_buf(),
            old_options,
            bases: HashMap::new(),
            next_base: FIRST_BASE,
        })
    }

    fn base_of(&mut self, module: &str) -> Option<u64> {
        let key = module.to_ascii_lowercase();
        if let Some(base) = self.bases.get(&key) {
            return *base;
        }
        let base = self.load(module);
        self.bases.insert(key, base);
        base
    }

    /// Loads the module file of the folder; its base when its own .pdb came with it.
    fn load(&mut self, module: &str) -> Option<u64> {
        let wanted = self.next_base;
        self.next_base += BASE_STEP;
        let path = self.folder.join(module);
        // SAFETY: the session is open; the path lives for the call; no file handle or data.
        let got = unsafe {
            SymLoadModuleExW(
                self.key,
                None,
                &HSTRING::from(path.as_path()),
                PCWSTR::null(),
                wanted,
                0,
                None,
                None,
            )
        };
        if got == 0 {
            return None;
        }
        let mut info = IMAGEHLP_MODULEW64 {
            SizeOfStruct: std::mem::size_of::<IMAGEHLP_MODULEW64>() as u32,
            ..Default::default()
        };
        // SAFETY: the module was loaded at `got`; `info` is sized for the call.
        let read = unsafe { SymGetModuleInfoW64(self.key, got, &mut info) };
        // Without its .pdb dbghelp falls back to the exports: not a name from a symbol file.
        let from_pdb = info.SymType == SymPdb || info.SymType == SymDia;
        (read.is_ok() && from_pdb).then_some(got)
    }

    /// `function+0xdisplacement (file:line)` for the offset into the module; None when the
    /// module has no .pdb here, or the address is past the nearest function.
    fn name(&mut self, module: &str, offset: u64) -> Option<String> {
        let address = self.base_of(module)?.checked_add(offset)?;
        let mut buffer = SymbolBuffer {
            info: SYMBOL_INFOW {
                SizeOfStruct: std::mem::size_of::<SYMBOL_INFOW>() as u32,
                MaxNameLen: NAME_CHARS as u32,
                ..Default::default()
            },
            _rest: [0; NAME_CHARS],
        };
        let mut displacement = 0u64;
        // SAFETY: the buffer has room for `MaxNameLen` characters from the name's start; the
        // pointer covers the whole buffer.
        unsafe {
            SymFromAddrW(
                self.key,
                address,
                Some(std::ptr::addr_of_mut!(displacement)),
                std::ptr::addr_of_mut!(buffer).cast::<SYMBOL_INFOW>(),
            )
        }
        .ok()?;
        let info = buffer.info;
        if info.Size != 0 && displacement >= u64::from(info.Size) {
            return None; // past the function: not a name to stand behind (the script's rule)
        }
        let len = (info.NameLen as usize).min(NAME_CHARS);
        let whole = std::ptr::addr_of!(buffer).cast::<u8>();
        let start = std::mem::offset_of!(SYMBOL_INFOW, Name);
        // SAFETY: dbghelp wrote `NameLen` characters from the name's start, inside the buffer
        // (at most `NAME_CHARS`); the start is 2-byte aligned like the struct.
        let units = unsafe { std::slice::from_raw_parts(whole.add(start).cast::<u16>(), len) };
        let function = String::from_utf16_lossy(units);
        let place = self.line_of(address);
        Some(symbol_text(
            &function,
            displacement,
            place.as_ref().map(|(file, line)| (file.as_str(), *line)),
        ))
    }

    /// The source file and line of the address, when the .pdb has lines.
    fn line_of(&self, address: u64) -> Option<(String, u32)> {
        let mut line = IMAGEHLP_LINEW64 {
            SizeOfStruct: std::mem::size_of::<IMAGEHLP_LINEW64>() as u32,
            ..Default::default()
        };
        let mut displacement = 0u32;
        // SAFETY: the session is open; `line` is sized for the call.
        unsafe { SymGetLineFromAddrW64(self.key, address, &mut displacement, &mut line) }.ok()?;
        if line.FileName.is_null() {
            return None;
        }
        // SAFETY: dbghelp's NUL-terminated file name, read before the next dbghelp call.
        let file = unsafe { line.FileName.to_string() }.ok()?;
        Some((file, line.LineNumber))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: closes the session `open` made and puts dbghelp's options back; the walk lock
        // is still held.
        unsafe {
            let _ = SymCleanup(self.key);
            SymSetOptions(self.old_options);
        }
    }
}

#[cfg(test)]
mod tests;
