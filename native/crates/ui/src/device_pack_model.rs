// SPDX-License-Identifier: GPL-3.0-only

//! `DevicePackModel`: the Export / Import Device window's model (08 S49-S51, S72-S79, S106-S107),
//! made by QML (`DevicePackModel {}` in `DialogDevicePack.qml`, `import Gremlin.Backend`). Moved
//! from the Device Pack slots of `HardwareProfile` (`gremlin/ui/hardware_profile.py`); the
//! rules are in [`crate::device_pack_window`] and the owners they call come from the backend
//! the app installs (`backends::device_pack::install`, J2-W8; no Python adapter inside). Every QML-facing name is kept.
//! A slot whose Python original raised logs the exception text and gives QML no value.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, pack_exporting, READ, NOTIFY = pack_exporting_changed)]
        type DevicePackModel = super::DevicePackModelRust;

        /// A background export started or ended.
        #[qsignal]
        fn pack_exporting_changed(self: Pin<&mut DevicePackModel>);

        /// A background export is done: its result as JSON.
        #[qsignal]
        fn pack_exported(self: Pin<&mut DevicePackModel>, result: &QString);

        #[qinvokable]
        fn export_folder_url(self: Pin<&mut DevicePackModel>) -> QString;

        #[qinvokable]
        fn default_export_url(self: Pin<&mut DevicePackModel>, device_name: &QString) -> QString;

        #[qinvokable]
        fn set_device_guid(self: Pin<&mut DevicePackModel>, guid: &QString);

        #[qinvokable]
        fn pack_devices(self: Pin<&mut DevicePackModel>) -> QString;

        #[qinvokable]
        fn peek_pack_device_by_id(
            self: Pin<&mut DevicePackModel>,
            device_name: &QString,
            device_guid: &QString,
        ) -> QString;

        #[qinvokable]
        fn peek_pack_zip(self: Pin<&mut DevicePackModel>, zip_url: &QString) -> QString;

        #[qinvokable]
        fn export_pack(
            self: Pin<&mut DevicePackModel>,
            device_name: &QString,
            dest_url: &QString,
            options: &QString,
        ) -> QString;

        #[qinvokable]
        fn export_pack_async(
            self: Pin<&mut DevicePackModel>,
            device_name: &QString,
            dest_url: &QString,
            options: &QString,
        ) -> QString;

        #[qinvokable]
        fn import_pack(
            self: Pin<&mut DevicePackModel>,
            zip_url: &QString,
            target_name: &QString,
            selection: &QString,
        ) -> QString;

        #[qinvokable]
        fn preview_pack_import(
            self: Pin<&mut DevicePackModel>,
            zip_url: &QString,
            target_name: &QString,
            selection: &QString,
        ) -> QString;

        /// Restore Import (`force`: the user said yes to the "changed since" question).
        #[qinvokable]
        fn undo_pack_import(self: Pin<&mut DevicePackModel>, force: bool) -> QString;

        #[qinvokable]
        fn keep_pack_import(self: Pin<&mut DevicePackModel>);

        #[qinvokable]
        fn drop_pack_preview(self: Pin<&mut DevicePackModel>);

        #[qinvokable]
        fn can_undo_pack_import(self: Pin<&mut DevicePackModel>) -> bool;

        /// Opens a folder in Explorer (Show Folder after Export).
        #[qinvokable]
        fn show_folder(self: Pin<&mut DevicePackModel>, folder_url: &QString);
    }

    impl cxx_qt::Threading for DevicePackModel {}
    impl cxx_qt::Initialize for DevicePackModel {}
}

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::device_pack_window::{
    self as win, DevicePackRules, Done, Event, PackBackend, SlotRaise,
};

/// Rust state behind `DevicePackModel`.
pub struct DevicePackModelRust {
    /// None until the app has installed the owners.
    rules: Option<DevicePackRules<dyn PackBackend>>,
    pack_exporting: bool,
}

