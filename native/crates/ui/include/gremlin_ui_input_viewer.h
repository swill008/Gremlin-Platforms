// SPDX-License-Identifier: GPL-3.0-only
// Delivery of Python's notices and the input module feed to the vJoy Viewer's models
// (src/input_viewer_model.rs); defined in src/input_viewer.cpp.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class ModulePairDeviceModel;
class ModulePairAxisModel;
class ModulePairButtonModel;
class PairLiveThrottle;
class ViewerDeviceModel;
class ModuleClaimedInputModel;
class DeviceLiveState;

// Lists a model so notices and events can reach it.
void gremlin_ui_viewer_register_devices(const ModulePairDeviceModel& model);
void gremlin_ui_viewer_register_axes(const ModulePairAxisModel& model);
void gremlin_ui_viewer_register_buttons(const ModulePairButtonModel& model);
void gremlin_ui_viewer_register_live(const PairLiveThrottle& model);
void gremlin_ui_viewer_register_editor_devices(const ViewerDeviceModel& model);
void gremlin_ui_viewer_register_claimed(const ModuleClaimedInputModel& model);
void gremlin_ui_viewer_register_state(const DeviceLiveState& model);

// The model's window can be seen (01 S207): its poll rests while not.
bool gremlin_ui_viewer_live_seen(const PairLiveThrottle& model);
bool gremlin_ui_viewer_state_seen(const DeviceLiveState& model);

// A notice (0 bindingsChanged, 1 configChanged, 2 deviceNamesChanged, 3 a device change,
// 5 profileChanged, 6 inputItemChanged; 4 is unused: the pairing's bindingsChanged burst covers a
// Logical Device change) to the slots Python's bound connections called: Qt's automatic
// connection, so a direct call on the models' thread and queued from another thread.
void gremlin_ui_viewer_notice(int32_t notice);

// One input module event for every PairLiveThrottle. `identifier` is the input's number as
// text ("" when it has none); `pressed` is -1 when unreadable, else 0 or 1; `hat` is "pair",
// "pair_bad", "neutral" or "other" with its two numbers. `queued` (Python's queued
// connection, the program's mode) always posts it to the model's thread; otherwise it is a
// direct call on that thread and queued from another one.
void gremlin_ui_viewer_event(const QString& device_key, const QString& kind,
                             const QString& identifier, double value, bool has_value,
                             int32_t pressed, const QString& hat, double hat_a, double hat_b,
                             bool queued);

// One input module event for every DeviceLiveState (`identifier` as text, "" when it has
// none; `device_uuid` the event's device as UUID text, "" when it has none); `queued` as above.
void gremlin_ui_viewer_live_event(const QString& device_key, const QString& device_uuid,
                                  const QString& kind, const QString& identifier,
                                  const QString& number_kind, double number,
                                  const QString& number_error, double value, bool has_value,
                                  bool pressed, int32_t hat_x, int32_t hat_y, bool queued);

// A Run started or stopped: every DeviceLiveState asks again whether it is locked.
void gremlin_ui_viewer_run(bool queued);
