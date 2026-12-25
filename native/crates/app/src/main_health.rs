// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HEALTH (TMP-83's Health part, TMP-319's can't-send list): what the main window reads of
//! Health and of the output module's can't-send check.
//!
//! - [`HealthCount`] is `health.broken_count()` (the toolbar's Health number): the open profile's
//!   rows with the `notFound` or loop finding, over the one [`HealthResults`] the Health window's backend
//!   also uses, and its change notice: a change of the results is queued to the main thread and
//!   told as `healthChanged`. The program keeps it ([`program_health`], like
//!   `program_owners::program`) once `search_health::install` has built the results.
//! - [`cant_send_bindings`] is `output.cant_send_bindings(profile)`: every use of the open profile
//!   that sends an output and has a reason it can't (`usage.why`), nested actions included. It is
//!   not the Health rule: Health's `notFound` also counts a use flagged as missing without a
//!   reason, and counts rows, not uses.

use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::health::Finding;
use gremlin_core::notices::MainThread;
use gremlin_core::profile_xml::Profile;
use gremlin_core::references::type_name;
use gremlin_core::search_index::{Callback, SearchIndex, SearchRow};
use gremlin_core::sync::lock;
use gremlin_core::usages::{iter_usages, UsageFacts};
use gremlin_ui::backends::health::HealthResults;
use gremlin_ui::module_window::CantSend;
use serde_json::{json, Value};

/// The checks Health's toolbar number counts: a binding whose output isn't found, a binding
/// whose boxes loop without a Wait box (01 S197, S270), a binding that reaches a box whose
/// settings can't be read (16 S5) and one that reaches a Change Mode with no mode or with a
/// mode the profile doesn't have (04 S46), and one that reaches an unfinished or loose part (L7 a).
/// "Not linked" is no fault.
const COUNTED: [&str; 6] = [
    "notFound",
    gremlin_core::health::loops::CHECK,
    gremlin_core::health::boxes::UNREADABLE,
    gremlin_core::health::boxes::NO_MODE,
    gremlin_core::health::boxes::MISSING_MODE,
    gremlin_core::health::boxes::UNFINISHED,
];

/// A profile's box lines (16 S5, 04 S46) with these rules: the one owner the Health window, the
/// toolbar's number, `health.list` and test mode's count (`state.health`) read.
pub(crate) fn box_lines(
    profile: &Profile,
    rules: Option<&gremlin_core::profile_model::ActionRules>,
) -> Vec<gremlin_core::health::boxes::BoxLine> {
    gremlin_core::health::boxes::box_lines_of(
        profile,
        rules,
        &gremlin_actions::change_mode::has_no_mode,
        &|action| {
            let known: Vec<String> = profile.modes.iter().map(|m| m.name.clone()).collect();
            gremlin_actions::change_mode::missing_modes(action, &known)
        },
    )
}

/// The open profiles' rows, each with its findings.
type OpenFindings = Vec<(Arc<SearchRow>, Vec<Finding>)>;

/// The toolbar's Health number and its change notice.
pub(crate) struct HealthCount {
    index: Arc<SearchIndex>,
    results: Arc<HealthResults>,
    /// The listener now on the results (the one [`HealthCount::follow`] added).
    following: Mutex<Option<Callback>>,
}

impl HealthCount {
    pub(crate) fn new(index: Arc<SearchIndex>, results: Arc<HealthResults>) -> Arc<Self> {
        Arc::new(Self {
            index,
            results,
            following: Mutex::new(None),
        })
    }

    /// `health.broken_count()`: the open profile's bindings whose output isn't found or whose
    /// boxes loop without a Wait box.
    pub(crate) fn count(&self) -> i32 {
        // A notice's rebuild still waiting (300 ms) is done first: right after `profile.load`
        // the number is the new profile's, never the one before's.
        self.index.settle_open();
        let open: Vec<Arc<SearchRow>> = self
            .index
            .rows()
            .iter()
            .filter(|row| row.source == "open")
            .cloned()
            .collect();
        let counts = self.results.counts(&open);
        let total: i64 = COUNTED
            .iter()
            .map(|check| counts.get(check).copied().unwrap_or(0))
            .sum();
        // 04 S111 (L25 a): the lines of parts no binding reaches, on their modes' rows.
        let on_modes = self
            .mode_findings()
            .iter()
            .filter(|(_, f)| COUNTED.contains(&f.check))
            .count();
        let total = total.saturating_add(i64::try_from(on_modes).unwrap_or(i64::MAX));
        i32::try_from(total).unwrap_or(i32::MAX)
    }

    /// The open profile's lines of parts no binding reaches, each with its mode (04 S111, L25
    /// a): the Health window's "in <mode>" rows, which `health.list` lists after the bindings.
    pub(crate) fn mode_findings(&self) -> Vec<(String, Finding)> {
        self.results
            .mode_lines()
            .into_iter()
            .map(|(mode, finding, _)| (mode, finding))
            .collect()
    }

