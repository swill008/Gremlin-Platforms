// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 contract: the notice hub that replaces the old signals (the
//! `Signal` singleton and its 28 Qt signals). This file is the API only; the hub itself
//! is J1 group B's (`notices/hub.rs`, `notices/tests.rs`). Changing a topic, a payload or a
//! delivery rule here is a contract change for the lead (claude/plans/rust-port-j0-contract.md).
//!
//! Topics keep the old signal names ([`Topic::name`]), so QML's
//! `signal.<name>` handlers map one to one. Payloads are the old signal's arguments
//! in order. Delivery follows Qt's connection types as the old program used them: the
//! `Signal` object lives on the main thread, so a slot of a main-thread object ran at once
//! when the sender was on the main thread and was queued to the main thread otherwise
//! ([`Delivery::Auto`]).

use std::sync::Arc;

pub mod hub; // J1-B: the hub
#[cfg(test)]
mod tests; // J1-B: the hub's rules and races

/// One notice of the hub. Order and names as the old signals had them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Topic {
    /// `reloadCurrentInputItem()`.
    ReloadCurrentInputItem,
    /// `inputItemChanged(int)`.
    InputItemChanged,
    /// `setInputIndex(int)`.
    SetInputIndex,
    /// `modesChanged()`.
    ModesChanged,
    /// `modeRenamed(str old, str new)`.
    ModeRenamed,
    /// `modeDeleted(str name)`.
    ModeDeleted,
    /// `profileChanged()`.
    ProfileChanged,
    /// `logicalDeviceModified()`.
    LogicalDeviceModified,
    /// `logicalDeviceReloaded()`: the Logical Device file was read again (D-04-LD-FILE).
    LogicalDeviceReloaded,
    /// `oscDeviceModified()`: OSC's address list changed in memory (D-09-OSC-FILE).
    OscDeviceModified,
    /// `oscDeviceReloaded()`: OSC's file was read again.
    OscDeviceReloaded,
    /// `oscServerSettingsChanged()`.
    OscServerSettingsChanged,
    /// `cantSendChanged()`: sent only by the output layer, once per burst, on the main thread
    /// (D-05-CANT-SEND-LIVE).
    CantSendChanged,
    /// `bindingsChanged()`: sent only by the pairing owner, once per burst, on the main thread
    /// (D-01-OWNER-NOTICES).
    BindingsChanged,
    /// `deviceNamesChanged()`: sent only by the device aliases owner, once per burst, on the
    /// main thread (D-01-OWNER-NOTICES).
    DeviceNamesChanged,
    /// `moduleFilesChanged()`: sent only by the module store, once per burst, on the
    /// main thread (D-01-OWNER-NOTICES).
    ModuleFilesChanged,
    /// `xboxPadsChanged()`: sent only by the Xbox pad count setter
    /// (D-XBOX-PADS).
    XboxPadsChanged,
    /// `openOscModuleSetup()`.
    OpenOscModuleSetup,
    /// `openOscModuleSetupAt(str tab)` (09 S154).
    OpenOscModuleSetupAt,
    /// `openOscPage()` (09 S154).
    OpenOscPage,
    /// `oscFeedbackChanged()` (D-09-OSC-FEEDBACK).
    OscFeedbackChanged,
    /// `oscDevicesFound()` (D-09-OSC-DISCOVERY).
    OscDevicesFound,
    /// `actionsChanged()`.
    ActionsChanged,
    /// `configChanged()`.
    ConfigChanged,
    /// `uiScaleChanged()`.
    UiScaleChanged,
    /// `showError(str message, str details)`.
    ShowError,
    /// `showNotification(str title, str text)`.
    ShowNotification,
    /// `goToBindingAt(str json)`: a plugin's window asks the main window to show one binding
    /// (15 S19). Not an old signal: added for the program plugins.
    GoToBinding,
    /// `settingsHaveEditsChanged()`: the open profile's settings dialogs turned: "a box's settings
    /// dialog has edits not applied" (`ProfileModel::settings_have_edits`; 13 S58 (4), 05 S21,
    /// 15 S9, 16 S85) or "a settings dialog is open" (`ProfileModel::settings_open`; 05 S36, 16
    /// S84). Sent only by the open profile's owner, once the lend that turned either ends.
    /// Not an old signal and not a program event: in neither [`Topic::ALL`] nor
    /// [`Topic::EVENTS`] (the pages pass it on as their own Qt signal).
    SettingsHaveEditsChanged,
    /// `modeShown()`: the mode the main window's Mode box shows changed (a pick in the box, a
    /// Go To, a profile load; `UiStateRules::set_current_mode`), whether or not a Run is
    /// going. Sent once the main window's own signals are out, queued to the main thread, so a
    /// reader (the Binding Flow Editor's gates, which show the main window's mode while the
    /// profile is stopped) may ask the window for the mode. Not an old signal and not a
    /// program event: in neither [`Topic::ALL`] nor [`Topic::EVENTS`].
    ModeShown,
    /// `actionLibraryChanged()`: the Action Library's list changed (a save, Duplicate, Rename,
    /// Edit Description, Delete, Import, or a read of the folder that found a difference; 16
    /// S170). Sent by the store's owner (`app/action_library_host.rs`), after the change and
    /// outside the store's lock. Not an old signal and not a program event: in neither
    /// [`Topic::ALL`] nor [`Topic::EVENTS`] (like [`Topic::ModeShown`], the window that shows
    /// the list passes it on as its own Qt signal).
    ActionLibraryChanged,
    // The program events (13 S62): sent on the hub for the control API's event feed
    // (`events.tail`), never Qt signals (not in [`Topic::ALL`]; see [`Topic::EVENTS`]). Each
    // is a [`Notice::Event`] with its data as a JSON object.
    /// `runStarted`: a Run started (`{profile}`).
    RunStarted,
    /// `runStopped`: the Run stopped.
    RunStopped,
    /// `devicePlugged`: a device was plugged in (`{guid, name}`).
    DevicePlugged,
    /// `deviceUnplugged`: a device was unplugged (`{guid, name}`).
    DeviceUnplugged,
    /// `windowOpened`: a window was shown (`{title}`).
    WindowOpened,
    /// `windowClosed`: a window was closed or hidden (`{title}`).
    WindowClosed,
    /// `pluginEnabled`: a program plugin was turned on (`{id, name}`).
    PluginEnabled,
    /// `pluginDisabled`: a program plugin was turned off (`{id, name}`).
    PluginDisabled,
    /// `pluginNotAnswering`: a program plugin stopped answering (`{id, name}`).
    PluginNotAnswering,
    /// `pluginNotice`: a program plugin showed a notice (`{id, name, text}`).
    PluginNotice,
}

