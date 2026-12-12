// SPDX-License-Identifier: GPL-3.0-only
// Factory and pointer helpers for the action editor models (src/action_editor_models.rs);
// defined in src/action_editors.cpp.
#pragma once

#include <QtCore/QVariant>
#include <cstddef>
#include <cstdint>

// A new editor model for the action tag, with the QObject at `parent` as its Qt parent and
// `handle` as its backend record; its address, or 0 for a tag with no Rust editor.
std::size_t gremlin_ui_new_action_editor(const QString& tag, std::uint64_t handle,
                                         std::size_t parent);
QVariant gremlin_ui_editor_object_variant(std::size_t address);
// Emits the signal `name` of the QObject at `address` at once (no argument / one double).
void gremlin_ui_editor_emit(std::size_t address, const QString& name);
void gremlin_ui_editor_emit_double(std::size_t address, const QString& name, double value);
