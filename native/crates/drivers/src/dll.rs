// SPDX-License-Identifier: GPL-3.0-only

//! Opening a DLL and resolving its declared functions by name.

use core::ffi::c_void;
use core::ptr::NonNull;
use std::path::Path;

use gremlin_core::error::ErrorText;
use gremlin_core::GremlinError;
use libloading::Library;

/// A DLL could not be loaded or lacks a declared function.
#[derive(Debug, thiserror::Error)]
pub enum DllError {
    /// The file could not be loaded.
    #[error("Could not load {dll} from {path}: {}", load_reason(.source))]
    Load {
        dll: &'static str,
        path: String,
        #[source]
        source: libloading::Error,
    },
    /// The DLL loaded but does not export a declared function.
    #[error("{dll} has no function {symbol}")]
    MissingSymbol {
        dll: &'static str,
        symbol: &'static str,
    },
    /// Real mode is off (a test, test mode, or a test exe started without cargo): no driver
    /// DLL is loaded (SAFETY-REAL-MODE).
    #[error("Refused to load {dll}: {}", gremlin_core::real_mode::REFUSED_TEXT)]
    Refused { dll: &'static str },
    /// The real vJoy DLL without `GREMLIN_REAL_VJOY=1`.
    #[error("Refused to load {path}: the real vJoy DLL needs GREMLIN_REAL_VJOY=1")]
    RealVJoyRefused { path: String },
}

/// Why the load failed, with Windows' own reason: libloading's text names only the call.
fn load_reason(error: &libloading::Error) -> String {
    match std::error::Error::source(error) {
        Some(reason) => format!("{error}: {reason}"),
        None => error.to_string(),
    }
}

impl From<DllError> for GremlinError {
    fn from(err: DllError) -> Self {
        let vjoy = matches!(
            &err,
            DllError::RealVJoyRefused { .. }
                | DllError::Refused {
                    dll: crate::vjoy::DLL_NAME,
                }
                | DllError::Load {
                    dll: crate::vjoy::DLL_NAME,
                    ..
                }
                | DllError::MissingSymbol {
                    dll: crate::vjoy::DLL_NAME,
                    ..
                }
        );
        // A load failure is an OSError that the vJoy interface prints, not a GremlinError.
        // UNLOGGED: Rust-only conversion of a DLL load failure.
        let text = ErrorText::unlogged(err.to_string());
        if vjoy {
            GremlinError::VJoy(text)
        } else {
            GremlinError::Gremlin(text)
        }
    }
}

/// Where symbol addresses come from: a loaded [`Library`], or a fake in tests.
pub(crate) trait SymbolSource {
    /// The address of the exported symbol `name`, if there is one.
    fn address(&self, name: &str) -> Option<NonNull<c_void>>;
}

impl SymbolSource for Library {
    fn address(&self, name: &str) -> Option<NonNull<c_void>> {
        // SAFETY: the symbol is read as a plain address (`*mut c_void`); nothing is called
        // and the value is not used beyond `self`'s lifetime by this function.
        let symbol = unsafe { self.get::<*mut c_void>(name) }.ok()?;
        NonNull::new(*symbol)
    }
}

/// Loads the DLL at `path`.
pub(crate) fn open(dll: &'static str, path: &Path) -> Result<Library, DllError> {
    if gremlin_core::real_mode::refused() {
        return Err(DllError::Refused { dll });
    }
    // SAFETY: loading runs the DLL's start-up code. Callers pass only the driver DLL they
    // name (dill, vJoy, ViGEm), which are made to be loaded into a process; the vJoy
    // loader refuses the real vJoy DLL unless asked for it.
    unsafe { Library::new(path) }.map_err(|source| DllError::Load {
        dll,
        path: path.display().to_string(),
        source,
    })
}

/// Declares a DLL's function table: one public function-pointer field per export,
/// `NAMES` in declaration order, and `resolve` that looks every one up by name.
macro_rules! dll_functions {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$fmeta:meta])* $field:ident: $ty:ty = $symbol:literal, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug)]
        pub struct $name {
            $( $(#[$fmeta])* pub $field: $ty, )*
        }

        impl $name {
            /// Every exported function name, in declaration order.
            pub const NAMES: &'static [&'static str] = &[$($symbol),*];

            /// Looks up every function; the first missing one is named in the error.
            pub(crate) fn resolve(
                dll: &'static str,
                source: &impl $crate::dll::SymbolSource,
            ) -> Result<Self, $crate::DllError> {
                Ok(Self {
                    $(
                        $field: {
                            let address = source.address($symbol).ok_or(
                                $crate::DllError::MissingSymbol { dll, symbol: $symbol },
                            )?;
                            // SAFETY: `address` is the non-null export named `$symbol`, and
                            // `$ty` is its declared C signature (checked against
                            // driver_abi.json). A function pointer and a data pointer have
                            // the same size on 64-bit Windows.
                            unsafe {
                                core::mem::transmute::<core::ptr::NonNull<core::ffi::c_void>, $ty>(
                                    address,
                                )
                            }
                        },
                    )*
                })
            }

            /// (name, argument type names, return type name) per function, for the golden test.
            #[cfg(test)]
            pub(crate) fn signatures() -> Vec<(&'static str, Vec<&'static str>, &'static str)> {
                use $crate::golden_tests::Signature;
                vec![$( ($symbol, <$ty as Signature>::args(), <$ty as Signature>::ret()), )*]
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start error box showed only "LoadLibraryExW failed", without the reason.
    // Windows' own LoadLibraryExW reason (error 126) exists only on Windows.
    #[cfg(windows)]
    #[test]
    fn a_failed_load_names_windows_own_reason() {
        let missing = std::env::temp_dir().join("gremlin_no_such_folder/none.dll");
        // SAFETY: the file does not exist, so nothing is loaded or run.
        let source = unsafe { Library::new(&missing) }.unwrap_err();
        let reason = std::error::Error::source(&source).unwrap().to_string();
        let text = DllError::Load {
            dll: "dill.dll",
            path: "X".to_owned(),
            source,
        }
        .to_string();
        assert!(reason.contains("126"), "{reason}");
        assert_eq!(
            text,
            format!("Could not load dill.dll from X: LoadLibraryExW failed: {reason}")
        );
    }
}
