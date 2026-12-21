// SPDX-License-Identifier: GPL-3.0-only

use std::sync::{Arc, Mutex};

use gremlin_core::error::GremlinError;
use gremlin_core::event::InputType;
use gremlin_core::keys::Key;

use super::*;

/// What the old util module's to local path answered (the old program, 2026-12-12).
#[cfg(feature = "qt_base")] // used only by the tests that read `file:` text (Qt)
const TO_LOCAL_PATH: &[(&str, &str)] = &[
    (
        "file:///C:/Scripts/my%20script.py",
        "C:\\Scripts\\my script.py",
    ),
    ("file:///c:/x/y.py", "c:\\x\\y.py"),
    ("file:C:/x/y.py", "C:\\x\\y.py"),
    ("file:/C:/x/y.py", "C:\\x\\y.py"),
    (
        "file://server/share/dir/s.py",
        "\\\\server\\share\\dir\\s.py",
    ),
    ("file://localhost/C:/a.py", r"\\localhost\C:\a.py"),
    ("file:///", "\\"),
    ("file:", "."),
    ("  C:/Scripts/a.py  ", "C:\\Scripts\\a.py"),
    ("C:/Scripts/b.py", "C:\\Scripts\\b.py"),
    ("", "."),
    ("   ", "."),
    ("file:///C:/%C3%A4/x.py", r"C:\ä\x.py"),
    ("relative/path.py", "relative\\path.py"),
    ("file:///C:/a.py?x=1#frag", "C:\\a.py"),
    ("file:///D:/with%2Fslash.py", "D:\\with\\slash.py"),
    ("file:///home/user/a.py", "\\home\\user\\a.py"),
    ("file:///C:/dir/", "C:\\dir"),
    ("file:///C:/a%zz.py", "C:\\a%zz.py"),
    ("C:\\Scripts\\c.py", "C:\\Scripts\\c.py"),
    ("file:///C:/a//b/./c.py", "C:\\a\\b\\c.py"),
    ("FILE:///C:/up.py", "FILE:\\C:\\up.py"),
];

#[derive(Default)]
struct Calls {
    log: Mutex<Vec<String>>,
}

impl Calls {
    fn push(&self, text: impl Into<String>) {
        self.log.lock().unwrap().push(text.into());
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }
}

struct FakeHost {
    calls: Arc<Calls>,
    valid_types: Vec<InputType>,
    started: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
}

impl FakeHost {
    fn new(calls: Arc<Calls>) -> Self {
        Self {
            calls,
            valid_types: vec![InputType::JoystickAxis, InputType::JoystickButton],
            started: Mutex::new(Vec::new()),
        }
    }
}

