// SPDX-License-Identifier: GPL-3.0-only

//! Driver setup work (spec 12 S25a, S25b): install, update, remove HidHide, set up and
//! restore vJoy devices. The Rust twin of `gremlin/driver_jobs.py` and of jobs mode in
//! `gremlin_device_helper.py`. Every command goes through a `CommandRunner`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::drivers::{
    self, axis_label, clear_lost, compare_devices, driver, installed_version, prune_lost,
    read_jobs, read_lost, uninstall_entry, write_lost, write_results, DriverInfo, FileChecks, Job,
    JobResult, Registry, VJoyDevice, VJOY_AXES,
};
use crate::runner::{code_and_text, CommandRunner};

pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(600);
pub const UNINSTALL_TIMEOUT: Duration = Duration::from_secs(300);
pub const VJOYCONFIG_TIMEOUT: Duration = Duration::from_secs(60);

/// Everything a job reads from or does to the machine, so a test can fake all of it.
pub struct JobEnv<'a> {
    pub commands: &'a dyn CommandRunner,
    pub checks: &'a dyn FileChecks,
    pub registry: &'a dyn Registry,
    /// vJoy's installer log goes here.
    pub log_dir: Option<PathBuf>,
    /// Where `vjoy_lost.json` lives.
    pub data_dir: PathBuf,
    /// `%ProgramFiles%` (vJoyConfig's folder).
    pub program_files: String,
    /// `%SystemRoot%` (msiexec, the ViGEmBus driver file).
    pub system_root: String,
}

impl JobEnv<'_> {
    fn run(&self, command: &[String], timeout: Duration) -> (i64, String) {
        code_and_text(self.commands.run(command, timeout), timeout)
    }

    pub fn vjoyconfig_path(&self) -> String {
        Path::new(&self.program_files)
            .join("vJoy")
            .join("x64")
            .join("vJoyConfig.exe")
            .to_string_lossy()
            .into_owned()
    }

    fn lost_path(&self) -> PathBuf {
        self.data_dir.join(drivers::LOST_FILE)
    }

    fn vigembus_sys(&self) -> String {
        Path::new(&self.system_root)
            .join("System32")
            .join("drivers")
            .join("ViGEmBus.sys")
            .to_string_lossy()
            .into_owned()
    }
}

/// One helper run's vJoy check (12 S25b): an "update vjoy" followed by a "vjoy_setup" in
/// the same run defers its device check to that set-up, so only devices still missing at
/// the end are reported. One per run.
#[derive(Debug, Default)]
pub struct VJoyRun {
    /// The ops of the run's jobs, in order.
    ops: Vec<String>,
    /// The deferred update's devices before it; None = nothing deferred.
    before: Option<Vec<VJoyDevice>>,
}

impl VJoyRun {
    pub fn new(jobs: &[Job]) -> Self {
        Self {
            ops: jobs.iter().map(|j| j.op.clone()).collect(),
            before: None,
        }
    }

    fn setup_follows(&self, index: Option<usize>) -> bool {
        index.is_some_and(|i| self.ops.iter().skip(i + 1).any(|op| op == "vjoy_setup"))
    }
}

// -- install / update / remove ------------------------------------------------

/// (state, message, restart) for an installer's exit code.
fn from_exit_code(
    info: &DriverInfo,
    code: i64,
    output: &str,
    what: &str,
) -> (&'static str, String, bool) {
    if code == 0 {
        return ("done", format!("{what}: done"), false);
    }
    if info.restart_codes.contains(&code) {
        return ("done", format!("{what}: done, restart needed"), true);
    }
    let trimmed = output.trim();
    let tail = if trimmed.is_empty() {
        ""
    } else {
        trimmed
            .split(['\n', '\r'])
            .rfind(|l| !l.is_empty())
            .unwrap_or("")
    };
    let detail = if tail.is_empty() {
        String::new()
    } else {
        format!(" ({tail})")
    };
    (
        "failed",
        format!("{what}: failed, exit code {code}{detail}"),
        false,
    )
}

