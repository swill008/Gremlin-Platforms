// SPDX-License-Identifier: GPL-3.0-only

//! Run Command: starts an external program and does not wait for it. The start goes
//! through the app's [`CommandLauncher`](gremlin_core::output::CommandLauncher).

use std::collections::HashSet;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::props::read_string;

/// `QProcess.splitCommand`: spaces separate arguments, double quotes group, three quotes in
/// a row are one literal quote. Ported from Qt's documented algorithm (Qt 6
/// `QProcess::splitCommand`); not checked against Qt's source on disk.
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

/// `RunCommandFunctor` (action_plugins/run_command/__init__.py:42).
struct RunCommand {
    executable: String,
    arguments: String,
    activation: Activation,
    /// `log_once` keys already logged (per action here, not per program).
    warned: HashSet<String>,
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
            // 05 S97: reported once in the user log; nothing else happens.
            if self.warned.insert(self.executable.clone()) {
                log::warn!(
                    target: "user",
                    "Run Command: could not start '{}' (shown once; it may keep happening)",
                    self.executable
                );
            }
            return false;
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// `RunCommandData._from_xml` (:118): "activation-mode" (base `from_xml`,
/// base_classes.py:265), "executable" and "arguments" (String), all required.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let executable = read_string(element, "executable")?;
    let arguments = read_string(element, "arguments")?;
    Ok(Some(Box::new(RunCommand {
        executable,
        arguments,
        activation,
        warned: HashSet::new(),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("run-command", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::event::{InputId, InputType, InputValue};
    use gremlin_core::output::{HostCall, HostRecorder, Outputs};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn prop(name: &str, value: &str) -> String {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    }

    fn wiring(executable: &str, arguments: &str) -> (Wiring, HostRecorder) {
        let xml = format!(
            "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <action-configuration><root-action>r</root-action><behavior>button</behavior>\
             </action-configuration></input></inputs><library>\
             <action id=\"a\" type=\"run-command\">{}{}{}</action>\
             <action id=\"r\" type=\"root\"><actions><action-id>a</action-id></actions>{}</action>\
             </library><modes><mode>Default</mode></modes></profile>",
            prop("executable", executable),
            prop("arguments", arguments),
            prop("activation-mode", "press"),
            prop("activation-mode", "disallowed"),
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

    /// Mirrors test_action_run_command.py `test_functor_launches_with_split_arguments`.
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

    /// Mirrors `test_functor_skips_when_no_executable`.
    #[test]
    fn no_executable_launches_nothing() {
        let (mut w, host) = wiring("", "--flag");
        button(&mut w, true);
        assert!(host.take().is_empty());
    }

    /// Mirrors `test_functor_skips_when_not_pressed`.
    #[test]
    fn a_release_launches_nothing() {
        let (mut w, host) = wiring("notepad.exe", "");
        button(&mut w, false);
        assert!(host.take().is_empty());
    }

    /// Mirrors `test_functor_failed_start_logged_once`: a program that cannot be started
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

    #[test]
    fn split_command_follows_qt() {
        assert_eq!(
            split_command("\"C:\\my notes\\todo.txt\" --readonly"),
            ["C:\\my notes\\todo.txt", "--readonly"]
        );
        assert_eq!(split_command("  --flag   \"a b\"  "), ["--flag", "a b"]);
        assert_eq!(split_command("a \"\"\"b\"\"\" c"), ["a", "\"b\"", "c"]);
        assert_eq!(split_command("a\"b c\"d"), ["ab cd"]);
        assert!(split_command("   ").is_empty());
        assert!(split_command("").is_empty());
    }
}
