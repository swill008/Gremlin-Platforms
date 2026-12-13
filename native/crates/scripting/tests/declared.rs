// SPDX-License-Identifier: GPL-3.0-only

//! What the Scripts page reads of a script: the variables its top-level code declared (in
//! order, with their defaults and valid types) and why a load failed, in the words of
//! Python's `describe_load_error`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::keys::KeyTables;
use gremlin_core::script_list::{Declared, ScriptLoader, Shape};
use gremlin_scripting::{ScriptDeclarer, ScriptHost, ScriptServices};

/// Python starts once per process; tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn declarer() -> ScriptDeclarer {
    ScriptDeclarer::new(
        ScriptServices::default().key_layout,
        Arc::new(Mutex::new(KeyTables::new())),
    )
}

fn written(name: &str, source: &str) -> std::io::Result<PathBuf> {
    let folder = std::env::temp_dir().join(format!("gremlin-declared-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(name);
    std::fs::write(&path, source)?;
    Ok(path)
}

#[test]
fn the_variables_come_in_the_order_the_script_made_them_with_their_defaults() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let list = declarer().declare(&fixture("saved_values.py")).unwrap();
    let shape = |name: &str| -> &Shape {
        &list
            .iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("{name} is declared"))
            .shape
    };
    let names: Vec<&str> = list.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(
        names,
        ["Mode", "Button", "Flag", "Gain", "Count", "Label", "Choice", "Target", "Logical"]
    );
    assert_eq!(shape("Mode"), &Shape::Mode);
    assert_eq!(shape("Flag"), &Shape::Bool { value: false });
    assert_eq!(
        shape("Gain"),
        &Shape::Float {
            value: 0.5,
            min: -2.0,
            max: 2.0
        }
    );
    assert_eq!(
        shape("Count"),
        &Shape::Int {
            value: 3,
            min: 0,
            max: 10
        }
    );
    assert_eq!(
        shape("Label"),
        &Shape::String {
            value: "hi".to_owned()
        }
    );
    assert_eq!(
        shape("Choice"),
        &Shape::Selection {
            options: vec!["a".to_owned(), "b".to_owned()],
            index: 0
        }
    );
    assert_eq!(
        shape("Button"),
        &Shape::PhysicalInput {
            valid_types: vec![InputType::JoystickButton, InputType::JoystickAxis]
        }
    );
    assert_eq!(
        shape("Target"),
        &Shape::VirtualInput {
            valid_types: vec![InputType::JoystickButton]
        }
    );
    assert_eq!(
        shape("Logical"),
        &Shape::LogicalDevice {
            valid_types: vec![InputType::JoystickButton]
        }
    );
    let button: &Declared = list.iter().find(|d| d.name == "Button").unwrap();
    assert!(!button.is_optional);
    assert_eq!(button.description, "A stick button");
}

#[test]
fn an_osc_variable_without_types_takes_python_s_default_pair() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let path = written(
        "osc_default.py",
        "from gremlin import user_script\nosc = user_script.OscInputVariable(\"Osc\", \"An address\", True)\n",
    )
    .unwrap();
    let list = declarer().declare(&path).unwrap();
    assert_eq!(
        list[0].shape,
        Shape::OscInput {
            valid_types: vec![InputType::JoystickAxis, InputType::JoystickButton]
        }
    );
}

#[test]
fn a_load_failure_is_said_as_python_describes_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let declare = |name: &str, source: &str| declarer().declare(&written(name, source).unwrap());
    assert_eq!(
        declare("raises.py", "raise ValueError('nope')\n"),
        Err("ValueError: nope".to_owned())
    );
    assert_eq!(
        declare("syntax.py", "x = 1\ndef broken(:\n    pass\n"),
        Err("Syntax error, line 2: invalid syntax".to_owned())
    );
    assert_eq!(
        declare("name.py", "undefined_name\n"),
        Err("NameError: name 'undefined_name' is not defined".to_owned())
    );
    // A `GremlinError` is its own text, without the host's "Script: " lead.
    assert_eq!(
        declare(
            "plugin.py",
            "from gremlin import user_script\nuser_script.SelectionVariable('S', 'd', True, ['a'], 4)\n"
        ),
        Err("Default index 4 is out of range for option list of length 1 for selection variable 'S'"
            .to_owned())
    );
    let missing = std::env::temp_dir().join("gremlin-declared-missing.py");
    assert_eq!(
        declarer().declare(&missing),
        Err("File not found".to_owned())
    );
}

#[test]
fn the_time_limit_is_said_without_the_script_lead() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let path = written("slow.py", "import time\ntime.sleep(3)\n").unwrap();
    let services = ScriptServices {
        top_level_limit: std::time::Duration::from_millis(300),
        ..ScriptServices::default()
    };
    let failure = ScriptHost::load_described(&path, &[], services)
        .err()
        .unwrap();
    assert_eq!(
        failure.described,
        "Its top-level code did not finish within 0.3 s (it may loop or wait)"
    );
    assert!(failure
        .error
        .to_string()
        .starts_with("Script: Its top-level code"));
}
