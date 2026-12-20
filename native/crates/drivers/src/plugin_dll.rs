// SPDX-License-Identifier: GPL-3.0-only

//! A program plugin's DLL (`native/plugin_abi/gremlin_plugin.h`, interface version 1).
//!
//! [`PluginDll`] opens one plugin DLL, resolves its four exports and implements
//! [`gremlin_core::plugins::PluginLibrary`]. Gremlin never frees plugin memory itself: a
//! reply is copied and then handed back to the plugin's own `gremlin_plugin_free`. Calls
//! are serialised (one at a time) and the DLL is never unloaded while a call runs.

use core::ffi::{c_char, CStr};
use std::ffi::{CString, OsStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Component, Path};
use std::sync::Mutex;

use gremlin_core::plugins::{PluginLibrary, INTERFACE_VERSION};
use libloading::Library;

use crate::DllError;

/// Name used in [`DllError`] texts for a plugin DLL.
pub const DLL_NAME: &str = "plugin";

/// Set to `1` (with [`TEST_DIR_ENV`]) to allow loading a plugin below that folder in tests.
pub const TEST_PLUGINS_ENV: &str = "GREMLIN_TEST_PLUGINS";
/// The only folder a plugin may be loaded from while [`TEST_PLUGINS_ENV`] is `1`.
pub const TEST_DIR_ENV: &str = "GREMLIN_TEST_PLUGINS_DIR";

pub type InterfaceVersionFn = unsafe extern "C" fn() -> u32;
pub type CallFn = unsafe extern "C" fn(*const c_char) -> *const c_char;
pub type FreeFn = unsafe extern "C" fn(*const c_char);
pub type ShutdownFn = unsafe extern "C" fn();

dll_functions! {
    /// The four exports of a plugin DLL.
    pub struct PluginFunctions {
        interface_version: InterfaceVersionFn = "gremlin_plugin_interface_version",
        call: CallFn = "gremlin_plugin_call",
        free: FreeFn = "gremlin_plugin_free",
        shutdown: ShutdownFn = "gremlin_plugin_shutdown",
    }
}