fn install(job: &Job, env: &JobEnv) -> JobResult {
    let Some(info) = driver(&job.driver) else {
        return JobResult::new(
            "failed",
            format!("unknown driver {:?}", job.driver),
            false,
            "",
        );
    };
    let mut notes: Vec<String> = Vec::new();
    for item in &job.files {
        let why = if item.kind == "download" {
            env.checks.download(&item.path, info)
        } else {
            env.checks.bundled(&item.path, info)
        };
        if !why.is_empty() {
            notes.push(format!("{} copy skipped: {why}", item.kind));
            continue;
        }
        let mut command: Vec<String> = vec![item.path.clone()];
        command.extend(info.install_args.iter().map(|a| (*a).to_owned()));
        if job.driver == "vjoy" {
            if let Some(dir) = &env.log_dir {
                command.push(format!("/LOG={}", dir.join("vjoy_install.log").display()));
            }
        }
        let verb = if job.op == "update" {
            "Updating"
        } else {
            "Installing"
        };
        let what = format!("{verb} {} ({} copy)", info.name, item.kind);
        let (code, output) = env.run(&command, INSTALL_TIMEOUT);
        let (mut state, mut message, mut restart) = from_exit_code(info, code, &output, &what);
        if job.driver == "vigembus"
            && state == "failed"
            && (code == 1604
                || installed_version(&job.driver, env.registry, &env.vigembus_sys()).is_empty())
        {
            // ViGEmBus's own release notes: updating needs the setup run twice. The first
            // run can remove the old driver and stop (1604); the same (already checked)
            // file is run once more, never a third time.
            let (code2, output2) = env.run(&command, INSTALL_TIMEOUT);
            (state, message, restart) = from_exit_code(info, code2, &output2, &what);
            if state == "done" {
                message.push_str(" (second run, as ViGEmBus needs when updating)");
            } else {
                message.push_str(&format!(
                    " (first run exit code {code}, second run exit code {code2})"
                ));
            }
        }
        notes.push(message);
        return JobResult::new(state, notes.join("; "), restart, &item.kind);
    }
    notes.push(format!(
        "{} not installed: no copy passed its check",
        info.name
    ));
    JobResult::new("failed", notes.join("; "), false, "")
}

/// The MSI product code ("{GUID}") in `text`, if any.
fn find_guid(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let shape = [8usize, 4, 4, 4, 12];
    let total = 1 + 8 + 4 + 4 + 4 + 12 + 4 + 1;
    for start in 0..bytes.len().saturating_sub(total - 1) {
        if bytes[start] != b'{' {
            continue;
        }
        let mut at = start + 1;
        let mut good = true;
        for (i, len) in shape.iter().enumerate() {
            if i > 0 {
                if bytes.get(at) != Some(&b'-') {
                    good = false;
                    break;
                }
                at += 1;
            }
            let part = bytes.get(at..at + len);
            if !part.is_some_and(|p| p.iter().all(u8::is_ascii_hexdigit)) {
                good = false;
                break;
            }
            at += len;
        }
        if good && bytes.get(at) == Some(&b'}') {
            return Some(text[start..=at].to_owned());
        }
    }
    None
}

/// The MSI product code of the installed HidHide, "" when none.
pub fn hidhide_product_code(reg: &dyn Registry) -> String {
    let Some((subkey, [_, _, uninstall])) = uninstall_entry("HidHide", reg) else {
        return String::new();
    };
    find_guid(&uninstall)
        .or_else(|| {
            (find_guid(&subkey).as_deref() == Some(subkey.as_str())).then(|| subkey.clone())
        })
        .unwrap_or_default()
}

