// SPDX-License-Identifier: GPL-3.0-only
// C++ helpers for the Qt calls the Input Tester needs that cxx-qt-lib does not bind
// (see src/shim.cpp). Objects and engines cross as pointer-sized integers.
#pragma once

#include <cstddef>

#include "rust/cxx.h"

class InputTesterModel;

namespace gremlin_tester_shim {
/// A new `InputTesterModel` (src/qt_model.rs) with no parent; the caller owns it.
InputTesterModel* new_model();
/// Registers `Style.qml` as the singleton `Gremlin.Style 1.0 Style`.
void register_style(rust::Str path);
/// `engine->rootContext()->setContextProperty(name, object)`; false when `engine` is not a
/// QQmlEngine.
bool set_context_property(std::size_t engine, rust::Str name, std::size_t object);
bool load_window(std::size_t engine, rust::Str path);
/// How many root objects the application engine created (0 when its QML did not load).
std::size_t root_object_count(std::size_t engine);
/// The text property `name` of the first root object.
rust::String root_text_property(std::size_t engine, rust::Str name);
/// Qt's own messages (QML errors, warnings) go to stderr and are kept for `take_messages`.
void install_message_handler();
rust::String take_messages();
void quit_application();
void set_clipboard_text(rust::Str text);
bool open_folder(rust::Str path);
}
