// SPDX-License-Identifier: GPL-3.0-only
//! Finding Elite Dangerous's install folder (G3): every Steam library, Epic's manifests, the
//! Frontier launcher and `%LOCALAPPDATA%\Frontier_Developments`. A folder counts only when some
//! `Products\*\ControlSchemes` exists in it. The machine (registry, environment) is read through
//! the [`Machine`] trait so tests use fakes; [`RealMachine`] is the only code that reads the real
//! registry, and test mode never uses it (see `settings::Ctx`).

use crate::util::read_text_limited;
use std::path::{Path, PathBuf};

/// A registry hive the detector reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

/// What the detector reads from the machine besides plain folders.
pub trait Machine: Send + Sync {
    /// A registry string value; None when the key or value is absent.
    fn registry_string(&self, hive: Hive, key: &str, value: &str) -> Option<String>;
    /// An environment variable naming a folder (`ProgramData`, `LOCALAPPDATA`, `ProgramFiles`,
    /// `ProgramFiles(x86)`); None when unset.
    fn env(&self, name: &str) -> Option<PathBuf>;
}

/// A machine that has nothing: used in test mode so no real place is ever read.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyMachine;

impl Machine for EmptyMachine {
    fn registry_string(&self, _hive: Hive, _key: &str, _value: &str) -> Option<String> {
        None
    }
    fn env(&self, _name: &str) -> Option<PathBuf> {
        None
    }
}

/// The machine the plugin runs on (Windows registry and environment).
#[derive(Debug, Clone, Copy, Default)]
pub struct RealMachine;

impl Machine for RealMachine {
    fn registry_string(&self, hive: Hive, key: &str, value: &str) -> Option<String> {
        real::registry_string(hive, key, value)
    }
    fn env(&self, name: &str) -> Option<PathBuf> {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
}

/// The machine to use: nothing in test mode, the real one otherwise.
pub fn machine(test_mode: bool) -> Box<dyn Machine> {
    if test_mode {
        Box::new(EmptyMachine)
    } else {
        Box::new(RealMachine)
    }
}

pub const STEAM_USER_KEY: &str = r"Software\Valve\Steam";
pub const STEAM_USER_VALUE: &str = "SteamPath";
pub const STEAM_MACHINE_KEY: &str = r"SOFTWARE\Valve\Steam";
pub const STEAM_MACHINE_VALUE: &str = "InstallPath";
pub const FRONTIER_UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{696F8871-C91D-4CB1-825D-36BE18065575}_is1";
pub const FRONTIER_UNINSTALL_VALUE: &str = "InstallLocation";
/// Steam's app number for Elite Dangerous.
pub const STEAM_APP_ID: &str = "359320";

const MAX_VDF: u64 = 1024 * 1024;
const MAX_ITEM: u64 = 256 * 1024;
const MAX_ITEMS: usize = 500;

/// `Products\*\ControlSchemes` folders for a folder given as the install folder, as its
/// `Products` folder, as one product folder, or as a `ControlSchemes` folder. Every product
/// folder is searched. Sorted, no duplicates; empty when none exists.
pub fn schemes_dirs(game: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    };
    for products in [game.join("Products"), game.to_path_buf()] {
        for product in sub_dirs(&products) {
            add(product.join("ControlSchemes"));
        }
    }
    add(game.join("ControlSchemes"));
    if game
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("ControlSchemes"))
    {
        add(game.to_path_buf());
    }
    out
}