fn remove(job: &Job, env: &JobEnv) -> JobResult {
    let Some(info) = driver(&job.driver) else {
        return JobResult::new(
            "failed",
            format!("unknown driver {:?}", job.driver),
            false,
            "",
        );
    };
    let code = hidhide_product_code(env.registry);
    if code.is_empty() {
        return JobResult::new(
            "failed",
            format!("Removing {}: not found in Windows' list", info.name),
            false,
            "",
        );
    }
    let msiexec = Path::new(&env.system_root)
        .join("System32")
        .join("msiexec.exe");
    let command = vec![
        msiexec.to_string_lossy().into_owned(),
        "/x".to_owned(),
        code,
        "/qn".to_owned(),
        "/norestart".to_owned(),
    ];
    let (exit_code, output) = env.run(&command, UNINSTALL_TIMEOUT);
    let what = format!("Removing {}", info.name);
    let (state, mut message, mut restart) = from_exit_code(info, exit_code, &output, &what);
    if state == "done" {
        // Spec 12 S25b: a removed HidHide always needs a restart.
        message = format!("{what}: done, restart needed");
        restart = true;
    }
    JobResult::new(state, message, restart, "")
}

// -- the vJoy checks around an update -------------------------------------------

fn listing(devices: &[VJoyDevice]) -> String {
    if devices.is_empty() {
        return "none".to_owned();
    }
    devices
        .iter()
        .map(|d| format!("vJoy {}: {}", d.id, describe_device(d)))
        .collect::<Vec<_>>()
        .join("; ")
}

fn update_vjoy(job: &Job, env: &JobEnv, index: Option<usize>, run: &mut VJoyRun) -> JobResult {
    let before = job.devices.clone(); // what the user saw; empty = couldn't be read
    if before.is_empty() {
        log::info!("vJoy devices before the update: couldn't be read");
    } else {
        log::info!("vJoy devices before the update: {}", listing(&before));
    }
    // Read first: a log macro does not evaluate its arguments when the level is off.
    let now = current_vjoy_devices(env);
    log::info!(
        "vJoy devices before the update (vJoyConfig now): {}",
        listing(&now)
    );
    let mut result = install(job, env);
    let after = current_vjoy_devices(env);
    log::info!(
        "vJoy devices after the update: {}",
        if after.is_empty() {
            "couldn't be read".to_owned()
        } else {
            listing(&after)
        }
    );
    let deferred = run.setup_follows(index);
    if result.state == "done" && deferred {
        run.before = Some(before);
        log::info!("vJoy device check: after the device set-up");
    } else if result.state == "done" && !before.is_empty() && !after.is_empty() {
        // Nothing read after (vJoyConfig gone, or a restart pending) is no proof the
        // devices are lost; the update always leaves one device.
        report_check(env, &mut result, &before, &after, "update", &[]);
    }
    result
}

fn report_check(
    env: &JobEnv,
    result: &mut JobResult,
    before: &[VJoyDevice],
    after: &[VJoyDevice],
    place: &str,
    ignore: &[i64],
) {
    let (lost, mut added) = compare_devices(before, after);
    added.retain(|i| !ignore.contains(i));
    result.lost = lost.clone();
    result.added = added.clone();
    if !lost.is_empty() {
        log::warn!("vJoy devices lost in the {place}: {}", listing(&lost));
        if let Err(error) = write_lost(&env.lost_path(), &lost) {
            log::warn!("vjoy_lost.json could not be updated: {error}");
        }
    }
    if !added.is_empty() {
        log::info!("vJoy devices added by the {place}: {}", id_text(&added));
    }
}

