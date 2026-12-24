// SPDX-License-Identifier: GPL-3.0-only

//! Checks layouts and declarations against `test/golden_files/driver_abi.json`, and the
//! loaders' errors. Never loads a real driver DLL: loader tests use paths that do not exist.

use core::any::type_name;
use core::ffi::c_void;
use core::mem::{align_of, offset_of, size_of};
use core::ptr::NonNull;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use gremlin_core::GremlinError;
use serde_json::Value;

use crate::abi::{AxisMap, DeviceSummary, Guid, JoystickInputData, XusbReport};
use crate::dill::{self, DeviceChangeCallback, Dill, DillFunctions, EventCallback};
use crate::dll::SymbolSource;
use crate::vigem::{self, ViGEm, ViGEmFunctions};
use crate::vjoy::{self, VJoy, VJoyFunctions};
use crate::DllError;

/// Argument and return type names of a C function-pointer type.
pub(crate) trait Signature {
    fn args() -> Vec<&'static str>;
    fn ret() -> &'static str;
}

macro_rules! impl_signature {
    ($($arg:ident),*) => {
        impl<R, $($arg),*> Signature for unsafe extern "C" fn($($arg),*) -> R {
            fn args() -> Vec<&'static str> {
                vec![$(type_name::<$arg>()),*]
            }
            fn ret() -> &'static str {
                type_name::<R>()
            }
        }
    };
}

impl_signature!();
impl_signature!(A);
impl_signature!(B, A);
impl_signature!(C, B, A);

/// Where Rust declares a 4-byte `BOOL` and the old program declared `c_bool`: (DLL, function,
/// argument index or `None` for the return value).
const BOOL_WIDENED: &[(&str, &str, Option<usize>)] = &[
    ("vjoy", "vJoyEnabled", None),
    ("vjoy", "AcquireVJD", None),
    ("vjoy", "GetVJDAxisMax", None),
    ("vjoy", "GetVJDAxisMin", None),
    ("vjoy", "UpdateVJD", None),
    ("vjoy", "ResetVJD", None),
    ("vjoy", "ResetButtons", None),
    ("vjoy", "ResetPovs", None),
    ("vjoy", "SetAxis", None),
    ("vjoy", "SetBtn", None),
    ("vjoy", "SetBtn", Some(0)),
    ("vjoy", "SetDiscPov", None),
    ("vjoy", "SetContPov", None),
];

/// Golden structure name to Rust type name.
const STRUCTS: &[(&str, &str)] = &[
    ("_GUID", "Guid"),
    ("_JoystickInputData", "JoystickInputData"),
    ("_AxisMap", "AxisMap"),
    ("_DeviceSummary", "DeviceSummary"),
    ("XUSB_REPORT", "XusbReport"),
];

fn golden() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/driver_abi.json");
    let text = std::fs::read_to_string(&path).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// True when the Rust type `rust` matches the golden ctypes name `ctype`.
fn type_matches(rust: &str, ctype: &str) -> bool {
    match ctype {
        "void" => rust == "()",
        "c_ulong" => rust == "u32",
        "c_long" => rust == "i32",
        "c_ushort" => rust == "u16",
        "c_short" => rust == "i16",
        "c_ubyte" | "c_bool" => rust == "u8",
        "c_wchar_p" => rust == "*const u16",
        "c_void_p" => rust.starts_with("*mut ") || rust.starts_with("*const "),
        "callback" => rust.starts_with("core::option::Option<unsafe extern \"C\" fn("),
        _ => STRUCTS
            .iter()
            .find(|(g, _)| *g == ctype)
            .is_some_and(|(_, r)| rust == format!("gremlin_drivers::abi::{r}")),
    }
}