impl Topic {
    /// Every topic the QML `signal` object carries, in the old signal order (the program
    /// events, [`Topic::EVENTS`], are not among them).
    pub const ALL: [Topic; 28] = [
        Topic::ReloadCurrentInputItem,
        Topic::InputItemChanged,
        Topic::SetInputIndex,
        Topic::ModesChanged,
        Topic::ModeRenamed,
        Topic::ModeDeleted,
        Topic::ProfileChanged,
        Topic::LogicalDeviceModified,
        Topic::LogicalDeviceReloaded,
        Topic::OscDeviceModified,
        Topic::OscDeviceReloaded,
        Topic::OscServerSettingsChanged,
        Topic::CantSendChanged,
        Topic::BindingsChanged,
        Topic::DeviceNamesChanged,
        Topic::ModuleFilesChanged,
        Topic::XboxPadsChanged,
        Topic::OpenOscModuleSetup,
        Topic::OpenOscModuleSetupAt,
        Topic::OpenOscPage,
        Topic::OscFeedbackChanged,
        Topic::OscDevicesFound,
        Topic::ActionsChanged,
        Topic::ConfigChanged,
        Topic::UiScaleChanged,
        Topic::ShowError,
        Topic::ShowNotification,
        Topic::GoToBinding,
    ];