impl Default for DevicePackModelRust {
    fn default() -> Self {
        Self {
            rules: win::backend().map(DevicePackRules::from_arc),
            pack_exporting: false,
        }
    }
}

impl cxx_qt::Initialize for qobject::DevicePackModel {
    fn initialize(self: Pin<&mut Self>) {}
}

/// `logging.getLogger("system").exception(text)`: the line, then the exception line `why`,
/// by target `system`. No Python traceback (accepted difference, user 2026-12-12).
fn log_exception(text: &str, why: &str) {
    log::error!(target: "system", "{text}\n{why}");
}

/// A program thread that could not start, as Python logged its `threads.start` failure: the
/// line, then `RuntimeError: <why>`.
fn log_start_failed(text: &str, why: &str) {
    log::error!(target: "system", "{text}\nRuntimeError: {why}");
}

fn raised(slot: &str, why: &SlotRaise) {
    log::error!(target: "system", "Export / Import Device: {slot} raised: {}", why.0);
}

impl qobject::DevicePackModel {
    /// Runs one slot over the rules: a raise is logged and gives `default`; the log lines
    /// and signals the rules queued go out in order.
    fn run<T>(
        mut self: Pin<&mut Self>,
        slot: &str,
        default: T,
        call: impl FnOnce(&mut DevicePackRules<dyn PackBackend>) -> Result<T, SlotRaise>,
    ) -> T {
        let (result, events, exporting) = {
            let mut rust = self.as_mut().rust_mut();
            let Some(rules) = rust.rules.as_mut() else {
                log::error!(target: "system", "Export / Import Device: {slot}: no backend installed");
                return default;
            };
            let result = call(rules);
            (result, rules.take_events(), rules.pack_exporting())
        };
        let value = match result {
            Ok(value) => value,
            Err(why) => {
                raised(slot, &why);
                default
            }
        };
        for event in events {
            match event {
                Event::LogException(text, why) => log_exception(&text, &why),
                Event::LogStartFailed(text, why) => log_start_failed(&text, &why),
                Event::PackExportingChanged => {
                    self.as_mut().rust_mut().pack_exporting = exporting;
                    self.as_mut().pack_exporting_changed();
                }
                Event::PackExported(text) => {
                    self.as_mut().pack_exported(&QString::from(text.as_str()));
                }
            }
        }
        value
    }

    fn text(
        self: Pin<&mut Self>,
        slot: &str,
        call: impl FnOnce(&mut DevicePackRules<dyn PackBackend>) -> Result<String, SlotRaise>,
    ) -> QString {
        QString::from(self.run(slot, String::new(), call).as_str())
    }

    fn export_folder_url(self: Pin<&mut Self>) -> QString {
        self.text("exportFolderUrl", |r| r.export_folder_url())
    }

    fn default_export_url(self: Pin<&mut Self>, device_name: &QString) -> QString {
        let name = device_name.to_string();
        self.text("defaultExportUrl", move |r| r.default_export_url(&name))
    }

    fn set_device_guid(self: Pin<&mut Self>, guid: &QString) {
        let guid = guid.to_string();
        self.run("setDeviceGuid", (), move |r| {
            r.set_device_guid(&guid);
            Ok(())
        });
    }

    fn pack_devices(self: Pin<&mut Self>) -> QString {
        self.text("packDevices", |r| r.pack_devices())
    }

    fn peek_pack_device_by_id(
        self: Pin<&mut Self>,
        device_name: &QString,
        device_guid: &QString,
    ) -> QString {
        let (name, guid) = (device_name.to_string(), device_guid.to_string());
        self.text("peekPackDeviceById", move |r| {
            r.peek_pack_device_by_id(&name, &guid)
        })
    }

    fn peek_pack_zip(self: Pin<&mut Self>, zip_url: &QString) -> QString {
        let url = zip_url.to_string();
        self.text("peekPackZip", move |r| r.peek_pack_zip(&url))
    }

