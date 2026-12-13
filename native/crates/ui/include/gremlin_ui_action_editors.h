// SPDX-License-Identifier: GPL-3.0-only
// Factory and pointer helpers for the action editor models (src/action_editor_models.rs);
// defined in src/action_editors.cpp.
#pragma once

#include <QtCore/QList>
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
// The QObject at `address` is deleted once control is back in the event loop (an editor of
// a binding whose tree was made again; the slot that asked may still be running).
void gremlin_ui_editor_delete_later(std::size_t address);
// Response Curve's Deadzone and dot objects, children of `parent`; their addresses.
std::size_t gremlin_ui_new_rc_deadzone(std::size_t parent, std::uint64_t handle);
std::size_t gremlin_ui_new_rc_point(std::size_t parent, std::uint64_t handle, std::uint64_t id);
// Condition's editors and sub-objects (`kind`: see action_editor_models.rs), children of
// `parent`; their addresses. `key`: the condition's (or comparator's) number in its record.
std::size_t gremlin_ui_new_cond_editor(std::int32_t kind, std::size_t parent,
                                       std::uint64_t handle, std::int64_t key);
std::size_t gremlin_ui_new_cmp_editor(std::int32_t kind, std::size_t parent,
                                      std::uint64_t handle, std::int64_t key);
std::size_t gremlin_ui_new_cond_hat(std::size_t parent, std::uint64_t handle, std::int64_t key);
// A signal with one list argument.
void gremlin_ui_editor_emit_variant(std::size_t address, const QString& name,
                                 const QVariant& value);
// Calls the invokable `name` of the QObject at `address` after `ms` ms (QTimer single shot).
void gremlin_ui_editor_later(std::size_t address, std::int32_t ms, const QString& name);
// Calls the slot or invokable `name` of the QObject at `address` at once with `args`
// (converted to its parameter types); its return value. `found`: there was such a method.
QVariant gremlin_ui_editor_invoke(std::size_t address, const QString& name,
                                  const QList<QVariant>& args, bool& found);
// The int property `name` of the QObject at `address` (-1: none such).
std::int32_t gremlin_ui_editor_int_property(std::size_t address, const QString& name);
// Macro's step list model and one step model (`key`: the step's number in the editor's
// record, `tag` its kind), children of `parent`; their addresses.
std::size_t gremlin_ui_new_macro_list(std::size_t parent, std::uint64_t handle);
std::size_t gremlin_ui_new_macro_step(std::size_t parent, std::uint64_t handle, std::uint64_t key,
                                      const QString& tag);
// The address of the QObject a variant holds (0 for none).
std::size_t gremlin_ui_editor_variant_object(const QVariant& value);
