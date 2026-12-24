// SPDX-License-Identifier: GPL-3.0-only

//! Profile files: save, load, new (04 S19, S94, GL-157).

use super::*;

/// `os.path.dirname` as Windows' `ntpath` splits it: the head without its trailing
/// separators, except a drive root.
pub fn ntpath_dirname(path: &str) -> String {
    let (drive, rest) = match path.as_bytes() {
        [_, b':', ..] => path.split_at(2),
        _ => ("", path),
    };
    let cut = rest.rfind(['\\', '/']).map_or(0, |i| i + 1);
    let head = &rest[..cut];
    let trimmed = head.trim_end_matches(['\\', '/']);
    let head = if trimmed.is_empty() { head } else { trimmed };
    format!("{drive}{head}")
}

/// ONE-TIME (OT-8): whether the file at `path` is in the layout before the Binding Flow Editor
/// (16 S303, S304): what File › Load Profile…, a Search result in another profile and Import
/// Device… ask before they open it, so a person's open of an old file shows the update window
/// with that one file (`MainConvert.qml`). By shape, not by number (16 S279). A file that isn't
/// there or can't be read is not old. The API, auto-load and `--profile` never ask: they load
/// plainly and get the sentence (16 S305).
pub fn is_old_layout_file(path: &str) -> bool {
    use gremlin_core::converter::{
        is_old_layout_pack, is_old_layout_profile, is_old_layout_recovery,
    };
    // The page may hand over the picked `file:` address.
    let path = crate::backends::scripts::to_local_path(path);
    let Ok(bytes) = std::fs::read(&path) else {
        return false;
    };
    if is_old_layout_pack(&bytes) {
        return true;
    }
    // As the converter reads it: a stray byte doesn't hide an old profile.
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    is_old_layout_profile(text) || is_old_layout_recovery(text)
}