impl ScriptHost for FakeHost {
    fn script_count(&self) -> usize {
        2
    }
    fn script(&self, row: usize) -> Option<ScriptRow> {
        match row {
            0 => Some(ScriptRow {
                path: "C:\\s\\a.py".into(),
                name: "a".into(),
                load_error: String::new(),
                starting: false,
                variables: vec![4, 7],
            }),
            1 => Some(ScriptRow {
                path: "C:\\s\\b.py".into(),
                name: "b".into(),
                load_error: "SyntaxError".into(),
                starting: true,
                variables: Vec::new(),
            }),
            _ => None,
        }
    }
    fn kind(&self, var: Handle) -> Option<Kind> {
        (var != 99).then_some(Kind::Bool)
    }
    fn add_script(&self, path: &str) -> Res<()> {
        self.calls.push(format!("add {path}"));
        Ok(())
    }
    fn index_of(&self, path: &str, name: &str) -> Res<i32> {
        self.calls.push(format!("index_of {path} {name}"));
        Ok(1)
    }
    fn remove_script(&self, path: &str, name: &str) -> Res<()> {
        self.calls.push(format!("remove {path} {name}"));
        Ok(())
    }
    fn rename_script(&self, path: &str, old: &str, new: &str) -> Res<()> {
        self.calls.push(format!("rename {path} {old} {new}"));
        Err(ScriptsError::Refused(
            "A script with that name exists".to_owned(),
        ))
    }
    fn on_started(&self, handler: Arc<dyn Fn() + Send + Sync>) {
        self.started.lock().unwrap().push(handler);
    }
    fn info(&self, _var: Handle) -> Res<VarInfo> {
        Ok(VarInfo {
            description: "d".into(),
            name: "n".into(),
            tag: "bool".into(),
            is_optional: false,
        })
    }
    fn is_valid(&self, _var: Handle) -> Res<bool> {
        Ok(true)
    }
    fn value(&self, _var: Handle) -> Res<Val> {
        Ok(Val::Bool(true))
    }
    fn set_value(&self, var: Handle, value: Val) -> Res<()> {
        self.calls.push(format!("set_value {var} {value:?}"));
        Ok(())
    }
    fn range(&self, _var: Handle) -> Res<(f64, f64)> {
        Ok((0.0, 1.0))
    }
    fn options(&self, _var: Handle) -> Res<Vec<String>> {
        Ok(vec!["x".into()])
    }
    fn valid_types(&self, _var: Handle) -> Res<Vec<InputType>> {
        Ok(self.valid_types.clone())
    }
    fn key_name(&self, _var: Handle) -> Res<Option<String>> {
        Ok(None)
    }
    fn set_key(&self, var: Handle, key: &Key) -> Res<()> {
        self.calls.push(format!(
            "set_key {var} {} {} {}",
            key.name(),
            key.scan_code(),
            key.is_extended()
        ));
        Ok(())
    }
    fn ld_label(&self, _var: Handle) -> Res<String> {
        Ok("Button 3".into())
    }
    fn ld_shown(&self, _var: Handle) -> Res<(InputType, i64)> {
        Ok((InputType::JoystickButton, 3))
    }
    fn ld_set(&self, var: Handle, input_type: InputType, id: i64) -> Res<()> {
        self.calls
            .push(format!("ld_set {var} {} {id}", input_type.name()));
        Ok(())
    }
    fn osc_choices(&self, _var: Handle) -> Res<Vec<(String, String)>> {
        Ok(Vec::new())
    }
    fn osc_is_missing(&self, _var: Handle) -> Res<bool> {
        Ok(false)
    }
    fn osc_uid(&self, _var: Handle) -> Res<Option<String>> {
        Ok(None)
    }
    fn set_osc_uid(&self, _var: Handle, _uid: &str) -> Res<()> {
        Ok(())
    }
    fn physical_label(&self, _var: Handle) -> Res<String> {
        Ok("Stick".into())
    }
    fn set_physical(&self, var: Handle, guid: &str, input_type: InputType, id: i64) -> Res<()> {
        self.calls.push(format!(
            "set_physical {var} {guid} {} {id}",
            input_type.name()
        ));
        Ok(())
    }
    fn virtual_type(&self, _var: Handle) -> Res<InputType> {
        Ok(InputType::JoystickHat)
    }
    fn set_virtual_type(&self, var: Handle, input_type: InputType) -> Res<()> {
        self.calls
            .push(format!("set_virtual_type {var} {}", input_type.name()));
        Ok(())
    }
    fn virtual_input_id(&self, _var: Handle) -> Res<i64> {
        Ok(2)
    }
    fn set_virtual_input_id(&self, _var: Handle, _id: i64) -> Res<()> {
        Ok(())
    }
    fn vjoy_id(&self, _var: Handle) -> Res<i64> {
        Ok(1)
    }
    fn set_vjoy_id(&self, _var: Handle, _id: i64) -> Res<()> {
        Ok(())
    }
}

struct FakeKeys;

impl KeyLookup for FakeKeys {
    fn key_from_code(&self, scan: u32, extended: bool) -> Result<Key, GremlinError> {
        if scan == 0xFF {
            return Err(GremlinError::keyboard(
                "Invalid scan code specified: (255, False)",
            ));
        }
        Ok(Key::new("A", scan, extended, 0x41))
    }
}

struct FakeIdentifiers;

impl IdentifierObjects for FakeIdentifiers {
    fn create(&self, parent: usize, input_type: InputType, id: i64) -> Res<usize> {
        Ok(parent
            + usize::try_from(id).unwrap()
            + usize::from(input_type == InputType::JoystickAxis))
    }
    fn fields(&self, address: usize) -> Res<(InputType, i64)> {
        Ok((InputType::JoystickButton, i64::try_from(address).unwrap()))
    }
}

