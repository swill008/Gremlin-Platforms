// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of "what drives what changed" (Python's signal.bindingsChanged) to the
// mapped-control models (src/mapped_model.rs); defined in src/device_map_live.cpp.
#pragma once

#include <cstdint>

#include <QtCore/QByteArray>
#include <QtCore/QString>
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

// Lists a HardwareProfile (an id above 0) for the signals it sends at the point Python sent
// them, while a slot of it may be running.
void gremlin_ui_hp_register(const HardwareProfile& model, uint64_t id);
// Sends model `id`'s signal `name` now (no argument / one text argument); false when the
// model is gone or this is not the Qt thread.
bool gremlin_ui_hp_emit(uint64_t id, const QString& name);
bool gremlin_ui_hp_emit_text(uint64_t id, const QString& name, const QString& text);

// A new HardwareProfile for Python (gremlin_ui.new_hardware_profile), owned by the caller.
HardwareProfile* gremlin_ui_new_hardware_profile();

class QImage;

// A picture's raw pixels: width, height, bytes per line and format (four little-endian
// 32-bit numbers), then the bits; empty for a null picture.
QByteArray gremlin_ui_image_raw(const QImage& image);
// The address of the QObject a QVariant holds (0 when none).
uint64_t gremlin_ui_object_address(const QVariant& value);
// Calls `method` on every listed HardwareProfile now, in the order they were made; false
// when this is not the models' thread.
bool gremlin_ui_hp_deliver(const QString& method);
// Sends model `id`'s signal `name(bool, QString)` now.
bool gremlin_ui_hp_emit_bool_text(uint64_t id, const QString& name, bool flag,
                                  const QString& text);

// A JavaScript value QML handed a QVariant slot (an array, an object) as the plain QVariant
// PySide6 made of it (QJSValue::toVariant); any other value as it is.
QVariant gremlin_ui_plain_variant(const QVariant& value);