/// The update's check after the device set-up (12 S25b): before = the update's devices
/// the set-up still lists (others were removed on purpose), in the layout the set-up
/// asked for; after = what vJoy has now. Never fails the job.
fn deferred_check(
    job: &Job,
    env: &JobEnv,
    index: Option<usize>,
    result: &mut JobResult,
    run: &mut VJoyRun,
) {
    if run.before.is_none() || run.setup_follows(index) {
        return;
    }
    let Some(remembered) = run.before.take() else {
        return;
    };
    let before: Vec<VJoyDevice> = remembered
        .iter()
        .filter_map(|d| job.devices.iter().find(|w| w.id == d.id).cloned())
        .collect();
    let after = current_vjoy_devices(env);
    log::info!(
        "vJoy devices after the update and device set-up: {}",
        if after.is_empty() {
            "couldn't be read".to_owned()
        } else {
            listing(&after)
        }
    );
    if !before.is_empty() && !after.is_empty() {
        let wanted: Vec<i64> = job.devices.iter().map(|d| d.id).collect();
        report_check(env, result, &before, &after, "update", &wanted);
    }
}

/// After every vJoy job: forget remembered lost devices present again with the same
/// layout (12 S25b). Reads vJoy only when something is remembered; never fails the job.
fn prune(env: &JobEnv) {
    if read_lost(&env.lost_path()).is_empty() {
        return;
    }
    if let Err(error) = prune_lost(&env.lost_path(), &current_vjoy_devices(env)) {
        // `log.exception("vjoy_lost.json: prune failed")`: the traceback ends `<class>: <text>`.
        log::warn!("vjoy_lost.json: prune failed: {}: {error}", error.class);
    }
}

/// Runs one job; never panics. `index` is the job's place in the run (for the deferred
/// update check); `run` carries that check from an update to a later vjoy_setup.
pub fn run_job(job: &Job, env: &JobEnv, index: Option<usize>, run: &mut VJoyRun) -> JobResult {
    let result = match (job.op.as_str(), job.driver.as_str()) {
        ("update", "vjoy") => update_vjoy(job, env, index, run),
        ("install" | "update", _) => return install(job, env),
        ("remove", _) => return remove(job, env),
        ("vjoy_setup", _) => {
            let (ok, message, restart) = vjoy_setup(&job.devices, env, true);
            let mut result =
                JobResult::new(if ok { "done" } else { "failed" }, message, restart, "");
            deferred_check(job, env, index, &mut result, run);
            result
        }
        ("vjoy_restore", _) => {
            let (ok, message, restart) = vjoy_restore(&job.devices, env);
            JobResult::new(if ok { "done" } else { "failed" }, message, restart, "")
        }
        _ => return JobResult::new("failed", format!("unknown job {:?}", job.op), false, ""),
    };
    prune(env);
    result
}

// -- vJoy devices -------------------------------------------------------------