    /// The program events (13 S62): on the hub for `events.tail` only, never Qt signals.
    pub const EVENTS: [Topic; 10] = [
        Topic::RunStarted,
        Topic::RunStopped,
        Topic::DevicePlugged,
        Topic::DeviceUnplugged,
        Topic::WindowOpened,
        Topic::WindowClosed,
        Topic::PluginEnabled,
        Topic::PluginDisabled,
        Topic::PluginNotAnswering,
        Topic::PluginNotice,
    ];

    /// The topic's name: the QML `signal.<name>` handler and the control API's event name
    /// (the names the old signals had).
    pub fn name(self) -> &'static str {
        match self {
            Topic::ReloadCurrentInputItem => "reloadCurrentInputItem",
            Topic::InputItemChanged => "inputItemChanged",
            Topic::SetInputIndex => "setInputIndex",
            Topic::ModesChanged => "modesChanged",
            Topic::ModeRenamed => "modeRenamed",
            Topic::ModeDeleted => "modeDeleted",
            Topic::ProfileChanged => "profileChanged",
            Topic::LogicalDeviceModified => "logicalDeviceModified",
            Topic::LogicalDeviceReloaded => "logicalDeviceReloaded",
            Topic::OscDeviceModified => "oscDeviceModified",
            Topic::OscDeviceReloaded => "oscDeviceReloaded",
            Topic::OscServerSettingsChanged => "oscServerSettingsChanged",
            Topic::CantSendChanged => "cantSendChanged",
            Topic::BindingsChanged => "bindingsChanged",
            Topic::DeviceNamesChanged => "deviceNamesChanged",
            Topic::ModuleFilesChanged => "moduleFilesChanged",
            Topic::XboxPadsChanged => "xboxPadsChanged",
            Topic::OpenOscModuleSetup => "openOscModuleSetup",
            Topic::OpenOscModuleSetupAt => "openOscModuleSetupAt",
            Topic::OpenOscPage => "openOscPage",
            Topic::OscFeedbackChanged => "oscFeedbackChanged",
            Topic::OscDevicesFound => "oscDevicesFound",
            Topic::ActionsChanged => "actionsChanged",
            Topic::ConfigChanged => "configChanged",
            Topic::UiScaleChanged => "uiScaleChanged",
            Topic::ShowError => "showError",
            Topic::ShowNotification => "showNotification",
            Topic::GoToBinding => "goToBindingAt",
            Topic::SettingsHaveEditsChanged => "settingsHaveEditsChanged",
            Topic::ModeShown => "modeShown",
            Topic::ActionLibraryChanged => "actionLibraryChanged",
            Topic::RunStarted => "runStarted",
            Topic::RunStopped => "runStopped",
            Topic::DevicePlugged => "devicePlugged",
            Topic::DeviceUnplugged => "deviceUnplugged",
            Topic::WindowOpened => "windowOpened",
            Topic::WindowClosed => "windowClosed",
            Topic::PluginEnabled => "pluginEnabled",
            Topic::PluginDisabled => "pluginDisabled",
            Topic::PluginNotAnswering => "pluginNotAnswering",
            Topic::PluginNotice => "pluginNotice",
        }
    }

    /// The topic of a [`Topic::name`] (a QML `signal` topic; the program events are not
    /// signals).
    pub fn from_name(name: &str) -> Option<Topic> {
        Topic::ALL.into_iter().find(|t| t.name() == name)
    }

    /// Whether the topic is a program event ([`Topic::EVENTS`]).
    pub fn is_event(self) -> bool {
        Topic::EVENTS.contains(&self)
    }
}

/// One notice: a topic with the old signal's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A topic whose old signal had no arguments.
    Plain(Topic),
    /// `inputItemChanged(int)`.
    InputItemChanged(i32),
    /// `setInputIndex(int)`.
    SetInputIndex(i32),
    /// `modeRenamed(old, new)`.
    ModeRenamed { old: String, new: String },
    /// `modeDeleted(name)`.
    ModeDeleted(String),
    /// `openOscModuleSetupAt(tab)`.
    OpenOscModuleSetupAt(String),
    /// `goToBindingAt(json)`: `{device, deviceName, mode, inputType, inputId, bindingIndex,
    /// title}`.
    GoToBinding(String),
    /// `showError(message, details)` (the error display notice).
    ShowError { message: String, details: String },
    /// `showNotification(title, text)`.
    ShowNotification { title: String, text: String },
    /// A program event (13 S62; a topic of [`Topic::EVENTS`]) with its data as JSON object
    /// text.
    Event { topic: Topic, data: String },
}

