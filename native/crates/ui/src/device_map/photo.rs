// SPDX-License-Identifier: GPL-3.0-only

//! The device's background picture maker's decisions (`gremlin/ui/device_photo.py`,
//! `DevicePhotoMaker`): which folders need their picture made again, one job at a time, a
//! failed job retried once, a job that took too long dropped, and the picture made from the
//! same drawing on black and on white ([`matte`]).
//!
//! No Qt: the two single-shot timers, the hidden QML host's `renderWanted` signal and the
//! `QImage` reads stay in the model, which carries out the [`Effect`]s this machine returns
//! in order and calls back (`timed_out`, `rendered`, `check_all`, `set_host_ready`). What the
//! module store owns is reached through [`PhotoStore`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// A job the host never answers is dropped after this many seconds.
pub const JOB_TIMEOUT: f64 = 10.0;
/// A start-up check after the host is ready, in seconds.
pub const START_DELAY: f64 = 2.0;
/// Tries per folder and background key before it waits for the next change.
pub const TRIES: u32 = 2;
/// `store.DEVICE_PHOTO_SIDE`: the longest side wanted.
pub const DEVICE_PHOTO_SIDE: i64 = 1024;

/// What the model does for the machine, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// `renderWanted(token, nodes JSON, pictures URL, side, out)`.
    RenderWanted {
        token: String,
        nodes: String,
        pictures: String,
        side: i64,
        out: PathBuf,
    },
    JobTimerStart(u64),
    JobTimerStop,
    StartTimerStart(u64),
    StartTimerStop,
}

/// The module store's calls the maker makes (names as in `gremlin.modules.store`).
pub trait PhotoStore {
    /// `store.device_dir(name, guid)`; Err when the lookup fails (logged, the page goes on).
    fn device_dir(&self, name: &str, guid: &str) -> Result<PathBuf, String>;
    /// `store.device_dirs().values()`.
    fn device_dirs(&self) -> Vec<PathBuf>;
    /// `store.read_path(store.module_file_in(folder))`.
    fn read_doc(&self, folder: &Path) -> Value;
    fn background_key(&self, doc: &Value, folder: &Path) -> String;
    fn device_photo_key(&self, folder: &Path) -> String;
    fn device_photo_exists(&self, folder: &Path) -> bool;
    fn remove_device_photo(&self, folder: &Path) -> Result<(), String>;
    fn notify_module_files(&self);
    /// `store.folder() / "cache" / "device-photo"`.
    fn temp_dir(&self) -> PathBuf;
    fn write_device_photo(&self, folder: &Path, png: &[u8]) -> Result<(), String>;
    /// `uuid.uuid4().hex`.
    fn new_token(&self) -> String;
    /// `QUrl.fromLocalFile(path).toString()`.
    fn local_file_url(&self, path: &Path) -> String;
    /// `syslog.exception(text)` (an error line with the trace).
    fn log_exception(&self, text: &str);
    /// `syslog.warning(text)`.
    fn warn(&self, text: &str);
}

/// `_with_key(on_black, on_white, key)`: the PNG made from the two pictures with the key in its
/// text chunk; None when unreadable.
pub type WithKey<'a> = dyn Fn(&Path, &Path, &str) -> Option<Vec<u8>> + 'a;

#[derive(Debug, Clone)]
struct Job {
    folder: PathBuf,
    key: String,
    token: String,
    out: PathBuf,
}

/// `white_path`: where the host saves the picture drawn on white, `<name>.white.png`.
pub fn white_path(out: &Path) -> PathBuf {
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.with_file_name(format!("{stem}.white.png"))
}

fn name_of(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `DevicePhotoMaker`.
pub struct PhotoMaker<'a> {
    store: &'a dyn PhotoStore,
    host_ready: bool,
    started: bool,
    /// Insertion-ordered (a dict).
    queue: Vec<(String, PathBuf)>,
    job: Option<Job>,
    tries: HashMap<String, (String, u32)>,
    /// What the model must do, in order; the model takes them with [`PhotoMaker::take_effects`].
    effects: Vec<Effect>,
}