fn count(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

fn count_i(n: i64, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

fn describe_axes(axes: &[String]) -> String {
    let text = count(axes.len(), "axis", "axes");
    if axes.len() == VJOY_AXES.len() {
        return format!(
            "{text} ({}-{})",
            axis_label(&axes[0]),
            axis_label(&axes[axes.len() - 1])
        );
    }
    if axes.is_empty() {
        return text;
    }
    let labels: Vec<String> = axes.iter().map(|a| axis_label(a)).collect();
    format!("{text} ({})", labels.join(", "))
}

/// "4 axes, 32 buttons, 1 hat": singular only for exactly one.
pub fn describe_device(device: &VJoyDevice) -> String {
    [
        describe_axes(&device.axes),
        count_i(device.buttons, "button", "buttons"),
        count_i(device.hats, "hat", "hats"),
    ]
    .join(", ")
}

fn id_text(ids: &[i64]) -> String {
    let list: Vec<String> = ids.iter().map(i64::to_string).collect();
    format!(
        "{}{}",
        if ids.len() == 1 {
            "device "
        } else {
            "devices "
        },
        list.join(", ")
    )
}

fn failed_text(output: &str) -> String {
    let text = output.trim();
    if text.is_empty() {
        String::new()
    } else {
        format!(" ({text})")
    }
}

/// Puts back exactly the devices a vJoy update lost (12 S25b): set up and read back like
/// vjoy_setup, never deletes another device; the restored ids leave vjoy_lost.json.
pub fn vjoy_restore(devices: &[VJoyDevice], env: &JobEnv) -> (bool, String, bool) {
    let (ok, mut message, restart) = vjoy_setup(devices, env, false);
    if ok {
        message = format!("vJoy repaired{}", &message["vJoy set up".len()..]);
        let ids: Vec<i64> = devices.iter().map(|d| d.id).collect();
        if let Err(error) = clear_lost(&env.lost_path(), &ids) {
            log::warn!("vjoy_lost.json could not be updated: {error}");
        }
    }
    (ok, message, restart)
}

/// Sets the devices up, deletes the others, reads back: (ok, message, restart).
///
/// With `delete_others` false (vjoy_restore) no other device is listed or deleted.
/// vJoyConfig's exit code is 0 even on bad arguments, so only the read-back
/// (`vJoyConfig -t <id>`) decides. The driver refreshes once: every set-up passes `-l`
/// (defer the refresh) and the deletion, which always refreshes (`-d` ignores `-l`),
/// runs last; with nothing to delete the last set-up omits `-l` and carries the refresh.
pub fn vjoy_setup(
    devices: &[VJoyDevice],
    env: &JobEnv,
    delete_others: bool,
) -> (bool, String, bool) {
    let exe = env.vjoyconfig_path();
    if devices.is_empty() {
        return (false, "vJoy: no devices to set up".to_owned(), false);
    }
    for device in devices {
        let problem = device.problem();
        if !problem.is_empty() {
            return (false, format!("vJoy: {problem}"), false);
        }
    }
    let mut stale: Vec<i64> = Vec::new();
    if delete_others {
        let (_, listing_text) = env.run(&[exe.clone(), "-t".to_owned()], VJOYCONFIG_TIMEOUT);
        stale = parse_status_list(&listing_text)
            .into_iter()
            .filter(|i| !devices.iter().any(|d| d.id == *i))
            .collect();
        stale.sort_unstable();
    }
    let last = devices.len() - 1;
    for (index, device) in devices.iter().enumerate() {
        let mut command = vec![exe.clone(), device.id.to_string(), "-f".to_owned()];
        if !device.axes.is_empty() {
            // UNVERIFIED (as in Python): how vJoyConfig takes zero axes.
            command.push("-a".to_owned());
            command.extend(device.axes.iter().cloned());
        }
        command.extend([
            "-b".to_owned(),
            device.buttons.to_string(),
            "-p".to_owned(),
            device.hats.to_string(),
        ]);
        if !stale.is_empty() || index != last {
            command.push("-l".to_owned());
        }
        let (code, output) = env.run(&command, VJOYCONFIG_TIMEOUT);
        if code != 0 {
            return (
                false,
                format!(
                    "vJoy device {}: vJoyConfig failed, exit code {code}{}",
                    device.id,
                    failed_text(&output)
                ),
                false,
            );
        }
    }
    if !stale.is_empty() {
        let mut command = vec![exe.clone(), "-d".to_owned()];
        command.extend(stale.iter().map(i64::to_string));
        let (code, output) = env.run(&command, VJOYCONFIG_TIMEOUT);
        if code != 0 {
            return (
                false,
                format!(
                    "vJoy: deleting {}: vJoyConfig failed, exit code {code}{}",
                    id_text(&stale),
                    failed_text(&output)
                ),
                false,
            );
        }
    }
    for device in devices {
        let (_, output) = env.run(
            &[exe.clone(), "-t".to_owned(), device.id.to_string()],
            VJOYCONFIG_TIMEOUT,
        );
        let Some(found) = parse_report(&output)
            .into_iter()
            .find(|d| d.id == device.id)
        else {
            return (
                false,
                format!("vJoy device {}: not found after setup", device.id),
                false,
            );
        };
        if (&found.axes, found.buttons, found.hats) != (&device.axes, device.buttons, device.hats) {
            return (
                false,
                format!(
                    "vJoy device {}: reads back as {}, asked for {}",
                    device.id,
                    describe_device(&found),
                    describe_device(device)
                ),
                false,
            );
        }
    }
    for device_id in &stale {
        let (_, output) = env.run(
            &[exe.clone(), "-t".to_owned(), device_id.to_string()],
            VJOYCONFIG_TIMEOUT,
        );
        if parse_report(&output).iter().any(|d| d.id == *device_id) {
            return (
                false,
                format!("vJoy device {device_id}: still listed after delete"),
                false,
            );
        }
    }
    let summary: Vec<String> = devices
        .iter()
        .map(|d| format!("device {}: {}", d.id, describe_device(d)))
        .collect();
    let noun = if devices.len() == 1 {
        "device"
    } else {
        "devices"
    };
    let mut message = format!(
        "vJoy set up, {} {noun} ({})",
        devices.len(),
        summary.join("; ")
    );
    if !stale.is_empty() {
        message.push_str(&format!("; deleted {}", id_text(&stale)));
    }
    (true, message, false)
}

// vJoyConfig -t report format, from BrunnerInnovation/vJoy
// apps/vJoyConf/vJoyConfig/vJoyConfig.cpp (as read for the Python code): `-t N` prints
// one block per existing device, "Device:\t\t\t%d", "State:\t\t\t%s", "Buttons:\t\t%d",
// "Descrete POVs:\t\t%d", "Continous POVs:\t\t%d", "Axes:\t\t\t" then "%s " per axis
// (X Y Z Rx Ry Rz Sl0 Sl1 ...; a missing axis prints "-"). Nothing is printed for a
// MISSING/UNKNOWN device. `-t` with no id prints "Device %d:\tStatus: %s" for 1-16.

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// "Name: value" as the Python `_FIELD` pattern splits it: the name has letters and
/// spaces only.
fn split_field(line: &str) -> Option<(String, &str)> {
    let colon = line.find(':')?;
    let name = line[..colon].trim();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
        return None;
    }
    Some((name.to_lowercase(), line[colon + 1..].trim()))
}

/// The devices in `vJoyConfig -t <id>` output.
pub fn parse_report(text: &str) -> Vec<VJoyDevice> {
    let mut found: Vec<VJoyDevice> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let Some((name, value)) = split_field(line) else {
            continue;
        };
        if name == "device" {
            open = is_digits(value);
            if open {
                found.push(VJoyDevice {
                    id: value.parse().unwrap_or(0),
                    axes: Vec::new(),
                    buttons: 0,
                    hats: 0,
                });
            }
            continue;
        }
        let Some(current) = found.last_mut().filter(|_| open) else {
            continue;
        };
        match name.as_str() {
            "buttons" if is_digits(value) => current.buttons = value.parse().unwrap_or(0),
            "continous povs" | "continuous povs" if is_digits(value) => {
                current.hats = value.parse().unwrap_or(0);
            }
            "axes" => {
                current.axes = VJOY_AXES
                    .iter()
                    .zip(value.split_whitespace())
                    .filter(|(_, token)| *token != "-")
                    .map(|(axis, _)| (*axis).to_owned())
                    .collect();
            }
            _ => {}
        }
    }
    found
}

