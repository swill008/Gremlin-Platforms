// SPDX-License-Identifier: GPL-3.0-only

//! The memory trace's sources over the running program (01 S214-S218, 13 S131, S132): the
//! process numbers from Windows, the window walk and the QML object census from Qt, handed to
//! the tracer once at start, and the `memory` facts section. The `--qml-census` start flag
//! starts the census before the first QML engine.
//!
//! Nothing here reads memory: the tracer reads its sources only while a Memory part is selected
//! and Tracing is on, or when someone asks (`perf.memory`, Save Diagnostics, `facts.*`).

use std::sync::Arc;

use gremlin_core::facts::Facts;
use gremlin_core::trace::Tracer;
use gremlin_core::trace_memory::MemorySources;
use serde_json::{json, Value};

/// Hands the tracer its four sources and registers the `memory` facts section (once, after
/// the QML engine is made).
pub(crate) fn wire(tracer: &Tracer, facts: &Facts) {
    tracer.set_memory_sources(MemorySources {
        process: Some(Arc::new(gremlin_os_win::memory::WindowsMemory::new())),
        windows: Some(Arc::new(gremlin_qt_tools::memory_walk::QtWindowWalk)),
        census: Some(Arc::new(gremlin_qt_tools::qml_census::QtCensus::new(
            Arc::new(gremlin_ui::main_thread_qt::QtMainThread),
        ))),
        graphics: Some(Arc::new(gremlin_ui::graphics_stats::QtGraphicsStats)),
    });
    let reader = tracer.clone();
    facts.register("memory", Arc::new(move || memory_fact(&reader)));
}

/// `--qml-census`: counting starts before the first QML engine and stays on (01 S218).
pub(crate) fn census_from_start(tracer: &Tracer) {
    if gremlin_qt_tools::qml_census::start_now() {
        tracer.set_census_pinned(true);
    } else {
        ::log::warn!(target: "system", "--qml-census: the QML object census couldn't start.");
    }
}

/// The `memory` facts section: the Process numbers read now plus `processor_percent`.
pub(crate) fn memory_fact(tracer: &Tracer) -> Result<Value, String> {
    let read = tracer.memory_read(false);
    let mut fact = read.process?.to_json();
    fact["processor_percent"] = json!(read.processor_percent);
    Ok(fact)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use gremlin_core::clock::{Clock, SystemClock};
    use gremlin_core::trace_memory::{Breakdown, MemorySource, ProcessMemory, ScreenCard};

    use super::*;

    /// A process source that counts its reads.
    struct FakeProcess(AtomicU32);

    impl MemorySource for FakeProcess {
        fn process(&self) -> Result<ProcessMemory, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(ProcessMemory {
                private_bytes: 300 << 20,
                private_ram_bytes: 200 << 20,
                working_set_bytes: 250 << 20,
                graphics: Vec::new(),
                threads: 40,
                handles: 900,
                drivers: vec!["NVIDIA".to_owned()],
                cpu_seconds: 2.0,
                cpu_count: 8,
                uptime_s: 10.0,
            })
        }
        fn breakdown(&self, _top_files: usize) -> Result<Breakdown, String> {
            Err("not in this test".to_owned())
        }
        fn screen_cards(&self) -> Vec<ScreenCard> {
            Vec::new()
        }
    }

    /// 13 S132: the `memory` section is the Process numbers with the processor percent, read
    /// while nothing is selected and Tracing is off (01 S214: a read someone asks for works
    /// cleared). Fails on the old code: there was no memory fact and no facts owner.
    #[test]
    fn the_memory_fact_is_the_process_numbers_read_now_while_unticked() {
        let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
        let source = Arc::new(FakeProcess(AtomicU32::new(0)));
        tracer.set_memory_sources(MemorySources {
            process: Some(Arc::clone(&source) as Arc<dyn MemorySource>),
            windows: None,
            census: None,
            graphics: None,
        });
        let facts = Facts::default();
        let reader = tracer.clone();
        facts.register("memory", Arc::new(move || memory_fact(&reader)));
        assert!(!tracer.enabled());
        assert_eq!(
            source.0.load(Ordering::SeqCst),
            0,
            "nothing read before asked"
        );
        let read = facts.read(Some("memory")).unwrap();
        assert_eq!(read["memory"]["private_bytes"], json!(300_u64 << 20));
        assert_eq!(read["memory"]["threads"], json!(40));
        assert!(read["memory"].get("processor_percent").is_some());
        assert!(source.0.load(Ordering::SeqCst) >= 1);
    }
}
