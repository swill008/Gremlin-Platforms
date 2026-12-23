// SPDX-License-Identifier: GPL-3.0-only

//! `UserTrace`: the QML singleton the shared controls report a use to (01 S227; `import
//! Gremlin.Backend`). `UserTrace.used(window, kind, id, text)` writes one USER line when the
//! Trace tab's User actions row is selected; the kind is "button", "menu-item", "select", "tab",
//! "shortcut" or "value", and an unknown kind does nothing. A value control writes only
//! "<id> changed", never the text. The rules and the line are `gremlin_core::trace_user`.
//! `commands.js` (`Commands.setUserTrace`) is handed this object by `Main.qml` and calls it from
//! the one action list and the command list; the style's value controls call it through
//! `Commands.valueUsed` and `Commands.tabUsed`.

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
        #[qml_singleton]
        type UserTrace = super::UserTraceRust;

        /// Whether the User actions row is on (one atomic load).
        #[qinvokable]
        fn active(self: &UserTrace) -> bool;

        /// A control was used (window title, kind, the control's id, its shown text).
        #[qinvokable]
        fn used(self: &UserTrace, window: &QString, kind: &QString, id: &QString, text: &QString);
    }
}

/// No state: every call goes to the program's tracer.
#[derive(Default)]
pub struct UserTraceRust;

impl qobject::UserTrace {
    fn active(&self) -> bool {
        gremlin_core::trace_user::active()
    }

    fn used(
        &self,
        window: &cxx_qt_lib::QString,
        kind: &cxx_qt_lib::QString,
        id: &cxx_qt_lib::QString,
        text: &cxx_qt_lib::QString,
    ) {
        gremlin_core::trace_user::used_by_key(
            &window.to_string(),
            &kind.to_string(),
            &id.to_string(),
            &text.to_string(),
        );
    }
}

#[cfg(test)]
mod tests;