/// Every device `vJoyConfig -t` lists: (id, upper-case status word), in order.
pub fn parse_status(text: &str) -> Vec<(i64, String)> {
    fn one(line: &str) -> Option<(i64, String)> {
        let rest = line.trim_start();
        let rest = rest
            .get(..6)
            .filter(|h| h.eq_ignore_ascii_case("device"))
            .map(|_| &rest[6..])?;
        let after_ws = rest.trim_start();
        if after_ws.len() == rest.len() {
            return None; // \s+ needs at least one blank
        }
        let digits_end = after_ws
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after_ws.len());
        if digits_end == 0 {
            return None;
        }
        let id = after_ws[..digits_end].parse().ok()?;
        let rest = after_ws[digits_end..]
            .trim_start()
            .strip_prefix(':')?
            .trim_start();
        let rest = rest
            .get(..6)
            .filter(|h| h.eq_ignore_ascii_case("status"))
            .map(|_| &rest[6..])?;
        let rest = rest.trim_start().strip_prefix(':')?.trim_start();
        let word: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        (!word.is_empty()).then(|| (id, word.to_uppercase()))
    }
    // A dict in Python: a repeated id keeps its first place and its last word.
    let mut found: Vec<(i64, String)> = Vec::new();
    for (id, word) in text.lines().filter_map(one) {
        match found.iter_mut().find(|(known, _)| *known == id) {
            Some(slot) => slot.1 = word,
            None => found.push((id, word)),
        }
    }
    found
}