    /// The open profile's rows that have a finding, each with its findings (the control API's
    /// `health.list`; the same results the Health window and the toolbar number read). The
    /// text is why not yet: Search is still reading the profiles.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the control API's info calls (feature qt)")
    )]
    pub(crate) fn open_findings(&self) -> Result<OpenFindings, String> {
        if self.index.status().state != "ready" {
            return Err("Search is still reading the profiles. Try again in a moment.".to_owned());
        }
        self.index.settle_open();
        Ok(self
            .index
            .rows()
            .iter()
            .filter(|row| row.source == "open")
            .map(|row| (Arc::clone(row), self.results.findings(row)))
            .filter(|(_, findings)| !findings.is_empty())
            .collect())
    }

    /// The health change hook: each change of the results queues `emit`
    /// (`healthChanged`) to the main thread, in order. Following again replaces the earlier
    /// `emit`, so a change is told once.
    pub(crate) fn follow(&self, main: Arc<dyn MainThread>, emit: Callback) {
        let callback: Callback = Arc::new(move || {
            let emit = Arc::clone(&emit);
            main.post(Box::new(move || emit()));
        });
        let mut following = lock(&self.following);
        if let Some(old) = following.replace(Arc::clone(&callback)) {
            self.results.remove_listener(&old);
        }
        self.results.on_changed(&callback);
    }
}

static PROGRAM_HEALTH: OnceLock<Arc<HealthCount>> = OnceLock::new();

/// Keeps the program's Health count (once); `search_health::install` calls it.
pub(crate) fn set_program_health(count: Arc<HealthCount>) {
    // A test's count is never the process's: other tests read `program_health()` for none.
    #[cfg(not(test))]
    let _ = PROGRAM_HEALTH.set(count);
    #[cfg(test)]
    drop(count);
}

/// The program's Health count; `None` before the program's Search and Health are installed.
pub(crate) fn program_health() -> Option<Arc<HealthCount>> {
    #[cfg(test)]
    if let Some(count) = TEST_HEALTH.with(|held| held.borrow().clone()) {
        return Some(count);
    }
    PROGRAM_HEALTH.get().cloned()
}

#[cfg(test)]
thread_local! {
    /// The count a test gives the calling thread's `program_health()` (never the process's).
    static TEST_HEALTH: std::cell::RefCell<Option<Arc<HealthCount>>> =
        const { std::cell::RefCell::new(None) };
}

/// A test's count for `program_health()` on this thread only (`None` takes it away).
#[cfg(test)]
pub(crate) fn set_test_program_health(count: Option<Arc<HealthCount>>) {
    TEST_HEALTH.with(|held| *held.borrow_mut() = count);
}

/// One binding output that can't be sent (a dictionary of `output.cant_send_bindings`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CantSendBinding {
    pub device_guid: String,
    pub device_name: String,
    /// `InputType.to_string`: "axis", "button", "hat", "key" ...
    pub input_type: String,
    pub input_id: Value,
    pub input_label: String,
    pub mode: String,
    /// The tooltip: why it can't be sent.
    pub text: String,
}

impl CantSendBinding {
    /// The dictionary the main window's load notice reads.
    pub(crate) fn to_value(&self) -> Value {
        json!({
            "device_guid": self.device_guid,
            "device_name": self.device_name,
            "input_type": self.input_type,
            "input_id": self.input_id,
            "input_label": self.input_label,
            "mode": self.mode,
            "text": self.text,
        })
    }

    /// What the module cards read.
    pub(crate) fn to_card(&self) -> CantSend {
        CantSend {
            device_guid: self.device_guid.clone(),
            input_label: self.input_label.clone(),
            mode: self.mode.clone(),
            text: self.text.clone(),
        }
    }
}

/// `output.cant_send_bindings(profile)`: every use that sends an output and has a reason it
/// can't, in the walk's order.
pub(crate) fn cant_send_bindings(
    profile: &Profile,
    facts: &dyn UsageFacts,
) -> Vec<CantSendBinding> {
    cant_send_of(iter_usages(profile, facts))
}

/// [`cant_send_bindings`] from usages already walked.
pub(crate) fn cant_send_of(refs: Vec<gremlin_core::usages::Ref>) -> Vec<CantSendBinding> {
    refs.into_iter()
        .filter(|r| r.usage.role == "sends-output" && !r.usage.why.is_empty())
        .map(|r| {
            let use_ = r.usage;
            CantSendBinding {
                // The one naming rule's name (02 S151), this profile holding the binding.
                device_name: use_.device_name,
                device_guid: use_.device_guid,
                input_type: type_name(use_.input_type),
                input_id: use_.input_id.to_value(),
                input_label: use_.input_label,
                mode: use_.mode,
                text: use_.why,
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