impl<'a> PhotoMaker<'a> {
    pub fn new(store: &'a dyn PhotoStore) -> Self {
        Self {
            store,
            host_ready: false,
            started: false,
            queue: Vec::new(),
            job: None,
            tries: HashMap::new(),
            effects: Vec::new(),
        }
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// The job's picture path when a job with this token is running.
    #[cfg(test)]
    pub fn job_out_if(&self, token: &str) -> Option<PathBuf> {
        self.job
            .as_ref()
            .filter(|j| j.token == token)
            .map(|j| j.out.clone())
    }

    pub fn host_ready(&self) -> bool {
        self.host_ready
    }

    /// `close`: stops following module files and drops any waiting job.
    pub fn close(&mut self) {
        self.effects.push(Effect::StartTimerStop);
        self.effects.push(Effect::JobTimerStop);
        if let Some(job) = self.job.take() {
            self.drop_job(&job);
        }
        self.queue.clear();
    }

    /// `hostReady` setter: true when `hostReadyChanged` is to be emitted.
    pub fn set_host_ready(&mut self, ready: bool) -> bool {
        if ready == self.host_ready {
            return false;
        }
        self.host_ready = ready;
        if ready && !self.started {
            self.started = true;
            self.effects
                .push(Effect::StartTimerStart((START_DELAY * 1000.0) as u64));
        }
        self.pump();
        true
    }

    /// `request`: queue one device; nothing when its file is current; its file is removed when
    /// it has no visible background.
    pub fn request(&mut self, device_name: &str, guid: &str) {
        match self.store.device_dir(device_name, guid) {
            Err(_) => {
                self.store
                    .log_exception(&format!("Device photo: no folder for {device_name}"));
            }
            Ok(path) => {
                if path.is_dir() {
                    self.request_folder(&path);
                    self.pump();
                }
            }
        }
    }

    /// `check_all`: every device folder: the stale ones are made again.
    pub fn check_all(&mut self) {
        for path in self.store.device_dirs() {
            self.request_folder(&path);
        }
        self.pump();
    }

    fn request_folder(&mut self, path: &Path) {
        let name = path.display().to_string();
        if self.queue.iter().any(|(n, _)| *n == name)
            || self
                .job
                .as_ref()
                .is_some_and(|j| j.folder.display().to_string() == name)
        {
            return;
        }
        let doc = self.store.read_doc(path);
        let key = self.store.background_key(&doc, path);
        if key.is_empty() {
            self.tries.remove(&name);
            if self.store.device_photo_exists(path) {
                if self.store.remove_device_photo(path).is_err() {
                    self.store
                        .log_exception(&format!("Device photo of {} not removed", name_of(path)));
                    return;
                }
                // Only a file that went sends the notice (no loop on a file that can't be
                // removed).
                if !self.store.device_photo_exists(path) {
                    self.store.notify_module_files();
                }
            }
            return;
        }
        if self.store.device_photo_key(path) == key {
            self.tries.remove(&name);
            return;
        }
        if let Some((held_key, count)) = self.tries.get(&name) {
            if *held_key == key && *count >= TRIES {
                return;
            }
        }
        self.queue.push((name, path.to_path_buf()));
    }

    fn pump(&mut self) {
        while self.job.is_none() && self.host_ready && !self.queue.is_empty() {
            let (_, path) = self.queue.remove(0);
            let doc = self.store.read_doc(&path);
            let key = self.store.background_key(&doc, &path);
            if key.is_empty() || self.store.device_photo_key(&path) == key {
                continue;
            }
            let token = self.store.new_token();
            let out = self.store.temp_dir().join(format!("{token}.png"));
            if std::fs::create_dir_all(out.parent().unwrap_or(Path::new(""))).is_err() {
                self.store
                    .log_exception("Device photo: no temporary folder");
                return;
            }
            let nodes = match doc.get("nodes") {
                Some(n @ Value::Array(_)) => n.clone(),
                _ => Value::Array(Vec::new()),
            };
            self.job = Some(Job {
                folder: path.clone(),
                key,
                token: token.clone(),
                out: out.clone(),
            });
            self.effects
                .push(Effect::JobTimerStart((JOB_TIMEOUT * 1000.0) as u64));
            let pictures = self.store.local_file_url(&path.join("pictures"));
            self.effects.push(Effect::RenderWanted {
                token,
                nodes: gremlin_core::pyjson::dumps(&nodes, &gremlin_core::pyjson::Style::DEFAULT),
                pictures: format!("{}/", pictures.trim_end_matches('/')),
                side: DEVICE_PHOTO_SIDE,
                out,
            });
        }
    }

    /// `_timed_out`: the job timer ran out.
    pub fn timed_out(&mut self) {
        let Some(job) = self.job.clone() else { return };
        self.store.warn(&format!(
            "Device photo of {}: no picture in time",
            name_of(&job.folder)
        ));
        self.failed(&job);
    }

    fn failed(&mut self, job: &Job) {
        let name = job.folder.display().to_string();
        let count = match self.tries.get(&name) {
            Some((k, c)) if *k == job.key => c + 1,
            _ => 1,
        };
        self.tries.insert(name, (job.key.clone(), count));
        self.job = None;
        self.drop_job(job);
        self.pump();
    }

    fn drop_job(&mut self, job: &Job) {
        self.effects.push(Effect::JobTimerStop);
        for path in [job.out.clone(), white_path(&job.out)] {
            let _ = std::fs::remove_file(path);
        }
    }

    /// `rendered`: the host saved the picture on black at the job's path and on white beside
    /// it (ok), or gave up. `with_key(on_black, on_white, key)` is `_with_key`: the PNG made
    /// from the two pictures with the key in its text chunk, None when unreadable.
    pub fn rendered(&mut self, token: &str, ok: bool, with_key: &WithKey) {
        let job = match &self.job {
            Some(j) if j.token == token => j.clone(),
            _ => {
                // Timed out or closed meanwhile: its late files go.
                if !token.is_empty() && token.chars().all(char::is_alphanumeric) {
                    let late = self.store.temp_dir().join(format!("{token}.png"));
                    for path in [late.clone(), white_path(&late)] {
                        let _ = std::fs::remove_file(path);
                    }
                }
                return;
            }
        };
        self.effects.push(Effect::JobTimerStop);
        if !ok {
            self.store.warn(&format!(
                "Device photo of {}: not drawn",
                name_of(&job.folder)
            ));
            self.failed(&job);
            return;
        }
        let doc = self.store.read_doc(&job.folder);
        if self.store.background_key(&doc, &job.folder) != job.key {
            // The background changed while it was drawn: draw it again.
            self.job = None;
            self.drop_job(&job);
            self.request_folder(&job.folder);
            self.pump();
            return;
        }
        let Some(data) = with_key(&job.out, &white_path(&job.out), &job.key) else {
            self.store.warn(&format!(
                "Device photo of {}: unreadable picture",
                name_of(&job.folder)
            ));
            self.failed(&job);
            return;
        };
        if self.store.write_device_photo(&job.folder, &data).is_err() {
            self.store.log_exception(&format!(
                "Device photo of {} not saved",
                name_of(&job.folder)
            ));
            self.failed(&job);
            return;
        }
        self.tries.remove(&job.folder.display().to_string());
        self.job = None;
        self.drop_job(&job);
        // Cards, Module Setup, HidHide and the Library read the photo again; the check this
        // sends finds the file current (no loop).
        self.store.notify_module_files();
        self.pump();
    }
}

/// `matte`: one transparent picture from the same drawing on black and on white, both
/// `Format_RGB32` pixels as `B, G, R, X` bytes of equal size. Alpha is 255 minus the difference
/// between the two (read at the green channel of the inverted difference), the colour the one
/// on black; the result is `Format_ARGB32_Premultiplied` bytes `B, G, R, A`. The model builds the
/// `QImage` from them and calls `convertToFormat(Format_ARGB32)`: Qt's own unpremultiply stays
/// Qt's (its rounding differs by one from any plain formula, so it is not copied here).
pub fn matte(on_black: &[u8], on_white: &[u8]) -> Vec<u8> {
    let mut out = on_black.to_vec();
    for (px, white) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(on_white.as_chunks::<4>().0)
    {
        // Difference of the two, inverted: 255 - |white - black| at green.
        let diff = white[1].abs_diff(px[1]);
        px[3] = 255 - diff;
    }
    out
}

#[cfg(test)]
mod tests;
