// SPDX-License-Identifier: GPL-3.0-only

//! The smaller script-engine stacks (01 S247): the QML engine starts with a 1 MiB script
//! stack and a 512 KiB clean-up stack (Qt's usual are about 4 MB and 2 MB), saving about
//! 4.5 MB. A value set from outside (the environment or `--qt-env`) wins and is said once in
//! system.log.

/// `(variable, value)`: the script stack in bytes, then the clean-up (garbage collector) stack.
const STACKS: [(&str, &str); 2] = [
    ("QV4_JS_MAX_STACK_SIZE", "1048576"),
    ("QV4_GC_MAX_STACK_SIZE", "524288"),
];

/// Before the QML engine is made: sets each variable that is not set from outside.
pub(crate) fn before_qt() {
    apply(
        &|name| std::env::var(name).ok(),
        &gremlin_os_win::process_env::set_or_warn,
    );
}

/// The one rule over a reader and a setter of the environment.
fn apply(get: &dyn Fn(&str) -> Option<String>, set: &dyn Fn(&str, &str)) {
    for (name, value) in STACKS {
        match get(name).filter(|outside| !outside.is_empty()) {
            Some(outside) => ::log::info!(
                target: "system",
                "{name}={outside} set outside the program: kept (the program's value is {value})"
            ),
            None => set(name, value),
        }
    }
}

#[cfg(test)]
mod tests;