impl Notice {
    /// The notice's topic.
    pub fn topic(&self) -> Topic {
        match self {
            Notice::Plain(topic) => *topic,
            Notice::InputItemChanged(_) => Topic::InputItemChanged,
            Notice::SetInputIndex(_) => Topic::SetInputIndex,
            Notice::ModeRenamed { .. } => Topic::ModeRenamed,
            Notice::ModeDeleted(_) => Topic::ModeDeleted,
            Notice::OpenOscModuleSetupAt(_) => Topic::OpenOscModuleSetupAt,
            Notice::GoToBinding(_) => Topic::GoToBinding,
            Notice::ShowError { .. } => Topic::ShowError,
            Notice::ShowNotification { .. } => Topic::ShowNotification,
            Notice::Event { topic, .. } => *topic,
        }
    }

    /// Whether the topic's old signal took no arguments (only those go in
    /// [`Notice::Plain`]).
    pub fn is_plain(topic: Topic) -> bool {
        !topic.is_event()
            && !matches!(
                topic,
                Topic::InputItemChanged
                    | Topic::SetInputIndex
                    | Topic::ModeRenamed
                    | Topic::ModeDeleted
                    | Topic::OpenOscModuleSetupAt
                    | Topic::GoToBinding
                    | Topic::ShowError
                    | Topic::ShowNotification
            )
    }
}

/// How a subscriber is called (Qt's connection types as the old program used them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// On the sending thread, before `send` returns (Qt `DirectConnection`).
    Direct,
    /// On the main thread: at once when the sender is on the main thread, else queued to the
    /// main thread in send order (Qt `AutoConnection` to a main-thread object; the default).
    Auto,
    /// Always queued to the main thread, in send order, even from the main thread (Qt
    /// `QueuedConnection`; the screens' `queued = true` notices).
    Queued,
}

/// Where a notice came from. Only the Rust program sends, so there is one origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Sent by a Rust owner.
    Rust,
}

/// A subscriber's callback.
pub type Handler = Arc<dyn Fn(&Notice) + Send + Sync>;

/// A subscription, for [`NoticeHub::unsubscribe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubscriptionId(pub u64);

/// Runs jobs on the main thread (the Qt GUI thread in the program, `MainJobs` in test
/// mode). The hub's only way to reach the main thread.
pub trait MainThread: Send + Sync {
    /// Whether the caller is on the main thread.
    fn is_main(&self) -> bool;
    /// Queues `job` to the main thread, after every job queued before it.
    fn post(&self, job: Box<dyn FnOnce() + Send>);
}

/// The notice hub: one per program, held by the app context. Rules every implementation
/// keeps:
/// - subscribers of one topic are called in subscription order (Qt's slot order);
/// - no hub lock is held while a handler runs (a handler may send, subscribe or
///   unsubscribe);
/// - a handler that panics is logged and the others still run (a slot's exception
///   was printed and the emit went on);
/// - a subscriber removed before a queued notice runs is not called.
pub trait NoticeHub: Send + Sync {
    /// Adds a subscriber for `topic`.
    fn subscribe(&self, topic: Topic, delivery: Delivery, handler: Handler) -> SubscriptionId;
    /// Removes a subscriber; unknown ids are ignored.
    fn unsubscribe(&self, id: SubscriptionId);
    /// Sends a notice to the topic's subscribers.
    fn send(&self, notice: Notice, origin: Origin);
    /// Program end (shutdown step S13, `close_hub()`): the hub sends nothing
    /// more. The default does nothing (a hub with nothing to stop).
    fn close(&self) {}
}

#[cfg(test)]
mod contract_tests {
    use super::*;