type Signatures = Vec<(&'static str, Vec<&'static str>, &'static str)>;

/// Compares declared signatures with a golden `functions` or `callbacks` table; returns
/// the mismatching slots as (function, argument index or None, golden type, Rust type).
fn compare(
    dll: &str,
    declared: &Signatures,
    table: &Value,
) -> Vec<(String, Option<usize>, String, String)> {
    let table = table.as_object().unwrap();
    let golden_names: BTreeSet<&str> = table.keys().map(String::as_str).collect();
    let declared_names: BTreeSet<&str> = declared.iter().map(|(n, _, _)| *n).collect();
    assert_eq!(
        declared_names, golden_names,
        "{dll}: declared names differ from driver_abi.json"
    );
    assert_eq!(declared.len(), declared_names.len(), "{dll}: a name twice");

    let mut mismatches = Vec::new();
    for (name, args, ret) in declared {
        let entry = &table[*name];
        assert_eq!(entry["convention"], "cdecl", "{dll} {name}: convention");
        let golden_args: Vec<&str> = entry["argtypes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        assert_eq!(
            args.len(),
            golden_args.len(),
            "{dll} {name}: argument count"
        );
        let slots = args
            .iter()
            .zip(&golden_args)
            .enumerate()
            .map(|(i, (r, g))| (Some(i), *r, *g))
            .chain([(None, *ret, entry["restype"].as_str().unwrap())]);
        for (slot, rust, ctype) in slots {
            if !type_matches(rust, ctype) {
                mismatches.push((name.to_string(), slot, ctype.to_owned(), rust.to_owned()));
            }
        }
    }
    mismatches
}

#[test]
fn functions_and_callbacks_match_driver_abi_json() {
    let golden = golden();
    assert_eq!(golden["pointer_size"], 8);
    let tables: [(&str, &str, Signatures, Signatures); 3] = [
        (
            "dill",
            dill::DLL_NAME,
            DillFunctions::signatures(),
            vec![
                (
                    dill::CALLBACK_NAMES[0],
                    <EventCallback as Signature>::args(),
                    <EventCallback as Signature>::ret(),
                ),
                (
                    dill::CALLBACK_NAMES[1],
                    <DeviceChangeCallback as Signature>::args(),
                    <DeviceChangeCallback as Signature>::ret(),
                ),
            ],
        ),
        ("vjoy", vjoy::DLL_NAME, VJoyFunctions::signatures(), vec![]),
        (
            "vigem",
            vigem::DLL_NAME,
            ViGEmFunctions::signatures(),
            vec![],
        ),
    ];

    let mut widened = BTreeSet::new();
    for (key, dll_name, functions, callbacks) in &tables {
        let section = &golden[*key];
        assert_eq!(section["dll"], *dll_name);
        for entry in section["functions"].as_object().unwrap().values() {
            assert_eq!(entry["declared"], true);
        }
        let mut mismatches = compare(key, functions, &section["functions"]);
        mismatches.extend(compare(key, callbacks, &section["callbacks"]));
        for (name, slot, ctype, rust) in mismatches {
            assert!(
                ctype == "c_bool" && rust == "i32",
                "{key} {name} {slot:?}: Rust {rust} does not match {ctype}"
            );
            widened.insert((key.to_string(), name, slot));
        }
    }
    let expected: BTreeSet<_> = BOOL_WIDENED
        .iter()
        .map(|(d, n, s)| (d.to_string(), n.to_string(), *s))
        .collect();
    assert_eq!(widened, expected, "BOOL widenings differ from BOOL_WIDENED");
}

#[test]
fn declared_names_are_the_table_fields() {
    assert_eq!(DillFunctions::NAMES.len(), 10);
    assert_eq!(VJoyFunctions::NAMES.len(), 24);
    assert_eq!(ViGEmFunctions::NAMES.len(), 14);
    let sig_names: Vec<_> = VJoyFunctions::signatures()
        .into_iter()
        .map(|(n, _, _)| n)
        .collect();
    assert_eq!(sig_names, VJoyFunctions::NAMES);
}

struct Layout {
    rust: &'static str,
    size: usize,
    align: usize,
    fields: Vec<(&'static str, usize, usize)>,
}

fn field_size<T, F>(_: impl Fn(&T) -> &F) -> usize {
    size_of::<F>()
}

macro_rules! layout {
    ($ty:ident { $($golden:literal: $field:ident),* $(,)? }) => {
        Layout {
            rust: stringify!($ty),
            size: size_of::<$ty>(),
            align: align_of::<$ty>(),
            fields: vec![$(
                ($golden, offset_of!($ty, $field), field_size(|s: &$ty| &s.$field)),
            )*],
        }
    };
}

fn layouts() -> Vec<Layout> {
    vec![
        layout!(Guid { "Data1": data1, "Data2": data2, "Data3": data3, "Data4": data4 }),
        layout!(JoystickInputData {
            "device_guid": device_guid,
            "input_type": input_type,
            "input_index": input_index,
            "value": value,
        }),
        layout!(AxisMap { "linear_index": linear_index, "axis_index": axis_index }),
        layout!(DeviceSummary {
            "device_guid": device_guid,
            "vendor_id": vendor_id,
            "product_id": product_id,
            "joystick_id": joystick_id,
            "name": name,
            "axis_count": axis_count,
            "button_count": button_count,
            "hat_count": hat_count,
            "axis_map": axis_map,
        }),
        layout!(XusbReport {
            "wButtons": w_buttons,
            "bLeftTrigger": b_left_trigger,
            "bRightTrigger": b_right_trigger,
            "sThumbLX": s_thumb_lx,
            "sThumbLY": s_thumb_ly,
            "sThumbRX": s_thumb_rx,
            "sThumbRY": s_thumb_ry,
        }),
    ]
}

#[test]
fn structures_match_driver_abi_json() {
    let golden = golden();
    let mut golden_structs = BTreeMap::new();
    for key in ["dill", "vjoy", "vigem"] {
        for (name, entry) in golden[key]["structures"].as_object().unwrap() {
            golden_structs.insert(name.clone(), entry.clone());
        }
    }
    let names: BTreeSet<&str> = golden_structs.keys().map(String::as_str).collect();
    let declared: BTreeSet<&str> = STRUCTS.iter().map(|(g, _)| *g).collect();
    assert_eq!(names, declared, "structures differ from driver_abi.json");

    let layouts = layouts();
    for (golden_name, rust_name) in STRUCTS {
        let entry = &golden_structs[*golden_name];
        let layout = layouts.iter().find(|l| l.rust == *rust_name).unwrap();
        assert_eq!(entry["kind"], "struct", "{golden_name}");
        assert!(entry["pack"].is_null(), "{golden_name}: packed");
        assert_eq!(entry["size"], layout.size, "{golden_name} size");
        assert_eq!(entry["alignment"], layout.align, "{golden_name} alignment");
        let golden_fields: Vec<(String, u64, u64)> = entry["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["name"].as_str().unwrap().to_owned(),
                    f["offset"].as_u64().unwrap(),
                    f["size"].as_u64().unwrap(),
                )
            })
            .collect();
        let rust_fields: Vec<(String, u64, u64)> = layout
            .fields
            .iter()
            .map(|(n, o, s)| ((*n).to_owned(), *o as u64, *s as u64))
            .collect();
        assert_eq!(rust_fields, golden_fields, "{golden_name} fields");
    }
}