fn rig() -> (RustScriptsBackend, Arc<Calls>, Arc<FakeHost>) {
    let calls = Arc::new(Calls::default());
    let host = Arc::new(FakeHost::new(calls.clone()));
    let backend =
        RustScriptsBackend::new(host.clone(), Arc::new(FakeKeys), Arc::new(FakeIdentifiers));
    (backend, calls, host)
}

#[cfg(feature = "qt_base")] // reads `file:` text: Qt's `toLocalFile` (`local_file`)
#[test]
fn a_chosen_file_address_becomes_the_local_path_python_made() {
    for (url, local) in TO_LOCAL_PATH {
        assert_eq!(&to_local_path(url), local, "{url:?}");
    }
    let (backend, calls, _) = rig();
    backend
        .add_script("file:///C:/Scripts/my%20script.py")
        .unwrap();
    assert_eq!(calls.take(), ["add C:\\Scripts\\my script.py"]);
}

#[test]
fn the_rows_show_the_scripts_texts() {
    let (b, _, _) = rig();
    assert_eq!(b.script_count(), 2);
    assert_eq!(b.script_text(0, Field::Path).unwrap(), "C:\\s\\a.py");
    assert_eq!(b.script_text(1, Field::Name).unwrap(), "b");
    assert_eq!(b.script_text(1, Field::LoadError).unwrap(), "SyntaxError");
    assert!(b.script_starting(1).unwrap());
    assert_eq!(b.script_variables(0).unwrap(), [4, 7]);
    for (row, err) in [
        (2, b.script_text(2, Field::Path).unwrap_err()),
        (2, b.script_starting(2).unwrap_err()),
        (9, b.script_variables(9).unwrap_err()),
    ] {
        assert_eq!(err, ScriptsError::OutOfRange(format!("no row {row}")));
        assert_eq!(err.to_string(), format!("out of range: no row {row}"));
    }
}

#[test]
fn a_variable_class_without_a_model_is_not_found() {
    let (b, _, _) = rig();
    assert_eq!(b.kind(4).unwrap(), Kind::Bool);
    assert_eq!(
        b.kind(99).unwrap_err(),
        ScriptsError::NotFound("no settings for this kind of variable".to_owned())
    );
}

#[test]
fn the_manager_calls_get_paths_as_python_wrote_them() {
    let (b, calls, _) = rig();
    assert_eq!(b.index_of("C:/s/a.py", "a").unwrap(), 1);
    b.remove_script("C:/s//a.py", "a").unwrap();
    let err = b.rename_script("C:/s/a.py", "a", "b").unwrap_err();
    assert_eq!(
        err,
        ScriptsError::Refused("A script with that name exists".to_owned())
    );
    assert_eq!(
        calls.take(),
        [
            "index_of C:\\s\\a.py a",
            "remove C:\\s\\a.py a",
            "rename C:\\s\\a.py a b"
        ]
    );
}

#[test]
fn input_types_have_the_profile_names_in_both_directions() {
    let (b, calls, _) = rig();
    assert_eq!(b.valid_types(4).unwrap(), ["axis", "button"]);
    assert_eq!(b.canonical_input_type(" HAT ").unwrap(), "hat");
    assert_eq!(
        b.canonical_input_type("stick").unwrap_err(),
        ScriptsError::Refused("Invalid type in lookup".to_owned())
    );
    assert_eq!(b.virtual_type(4).unwrap(), "hat");
    b.set_virtual_type(4, "Axis").unwrap();
    assert_eq!(calls.take(), ["set_virtual_type 4 axis"]);
    assert_eq!(b.ld_shown(4).unwrap(), ("button".to_owned(), 3));
}

#[test]
fn a_logical_device_control_is_chosen_only_when_its_type_is_valid() {
    let (b, calls, _) = rig();
    assert!(b.ld_choose(4, "axis", 2).unwrap());
    assert!(!b.ld_choose(4, "hat", 1).unwrap());
    assert!(b.ld_choose(4, "bogus", 1).is_err());
    assert_eq!(calls.take(), ["ld_set 4 axis 2"]);
}

#[test]
fn a_key_comes_from_its_scan_code() {
    let (b, calls, _) = rig();
    b.set_key(4, &[30, 1]).unwrap();
    assert_eq!(calls.take(), ["set_key 4 A 30 true"]);
    let err = b.set_key(4, &[0xFF, 0]).unwrap_err();
    assert_eq!(
        err,
        ScriptsError::Keyboard("Invalid scan code specified: (255, False)".to_owned())
    );
    assert!(calls.take().is_empty());
}

