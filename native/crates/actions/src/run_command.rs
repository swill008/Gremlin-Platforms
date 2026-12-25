// SPDX-License-Identifier: GPL-3.0-only

//! Run Command: starts an external program and does not wait for it. The start goes
//! through the app's [`CommandLauncher`](gremlin_core::output::CommandLauncher).

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::file_refs;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::log_once::log_once;
use crate::props::read_string;

/// `QProcess.splitCommand`: white space separates arguments, double quotes group, three
/// quotes in a row are one literal quote, a quote pair left open at the end counts for
/// nothing. Checked against Qt 6.11.2's own `QProcess.splitCommand` on a table of inputs
/// (the `split_command_follows_qt` test, run against Qt itself).
pub fn split_command(command: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote_count = 0;
    let mut in_quote = false;
    for ch in command.chars() {
        if ch == '"' {
            quote_count += 1;
            if quote_count == 3 {
                quote_count = 0;
                current.push(ch);
            }
            continue;
        }
        if quote_count != 0 {
            if quote_count == 1 {
                in_quote = !in_quote;
            }
            quote_count = 0;
        }
        if !in_quote && ch.is_whitespace() {
            if !current.is_empty() {
                args.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

/// The action's functor.
struct RunCommand {
    executable: String,
    arguments: String,
    activation: Activation,
}

impl Action for RunCommand {
    fn process(&mut self, _event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        if self.executable.is_empty() {
            return false;
        }
        let arguments = split_command(&self.arguments);
        if !ctx
            .outputs
            .launcher()
            .start_detached(&self.executable, &arguments)
        {
            // 05 S97: reported once in the user log; nothing else happens. One set for
            // the program, keyed ("run-command-failed", executable).
            log_once(
                ctx,
                "user",
                "run-command-failed",
                &self.executable,
                log::Level::Warn,
                &format!("Run Command: could not start '{}'", self.executable),
            );
            return false;
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The data read from XML: "activation-mode" (base
/// activation mode), "executable" and "arguments" (String), all required.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let executable = read_string(element, "executable")?;
    let arguments = read_string(element, "arguments")?;
    // An error in its feedback leaves it out of the Run (05 Q3).
    if !crate::validity::run_command(element).is_empty() {
        return Ok(None);
    }
    // 05 S184: a program that waits to be linked does nothing: no error, no log line.
    let executable = if file_refs::is_unlinked(&executable) {
        String::new()
    } else {
        executable
    };
    Ok(Some(Box::new(RunCommand {
        executable,
        arguments,
        activation,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("run-command", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "run-command",
        name: "Run Command",
        short_name: "Run",
        heading: Heading::Other,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Runs a program or command.",
        form: "action_plugins/run_command/RunCommandAction.qml",
        icon: "\u{f5c3}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "executable",
                label: "Executable",
                line: 1,
                editor: ValueEditor::Text,
                shared: None,
            },
            BoxValue {
                key: "arguments",
                label: "Arguments",
                line: 2,
                editor: ValueEditor::Text,
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::event::{InputId, InputType, InputValue};
    use gremlin_core::output::{HostCall, HostRecorder, Outputs};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    use crate::test_log::{capture_logs, logged};

    fn prop(name: &str, value: &str) -> String {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    }

    fn wiring(executable: &str, arguments: &str) -> (Wiring, HostRecorder) {
        let xml = format!(
            "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <binding id=\"r\"><behavior>button</behavior><connect id=\"c-r\" to=\"a\"/></binding>\
             </input></inputs><library>\
             <action id=\"a\" type=\"run-command\">{}{}{}</action>\
             </library><modes><mode>Default</mode></modes></profile>",
            prop("executable", executable),
            prop("arguments", arguments),
            prop("activation-mode", "press"),
        );
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        let mut w = Wiring::build(&profile, &factory).unwrap();
        let (outputs, _rec, host) = Outputs::recording_with_host();
        w.set_outputs(outputs);
        w.start("Default");
        (w, host)
    }

    fn button(w: &mut Wiring, pressed: bool) {
        w.process_event(Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            STICK,
            InputValue::Button(pressed),
        ));
    }

    /// Functor launches with split arguments.
    #[test]
    fn a_press_launches_with_split_arguments() {
        let (mut w, host) = wiring(
            "C:\\Windows\\System32\\notepad.exe",
            "&quot;C:\\my notes\\todo.txt&quot; --readonly",
        );
        button(&mut w, true);
        assert_eq!(
            host.take(),
            [HostCall::Command(
                "C:\\Windows\\System32\\notepad.exe".into(),
                vec!["C:\\my notes\\todo.txt".into(), "--readonly".into()]
            )]
        );
    }

    /// Functor skips when no executable.
    #[test]
    fn no_executable_launches_nothing() {
        let (mut w, host) = wiring("", "--flag");
        button(&mut w, true);
        assert!(host.take().is_empty());
    }

    /// 05 S184: a program that waits to be linked is skipped in a Run: nothing starts, no log
    /// line, and the action still counts as finished (the old code started the text as a path).
    #[test]
    fn an_unlinked_program_does_nothing_and_says_nothing() {
        capture_logs();
        for path in [
            "<unlinked>C:\\unlinked-quiet\\hello.exe",
            "<user>\\unlinked-quiet\\hello.exe",
        ] {
            let (mut w, host) = wiring(&path.replace('<', "&lt;").replace('>', "&gt;"), "--quiet");
            button(&mut w, true);
            button(&mut w, false);
            assert!(host.take().is_empty(), "{path}");
        }
        assert!(!logged().iter().any(|l| l.contains("unlinked-quiet")));
        let element = read(&format!(
            "<profile version=\"17\"><library><action id=\"a\" type=\"run-command\">{}{}</action></library></profile>",
            prop("executable", "&lt;unlinked&gt;C:\\x\\hello.exe"),
            prop("arguments", "")
        ))
        .unwrap();
        let action = element.action("a").unwrap();
        assert!(crate::validity::run_command(action).is_empty());
    }

    /// Functor skips when not pressed.
    #[test]
    fn a_release_launches_nothing() {
        let (mut w, host) = wiring("notepad.exe", "");
        button(&mut w, false);
        assert!(host.take().is_empty());
    }

    /// Functor failed start logged once: a program that cannot be started
    /// does nothing else, press after press.
    #[test]
    fn a_failed_start_changes_nothing_else() {
        let (mut w, host) = wiring("C:/missing/nothing.exe", "");
        host.set_command_started(false);
        button(&mut w, true);
        button(&mut w, true);
        assert_eq!(host.take().len(), 2);
        assert!(w.is_active());
    }

    /// `QProcess.splitCommand` of Qt 6.11.2 (checked against Qt itself), every input of this
    /// table run through it; the quotes, the three-quote literal, the open ends, the
    /// backslashes (which Qt does not treat as escapes) and Unicode white space.
    #[test]
    fn split_command_follows_qt() {
        let table: &[(&str, &[&str])] = &[
            ("", &[]),
            (" ", &[]),
            ("   ", &[]),
            ("a", &["a"]),
            ("a b", &["a", "b"]),
            ("  a   b  ", &["a", "b"]),
            ("a\tb", &["a", "b"]),
            ("a\nb", &["a", "b"]),
            ("a\u{a0}b", &["a", "b"]),
            ("a\u{3000}b", &["a", "b"]),
            ("\"a b\"", &["a b"]),
            ("\"a b\" c", &["a b", "c"]),
            ("a \"b c\" d", &["a", "b c", "d"]),
            ("a\"b c\"d", &["ab cd"]),
            ("\"", &[]),
            ("\"\"", &[]),
            ("\"\" a", &["a"]),
            ("a \"\"", &["a"]),
            ("a \"\" b", &["a", "b"]),
            ("\"a", &["a"]),
            ("a \"b c", &["a", "b c"]),
            ("\"a b", &["a b"]),
            ("a \"b", &["a", "b"]),
            ("\"\"\"", &["\""]),
            ("\"\"\"\"", &["\""]),
            ("\"\"\"\"\"", &["\""]),
            ("\"\"\"\"\"\"", &["\"\""]),
            ("\"\"\"a\"\"\"", &["\"a\""]),
            ("a \"\"\"b\"\"\" c", &["a", "\"b\"", "c"]),
            ("a\"\"\"b", &["a\"b"]),
            ("a \"\"\" b", &["a", "\"", "b"]),
            ("\"\"a\"\"", &["a"]),
            ("\"a\"\"b\"", &["ab"]),
            ("\"a\"\" b\"", &["a b"]),
            ("\"a\"\"\" b\"", &["a\" b"]),
            ("\"a\"\"\"\" b\"", &["a\"", "b"]),
            ("\\\"a b\\\"", &["\\a b\\"]),
            ("a\\ b", &["a\\", "b"]),
            ("\"a\\\" b\"", &["a\\", "b"]),
            ("C:\\x y\\z.exe", &["C:\\x", "y\\z.exe"]),
            (
                "\"C:\\my notes\\todo.txt\" --readonly",
                &["C:\\my notes\\todo.txt", "--readonly"],
            ),
            ("a\\\\\"b c\"", &["a\\\\b c"]),
            ("\\\\", &["\\\\"]),
            ("a\\\\ b", &["a\\\\", "b"]),
            ("'a b'", &["'a", "b'"]),
            ("a   \"b  c\"   d", &["a", "b  c", "d"]),
            ("\"a b\"\"c d\"", &["a bc d"]),
            ("\"\"\"a b\"\"\"", &["\"a", "b\""]),
            ("\"\" \"\"", &[]),
            ("\"\"x", &["x"]),
            ("x\"\"", &["x"]),
            ("x\"\" y", &["x", "y"]),
            (" \"a\" ", &["a"]),
            ("\"a\"b", &["ab"]),
            ("a\"b\"", &["ab"]),
            ("\"a\"\" \"b", &["a b"]),
            ("\"a\"\"\"b\"", &["a\"b"]),
            ("a \"b\"\" c", &["a", "b c"]),
            ("\"a \"\"b\"\" c\"", &["a b c"]),
        ];
        for (input, want) in table {
            assert_eq!(split_command(input), *want, "{input:?}");
        }
    }

    /// `log_once` keys the failure by executable for the whole program, not by action
    /// (`("run-command-failed", executable)`): two Run Command actions with the same
    /// executable say it once, a different executable says it again.
    #[test]
    fn a_failed_start_is_told_once_per_executable() {
        capture_logs();
        let action = |id: &str, exe: &str| {
            format!(
                "<action id=\"{id}\" type=\"run-command\">{}{}{}</action>",
                prop("executable", exe),
                prop("arguments", ""),
                prop("activation-mode", "press")
            )
        };
        let input = |button: u32, root: &str, child: &str| {
            format!(
                "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{button}</input-id><binding id=\"{root}\"><behavior>button</behavior><connect id=\"c-{root}\" to=\"{child}\"/></binding></input>"
            )
        };
        let xml = format!(
            "<profile version=\"17\"><inputs>{}{}{}</inputs><library>{}{}{}</library><modes><mode>Default</mode></modes></profile>",
            input(1, "r1", "a1"),
            input(2, "r2", "a2"),
            input(3, "r3", "a3"),
            action("a1", "C:/missing/shared-once.exe"),
            action("a2", "C:/missing/shared-once.exe"),
            action("a3", "C:/missing/other-once.exe"),
        );
        let mut factory = ActionFactory::new();
        register(&mut factory);
        let mut w = Wiring::build(&read(&xml).unwrap(), &factory).unwrap();
        let (outputs, _rec, host) = Outputs::recording_with_host();
        host.set_command_started(false);
        w.set_outputs(outputs);
        w.start("Default");
        for button in [1, 2, 1, 2, 3, 3] {
            let event = |pressed| {
                Event::new(
                    InputType::JoystickButton,
                    InputId::Index(button),
                    STICK,
                    InputValue::Button(pressed),
                )
            };
            w.process_event(event(true));
            w.process_event(event(false));
        }
        let told = |name: &str| logged().iter().filter(|l| l.contains(name)).count();
        assert_eq!(told("shared-once.exe"), 1);
        assert_eq!(told("other-once.exe"), 1);
    }
}