/// True when `path` lies below `dir` (both absolute, no `..` in `path`, case-insensitive
/// as on Windows).
fn is_below(path: &Path, dir: &Path) -> bool {
    if !path.is_absolute() || !dir.is_absolute() {
        return false;
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let key = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (path, dir) = (key(path), key(dir));
    path.len() > dir.len() && path.starts_with(&dir)
}

/// The load check: allowed when real mode is on, or (tests only) when the flag is `1` and
/// `path` is below the test folder.
fn check_allowed(
    path: &Path,
    refused: bool,
    flag: Option<&OsStr>,
    test_dir: Option<&OsStr>,
) -> Result<(), DllError> {
    if !refused {
        return Ok(());
    }
    let excepted = flag == Some(OsStr::new("1"))
        && test_dir.is_some_and(|d| !d.is_empty() && is_below(path, Path::new(d)));
    if excepted {
        Ok(())
    } else {
        Err(DllError::Refused { dll: DLL_NAME })
    }
}

/// Loads `path` with its own folder searched for the plugin's dependencies.
fn load_library(path: &Path) -> Result<Library, DllError> {
    let fail = |source: libloading::Error| DllError::Load {
        dll: DLL_NAME,
        path: path.display().to_string(),
        source,
    };
    // The load-directory flag needs an absolute path.
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        use libloading::os::windows::{
            Library as WinLibrary, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        };
        // SAFETY: loading runs the plugin's start-up code. Only a plugin the user turned on
        // (or, in tests, one below GREMLIN_TEST_PLUGINS_DIR) reaches here (`check_allowed`).
        let library = unsafe {
            WinLibrary::load_with_flags(
                &absolute,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        }
        .map_err(fail)?;
        Ok(Library::from(library))
    }
    #[cfg(not(windows))]
    {
        // SAFETY: as above.
        unsafe { Library::new(&absolute) }.map_err(fail)
    }
}

struct Gate {
    /// `gremlin_plugin_shutdown` ran; no call goes through.
    shut: bool,
}

/// One loaded plugin DLL.
pub struct PluginDll {
    functions: PluginFunctions,
    version: u32,
    /// Held for the whole of a call and of shutdown: one call at a time, and no unload
    /// while a call runs.
    gate: Mutex<Gate>,
    /// Last field: dropped after [`Drop::drop`] has shut the plugin down.
    _library: Option<Library>,
}

impl PluginDll {
    /// Loads the plugin DLL at `dll` and resolves its exports. Refused while real mode is
    /// off, except below `GREMLIN_TEST_PLUGINS_DIR` when `GREMLIN_TEST_PLUGINS=1`.
    pub fn open(dll: &Path) -> Result<PluginDll, DllError> {
        check_allowed(
            dll,
            gremlin_core::real_mode::refused(),
            std::env::var_os(TEST_PLUGINS_ENV).as_deref(),
            std::env::var_os(TEST_DIR_ENV).as_deref(),
        )?;
        let library = load_library(dll)?;
        let functions = PluginFunctions::resolve(DLL_NAME, &library)?;
        Ok(Self::new(functions, Some(library)))
    }

    /// Reads the version and wraps the resolved functions; `library` keeps the DLL loaded
    /// for the value's life.
    fn new(functions: PluginFunctions, library: Option<Library>) -> PluginDll {
        // SAFETY: `interface_version` is the resolved export of that name, a plain C
        // function without arguments; the DLL stays loaded (held in `_library`).
        let version = unsafe { (functions.interface_version)() };
        PluginDll {
            functions,
            version,
            gate: Mutex::new(Gate { shut: false }),
            _library: library,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl PluginLibrary for PluginDll {
    fn interface_version(&self) -> u32 {
        self.version
    }

    fn call(&self, request_json: &str) -> Result<String, String> {
        if self.version != INTERFACE_VERSION {
            return Err("The plugin needs an update.".to_owned());
        }
        let request = CString::new(request_json)
            .map_err(|_| "The request contained a NUL character.".to_owned())?;
        let gate = self.lock();
        if gate.shut {
            return Err("The plugin is stopped.".to_owned());
        }
        let functions = self.functions;
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: `call` is the plugin's export; `request` is a NUL-terminated string
            // that outlives the call; no other call runs (the gate is held).
            let reply = unsafe { (functions.call)(request.as_ptr()) };
            if reply.is_null() {
                return Err("The plugin returned no reply.".to_owned());
            }
            // SAFETY: a non-null reply is a NUL-terminated string owned by the plugin and
            // valid until it is freed below.
            let copied = unsafe { CStr::from_ptr(reply) }
                .to_str()
                .map(str::to_owned)
                .map_err(|_| "The plugin's reply was not valid text.".to_owned());
            // SAFETY: `reply` came from this plugin's `call` and is freed exactly once,
            // by the plugin's own `free`, after the copy above.
            unsafe { (functions.free)(reply) };
            copied
        }));
        drop(gate);
        result.unwrap_or_else(|_| Err("The call failed inside the program.".to_owned()))
    }

    fn shutdown(&self) {
        let mut gate = self.lock();
        if gate.shut {
            return;
        }
        gate.shut = true;
        // A DLL made for another interface was never started: nothing of it is called, its
        // shutdown included (its export may not even mean the same).
        if self.version != INTERFACE_VERSION {
            return;
        }
        let functions = self.functions;
        // SAFETY: `shutdown` is the plugin's export of that name; the gate is held, so no
        // call is running, and the DLL is still loaded.
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe { (functions.shutdown)() }));
    }
}

impl Drop for PluginDll {
    fn drop(&mut self) {
        // The DLL is unloaded after this (`_library` drops last), never during a call.
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dll::SymbolSource;
    use core::ffi::c_void;
    use core::ptr::NonNull;
    use core::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering};
    use std::path::PathBuf;

