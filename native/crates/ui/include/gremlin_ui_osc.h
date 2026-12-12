// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of events to the OSC Module Setup models (src/osc_server_model.rs,
// src/osc_feedback_model.rs); defined in src/osc_live.cpp. The Monitor and card models:
// gremlin_ui_osc_monitor.h.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class OscServerModel;
class OscFeedbackModel;

// The Module Setup models (a number above 0 each, in creation order): lists a model, and calls
// its `reload` (kind 0) or `refreshFound` (kind 1) now. False (nothing called) when the calling
// thread is not the models' thread.
void gremlin_ui_osc_server_register(const OscServerModel& model, uint64_t id);
bool gremlin_ui_osc_server_deliver(int32_t kind, uint64_t id);
void gremlin_ui_osc_feedback_register(const OscFeedbackModel& model, uint64_t id);
bool gremlin_ui_osc_feedback_deliver(uint64_t id);
