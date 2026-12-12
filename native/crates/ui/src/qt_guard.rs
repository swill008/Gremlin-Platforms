// SPDX-License-Identifier: GPL-3.0-only

//! Start-up guard: the Rust UI code and PySide6 must run on one Qt build. The Rust side is
//! compiled against a separate Qt copy (`QMAKE`) but loads PySide6's DLLs at run time, so
//! a PySide6 upgrade without a matching rebuild, or a second Qt on the DLL path, is refused
//! before any QML loads (RP-SPIKE recommendation; plan rust-port-screen-order.md H0).

/// The Qt the Rust UI code sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustQt {
    /// `QT_VERSION_STR` of the headers it was compiled against.
    pub built: String,
    /// `qVersion()` of the DLL it is bound to.
    pub running: String,
    /// Full path of that `Qt6Core.dll`.
    pub qtcore_path: String,
}

/// The Qt PySide6 reports (`PySide6.QtCore.qVersion()` and its `Qt6Core.dll` path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PySideQt {
    pub running: String,
    pub qtcore_path: String,
}

/// Why the guard refused to start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QtMismatch {
    #[error("Qt not identified: {0} is empty")]
    Unknown(&'static str),
    #[error("Qt version differs: the Rust UI code runs on Qt {rust}, PySide6 on Qt {pyside}")]
    Version { rust: String, pyside: String },
    #[error("the Rust UI code was built for Qt {built} but runs on Qt {running}; rebuild it")]
    Built { built: String, running: String },
    #[error("two Qt6Core.dll files: the Rust UI code uses {rust}, PySide6 uses {pyside}")]
    Path { rust: String, pyside: String },
}

/// Refuses unless both sides run the same Qt version from the same `Qt6Core.dll` and the
/// Rust side was built for exactly that version.
pub fn check(rust: &RustQt, pyside: &PySideQt) -> Result<(), QtMismatch> {
    for (value, name) in [
        (&rust.built, "the Rust build version"),
        (&rust.running, "the Rust Qt version"),
        (&rust.qtcore_path, "the Rust Qt6Core.dll path"),
        (&pyside.running, "the PySide6 Qt version"),
        (&pyside.qtcore_path, "the PySide6 Qt6Core.dll path"),
    ] {
        if value.trim().is_empty() {
            return Err(QtMismatch::Unknown(name));
        }
    }
    if rust.running.trim() != pyside.running.trim() {
        return Err(QtMismatch::Version {
            rust: rust.running.clone(),
            pyside: pyside.running.clone(),
        });
    }
    if rust.built.trim() != rust.running.trim() {
        return Err(QtMismatch::Built {
            built: rust.built.clone(),
            running: rust.running.clone(),
        });
    }
    if normalise_path(&rust.qtcore_path) != normalise_path(&pyside.qtcore_path) {
        return Err(QtMismatch::Path {
            rust: rust.qtcore_path.clone(),
            pyside: pyside.qtcore_path.clone(),
        });
    }
    Ok(())
}

/// Windows path compare form: no `\\?\` prefix, backslashes, lower case.
fn normalise_path(path: &str) -> String {
    let path = path.trim();
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    path.replace('/', "\\").to_lowercase()
}

/// The Qt this code is bound to, read through the C++ shim.
#[cfg(feature = "qt_base")]
pub fn rust_qt() -> RustQt {
    RustQt {
        built: gremlin_ui_shim::qt_build_version(),
        running: gremlin_ui_shim::qt_version(),
        qtcore_path: gremlin_ui_shim::qtcore_path(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DLL: &str = r"C:\Venv\Lib\site-packages\PySide6\Qt6Core.dll";

    fn rust(built: &str, running: &str, path: &str) -> RustQt {
        RustQt {
            built: built.into(),
            running: running.into(),
            qtcore_path: path.into(),
        }
    }

    fn pyside(running: &str, path: &str) -> PySideQt {
        PySideQt {
            running: running.into(),
            qtcore_path: path.into(),
        }
    }

    #[test]
    fn same_qt_passes() {
        assert_eq!(
            check(&rust("6.11.2", "6.11.2", DLL), &pyside("6.11.2", DLL)),
            Ok(())
        );
    }

    #[test]
    fn path_compare_ignores_case_slashes_and_long_prefix() {
        let other = r"\\?\c:/venv/lib/site-packages/pyside6/QT6CORE.DLL";
        assert_eq!(
            check(&rust("6.11.2", "6.11.2", other), &pyside("6.11.2", DLL)),
            Ok(())
        );
    }

    #[test]
    fn version_mismatch_refused() {
        assert_eq!(
            check(&rust("6.11.2", "6.11.2", DLL), &pyside("6.12.0", DLL)),
            Err(QtMismatch::Version {
                rust: "6.11.2".into(),
                pyside: "6.12.0".into()
            })
        );
    }

    #[test]
    fn built_for_other_version_refused() {
        assert_eq!(
            check(&rust("6.11.1", "6.11.2", DLL), &pyside("6.11.2", DLL)),
            Err(QtMismatch::Built {
                built: "6.11.1".into(),
                running: "6.11.2".into()
            })
        );
    }

    #[test]
    fn second_qtcore_refused() {
        let c_qt = r"C:\Qt\6.11.2\msvc2022_64\bin\Qt6Core.dll";
        assert_eq!(
            check(&rust("6.11.2", "6.11.2", c_qt), &pyside("6.11.2", DLL)),
            Err(QtMismatch::Path {
                rust: c_qt.into(),
                pyside: DLL.into()
            })
        );
    }

    #[test]
    fn empty_field_refused() {
        assert_eq!(
            check(&rust("6.11.2", "6.11.2", ""), &pyside("6.11.2", DLL)),
            Err(QtMismatch::Unknown("the Rust Qt6Core.dll path"))
        );
        assert_eq!(
            check(&rust("6.11.2", "6.11.2", DLL), &pyside(" ", DLL)),
            Err(QtMismatch::Unknown("the PySide6 Qt version"))
        );
    }

    #[test]
    fn message_names_both_sides() {
        let err = QtMismatch::Version {
            rust: "6.11.2".into(),
            pyside: "6.12.0".into(),
        };
        assert_eq!(
            err.to_string(),
            "Qt version differs: the Rust UI code runs on Qt 6.11.2, PySide6 on Qt 6.12.0"
        );
    }

    /// Feature `qt_base`: the shim reads the bound Qt (needs the Qt DLL folder on PATH).
    #[cfg(feature = "qt_base")]
    #[test]
    fn rust_qt_reads_the_bound_qt() {
        let qt = rust_qt();
        assert_eq!(qt.built, qt.running);
        assert!(qt.running.starts_with("6."), "{qt:?}");
        assert!(
            qt.qtcore_path.to_lowercase().ends_with("qt6core.dll"),
            "{qt:?}"
        );
        let same = PySideQt {
            running: qt.running.clone(),
            qtcore_path: qt.qtcore_path.clone(),
        };
        assert_eq!(check(&qt, &same), Ok(()));
    }
}