    /// The fakes below share statics: one test at a time.
    static SERIAL: Mutex<()> = Mutex::new(());
    static VERSION: AtomicU32 = AtomicU32::new(1);
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static FREES: AtomicUsize = AtomicUsize::new(0);
    static SHUTDOWNS: AtomicUsize = AtomicUsize::new(0);
    static FREED_PTR: AtomicPtr<c_char> = AtomicPtr::new(core::ptr::null_mut());
    const REPLY: &CStr = c"{\"id\":1,\"ok\":true,\"result\":{}}";
    const NULL_REQUEST: &str = "return-null";

    unsafe extern "C" fn fake_version() -> u32 {
        VERSION.load(Ordering::SeqCst)
    }
    unsafe extern "C" fn fake_call(request: *const c_char) -> *const c_char {
        CALLS.fetch_add(1, Ordering::SeqCst);
        // SAFETY: the tests pass a NUL-terminated request.
        let text = unsafe { CStr::from_ptr(request) }.to_string_lossy();
        if text == NULL_REQUEST {
            core::ptr::null()
        } else {
            REPLY.as_ptr()
        }
    }
    unsafe extern "C" fn fake_free(reply: *const c_char) {
        FREES.fetch_add(1, Ordering::SeqCst);
        FREED_PTR.store(reply.cast_mut(), Ordering::SeqCst);
    }
    unsafe extern "C" fn fake_shutdown() {
        SHUTDOWNS.fetch_add(1, Ordering::SeqCst);
    }

    struct FakeExports;
    impl SymbolSource for FakeExports {
        fn address(&self, name: &str) -> Option<NonNull<c_void>> {
            let address = match name {
                "gremlin_plugin_interface_version" => fake_version as *const (),
                "gremlin_plugin_call" => fake_call as *const (),
                "gremlin_plugin_free" => fake_free as *const (),
                "gremlin_plugin_shutdown" => fake_shutdown as *const (),
                _ => return None,
            };
            NonNull::new(address.cast_mut().cast::<c_void>())
        }
    }

