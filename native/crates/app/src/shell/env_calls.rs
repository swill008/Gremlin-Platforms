// SPDX-License-Identifier: GPL-3.0-only

//! `env.changes {a?, b?}` (13 S141): compares two kept start environments (01 S238), field by
//! field, with the facts owner's compare rule (S132). The starts are counted back from the
//! newest (0); by default `a` is the one before the newest and `b` the newest. The kept starts
//! are the capped file in the logs folder (`gremlin_core::start_records`), not the facts
//! owner's memory-only kept sets.

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::facts::compare_sets;
use gremlin_core::start_records::{self, Start, KEEP_STARTS};
use serde_json::{json, Map, Value};

use crate::env_wiring::SECTION;

/// What the call works through: the logs folder holding the start records.
struct Env {
    logs_dir: PathBuf,
}

/// Registers `env.changes` (in the normal program and in test mode).
pub(crate) fn register(api: &ControlApi, logs_dir: PathBuf) {
    let env = Arc::new(Env { logs_dir });
    api.register(
        "env.changes",
        CallSpec::new(&format!(
            "What changed between two start environments {{a?, b?}}: Windows version and update, \
             administrator, session, graphics cards and driver versions, screens, power plan, \
             Efficiency mode, Qt's drawing method. Starts count back from the newest (0); \
             default a=1 (the one before) and b=0 (the newest). The last {KEEP_STARTS} starts \
             are kept. Answers each difference (path, a, b) and how many fields are the same."
        ))
        .reads()
        .arg(
            "a",
            Arg::new(ArgType::Int)
                .min(0.0)
                .help("The start to compare from, counted back from the newest (0). Default 1."),
        )
        .arg(
            "b",
            Arg::new(ArgType::Int)
                .min(0.0)
                .help("The start to compare to, counted back from the newest (0). Default 0."),
        ),
        Arc::new(move |args| changes(&env, args)),
    );
}

/// The start `back` places before the newest of `starts` (oldest first).
fn nth_back(starts: &[Start], back: usize) -> Option<&Start> {
    starts
        .len()
        .checked_sub(back + 1)
        .and_then(|i| starts.get(i))
}

fn index_arg(args: &Map<String, Value>, key: &str, default: usize) -> usize {
    args.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(default)
}

fn set_of(start: &Start) -> Map<String, Value> {
    let mut set = Map::new();
    set.insert(SECTION.to_owned(), start.environment.clone());
    set
}

fn changes(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let starts = start_records::read_starts(&env.logs_dir);
    if starts.len() < 2 {
        return Err(CallError::new(
            format!(
                "Fewer than two starts are recorded ({}); compare after the program has \
                 started twice.",
                starts.len()
            ),
            Code::NotReady,
        ));
    }
    let (a, b) = (index_arg(args, "a", 1), index_arg(args, "b", 0));
    let pick = |back: usize, name: &str| {
        nth_back(&starts, back).ok_or_else(|| {
            CallError::new(
                format!(
                    "{name}: no start {back} back; {} starts are recorded (0 is the newest).",
                    starts.len()
                ),
                Code::NotFound,
            )
        })
    };
    let (left, right) = (pick(a, "a")?, pick(b, "b")?);
    let compared = compare_sets(&set_of(left), &set_of(right));
    let differences: Vec<Value> = compared
        .differences
        .into_iter()
        .map(|d| json!({ "path": d.path, "a": d.a, "b": d.b }))
        .collect();
    Ok(json!({
        "a": left.time,
        "b": right.time,
        "differences": differences,
        "same": compared.same,
    }))
}

#[cfg(test)]
mod tests;
