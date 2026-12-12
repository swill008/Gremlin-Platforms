// SPDX-License-Identifier: GPL-3.0-only

//! What OSC's file owner (`core::osc_files::OscFiles`) asks of the program (J3; Python
//! `gremlin/osc_device_file.py`'s `path`, `_write_path`, `_trace`, `new_id`): OSC's module file
//! in its device folder, made with its `device.json` before a write, the "Setup and files"
//! trace lines, fresh ids, and the engine told when the file changed (09 S155).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::device_zip::MODULE_JSON;
use gremlin_core::module_folders;
use gremlin_core::modules::{DeviceContext, UUID_OSC};
use gremlin_core::osc_files::{OscError, OscFilesHooks, OscResult, WHO};
use gremlin_core::owners::ModuleStoreOwner;
use gremlin_core::trace::{self, OscArea, OscOpts};

/// The connected devices as the folder rules read them (the engine's).
pub(crate) type Context = Arc<dyn Fn() -> DeviceContext + Send + Sync>;
/// Tells the engine OSC's file changed.
pub(crate) type Changed = Arc<dyn Fn() + Send + Sync>;

/// The program's hooks for OSC's file.
pub(crate) struct AppOscFilesHooks {
    modules: PathBuf,
    context: Context,
    store: Arc<dyn ModuleStoreOwner>,
    changed: Changed,
}

impl AppOscFilesHooks {
    pub(crate) fn new(
        modules: &Path,
        context: Context,
        store: Arc<dyn ModuleStoreOwner>,
        changed: Changed,
    ) -> Self {
        Self {
            modules: modules.to_path_buf(),
            context,
            store,
            changed,
        }
    }
}

/// Python `uuid.uuid4().hex`: 16 random bytes with the version 4 and RFC 4122 variant bits.
pub(crate) fn uuid4_hex() -> OscResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| OscError::Hook(e.to_string()))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl OscFilesHooks for AppOscFilesHooks {
    fn path(&self) -> OscResult<PathBuf> {
        let ctx = (self.context)();
        Ok(module_folders::device_dir(&self.modules, &ctx, WHO, UUID_OSC).join(MODULE_JSON))
    }

    fn write_path(&self) -> OscResult<PathBuf> {
        self.store
            .ensure_device_dir(WHO, UUID_OSC)
            .map_err(|e| OscError::Hook(e.to_string()))?;
        self.path()
    }

    fn trace_on(&self) -> OscResult<bool> {
        Ok(trace::global().osc_on(OscArea::Setup))
    }

    fn trace(&self, text: &str, warning: Option<bool>) -> OscResult<()> {
        trace::global().osc(
            OscArea::Setup,
            text,
            OscOpts {
                warning: warning.unwrap_or(false),
                ..OscOpts::default()
            },
        );
        Ok(())
    }

    fn new_id(&self) -> OscResult<String> {
        uuid4_hex()
    }

    fn file_changed(&self) {
        (self.changed)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_id_is_a_uuid4_in_hex() {
        let id = uuid4_hex().unwrap();
        assert_eq!(id.len(), 32);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(&id[12..13], "4");
        assert!(matches!(&id[16..17], "8" | "9" | "a" | "b"));
        assert_ne!(uuid4_hex().unwrap(), id);
    }
}
