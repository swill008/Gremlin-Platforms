// SPDX-License-Identifier: GPL-3.0-only

//! Test helper: the log lines the code under test writes, with their target and level.
//!
//! The program's own logger (`logs.rs`) is installed by `main` only, so a test process has
//! none; this one takes its place once. Lines are kept per thread, so tests that run side by
//! side on their own threads never see each other's lines.

use std::cell::RefCell;
use std::sync::Once;

use ::log::{Level, LevelFilter, Log, Metadata, Record};

/// One captured line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) target: String,
    pub(crate) level: Level,
    pub(crate) text: String,
}

thread_local! {
    static LINES: RefCell<Vec<Line>> = const { RefCell::new(Vec::new()) };
}

struct Capture;

impl Log for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        LINES.with(|lines| {
            lines.borrow_mut().push(Line {
                target: record.target().to_owned(),
                level: record.level(),
                text: record.args().to_string(),
            });
        });
    }

    fn flush(&self) {}
}

static CAPTURE: Capture = Capture;
static INSTALL: Once = Once::new();

/// Runs `f` and returns the lines it wrote on this thread, in order.
pub(crate) fn capture(f: impl FnOnce()) -> Vec<Line> {
    INSTALL.call_once(|| {
        ::log::set_logger(&CAPTURE).expect("no other logger is installed in a test process");
        ::log::set_max_level(LevelFilter::Trace);
    });
    LINES.with(|lines| lines.borrow_mut().clear());
    f();
    LINES.with(|lines| std::mem::take(&mut *lines.borrow_mut()))
}
