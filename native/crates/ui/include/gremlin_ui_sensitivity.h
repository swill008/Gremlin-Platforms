// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the Sensitivity window's object (src/sensitivity_model.rs) and its Qt side
// (src/sensitivity_world.rs); defined in src/sensitivity_live.cpp.
#pragma once

#include <QtCore/QList>
#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtCore/QVariant>
#include <cstddef>
#include <cstdint>

// The QObject* at `address` (0: none).
QObject* gremlin_ui_sensitivity_object(std::size_t address);

// ---- the Qt side of one window model (every call on the main thread) ----

// Starts to watch the model at `model`: once it is destroyed, its record is dropped here
// and `gremlin_ui_sens_model_gone(handle)` tells Rust.
void gremlin_ui_sens_watch(std::size_t model, std::uint64_t handle);
// Whether the model is watched and not destroyed yet.
bool gremlin_ui_sens_alive(std::size_t model);
// The page the model asks (0: none): its `settingsHaveEditsChanged()` (a binding page's,
// `ControlLayoutModel`) calls the model's `onSettingsHaveEditsChanged`; an earlier page is let
// go. False when the connection was not made (no page, or not a binding page).
bool gremlin_ui_sens_set_layout(std::size_t model, std::size_t layout);
// The Backend's `activityChanged()`, `runStartHandled(ok, error)` and `runStopHandled()` (at
// `owner`, a `Backend`) call the model's `refresh`. False when `owner` is no Backend.
bool gremlin_ui_sens_follow_activity(std::size_t model, std::size_t owner);
// Calls the slot `name` of the model's page with `args`; `found`: the page is alive and has
// such a method.
QVariant gremlin_ui_sens_page_invoke(std::size_t model, const QString& name,
                                     const QList<QVariant>& args, bool& found);
// A property of the model's page (invalid when there is none).
QVariant gremlin_ui_sens_page_property(std::size_t model, const QString& name);
QString gremlin_ui_sens_variant_text(const QVariant& value);
// The Response Curve editor at `editor` calls the model's `onCurveEdited(slot)` when it is
// edited; its Deadzone object is made now so its edits are heard.
bool gremlin_ui_sens_wire_editor(std::size_t editor, std::size_t model, const QString& slot);