#[test]
fn a_physical_input_needs_a_real_device_id_and_type() {
    let (b, calls, _) = rig();
    let event = |guid: &str, kind: &str| JoystickEvent {
        device_guid: guid.into(),
        event_type: kind.into(),
        identifier: 5,
    };
    b.set_physical(
        4,
        &event("{ABCDEF01-2345-6789-ABCD-EF0123456789}", "button"),
    )
    .unwrap();
    b.set_physical(
        4,
        &event("urn:uuid:abcdef0123456789abcdef0123456789", "AXIS"),
    )
    .unwrap();
    assert_eq!(
        calls.take(),
        [
            "set_physical 4 abcdef01-2345-6789-abcd-ef0123456789 button 5",
            "set_physical 4 abcdef01-2345-6789-abcd-ef0123456789 axis 5"
        ]
    );
    assert_eq!(
        b.set_physical(4, &event("not-a-guid", "button"))
            .unwrap_err(),
        ScriptsError::BadValue("not a valid device id".to_owned())
    );
    assert!(b
        .set_physical(4, &event("abcdef0123456789abcdef0123456789", "wheel"))
        .is_err());
    assert!(calls.take().is_empty());
}

#[test]
fn identifier_objects_cross_with_type_names() {
    let (b, _, _) = rig();
    assert_eq!(b.identifier_object(100, "axis", 3).unwrap(), 104);
    assert_eq!(b.identifier_fields(7).unwrap(), ("button".to_owned(), 7));
    assert!(b.identifier_object(100, "bogus", 3).is_err());
}

#[test]
fn a_started_script_reaches_the_host_hook() {
    let (_, _, host) = rig();
    let count = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&count);
    host.on_started(Arc::new(move || *counter.lock().unwrap() += 1));
    for handler in host.started.lock().unwrap().iter() {
        handler();
    }
    assert_eq!(*count.lock().unwrap(), 1);
}

#[test]
fn values_pass_through_to_the_host_unchanged() {
    let (b, calls, _) = rig();
    b.set_value(4, Val::Float(0.5)).unwrap();
    assert_eq!(b.value(4).unwrap(), Val::Bool(true));
    assert_eq!(b.range(4).unwrap(), (0.0, 1.0));
    assert_eq!(calls.take(), ["set_value 4 Float(0.5)"]);
}

/// A `file:` URL reads as Qt's `QUrl(url).toLocalFile()` (the 45 URLs of the golden file made
/// by Qt for Python's `QUrl`, odd forms included): the path is the golden's local file through the
/// module's own path rules, "." where Qt names no file.
#[cfg(feature = "qt_base")]
#[test]
fn file_urls_read_as_qt_reads_them_scripts() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_setup_expected.json"
    );
    let g: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("golden")).unwrap();
    let rows = g["to_local_file"].as_array().expect("rows");
    assert!(rows.len() > 40, "the odd URLs are in the golden file");
    for row in rows {
        let (url, local) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        if !url.starts_with("file:") {
            continue;
        }
        let want = to_local_path(local);
        assert_eq!(to_local_path(url), want, "{row}");
    }
}

/// Gripe 2: a chosen name with %, # and + in it keeps those characters, and a space
/// (sent as %20) is a space; the choosers store this converter's answer.
#[cfg(feature = "qt_base")]
#[test]
fn a_chosen_name_with_percent_hash_plus_and_space_survives() {
    assert_eq!(
        to_local_path("file:///C:/My%20Stuff/100%25%20%23a+b.xml"),
        "C:\\My Stuff\\100% #a+b.xml"
    );
}

/// Gripe 2: no chooser cuts "file:///" off a picked address by hand (that stores %20 for
/// a space); every one goes through the converter.
#[test]
fn no_chooser_cuts_the_file_prefix_by_hand() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../");
    let mut bad = Vec::new();
    for folder in ["qml", "action_plugins"] {
        let mut stack = vec![root.join(folder)];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "qml") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    if text.contains("substring(\"file:///\".length)") {
                        bad.push(path.display().to_string());
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