/// Device numbers `vJoyConfig -t` lists as existing (not MISSING/UNKNOWN).
pub fn parse_status_list(text: &str) -> Vec<i64> {
    parse_status(text)
        .into_iter()
        .filter(|(_, word)| word != "MISSING" && word != "UNKNOWN")
        .map(|(id, _)| id)
        .collect()
}

/// Ids another process holds (BUSY or OWNED; vJoyConfig is its own process, so both mean
/// someone else), sorted; empty when vJoyConfig can't be read (Python `busy_vjoy_devices`).
pub fn busy_vjoy_devices(env: &JobEnv) -> Vec<i64> {
    let (_, output) = env.run(
        &[env.vjoyconfig_path(), "-t".to_owned()],
        VJOYCONFIG_TIMEOUT,
    );
    let mut busy: Vec<i64> = parse_status(&output)
        .into_iter()
        .filter(|(_, word)| word == "BUSY" || word == "OWNED")
        .map(|(id, _)| id)
        .collect();
    busy.sort_unstable();
    busy
}

/// What vJoy has now (read-only); empty when vJoy or vJoyConfig is missing.
pub fn current_vjoy_devices(env: &JobEnv) -> Vec<VJoyDevice> {
    let exe = env.vjoyconfig_path();
    let (_, output) = env.run(&[exe.clone(), "-t".to_owned()], VJOYCONFIG_TIMEOUT);
    let mut devices = Vec::new();
    for device_id in parse_status_list(&output) {
        let (_, report) = env.run(
            &[exe.clone(), "-t".to_owned(), device_id.to_string()],
            VJOYCONFIG_TIMEOUT,
        );
        devices.extend(
            parse_report(&report)
                .into_iter()
                .filter(|d| d.id == device_id),
        );
    }
    devices
}

// -- jobs mode ----------------------------------------------------------------

/// Jobs mode: writes the results at every state change; a job that fails stays "failed"
/// and the rest still run. Returns the exit code: 0 results written, 2 bad job file.
pub fn run_jobs(jobs_path: &Path, results_path: &Path, env: &JobEnv) -> i32 {
    let jobs = match read_jobs(jobs_path) {
        Ok(jobs) => jobs,
        Err(error) => {
            log::error!("Bad job file {}: {error}", jobs_path.display());
            return 2;
        }
    };
    let mut results: Vec<JobResult> = jobs
        .iter()
        .map(|_| JobResult::state_only("waiting"))
        .collect();
    let mut run = VJoyRun::new(&jobs);
    let publish = |results: &[JobResult], finished: bool| {
        if let Err(error) = write_results(results_path, results, finished) {
            log::error!("Could not write the results: {error}");
        }
    };
    publish(&results, false);
    for (index, job) in jobs.iter().enumerate() {
        results[index] = JobResult::state_only("running");
        publish(&results, false);
        log::info!("Job {index}: {} {}", job.op, job.driver);
        results[index] = run_job(job, env, Some(index), &mut run);
        log::info!(
            "Job {index}: {} {}",
            results[index].state,
            results[index].message
        );
        publish(&results, false);
    }
    publish(&results, true);
    0
}
