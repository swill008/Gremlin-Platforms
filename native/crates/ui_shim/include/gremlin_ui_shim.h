// SPDX-License-Identifier: GPL-3.0-only
// C++ helpers for Qt calls cxx-qt-lib does not bind (see src/lib.rs).
#pragma once
#include <cstddef>
#include "rust/cxx.h"

namespace gremlin_ui_shim {
rust::String qt_build_version();
rust::String qt_version();
rust::String qtcore_path();
bool set_context_property(std::size_t engine, rust::Str name, std::size_t object);
}
