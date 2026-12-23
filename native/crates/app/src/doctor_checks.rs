// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's checks that the program's shell registers (01 S236; the owner is
//! `gremlin_core::doctor`). All of them are on page 01 and only read, except the folders'
//! write check, which makes and removes one small file per folder:
//!
//! * [`folders`]: the data folders are inside the data folder and can be written;
//! * [`versions`]: the program files and resources are of one version;
//! * [`copies`]: other running copies of the program and whether they use this data folder;
//! * [`logs`]: errors in system.log since this start that are not on the allowed list
//!   (setting 19);
//! * [`settings_switch`]: Log When Not Responding (the setting's state is in the result).
//!
//! Each module's `checks` takes the parts it reads, so its closures hold them; nothing here
//! runs until the doctor is asked.
//!
//! The checks of other pages (01 S237) read parts the program hands them once at start through
//! their `install`: [`profile`] (page 04: Health's findings, modes no binding reaches, actions
//! with no target), [`settings`], [`drivers`] (page 06), [`plugins`] (page 15: plugins and the
//! profile's scripts) and [`access`] (the data and logs folders, administrator or not).

pub(crate) mod access;
mod copies;
pub(crate) mod drivers;
mod folders;
mod logs;
pub(crate) mod plugins;
pub(crate) mod profile;
pub(crate) mod settings;
mod settings_switch;
mod versions;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::doctor::Doctor;

/// What the shell's checks read of the running program.
pub(crate) struct Program {
    /// The settings (Log When Not Responding).
    pub config: Arc<Config>,
    /// This start's data folders.
    pub folders: Arc<DataFolders>,
    /// The program folder, which holds `version.json` and `qml`.
    pub root: PathBuf,
    /// The program file that runs; the other shipped programs sit beside it.
    pub exe: PathBuf,
    /// `version.json`'s version, as the program read it at start.
    pub version: String,
    /// When this start began: errors in the logs from then on count.
    pub started: SystemTime,
}

/// Registers every check of the shell's parts in `doctor`.
pub(crate) fn register_all(doctor: &Doctor, program: &Program) {
    for c in folders::checks(&program.folders) {
        doctor.register(c);
    }
    for c in versions::checks(&program.root, &program.exe, &program.version) {
        doctor.register(c);
    }
    for c in copies::checks(&program.folders) {
        doctor.register(c);
    }
    for c in logs::checks(program.folders.logs_dir(), program.started) {
        doctor.register(c);
    }
    for c in settings_switch::checks(&program.config) {
        doctor.register(c);
    }
    for c in profile::checks() {
        doctor.register(c);
    }
    for c in settings::checks() {
        doctor.register(c);
    }
    for c in drivers::checks() {
        doctor.register(c);
    }
    for c in plugins::checks() {
        doctor.register(c);
    }
    for c in access::checks() {
        doctor.register(c);
    }
}

#[cfg(test)]
mod tests;