    fn export_pack(
        self: Pin<&mut Self>,
        device_name: &QString,
        dest_url: &QString,
        options: &QString,
    ) -> QString {
        let (name, dest, options) = (
            device_name.to_string(),
            dest_url.to_string(),
            options.to_string(),
        );
        self.text("exportPack", move |r| r.export_pack(&name, &dest, &options))
    }

    fn export_pack_async(
        self: Pin<&mut Self>,
        device_name: &QString,
        dest_url: &QString,
        options: &QString,
    ) -> QString {
        let (name, dest, options) = (
            device_name.to_string(),
            dest_url.to_string(),
            options.to_string(),
        );
        // The worker's log lines go out from its thread; its text goes to the Qt thread
        // (nothing when the model is gone: the window closed while it ran).
        let thread = self.qt_thread();
        let done: Done = Box::new(move |text, log| {
            for event in log {
                match event {
                    Event::LogException(line, why) => log_exception(&line, &why),
                    Event::LogStartFailed(line, why) => log_start_failed(&line, &why),
                    _ => {}
                }
            }
            thread.queue(move |model| model.finish_export(&text)).ok();
        });
        self.text("exportPackAsync", move |r| {
            r.export_pack_async(&name, &dest, &options, done)
        })
    }

    /// `_pack_done`, on the Qt thread.
    fn finish_export(self: Pin<&mut Self>, result: &str) {
        let result = result.to_owned();
        self.run("packDone", (), move |r| {
            r.pack_done(&result);
            Ok(())
        });
    }

    fn import_pack(
        self: Pin<&mut Self>,
        zip_url: &QString,
        target_name: &QString,
        selection: &QString,
    ) -> QString {
        let (url, target, selection) = (
            zip_url.to_string(),
            target_name.to_string(),
            selection.to_string(),
        );
        self.text("importPack", move |r| {
            r.import_pack(&url, &target, &selection)
        })
    }

    fn preview_pack_import(
        self: Pin<&mut Self>,
        zip_url: &QString,
        target_name: &QString,
        selection: &QString,
    ) -> QString {
        let (url, target, selection) = (
            zip_url.to_string(),
            target_name.to_string(),
            selection.to_string(),
        );
        self.text("previewPackImport", move |r| {
            r.preview_pack_import(&url, &target, &selection)
        })
    }

    fn undo_pack_import(self: Pin<&mut Self>, force: bool) -> QString {
        self.text("undoPackImport", move |r| r.undo_pack_import(force))
    }

    fn keep_pack_import(self: Pin<&mut Self>) {
        self.run("keepPackImport", (), |r| r.keep_pack_import());
    }

    fn drop_pack_preview(self: Pin<&mut Self>) {
        self.run("dropPackPreview", (), |r| r.drop_pack_preview());
    }

    fn can_undo_pack_import(self: Pin<&mut Self>) -> bool {
        self.run("canUndoPackImport", false, |r| r.can_undo_pack_import())
    }

    fn show_folder(self: Pin<&mut Self>, folder_url: &QString) {
        let url = folder_url.to_string();
        self.run("showFolder", (), move |r| {
            Ok(r.backend.show_folder(&url)?)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{log_exception, log_start_failed};
    use crate::test_log::{capture_logs, logged};

    /// The two log lines of an exception go out as one record on target `system` (Python's
    /// `logger.exception(text)` without a traceback: accepted difference, user 2026-12-12).
    #[test]
    fn an_exception_is_logged_as_the_text_then_the_exception_line() {
        capture_logs();
        log_exception(
            "Export / Import Device: pack_done raised",
            "OSError: disk full (pack-model-test)",
        );
        assert!(logged(
            "ERROR: Export / Import Device: pack_done raised\nOSError: disk full (pack-model-test)"
        ));
    }

    /// A worker that could not start is logged as `RuntimeError: <why>` under the text.
    #[test]
    fn a_thread_that_could_not_start_is_logged_as_a_runtime_error() {
        capture_logs();
        log_start_failed("Export: could not start (pack-model-test)", "no thread");
        assert!(logged(
            "ERROR: Export: could not start (pack-model-test)\nRuntimeError: no thread"
        ));
    }
}
