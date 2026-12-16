// SPDX-License-Identifier: GPL-3.0-only
// Delivery of Python's notices and the input module feed to the Xbox page's models
// (src/xbox_device_model.rs); defined in src/xbox_live.cpp.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class XboxOutputListModel;
class XboxPadSectionsModel;
class XboxPadChipsModel;
class XboxPadLive;

// Lists a model so notices and events can reach it.
void gremlin_ui_xbox_register_list(const XboxOutputListModel& model);
void gremlin_ui_xbox_register_sections(const XboxPadSectionsModel& model);
void gremlin_ui_xbox_register_chips(const XboxPadChipsModel& model);
void gremlin_ui_xbox_register_live(const XboxPadLive& model);

// The model's window can be seen (01 S207): its poll rests while not.
bool gremlin_ui_xbox_live_seen(const XboxPadLive& model);

// A signal hub notice (0 bindings, 1 names, 2 logical, 3 pads) as the Python models'
// bound slots took it: a direct call on the models' thread, queued from another thread.
void gremlin_ui_xbox_notice(int32_t notice);

// One input module event for every XboxPadLive (`identifier` is the input's number as text,
// empty when it has none): `queued` (Python's queued connection, the
// program's mode) always posts it to the model's thread; otherwise it is a direct call on
// that thread and queued from another one (Qt's automatic connection).
void gremlin_ui_xbox_event(const QString& guid, const QString& identifier,
                           const QString& kind, double value, bool has_value, bool pressed,
                           bool queued);
