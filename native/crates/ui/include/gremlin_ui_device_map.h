// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of "what drives what changed" (Python's signal.bindingsChanged) to the
// mapped-control models (src/mapped_model.rs); defined in src/device_map_live.cpp.
#pragma once

#include <cstdint>

#include <QtCore/QVariant>

class MappedAxisModel;
class MappedButtonModel;
class MappedHatModel;

// Lists a model (an id above 0) so the notice can reach it at once.
void gremlin_ui_mapped_register_axis(const MappedAxisModel& model, uint64_t id);
void gremlin_ui_mapped_register_button(const MappedButtonModel& model, uint64_t id);
void gremlin_ui_mapped_register_hat(const MappedHatModel& model, uint64_t id);

// Calls `_reload` on every listed model except `skip`, now, in the order they were made, as
// Python's connected slots ran. False (nothing called) when the calling thread is not the
// models' thread.
bool gremlin_ui_mapped_deliver(uint64_t skip);

class DeviceMapOptions;

// Lists a DeviceMapOptions (an id above 0) so notices can reach it at once.
void gremlin_ui_options_register(const DeviceMapOptions& model, uint64_t id);

// `kind` 0: calls `_on_config`, 1: emits `panelsChanged`, 2: emits `favouritesChanged` on the
// listed models in the order they were made, now, stopping before the one numbered `stop`:
// 1 when it stopped there, 0 when every model had it, -1 (nothing called) when the calling
// thread is not the models' thread.
int32_t gremlin_ui_options_deliver(int32_t kind, uint64_t stop);

// The same to the models listed after the one numbered `id`, now.
void gremlin_ui_options_deliver_after(int32_t kind, uint64_t id);

class HardwareProfile;

// A new HardwareProfile for Python (gremlin_ui.new_hardware_profile), owned by the caller.
HardwareProfile* gremlin_ui_new_hardware_profile();

// A JavaScript value QML handed a QVariant slot (an array, an object) as the plain QVariant
// PySide6 made of it (QJSValue::toVariant); any other value as it is.
QVariant gremlin_ui_plain_variant(const QVariant& value);
