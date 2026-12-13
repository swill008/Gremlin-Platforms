// SPDX-License-Identifier: GPL-3.0-only
// Factory and direct delivery for Map to Logical Device's ControlPicker
// (src/control_picker_model.rs); defined in src/control_picker.cpp.
#pragma once

#include <cstddef>
#include <cstdint>

// The editor's control picker: the QObject at `parent` has one child named "picker"; made
// when there is none, with `handle` as the editor's backend record. Its address (0: no
// parent).
std::size_t gremlin_ui_new_control_picker(std::size_t parent, std::uint64_t handle);

// Sends `changed` to every picker now, in the calling thread (the Logical Device's controls
// or what can't be sent changed).
void gremlin_ui_control_pickers_changed();
