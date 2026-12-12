// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the binding pages' objects (src/binding_catalog.rs); defined in
// src/binding_pages.cpp.
#pragma once

#include <cstddef>

class EditLock;

bool gremlin_ui_edit_lock_follow(EditLock& lock, std::size_t owner);