/// The `setAside` sentences of an offer (none when it has none).
fn set_aside_of(offer: Option<&Value>) -> Vec<Value> {
    offer
        .and_then(|o| o.get("setAside"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The offer to keep when a check gives `offer` while `waiting` is not yet taken: `offer`, but
/// the waiting one when `offer` only names copies kept aside (`{setAside}` alone); with every
/// `setAside` sentence of both, oldest first, so none is lost before the dialog shows it.
pub fn merge_recovery_offer(waiting: Option<Value>, offer: Option<Value>) -> Option<Value> {
    let mut aside = set_aside_of(waiting.as_ref());
    aside.extend(set_aside_of(offer.as_ref()));
    let only_aside = offer
        .as_ref()
        .and_then(Value::as_object)
        .is_some_and(|o| o.len() == 1 && o.contains_key("setAside"));
    let mut kept = if only_aside { waiting } else { offer };
    if aside.is_empty() {
        return kept;
    }
    let shown = kept.get_or_insert_with(|| Value::Object(serde_json::Map::new()));
    if let Some(map) = shown.as_object_mut() {
        map.insert("setAside".into(), Value::Array(aside));
    }
    kept
}

impl BackendRules {
    /// `_set_recovery_offer(offer)`. What a check says of copies kept aside (`setAside`, R2) is
    /// shown once each: it joins the offer waiting, so the start's Untitled offer stays when the
    /// last profile's check has only those to say ([`merge_recovery_offer`]).
    pub fn set_recovery_offer(&self, host: &mut dyn BackendHost, offer: Option<Value>) {
        let waiting = self.recovery_offer.borrow_mut().take();
        *self.recovery_offer.borrow_mut() = merge_recovery_offer(waiting, offer);
        host.emit("recoveryOfferChanged", &[]);
    }

    /// `saveProfile(qml_url)` (slot): false when anything was not written; when the profile
    /// was but another file its Save writes was not, the profile still counts as saved at
    /// the path and the message naming that file is shown and kept in `saveProblem`. Never
    /// raises.
    pub fn save_profile(&self, host: &mut dyn BackendHost, qml_url: Option<&str>) -> bool {
        gremlin_core::trace_response::timed("profile.save", || {
            self.save_profile_steps(host, qml_url, false)
        })
    }

    /// `saveProfileConfirmed(qml_url)` (slot): as `save_profile`, after the person (or the API's
    /// `confirm: true`) said yes to the replaced-characters question (04 S110): the one way a
    /// profile read with replaced characters is written.
    pub fn save_profile_confirmed(
        &self,
        host: &mut dyn BackendHost,
        qml_url: Option<&str>,
    ) -> bool {
        gremlin_core::trace_response::timed("profile.save", || {
            self.save_profile_steps(host, qml_url, true)
        })
    }

    fn save_profile_steps(
        &self,
        host: &mut dyn BackendHost,
        qml_url: Option<&str>,
        confirmed: bool,
    ) -> bool {
        *self.save_problem.borrow_mut() = String::new();
        // Why the profile itself wasn't written, for last_save_problem only.
        *self.save_failure.borrow_mut() = String::new();
        *self.save_notice.borrow_mut() = String::new();
        let path = host.to_local_path(qml_url);
        if path.is_empty() || path == "." {
            *self.save_failure.borrow_mut() =
                "The profile wasn't saved because it has no file yet. Save it with a file name first.".to_owned();
            return false;
        }
        // 04 S110: a profile read with replaced characters is written only once confirmed;
        // every save (File > Save, the exits' saves, the API's) comes through here.
        if !confirmed && host.profile_characters_replaced() {
            *self.save_failure.borrow_mut() =
                gremlin_core::error::CHARACTERS_REPLACED_SAVE_QUESTION.to_owned();
            return false;
        }
        // Written first: a save that fails leaves the profile on its file.
        let mut incomplete: Option<(String, Vec<String>)> = None;
        match host.profile_to_xml(&path) {
            Ok(()) => {}
            Err(SaveIssue::Incomplete { message, failed }) => incomplete = Some((message, failed)),
            Err(SaveIssue::Failed { class, text }) => {
                host.persist_log(&format!(
                    "Persist profile save failed path={}",
                    qml_url.map_or("None".to_owned(), str_repr)
                ));
                let reason = text.trim().trim_end_matches('.').to_owned();
                let exact = if reason.is_empty() {
                    class.clone()
                } else {
                    reason
                };
                // Gripe 93: the box names the file and says why in plain words; the exact
                // cause goes to the log.
                host.log_system(
                    "exception",
                    &format!("Failed to save profile {path}: {exact}"),
                );
                *self.save_notice.borrow_mut() =
                    gremlin_core::stores::plain_save_failure(&path, &class, &text);
                // Question 22 a: what last_save_problem says is plain words too; the exact
                // text above stays in the log.
                *self.save_failure.borrow_mut() = format!(
                    "{} Check the folder and try again.",
                    gremlin_core::stores::plain_save_failure_closed(&path, &class, &text)
                );
                return false;
            }
        }
        host.set_profile_path(&path);
        let now = host.profile_path().unwrap_or_default();
        if !host.isfile(&now) {
            host.persist_log(&format!(
                "Persist profile save failed path=WindowsPath({}) reason='file missing after write'",
                str_repr(&path.replace('\\', "/"))
            ));
            *self.save_failure.borrow_mut() =
                format!("The profile wasn't saved: the file '{path}' isn't there after saving. Try saving again.");
            return false;
        }
        self.record_profile_use(host, &path);
        host.recovery_saved(&path);
        host.emit("windowTitleChanged", &[]);
        if let Some((message, failed)) = incomplete {
            *self.save_problem.borrow_mut() = message;
            let failed = Value::Array(failed.into_iter().map(Value::String).collect());
            host.persist_log(&format!(
                "Persist profile save incomplete path={path} failed={}",
                value_repr(&failed)
            ));
            host.emit(
                "notify",
                &["Save".to_owned(), self.save_problem.borrow().clone()],
            );
            return false;
        }
        host.persist_log(&format!("Persist profile save ok path={path}"));
        true
    }

    /// `_source_device_name(binding, loaded)`: a source device's name, even unplugged (04
    /// S32a): Gremlin's live name, then its module's name, then the profile's stored name;
    /// the id only when nothing names it.
    fn source_device_name(host: &mut dyn BackendHost, binding: &Value) -> String {
        let text = |key: &str| {
            binding
                .get(key)
                .filter(|v| py_truthy(v))
                .map(value_str)
                .unwrap_or_default()
        };
        let guid = text("device_guid");
        let live = text("device_name").trim().to_owned();
        let strip = |s: &str| s.trim_matches(|c| c == '{' || c == '}').to_lowercase();
        if !live.is_empty() && strip(&live) != strip(&guid) {
            return live;
        }
        if !guid.is_empty() {
            return host.binding_device_name(&guid);
        }
        if live.is_empty() {
            "?".to_owned()
        } else {
            live
        }
    }

    /// `_cant_send_notice(loaded)`: the load notice for bindings that can't be sent, per
    /// source device with its count; "" when there are none.
    pub fn cant_send_notice(host: &mut dyn BackendHost) -> String {
        let found = match host.cant_send_bindings() {
            Ok(found) => found,
            Err(_) => {
                host.log_system("exception", "Could not check what can't be sent");
                return String::new();
            }
        };
        let mut counts: Vec<(String, usize)> = Vec::new();
        for binding in &found {
            let name = Self::source_device_name(host, binding);
            match counts.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 += 1,
                None => counts.push((name, 1)),
            }
        }
        let mut parts: Vec<String> = Vec::new();
        for (name, count) in counts {
            if parts.is_empty() {
                let noun = if count == 1 {
                    "binding output"
                } else {
                    "binding outputs"
                };
                parts.push(format!("{name}: {count} {noun} not found."));
            } else {
                parts.push(format!("{name}: {count}."));
            }
        }
        parts.join(" ")
    }

    /// `_load_notes(logical, osc)`: (title, text) per file with warnings.
    pub fn load_notes(logical: &[String], osc: &[String]) -> Vec<(String, String)> {
        let mut notes = Vec::new();
        if !logical.is_empty() {
            notes.push(("Logical Device".to_owned(), logical.join("\n")));
        }
        if !osc.is_empty() {
            notes.push(("OSC".to_owned(), osc.join("\n")));
        }
        notes
    }

    /// `_read_profile(fpath)`: makes the profile at fpath the open one; raises when it can't
    /// be read (the open profile stays then).
    pub fn read_profile(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<(), MainError> {
        self.read_pending(host, fpath)?;
        self.adopt_pending(host, fpath);
        Ok(())
    }

    /// The first half of `_read_profile`: reads the file into the pending profile and
    /// changes nothing else, so the open profile (and a Run of it) stays whole.
    fn read_pending(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<(), MainError> {
        host.profile_create_pending();
        gremlin_core::trace_response::timed("profile.read", || host.profile_from_xml(fpath))?;
        Ok(())
    }

    /// The second half: the pending profile becomes the open one.
    fn adopt_pending(&self, host: &mut dyn BackendHost, fpath: &str) {
        gremlin_core::trace_response::timed("profile.adopt", || {
            self.adopt_pending_steps(host, fpath);
        });
    }

    fn adopt_pending_steps(&self, host: &mut dyn BackendHost, fpath: &str) {
        let folder = ntpath_dirname(fpath);
        // Added once, in front; the rest keeps its order.
        if !host.sys_path_contains(&folder) {
            host.sys_path_insert(&folder);
        }
        host.profile_adopt_pending();
        host.persist_log(&format!("Persist profile load path={fpath}"));
        // What opened but won't run as saved (actions of an unknown type, GL-105): said
        // once, at load.
        // One message, all of it: what was repaired, what was left out (gripe 87) and what
        // can't be sent; the window has one notice, so a second would replace the first.
        let mut warnings = host.profile_load_warnings();
        for warning in &warnings {
            host.log_system("warning", warning);
        }
        let notice = Self::cant_send_notice(host);
        if !notice.is_empty() {
            warnings.push(notice);
        }
        if !warnings.is_empty() {
            host.emit(
                "notify",
                &["Open Profile".to_owned(), warnings.join("\n\n")],
            );
        }
    }

    /// `_load_profile(fpath, report)`: opens a profile; false if it couldn't. With
    /// `report` false the reason is kept in `load_problem` for the caller to show.
    pub fn load_profile_file(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
        report: bool,
    ) -> Result<bool, MainError> {
        gremlin_core::trace_response::timed("profile.load", || {
            self.load_profile_file_steps(host, fpath, report)
        })
    }

    /// Gripe 92: a profile that didn't load, as the window says it: a plain sentence. The
    /// exact cause (the parser's own words) goes to the log.
    fn plain_load_failure(host: &mut dyn BackendHost, fpath: &str, error: MainError) -> String {
        let exact = if error.detail().is_empty() {
            error.to_string()
        } else {
            error.detail().to_owned()
        };
        host.log_system(
            "exception",
            &format!("Failed to load profile {fpath}: {exact}"),
        );
        gremlin_core::device_pack::xml_error::plain_read_reason(
            gremlin_core::device_pack::xml_error::FileKind::Profile,
            &exact,
        )
    }

    fn load_profile_file_steps(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
        report: bool,
    ) -> Result<bool, MainError> {
        *self.load_problem.borrow_mut() = String::new();
        if !host.isfile(fpath) {
            *self.load_problem.borrow_mut() = "That file isn't there anymore.".to_owned();
            if report {
                host.display_error(
                    &format!("The program couldn't load the profile {fpath}, because the file doesn't exist."),
                    "",
                );
            }
            return Ok(false);
        }
        self.activate_gremlin(host, false)?;
        let previous = host.profile_path().unwrap_or_default();
        if let Err(error) = self.read_profile(host, fpath) {
            // Any failure (bad XML, content this version can't read, a missing plugin...):
            // say so, and put back what was open, read again from its file.
            let reason = Self::plain_load_failure(host, fpath, error);
            let mut reopened = false;
            if !previous.is_empty() && previous != fpath && host.isfile(&previous) {
                match self.read_profile(host, &previous) {
                    Ok(()) => reopened = true,
                    Err(_) => host
                        .log_system("exception", &format!("Failed to reopen profile {previous}")),
                }
            }
            if !reopened {
                self.new_profile(host)?;
            }
            *self.load_problem.borrow_mut() = reason.clone();
            if report {
                let tail = if reopened {
                    format!("The profile you had open ({previous}) is open again.")
                } else {
                    "A new, empty profile is open instead.".to_owned()
                };
                host.display_error(
                    &format!("The program couldn't load the profile {fpath}."),
                    &format!("{reason}\n\n{tail}"),
                );
            }
            return Ok(false);
        }
        Ok(true)
    }

    /// `newProfile()` (slot).
    pub fn new_profile(&self, host: &mut dyn BackendHost) -> Result<(), MainError> {
        self.activate_gremlin(host, false)?;
        // The open profile's edits were saved or discarded (or there were none): this
        // session's recovery copies go.
        host.recovery_forget_session();
        host.profile_open_new();
        host.profile_mark_clean();
        let offer = host.recovery_offer_for(None);
        self.set_recovery_offer(host, offer);
        host.emit("profileChanged", &[]);
        host.emit("windowTitleChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `_opened_by_user(path)`: a profile opened after Save / Discard: the copies this
    /// session kept of the one before go, and this one's copy (a crash's) is offered.
    fn opened_by_user(&self, host: &mut dyn BackendHost, path: &str) {
        host.recovery_forget_session();
        let offer = gremlin_core::trace_response::timed("profile.recovery_check", || {
            host.recovery_offer_for(Some(path))
        });
        self.set_recovery_offer(host, offer);
    }

    /// `loadProfile(fpath)` (slot; the real one, not the auto-load seam).
    pub fn load_profile(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<(), MainError> {
        let local = host.to_local_path(Some(fpath));
        if self.load_profile_file(host, &local, true)? {
            self.record_profile_use(host, &local);
            self.opened_by_user(host, &local);
        }
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `loadRecentProfile(fpath)` (slot): as `load_profile`, but one that doesn't open is
    /// reported through `recentProfileFailed` (GL-157, 04 Q15, S19).
    pub fn load_recent_profile(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
    ) -> Result<(), MainError> {
        let local = host.to_local_path(Some(fpath));
        if self.load_profile_file(host, &local, false)? {
            self.record_profile_use(host, &local);
            self.opened_by_user(host, &local);
        } else {
            host.emit(
                "recentProfileFailed",
                &[local.clone(), self.load_problem.borrow().clone()],
            );
        }
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `openLastProfile(fpath)`: at start, open the profile used last; if it won't open,
    /// say why once (`lastProfileFailed`).
    pub fn open_last_profile(
        &self,
        host: &mut dyn BackendHost,
        fpath: &str,
    ) -> Result<(), MainError> {
        let local = host.to_local_path(Some(fpath));
        if self.load_profile_file(host, &local, false)? {
            self.record_profile_use(host, &local);
            // At start: this profile's copy, else an Untitled one (offered by newProfile
            // before it).
            let offer = host.recovery_offer_for(Some(&local));
            if offer.is_some() {
                self.set_recovery_offer(host, offer);
            }
        } else {
            host.emit(
                "lastProfileFailed",
                &[local.clone(), self.load_problem.borrow().clone()],
            );
        }
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        Ok(())
    }

    /// `run_profile(fpath)`: open the profile at fpath, then Stop and Run it; false when it
    /// didn't open. Nothing stops before the new file is read (04 S38): over unsaved
    /// changes nothing is loaded and a notice says so; a file that is missing or can't be
    /// read shows its error and the current Run goes on.
    pub fn run_profile(&self, host: &mut dyn BackendHost, fpath: &str) -> Result<bool, MainError> {
        host.assert_main("Backend.run_profile");
        // A Run of a profile leaves no earlier load problem behind.
        *self.load_problem.borrow_mut() = String::new();
        let local = host.to_local_path(Some(fpath));
        if host.has_unsaved_changes() {
            host.emit(
                "notify",
                &[
                    "Load Profile Waited".to_owned(),
                    format!(
                        "{} was not loaded because the open profile has unsaved changes. \
                         Save or discard them first.",
                        path_name(&local)
                    ),
                ],
            );
            return Ok(false);
        }
        if !host.isfile(&local) {
            *self.load_problem.borrow_mut() = "That file isn't there anymore.".to_owned();
            host.display_error(
                &format!("The program couldn't load the profile {local}, because the file doesn't exist."),
                "",
            );
            return Ok(false);
        }
        // Read first: a failure leaves the open profile and its Run alone.
        if let Err(error) = self.read_pending(host, &local) {
            let reason = Self::plain_load_failure(host, &local, error);
            host.display_error(
                &format!("The program couldn't load the profile {local}."),
                &format!("{reason}\n\nThe profile you had open is still open."),
            );
            return Ok(false);
        }
        // Stop the open profile whole (its Screen Saver Mode, scripts, vJoy at rest and last
        // mode see it), and only then take the new one in.
        self.activate_gremlin(host, false)?;
        self.adopt_pending(host, &local);
        self.record_profile_use(host, &local);
        host.emit("profileChanged", &[]);
        host.emit("reloadCurrentInputItem", &[]);
        self.activate_gremlin(host, true)?;
        Ok(true)
    }

    /// `forgetProfile(fpath)`: takes a profile off the start-up and Recent lists.
    pub fn forget_profile(&self, host: &mut dyn BackendHost, fpath: &str) {
        let value = host.config_value("global.internal.last-profile");
        let last = if py_truthy(&value) {
            value_str(&value)
        } else {
            String::new()
        };
        if host.same_path(Some(&last), Some(fpath)) {
            host.config_set(
                "global.internal.last-profile",
                &Value::String(String::new()),
            );
        }
        let value = host.config_value("global.internal.recent-profiles");
        let recent: Vec<Value> = match value {
            Value::Array(items) => items,
            _ => Vec::new(),
        };
        let mut kept = Vec::new();
        for entry in &recent {
            let text = value_str(entry);
            if !host.same_path(Some(&text), Some(fpath)) {
                kept.push(entry.clone());
            }
        }
        if kept != recent {
            host.config_set("global.internal.recent-profiles", &Value::Array(kept));
            host.emit("recentProfilesChanged", &[]);
        }
    }
}

#[cfg(test)]
mod old_layout_tests {
    use super::is_old_layout_file;

    const OLD: &str = include_str!("../../../../core/src/converter/testdata/raw_xml_v16.xml");

    /// 16 S303, S279: a profile in the old layout is found by its shape; a missing file, a file of
    /// something else and an empty file are not old. Fails on the old code: there is no
    /// `is_old_layout_file`.
    #[test]
    fn an_old_profile_is_found_by_its_shape_and_nothing_else_is() {
        let dir = std::env::temp_dir().join(format!("old-layout-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (old, other, empty) = (
            dir.join("old.xml"),
            dir.join("other.txt"),
            dir.join("e.xml"),
        );
        std::fs::write(&old, OLD).unwrap();
        std::fs::write(&other, "not a profile").unwrap();
        std::fs::write(&empty, "").unwrap();
        assert!(is_old_layout_file(&old.display().to_string()));
        assert!(!is_old_layout_file(&other.display().to_string()));
        assert!(!is_old_layout_file(&empty.display().to_string()));
        assert!(!is_old_layout_file(
            &dir.join("gone.xml").display().to_string()
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 04 S107: File > Load Profile hands over the picker's `file:` address (QUrl's own text,
    /// `file:///D:/...`); the file is read by its local path. Needs Qt's reading of a `file:`
    /// URL (`qt_base`), as the other tests of `to_local_path` do. Fails on the old code: the
    /// address was read as a path and the old file was not found.
    #[cfg(feature = "qt_base")]
    #[test]
    fn an_old_profile_is_found_from_the_pickers_file_address() {
        let dir = std::env::temp_dir().join(format!("old-layout-url-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old.xml");
        std::fs::write(&old, OLD).unwrap();
        // What QUrl::toString gives for a local Windows file: three slashes, then D:/...
        let url = format!("file:///{}", old.display().to_string().replace('\\', "/"));
        assert!(is_old_layout_file(&url), "{url}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
