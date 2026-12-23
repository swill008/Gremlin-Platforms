// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, plugins and scripts (01 S236, 15). New with the module; the tests do not compile on
//! today's code (`doctor_checks` does not exist there).

use super::*;

const BOTH: Scope = Scope {
    profile: true,
    settings: true,
};

fn plugin(name: &str, state: &str, note: &str) -> PluginFact {
    PluginFact {
        name: name.to_owned(),
        state: state.to_owned(),
        note: note.to_owned(),
    }
}

#[test]
fn a_failed_plugin_is_a_problem_with_its_note() {
    let lines = plugin_lines(&[
        plugin("Elite", "failed", "the file is damaged"),
        plugin("Example", "on", ""),
    ]);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert_eq!(lines[0].check, "plugin Elite");
    assert!(lines[0].detail.contains("the file is damaged"));
    assert_eq!(lines[0].area, "plugins");
}

#[test]
fn a_plugin_that_does_not_answer_or_needs_an_update_is_a_warning() {
    let lines = plugin_lines(&[
        plugin("A", "notAnswering", ""),
        plugin("B", "needsUpdate", "built for version 1"),
    ]);
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| l.result == Outcome::Warning));
    assert_eq!(lines[0].detail, "The plugin is not answering.");
    assert!(lines[1].detail.contains("built for version 1"));
}

#[test]
fn plugins_that_are_on_or_off_give_one_ok_line() {
    let lines = plugin_lines(&[plugin("A", "on", ""), plugin("B", "off", "")]);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Ok);
    assert_eq!(lines[0].detail, "2 found, none failed.");
    assert_eq!(plugin_lines(&[])[0].detail, "0 found, none failed.");
}

#[test]
fn a_script_that_did_not_load_is_a_problem() {
    let lines = script_lines(
        &[
            ScriptFact {
                name: "ok.py".to_owned(),
                error: String::new(),
            },
            ScriptFact {
                name: "bad.py".to_owned(),
                error: "File not found".to_owned(),
            },
        ],
        &BOTH,
    );
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert_eq!(lines[0].check, "script bad.py");
    assert!(lines[0].detail.contains("File not found"));
    assert_eq!(script_lines(&[], &BOTH)[0].result, Outcome::Ok);
}

#[test]
fn unticked_profile_gives_script_counts_only() {
    let off = Scope {
        profile: false,
        settings: true,
    };
    let lines = script_lines(
        &[ScriptFact {
            name: "secret_name.py".to_owned(),
            error: "C:\\Users\\x\\secret_name.py line 3".to_owned(),
        }],
        &off,
    );
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Problem);
    let all = format!("{} {}", lines[0].check, lines[0].detail);
    assert!(!all.contains("secret_name") && !all.contains("Users"));
    assert!(lines[0].detail.contains("1 failed"));
}

#[test]
fn the_scripts_view_becomes_a_fact() {
    let view = ScriptView {
        path: "C:\\s\\a.py".to_owned(),
        name: "a.py".to_owned(),
        load_error: "bad".to_owned(),
        starting: false,
        variables: Vec::new(),
    };
    assert_eq!(
        script_fact(&view),
        ScriptFact {
            name: "a.py".to_owned(),
            error: "bad".to_owned()
        }
    );
}

#[test]
fn the_registered_checks_read_through_the_installed_reader() {
    let all = checks();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|c| c.page == "15" && c.area == "plugins"));
    install(Arc::new(|| PluginFacts {
        plugins: vec![plugin("Elite", "failed", "x")],
        scripts: Vec::new(),
    }));
    let plugins = all.iter().find(|c| c.name == "plugin-load-errors").unwrap();
    assert_eq!((plugins.run)(&BOTH)[0].result, Outcome::Problem);
    let scripts = all.iter().find(|c| c.name == "script-load-errors").unwrap();
    assert_eq!((scripts.run)(&BOTH)[0].result, Outcome::Ok);
}
