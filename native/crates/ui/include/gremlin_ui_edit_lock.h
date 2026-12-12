// SPDX-License-Identifier: GPL-3.0-only
// The edit lock's connection to the Backend (src/binding_catalog.rs); defined in
// src/edit_lock.cpp.
#pragma once

#include <cstddef>

class EditLock;

// Connects `activityChanged()` of the QObject at `owner` to the lock's `lockedChanged()`.
bool gremlin_ui_edit_lock_follow(EditLock& lock, std::size_t owner);