fn sub_dirs(folder: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The game folder found by the usual places: the first candidate (Steam, Epic, Frontier
/// launcher, Frontier products) that has a `ControlSchemes` folder, and where it was found
/// ("Steam", "Epic", "Frontier launcher", "Frontier products").
pub fn find(machine: &dyn Machine) -> Option<(PathBuf, &'static str)> {
    candidates(machine)
        .into_iter()
        .find(|(path, _)| !schemes_dirs(path).is_empty())
}

/// Every candidate folder, in order, with where it came from, without duplicates. A candidate is
/// not checked for `ControlSchemes` here.
pub fn candidates(machine: &dyn Machine) -> Vec<(PathBuf, &'static str)> {
    let mut out: Vec<(PathBuf, &'static str)> = Vec::new();
    let mut push = |p: PathBuf, from: &'static str| {
        let same = |a: &Path, b: &Path| {
            a == b
                || match (a.canonicalize(), b.canonicalize()) {
                    (Ok(x), Ok(y)) => x == y,
                    _ => false,
                }
        };
        if !out.iter().any(|(q, _)| same(q, &p)) {
            out.push((p, from));
        }
    };
    for library in steam_libraries(machine) {
        let common = library.join("steamapps").join("common");
        if let Some(dir) = steam_install_dir(&library) {
            push(common.join(dir), "Steam");
        }
        push(common.join("Elite Dangerous"), "Steam");
    }
    if let Some(program_data) = machine.env("ProgramData") {
        let manifests = program_data
            .join("Epic")
            .join("EpicGamesLauncher")
            .join("Data")
            .join("Manifests");
        for p in epic_install_locations(&manifests) {
            push(p, "Epic");
        }
    }
    if let Some(p) = machine.registry_string(
        Hive::LocalMachine,
        FRONTIER_UNINSTALL_KEY,
        FRONTIER_UNINSTALL_VALUE,
    ) {
        let p = PathBuf::from(p.trim());
        if !p.as_os_str().is_empty() {
            push(p.clone(), "Frontier launcher");
            push(p.join("EDLaunch"), "Frontier launcher");
        }
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(base) = machine.env(var) {
            push(base.join("Frontier").join("EDLaunch"), "Frontier launcher");
            push(base.join("Frontier"), "Frontier launcher");
        }
    }
    if let Some(local) = machine.env("LOCALAPPDATA") {
        push(local.join("Frontier_Developments"), "Frontier products");
    }
    out
}

/// The Steam folder plus every library folder in `libraryfolders.vdf`.
pub fn steam_libraries(machine: &dyn Machine) -> Vec<PathBuf> {
    let root = machine
        .registry_string(Hive::CurrentUser, STEAM_USER_KEY, STEAM_USER_VALUE)
        .or_else(|| {
            machine.registry_string(Hive::LocalMachine, STEAM_MACHINE_KEY, STEAM_MACHINE_VALUE)
        })
        .map(|s| PathBuf::from(s.trim().replace('/', "\\")))
        .filter(|p| !p.as_os_str().is_empty());
    let Some(root) = root else {
        return Vec::new();
    };
    let mut out = vec![root.clone()];
    for file in [
        root.join("steamapps").join("libraryfolders.vdf"),
        root.join("config").join("libraryfolders.vdf"),
    ] {
        if let Ok(text) = read_text_limited(&file, MAX_VDF) {
            for p in parse_libraryfolders(&text) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// The library folders named in a `libraryfolders.vdf`, in the old form (`"1" "D:\\Lib"`) and the
/// new nested form (`"path" "D:\\Lib"`). Not a full VDF parser: it reads line by line.
pub fn parse_libraryfolders(text: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for line in text.lines() {
        let tokens = quoted_tokens(line);
        let [key, value] = tokens.as_slice() else {
            continue;
        };
        let is_path_key = key.eq_ignore_ascii_case("path");
        let is_old_key = !key.is_empty() && key.chars().all(|c| c.is_ascii_digit());
        let pathlike = value.contains('\\') || value.contains('/');
        if (is_path_key || (is_old_key && pathlike)) && !value.is_empty() {
            let p = PathBuf::from(value);
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// The quoted strings of one line, with `\\` and `\"` unescaped.
fn quoted_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (&mut cur, c) {
            (None, '"') => cur = Some(String::new()),
            (Some(_), '"') => out.extend(cur.take()),
            (Some(s), '\\') => match chars.peek() {
                Some('\\') => {
                    s.push('\\');
                    chars.next();
                }
                Some('"') => {
                    s.push('"');
                    chars.next();
                }
                _ => s.push('\\'),
            },
            (Some(s), c) => s.push(c),
            (None, _) => {}
        }
    }
    out
}

/// The `installdir` of Elite's Steam manifest in a library, if the manifest is there.
fn steam_install_dir(library: &Path) -> Option<String> {
    let file = library
        .join("steamapps")
        .join(format!("appmanifest_{STEAM_APP_ID}.acf"));
    let text = read_text_limited(&file, MAX_VDF).ok()?;
    text.lines().find_map(|line| {
        let t = quoted_tokens(line);
        match t.as_slice() {
            [k, v] if k.eq_ignore_ascii_case("installdir") && !v.is_empty() => Some(v.clone()),
            _ => None,
        }
    })
}

/// `InstallLocation` of every `*.item` manifest in Epic's manifests folder (damaged ones skipped).
pub fn epic_install_locations(manifests: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(manifests) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("item"))
        })
        .collect();
    files.sort();
    files.truncate(MAX_ITEMS);
    files
        .iter()
        .filter_map(|f| {
            let text = read_text_limited(f, MAX_ITEM).ok()?;
            let v: serde_json::Value =
                serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
            let s = v.get("InstallLocation")?.as_str()?.trim();
            (!s.is_empty()).then_some(PathBuf::from(s))
        })
        .collect()
}

/// Registry reading on Windows; nothing elsewhere.
#[cfg(windows)]
#[allow(unsafe_code, reason = "registry reads through the windows crate")]
mod real {
    use super::Hive;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A registry key opened for reading, closed on drop.
    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the key is owned by this value and closed once.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    /// Tries the 64-bit view, then the 32-bit view (where `WOW6432Node` values live).
    pub fn registry_string(hive: Hive, key: &str, value: &str) -> Option<String> {
        [KEY_WOW64_64KEY, KEY_WOW64_32KEY]
            .into_iter()
            .find_map(|view| read(hive, key, value, view))
    }

    fn read(
        hive: Hive,
        key: &str,
        value: &str,
        view: windows::Win32::System::Registry::REG_SAM_FLAGS,
    ) -> Option<String> {
        let root = match hive {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        };
        let key_w = wide(key);
        let mut handle = HKEY::default();
        // SAFETY: opens a key for reading; `handle` is closed by `Key`.
        let rc = unsafe {
            RegOpenKeyExW(
                root,
                PCWSTR(key_w.as_ptr()),
                None,
                KEY_READ | view,
                &mut handle,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let key = Key(handle);
        let name = wide(value);
        let mut kind = REG_VALUE_TYPE(0);
        let mut bytes = 0u32;
        // SAFETY: asks for the type and size only; the out pointers are valid.
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut bytes),
            )
        };
        if rc != ERROR_SUCCESS || (kind != REG_SZ && kind != REG_EXPAND_SZ) || bytes > 65_536 {
            return None;
        }
        let mut data = vec![0u8; bytes as usize + 2];
        let mut got = bytes;
        // SAFETY: `data` has `bytes` + 2 bytes; `got` says how many may be written.
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut got),
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        data.truncate(got as usize);
        let units: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|u| *u != 0)
            .collect();
        let text = String::from_utf16_lossy(&units);
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(not(windows))]
mod real {
    use super::Hive;
    pub fn registry_string(_hive: Hive, _key: &str, _value: &str) -> Option<String> {
        None
    }
}
