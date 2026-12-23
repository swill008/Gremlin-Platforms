// SPDX-License-Identifier: GPL-3.0-only

use std::cell::RefCell;
use std::collections::HashMap;

use super::*;

/// The environment as a map: what `apply` reads and writes.
fn run(outside: &[(&str, &str)]) -> HashMap<String, String> {
    let env: RefCell<HashMap<String, String>> = RefCell::new(
        outside
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    );
    apply(&|name| env.borrow().get(name).cloned(), &|name, value| {
        env.borrow_mut().insert(name.to_owned(), value.to_owned());
    });
    env.into_inner()
}

// Fails on the old code: no start set either variable (the module did not exist).
#[test]
fn both_stacks_are_set_when_nothing_is_set_outside() {
    let env = run(&[]);
    assert_eq!(env["QV4_JS_MAX_STACK_SIZE"], "1048576");
    assert_eq!(env["QV4_GC_MAX_STACK_SIZE"], "524288");
}

// Fails on the old code: the values were Qt's usual, not these.
#[test]
fn the_values_are_one_mib_and_512_kib() {
    assert_eq!(1_048_576, 1024 * 1024);
    assert_eq!(524_288, 512 * 1024);
    assert_eq!(
        STACKS,
        [
            ("QV4_JS_MAX_STACK_SIZE", "1048576"),
            ("QV4_GC_MAX_STACK_SIZE", "524288")
        ]
    );
}

// Fails on the old code: nothing handled an outside value; a plain overwrite would lose it.
#[test]
fn an_outside_value_is_kept_and_the_other_is_still_set() {
    let env = run(&[("QV4_JS_MAX_STACK_SIZE", "4194304")]);
    assert_eq!(env["QV4_JS_MAX_STACK_SIZE"], "4194304");
    assert_eq!(env["QV4_GC_MAX_STACK_SIZE"], "524288");
}