    fn reset(version: u32) -> std::sync::MutexGuard<'static, ()> {
        let guard = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        VERSION.store(version, Ordering::SeqCst);
        for counter in [&CALLS, &FREES, &SHUTDOWNS] {
            counter.store(0, Ordering::SeqCst);
        }
        FREED_PTR.store(core::ptr::null_mut(), Ordering::SeqCst);
        guard
    }

    fn plugin() -> PluginDll {
        PluginDll::new(
            PluginFunctions::resolve(DLL_NAME, &FakeExports).unwrap(),
            None,
        )
    }

    /// A wrong interface version is reported and no call goes to the plugin. Fails on the
    /// old code: there was no plugin loader.
    #[test]
    fn a_wrong_version_is_refused_and_nothing_is_called() {
        let _serial = reset(2);
        let dll = plugin();
        assert_eq!(dll.interface_version(), 2);
        assert!(dll.call("{}").is_err());
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    }

    /// The reply is copied, then freed once with the plugin's own free, with the pointer the
    /// plugin returned.
    #[test]
    fn a_reply_is_copied_and_freed_once_by_the_plugin() {
        let _serial = reset(1);
        let dll = plugin();
        let reply = dll.call("{\"id\":1}").unwrap();
        assert_eq!(reply, REPLY.to_str().unwrap());
        assert_eq!(FREES.load(Ordering::SeqCst), 1);
        assert_eq!(
            FREED_PTR.load(Ordering::SeqCst).cast_const(),
            REPLY.as_ptr()
        );
    }

    /// A null reply is an error and there is nothing to free.
    #[test]
    fn a_null_reply_is_an_error() {
        let _serial = reset(1);
        let dll = plugin();
        assert!(dll.call(NULL_REQUEST).is_err());
        assert_eq!(FREES.load(Ordering::SeqCst), 0);
    }

    /// Shutdown runs once (also when dropped after an explicit shutdown) and calls after it
    /// are refused.
    #[test]
    fn shutdown_runs_once_and_ends_calls() {
        let _serial = reset(1);
        let dll = plugin();
        dll.shutdown();
        assert!(dll.call("{}").is_err());
        drop(dll);
        assert_eq!(SHUTDOWNS.load(Ordering::SeqCst), 1);
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_missing_export_is_named() {
        struct Without;
        impl SymbolSource for Without {
            fn address(&self, name: &str) -> Option<NonNull<c_void>> {
                (name != "gremlin_plugin_free").then(NonNull::dangling)
            }
        }
        let err = PluginFunctions::resolve(DLL_NAME, &Without).err().unwrap();
        assert_eq!(
            err.to_string(),
            "plugin has no function gremlin_plugin_free"
        );
    }

    /// A DLL made for another interface version gets no shutdown either, also when dropped:
    /// nothing of it is called. Fails on the old code: `shutdown` (and the drop) called the
    /// plugin's export whatever its version.
    #[test]
    fn a_wrong_version_gets_no_shutdown() {
        let _serial = reset(2);
        let dll = plugin();
        dll.shutdown();
        drop(dll);
        assert_eq!(SHUTDOWNS.load(Ordering::SeqCst), 0);
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    }

    /// Real mode is off in tests, so the loader refuses (before touching the file).
    #[test]
    fn open_is_refused_while_real_mode_is_off() {
        let path = std::env::temp_dir()
            .join("gremlin-plugin-test-no-such-folder-4e1b")
            .join("p.dll");
        match PluginDll::open(&path) {
            Err(DllError::Refused { dll }) => assert_eq!(dll, DLL_NAME),
            other => panic!("expected a refusal, got {:?}", other.err()),
        }
    }

    /// The test exception holds only with the flag `1` and a path below the test folder.
    #[test]
    fn the_test_exception_needs_the_flag_and_the_folder() {
        let dir = std::env::temp_dir().join("gremlin-plugin-test-dir");
        let inside = dir.join("example").join("p.dll");
        let outside = std::env::temp_dir().join("elsewhere").join("p.dll");
        let escaping: PathBuf = dir.join("..").join("elsewhere").join("p.dll");
        let one = Some(OsStr::new("1"));
        let folder = Some(dir.as_os_str());

        assert!(check_allowed(&inside, true, one, folder).is_ok());
        assert!(check_allowed(&inside, false, None, None).is_ok());
        for (path, flag, folder) in [
            (&outside, one, folder),
            (&escaping, one, folder),
            (&dir, one, folder),
            (&inside, Some(OsStr::new("0")), folder),
            (&inside, None, folder),
            (&inside, one, None),
            (&inside, one, Some(OsStr::new(""))),
        ] {
            assert!(
                matches!(
                    check_allowed(path, true, flag, folder),
                    Err(DllError::Refused { .. })
                ),
                "{path:?} {flag:?} {folder:?}"
            );
        }
    }

    /// The declared signatures match `plugin_abi.json`.
    #[test]
    fn signatures_match_plugin_abi_json() {
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin_abi/plugin_abi.json"),
        )
        .unwrap();
        let golden: serde_json::Value = serde_json::from_str(&text).unwrap();
        let name_of = |c: &str| match c {
            "uint32_t" => core::any::type_name::<u32>(),
            "const char*" => core::any::type_name::<*const c_char>(),
            "void" => core::any::type_name::<()>(),
            other => panic!("unknown C type {other}"),
        };
        assert_eq!(golden["interface_version"], INTERFACE_VERSION);
        assert_eq!(golden["convention"], "cdecl");
        let functions = golden["functions"].as_object().unwrap();
        let declared = PluginFunctions::signatures();
        assert_eq!(declared.len(), functions.len());
        for (name, args, ret) in declared {
            let entry = &functions[name];
            let golden_args: Vec<&str> = entry["argtypes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| name_of(a.as_str().unwrap()))
                .collect();
            assert_eq!(args, golden_args, "{name} arguments");
            assert_eq!(
                ret,
                name_of(entry["restype"].as_str().unwrap()),
                "{name} return"
            );
        }
    }
}