/// A path in a folder that does not exist, so nothing can be loaded from it.
fn absent(file: &str) -> PathBuf {
    std::env::temp_dir()
        .join("gremlin-drivers-test-no-such-folder-7f3a9c")
        .join(file)
}

/// SAFETY-REAL-MODE: in a test no driver DLL is loaded at all, whatever the path (an absent
/// folder here, so even a missing guard would only fail to load). The error names the DLL.
#[test]
fn loaders_refuse_while_real_mode_is_off() {
    match Dill::load(&absent("dill.dll")) {
        Err(DllError::Refused { dll }) => assert_eq!(dll, "dill.dll"),
        other => panic!("expected a refusal, got {:?}", other.err()),
    }
    match ViGEm::load(&absent("ViGEmClient.dll")) {
        Err(DllError::Refused { dll }) => assert_eq!(dll, "ViGEmClient.dll"),
        other => panic!("expected a refusal, got {:?}", other.err()),
    }
    match VJoy::load(&absent("fake-vjoy.dll")) {
        Err(DllError::Refused { dll }) => assert_eq!(dll, "vJoyInterface.dll"),
        other => panic!("expected a refusal, got {:?}", other.err()),
    }
}

/// RUST-DRV-VJOY-NAME: the old program's guard decides by the
/// lower-cased base name alone, in any folder, so Rust does the same: a copy under another
/// name is not "the real DLL" to either (a renamed copy cannot be told apart by name).
/// Windows only: the paths are Windows paths (`C:\...`), which Linux does not split.
/// These guard the real-DLL refusal, so they must keep running on the PC.
#[cfg(windows)]
#[test]
fn vjoy_refusal_is_by_base_name_only_as_in_python() {
    for refused in [
        r"vJoyInterface.dll",
        r"VJOYINTERFACE.DLL",
        r"C:\anywhere\vjoyinterface.dll",
        "sub/dir/vJoyInterface.dll",
    ] {
        assert!(vjoy::is_real_vjoy(Path::new(refused)), "{refused}");
        assert!(!vjoy::load_allowed(Path::new(refused), None), "{refused}");
    }
    for allowed in [
        "vJoyInterface2.dll",
        "my-vjoy.dll",
        "vJoyInterface.dll.bak",
        r"C:\vJoyInterface.dll\fake.dll",
    ] {
        assert!(!vjoy::is_real_vjoy(Path::new(allowed)), "{allowed}");
        assert!(vjoy::load_allowed(Path::new(allowed), None), "{allowed}");
    }
}

