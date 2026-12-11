// SPDX-License-Identifier: GPL-3.0-only

//! Gremlin Device Helper (spec 12 S25): the only part of Gremlin with administrator
//! rights. The Rust twin of `gremlin_device_helper.py`, `gremlin/device_helper_protocol.py`
//! and `gremlin/driver_jobs.py`.
//!
//! ```text
//! gremlin_device_helper --pipe NAME --journal PATH --key PATH --parent PID
//! gremlin_device_helper --jobs PATH --results PATH [--parent PID]
//! ```
//!
//! Pipe mode connects back to Gremlin's private pipe and disables or enables the devices
//! the journal lists; jobs mode runs the driver jobs of a job file and writes a results
//! file. Every operating-system action goes behind the traits in `runner` and `drivers`.

pub mod cli;
pub mod drivers;
pub mod jobs;
pub mod protocol;
pub mod runner;
pub mod serve;
