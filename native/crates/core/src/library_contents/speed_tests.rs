// SPDX-License-Identifier: GPL-3.0-only

//! The work for a big stick (8 modes with 128 buttons each) grows with its bindings, not with
//! their square: each step takes at most a few times its share of what a small stick takes.

#![allow(clippy::disallowed_methods, reason = "the test measures real time")]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use super::tests::facts;
use super::*;
use crate::device_zip::build_setup;
use crate::device_zip::tests::{Env, BRACED, LEFT, LEFT_ID};
use crate::profile_model::LoadContext;

/// A profile with `modes` modes of 128 bound buttons.
fn profile_text(modes: usize) -> String {
    let (mut inputs, mut actions, mut names) = (String::new(), String::new(), String::new());
    for mode in 0..modes {
        let name = if mode == 0 {
            DEFAULT.to_owned()
        } else {
            format!("M{mode}")
        };
        let _ = write!(names, "<mode>{name}</mode>");
        for button in 1..=128 {
            let n = mode * 128 + button;
            let root = format!("11111111-1111-4111-8111-{n:012x}");
            let leaf = format!("22222222-2222-4222-8222-{n:012x}");
            let _ = write!(
                inputs,
                "<input><device-id>{LEFT_ID}</device-id><input-type>button</input-type>\
                 <mode>{name}</mode><input-id>{button}</input-id><action-configuration>\
                 <root-action>{root}</root-action><behavior>button</behavior>\
                 </action-configuration></input>"
            );
            let _ = write!(
                actions,
                "<action id=\"{root}\" type=\"root\"><actions><action-id>{leaf}</action-id>\
                 </actions></action><action id=\"{leaf}\" type=\"map-to-vjoy\">\
                 <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
                 <property type=\"int\"><name>vjoy-input-id</name><value>{button}</value></property>\
                 <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value>\
                 </property></action>"
            );
        }
    }
    format!(
        "<profile version=\"16\"><inputs>{inputs}</inputs><settings><startup-mode>Last Active\
         </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
         <library>{actions}</library><modes>{names}</modes><scripts/><devices/></profile>"
    )
}

/// The best of `times` runs of each step, by name.
fn steps(modes: usize, times: usize) -> Vec<(&'static str, Duration)> {
    let (env, facts) = (Env::new(), facts());
    let text = profile_text(modes);
    let mut out: Vec<(&'static str, Duration)> = Vec::new();
    for _ in 0..times {
        let mut at = Instant::now();
        let mut done = |name: &'static str| {
            let took = at.elapsed();
            match out.iter_mut().find(|(n, _)| *n == name) {
                Some((_, best)) => *best = took.min(*best),
                None => out.push((name, took)),
            }
            at = Instant::now();
        };
        let model = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
        done("ProfileModel::load");
        let _ = model.xml_text();
        done("xml_text");
        let wires = collect_wires(&model, BRACED, None, &env);
        done("collect_wires");
        let _ = stick_digests(&env, LEFT, BRACED, Some(&model));
        done("stick_digests");
        let built = build_setup(&env, LEFT, BRACED, Some(&wires), false).unwrap();
        done("build_setup");
        let pack = read_back(&built.data).unwrap();
        done("read_back");
        let _ = contents(&pack);
        done("contents");
        let read = Contents::read(&built.data, &facts).unwrap();
        done("Contents::read");
        let _ = read.json(&|_| NeedState::Ready);
        done("json");
        let _ = compare(&read, &read);
        done("compare");
        let _ = read.map("M7", "does");
        done("map");
    }
    out
}

/// Eight times the bindings take about eight times as long. Looking every action up among all of
/// them took about 40 times as long (read_input, find_action).
#[test]
fn a_big_stick_takes_its_share_of_the_time() {
    const MOST: f64 = 16.0;
    // A busy PC can spoil a round, never make slow code quick: one good round is enough.
    let mut slow: Vec<String> = Vec::new();
    for _ in 0..4 {
        let (small, big) = (steps(1, 3), steps(8, 2));
        slow = small
            .iter()
            .zip(&big)
            .filter(|((name, _), _)| GUARDED.contains(name))
            .map(|((name, a), (_, b))| (name, b.as_secs_f64() / a.as_secs_f64()))
            .filter(|(_, times)| *times > MOST)
            .map(|(name, times)| format!("{name}: {times:.0} times"))
            .collect();
        if slow.is_empty() {
            return;
        }
    }
    panic!("8 times the bindings took more than {MOST} times as long: {slow:?}");
}

/// The steps long enough to compare.
const GUARDED: [&str; 4] = [
    "ProfileModel::load",
    "collect_wires",
    "stick_digests",
    "Contents::read",
];

/// The figures themselves: `--ignored --nocapture`.
#[test]
#[ignore = "prints times"]
#[allow(clippy::print_stdout, reason = "it is there to print")]
fn print_the_times() {
    let (small, big) = (steps(1, 3), steps(8, 3));
    for ((name, a), (_, b)) in small.iter().zip(&big) {
        println!("{name:20} 128: {a:>10.1?}  1024: {b:>10.1?}");
    }
}
