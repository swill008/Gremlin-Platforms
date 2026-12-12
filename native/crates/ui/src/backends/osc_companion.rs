// SPDX-License-Identifier: GPL-3.0-only

//! The Output tab's Companion setup check, Rust backend (J2-W3A; 09 D-09-OSC-COMPANION, S144):
//! [`CompanionBackend`] over OSC's file owner, the OSC manager's open state, the port's
//! holder and the tracer. Python: `rust_install._OscCompanionBackend` over
//! `gremlin.osc_companion_check` (`check()` read OSC's file, `OscRuntime().is_open` and
//! `osc.port_holder`).

use std::sync::Arc;

use gremlin_core::osc_companion_check::{self as check, Holder, Line, Server, Target};
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::trace::Tracer;
use serde_json::Value;

use crate::osc_companion_window::CompanionBackend;

/// Whether the runtime has OSC's port open (`OscRuntime().is_open()`).
pub type IsOpen = Arc<dyn Fn() -> bool + Send + Sync>;
/// `osc.port_holder(port, host)`.
pub type PortHolder = Arc<dyn Fn(i64, &str) -> Option<Holder> + Send + Sync>;

pub struct RustOscCompanionBackend {
    files: Arc<dyn OscFilesOwner>,
    is_open: IsOpen,
    holder: PortHolder,
    tracer: Tracer,
}

impl RustOscCompanionBackend {
    pub fn new(
        files: Arc<dyn OscFilesOwner>,
        is_open: IsOpen,
        holder: PortHolder,
        tracer: Tracer,
    ) -> Self {
        Self {
            files,
            is_open,
            holder,
            tracer,
        }
    }

    /// The lines, or why OSC's file could not be read.
    fn lines(&self) -> Result<Vec<Line>, String> {
        let server = self.files.read_server().map_err(|e| e.to_string())?;
        let targets = self.files.read_targets().map_err(|e| e.to_string())?;
        let feedback = self.files.read_feedback().map_err(|e| e.to_string())?;
        let targets: Vec<Target> = targets
            .into_iter()
            .map(|t| Target::from_value(&Value::Object(t)))
            .collect();
        Ok(check::check(
            &Server::from_value(&Value::Object(server)),
            &targets,
            feedback.len(),
            &*self.is_open,
            &*self.holder,
        ))
    }
}

impl CompanionBackend for RustOscCompanionBackend {
    fn check(&self) -> Vec<Value> {
        match self.lines() {
            Ok(lines) => lines.iter().map(Line::to_value).collect(),
            Err(why) => {
                // The slot ends and the check reads as nothing, as a raising call did.
                log::error!("OscCompanionCheck.run raised: {why}");
                Vec::new()
            }
        }
    }

    fn trace_lines(&self, lines: &[Value]) {
        let Some(lines) = lines
            .iter()
            .map(Line::from_value)
            .collect::<Option<Vec<_>>>()
        else {
            log::error!("OscCompanionCheck.run raised: KeyError: a check line is not complete");
            return;
        };
        check::trace_lines(&self.tracer, &lines);
    }
}

/// The real port holder (`osc.port_holder`): a port outside 0 to 65535 is nobody's.
pub fn real_holder() -> PortHolder {
    Arc::new(|port, _host| {
        let port = u16::try_from(port).ok()?;
        gremlin_os_win::osc_net::port_holder(port)
    })
}

/// The program's wiring (J3): installs the backend; `is_open` is the OSC manager's.
#[cfg(feature = "qt_base")]
pub fn install(files: Arc<dyn OscFilesOwner>, is_open: IsOpen, holder: PortHolder, tracer: Tracer) {
    crate::osc_companion_window::set_backend(Arc::new(RustOscCompanionBackend::new(
        files, is_open, holder, tracer,
    )));
}

#[cfg(test)]
mod tests;
