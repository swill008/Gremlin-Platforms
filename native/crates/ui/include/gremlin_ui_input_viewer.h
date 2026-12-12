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

// Lists a model so notices and events can reach it.
void gremlin_ui_viewer_register_devices(const ModulePairDeviceModel& model);
void gremlin_ui_viewer_register_axes(const ModulePairAxisModel& model);
void gremlin_ui_viewer_register_buttons(const ModulePairButtonModel& model);
void gremlin_ui_viewer_register_live(const PairLiveThrottle& model);

// A notice (0 bindingsChanged, 1 configChanged, 2 deviceNamesChanged, 3 a device change,
// 4 logicalDeviceModified) to the slots Python's bound connections called: Qt's automatic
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
