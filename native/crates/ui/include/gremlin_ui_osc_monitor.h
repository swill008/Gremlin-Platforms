// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of OSC traffic and runtime events to the OSC Monitor and the Home OSC card
// models (src/osc_monitor_model.rs, src/osc_card_model.rs); defined in src/osc_monitor_live.cpp.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class OscMonitorModel;
class OscCardStatus;

// Lists a model so events reach it at once.
void gremlin_ui_osc_monitor_register(const OscMonitorModel& model);
void gremlin_ui_osc_card_register(const OscCardStatus& model);

// Calls the model slot on every listed model, now, as a Python listener or signal handler
// ran. False (nothing called) when the calling thread is not the models' thread.
bool gremlin_ui_osc_monitor_deliver(const QString& entry_json);
// kind 0: the runtime's listen state changed; kind 1: a message arrived (its card text).
bool gremlin_ui_osc_card_deliver(int32_t kind, const QString& text);
