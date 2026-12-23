// SPDX-License-Identifier: GPL-3.0-only

//! `osc.diagnose` (13 S151; 09 S194): why a game may not hear OSC, read from the one owner
//! (`crate::osc_diagnose`), changing nothing.
//!
//! With `send_test: true` it also sends one test message to a target on this PC and says
//! whether a reply came within 2 s. That is allowed in test mode only (as `osc.send` is,
//! 13 S79); elsewhere it is `refused`. A `target` that is not on this PC is `bad_args`.
//! Registering the call also hands the Doctor's `osc` check its source.

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use serde_json::{json, Map, Value};

use crate::osc_diagnose::{self, Facts, OscDiagSource};

#[cfg(test)]
mod tests;

/// Registers `osc.diagnose`; `source` is the program's OSC facts.
pub(crate) fn register(api: &ControlApi, source: Arc<dyn OscDiagSource>, test_mode: bool) {
    osc_diagnose::wire(Arc::clone(&source));
    api.register(
        "osc.diagnose",
        CallSpec::new(
            "Why a game may not hear OSC {send_test?, target?}: on, port, listening, held_by, \
             addresses, listener_address, firewall_rule, allowed_senders, senders_seen, \
             send_targets; changes nothing. send_test (test mode only) sends one message to a \
             target on this PC and says whether a reply came within 2 s.",
        )
        .reads()
        .waits()
        .arg(
            "send_test",
            Arg::new(ArgType::Bool).help(
                "true: send one test message and wait up to 2 s for a reply (test mode only).",
            ),
        )
        .arg(
            "target",
            Arg::new(ArgType::Str).help(
                "With send_test: a send target's name or id, or host:port on this PC \
                 (the first send target on this PC if not given).",
            ),
        ),
        Arc::new(move |args: &Map<String, Value>| diagnose(source.as_ref(), test_mode, args)),
    );
}

fn bad_args(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn diagnose(
    source: &dyn OscDiagSource,
    test_mode: bool,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let send_test = args.get("send_test") == Some(&Value::Bool(true));
    let target = args.get("target").and_then(Value::as_str);
    if send_test && !test_mode {
        return Err(CallError::new(
            "osc.diagnose send_test is only allowed in test mode (as osc.send is).",
            Code::Refused,
        ));
    }
    if target.is_some() && !send_test {
        return Err(bad_args("target is only used with send_test: true."));
    }
    let facts = osc_diagnose::read(source);
    let mut answer = answer(&facts);
    if send_test {
        let at = osc_diagnose::resolve_target(target, &facts.send_targets, &facts.addresses)
            .map_err(bad_args)?;
        let probe = source.probe(at);
        if let Some(map) = answer.as_object_mut() {
            map.insert(
                "send_test".to_owned(),
                json!({"target": at.to_string(), "replied": probe.replied, "ms": probe.ms}),
            );
        }
    }
    Ok(answer)
}

/// `osc.diagnose` without the test send, over the source the call registered (Save
/// Diagnostics' Running now, 01 S254); none before the call registered.
pub(crate) fn answer_now() -> Option<Value> {
    osc_diagnose::wired().map(|source| answer(&osc_diagnose::read(source.as_ref())))
}

/// The facts as the call answers them.
fn answer(facts: &Facts) -> Value {
    json!({
        "on": facts.on,
        "port": facts.port,
        "listening": facts.listening,
        "held_by": facts.held_by,
        "addresses": facts.addresses,
        "listener_address": facts.listener_address,
        "firewall_rule": facts.firewall_rule,
        "allowed_senders": facts.allowed_senders,
        "senders_seen": facts.senders_seen.iter().map(|s| json!({
            "address": s.address,
            "last": s.last,
            "good": s.good,
            "bad": s.bad,
            "blocked": s.blocked,
        })).collect::<Vec<Value>>(),
        "send_targets": facts.send_targets.iter().map(|t| json!({
            "id": t.id,
            "name": t.name,
            "host": t.host,
            "port": t.port,
        })).collect::<Vec<Value>>(),
    })
}