// Windows only: the real DLL path is a Windows path. Guards the real-DLL refusal on the PC.
#[cfg(windows)]
#[test]
fn vjoy_loader_refuses_the_real_dll_without_the_variable() {
    // This crate's tests are a test run from the start.
    assert!(vjoy::is_test_run());
    let real = Path::new(r"C:\Program Files\vJoy\x64\vJoyInterface.dll");
    assert!(vjoy::is_real_vjoy(real));
    assert!(vjoy::is_real_vjoy(Path::new("VJOYINTERFACE.DLL")));
    assert!(!vjoy::load_allowed(real, None));
    assert!(!vjoy::load_allowed(real, Some("0")));
    assert!(vjoy::load_allowed(real, Some("1")));
    assert!(vjoy::load_allowed(Path::new("fake-vjoy.dll"), None));
    // Absent folder: even with GREMLIN_REAL_VJOY=1 set, nothing can load.
    let err = VJoy::load(&absent("vJoyInterface.dll")).err().unwrap();
    if std::env::var(vjoy::REAL_VJOY_ENV).as_deref() != Ok("1") {
        assert!(matches!(err, DllError::RealVJoyRefused { .. }), "{err}");
    }
    assert!(GremlinError::from(err).is_vjoy());
}

/// D-14-ERRORS-LOG-WHEN-MADE: a refused or failed DLL load is Rust-only (the old program prints an
/// `OSError`), so turning it into a `GremlinError` writes no line. Fails on the old code,
/// where the conversion went through the logging constructors.
#[test]
fn a_dll_load_error_becomes_a_gremlin_error_without_a_log_line() {
    crate::test_log::capture_logs();
    let _ = GremlinError::from(DllError::RealVJoyRefused {
        path: "g4-unique-dll-path".into(),
    });
    let _ = GremlinError::from(DllError::MissingSymbol {
        dll: "g4-unique-dll",
        symbol: "x",
    });
    assert!(crate::test_log::lines()
        .iter()
        .all(|l| !l.contains("g4-unique-dll")));
}

/// Symbols from a name list; addresses are dangling and never called.
struct FakeExports(HashSet<&'static str>);

impl SymbolSource for FakeExports {
    fn address(&self, name: &str) -> Option<NonNull<c_void>> {
        self.0.contains(name).then(NonNull::dangling)
    }
}

fn exports_without(names: &[&'static str], missing: &str) -> FakeExports {
    FakeExports(names.iter().copied().filter(|n| *n != missing).collect())
}

#[test]
fn resolve_names_the_missing_function() {
    assert!(DillFunctions::resolve("dill.dll", &exports_without(DillFunctions::NAMES, "")).is_ok());
    assert!(VJoyFunctions::resolve("x", &exports_without(VJoyFunctions::NAMES, "")).is_ok());
    assert!(ViGEmFunctions::resolve("x", &exports_without(ViGEmFunctions::NAMES, "")).is_ok());

    let err = DillFunctions::resolve(
        "dill.dll",
        &exports_without(DillFunctions::NAMES, "get_hat"),
    )
    .err()
    .unwrap();
    assert_eq!(err.to_string(), "dill.dll has no function get_hat");
    assert!(!GremlinError::from(err).is_vjoy());

    let err = VJoyFunctions::resolve(
        vjoy::DLL_NAME,
        &exports_without(VJoyFunctions::NAMES, "SetBtn"),
    )
    .err()
    .unwrap();
    assert!(matches!(
        err,
        DllError::MissingSymbol {
            symbol: "SetBtn",
            ..
        }
    ));
    assert!(GremlinError::from(err).is_vjoy());

    let err = ViGEmFunctions::resolve(
        vigem::DLL_NAME,
        &exports_without(ViGEmFunctions::NAMES, "vigem_target_x360_update"),
    )
    .err()
    .unwrap();
    assert!(matches!(
        err,
        DllError::MissingSymbol {
            symbol: "vigem_target_x360_update",
            ..
        }
    ));
}