    #[test]
    fn names_are_unique_and_round_trip() {
        let mut seen = std::collections::HashSet::new();
        for topic in Topic::ALL {
            assert!(seen.insert(topic.name()), "{topic:?}");
            assert_eq!(Topic::from_name(topic.name()), Some(topic));
        }
        assert_eq!(Topic::from_name("noSuchSignal"), None);
        // The program events: own names, not QML signals, not plain (13 S62).
        for topic in Topic::EVENTS {
            assert!(seen.insert(topic.name()), "{topic:?}");
            assert!(topic.is_event() && !Topic::ALL.contains(&topic));
            assert!(!Notice::is_plain(topic));
            let event = Notice::Event {
                topic,
                data: "{}".into(),
            };
            assert_eq!(event.topic(), topic);
        }
    }

    /// Fails on the old code: there was no topic for the settings dialogs' edits.
    #[test]
    fn settings_have_edits_changed_is_plain_and_neither_a_signal_nor_an_event() {
        let topic = Topic::SettingsHaveEditsChanged;
        assert_eq!(topic.name(), "settingsHaveEditsChanged");
        assert!(!Topic::ALL.contains(&topic) && !Topic::EVENTS.contains(&topic));
        assert!(Topic::ALL
            .into_iter()
            .chain(Topic::EVENTS)
            .all(|t| t.name() != topic.name()));
        assert!(Notice::is_plain(topic) && !topic.is_event());
        assert_eq!(Notice::Plain(topic).topic(), topic);
    }

    /// Fails on the old code: no notice reported the mode the main window shows.
    #[test]
    fn mode_shown_is_plain_and_neither_a_signal_nor_an_event() {
        let topic = Topic::ModeShown;
        assert_eq!(topic.name(), "modeShown");
        assert!(!Topic::ALL.contains(&topic) && !Topic::EVENTS.contains(&topic));
        assert!(Topic::ALL
            .into_iter()
            .chain(Topic::EVENTS)
            .all(|t| t.name() != topic.name()));
        assert!(Notice::is_plain(topic) && !topic.is_event());
        assert_eq!(Notice::Plain(topic).topic(), topic);
    }

    /// Fails on the old code: no notice told the Action Library's list changed.
    #[test]
    fn action_library_changed_is_plain_and_neither_a_signal_nor_an_event() {
        let topic = Topic::ActionLibraryChanged;
        assert_eq!(topic.name(), "actionLibraryChanged");
        assert!(!Topic::ALL.contains(&topic) && !Topic::EVENTS.contains(&topic));
        assert!(Topic::ALL
            .into_iter()
            .chain(Topic::EVENTS)
            .all(|t| t.name() != topic.name()));
        assert!(Notice::is_plain(topic) && !topic.is_event());
        assert_eq!(Notice::Plain(topic).topic(), topic);
    }

    #[test]
    fn go_to_binding_is_a_text_topic_named_go_to_binding_at() {
        assert_eq!(Topic::GoToBinding.name(), "goToBindingAt");
        assert!(!Notice::is_plain(Topic::GoToBinding));
        assert_eq!(Notice::GoToBinding("{}".into()).topic(), Topic::GoToBinding);
    }

    #[test]
    fn plain_topics_round_trip_and_payload_topics_are_not_plain() {
        let payload = [
            Notice::InputItemChanged(0),
            Notice::SetInputIndex(0),
            Notice::ModeRenamed {
                old: String::new(),
                new: String::new(),
            },
            Notice::ModeDeleted(String::new()),
            Notice::OpenOscModuleSetupAt(String::new()),
            Notice::GoToBinding(String::new()),
            Notice::ShowError {
                message: String::new(),
                details: String::new(),
            },
            Notice::ShowNotification {
                title: String::new(),
                text: String::new(),
            },
        ];
        for notice in &payload {
            assert!(!Notice::is_plain(notice.topic()), "{notice:?}");
        }
        let plain = Topic::ALL.into_iter().filter(|t| Notice::is_plain(*t));
        assert_eq!(plain.clone().count() + payload.len(), Topic::ALL.len());
        for topic in plain {
            assert_eq!(Notice::Plain(topic).topic(), topic);
        }
    }
}
