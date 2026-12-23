// SPDX-License-Identifier: GPL-3.0-only

//! `trace.read` and `perf.response`.

use super::{bad, flag, Parts, POINTS, READ_DEFAULT};
use gremlin_core::control::CallError;
use gremlin_core::trace::{self, Line};
use gremlin_core::trace_response::{FREEZE_MS, SLOW_MS};
use serde_json::{json, Map, Value};

fn line_json(n: u64, line: &Line) -> Value {
    json!({
        "n": n,
        "time": line.stamp,
        "control": line.control,
        "point": line.point,
        "detail": line.detail,
        "warning": line.warning,
    })
}

fn limit_of(args: &Map<String, Value>) -> usize {
    args.get("limit")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(READ_DEFAULT)
}

pub(super) fn trace_read(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let mut points: Vec<String> = Vec::new();
    match args.get("points") {
        None => {}
        Some(Value::Array(list)) => {
            for item in list {
                match item.as_str().filter(|k| POINTS.contains(k)) {
                    Some(point) => points.push(point.to_owned()),
                    None => {
                        return Err(bad(format!(
                            "points: {item} is not one of {}.",
                            POINTS.join(", ")
                        )))
                    }
                }
            }
        }
        Some(_) => return Err(bad("points is a list.")),
    }
    let find = args
        .get("find")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let warnings = flag(args, "warnings");
    let keep = move |line: &Line| {
        (points.is_empty() || points.contains(&line.point))
            && (!warnings || line.warning)
            && (find.is_empty()
                || format!("{} {} {}", line.control, line.point, line.detail)
                    .to_lowercase()
                    .contains(&find))
    };
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let (rows, next, first) = p.tracer.lines_since_where(after, limit_of(args), &keep);
    Ok(json!({
        "tracing": p.tracer.enabled(),
        "lines": rows.iter().map(|(n, l)| line_json(*n, l)).collect::<Vec<_>>(),
        "next": next,
        "first": first,
    }))
}

pub(super) fn perf_response(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let parts: Vec<&str> = p
        .tracer
        .response_ticked()
        .into_iter()
        .map(|part| part.key())
        .collect();
    let tracing = p.tracer.enabled();
    let measuring = tracing && !parts.is_empty();
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let keep = |line: &Line| line.point == trace::RESPONSE;
    let (rows, next, first) = p.tracer.lines_since_where(after, limit_of(args), &keep);
    let mut answer = json!({
        "measuring": measuring,
        "tracing": tracing,
        "parts": parts,
        "slow_ms": SLOW_MS,
        "freeze_ms": FREEZE_MS,
        "steps": rows.iter().map(|(n, l)| line_json(*n, l)).collect::<Vec<_>>(),
        "next": next,
        "first": first,
    });
    if !measuring {
        answer["note"] = json!(
            "Nothing is measured: switch tracing on (trace.on) and select a response-times part \
             (trace.set rows), so an empty list is not read as fast."
        );
    }
    Ok(answer)
}
