// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of the program's events to the Screen Saver Mode models
// (src/screen_saver_model.rs); defined in src/screen_saver_live.cpp.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class ScreenSaverModeModel;

// Lists a model (an id above 0) so events can reach it at once.
void gremlin_ui_ssm_register(const ScreenSaverModeModel& model, uint64_t id);

// Calls the model slot for `kind` (0 config changed, 1 devices changed, 2 press, 3 activity)
// on every listed model except `skip`, now, as a Python signal handler or listener ran. False
// (nothing called) when the calling thread is not the models' thread.
bool gremlin_ui_ssm_deliver(int32_t kind, const QString& id, const QString& what, double now,
                            uint64_t skip);
