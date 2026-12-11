// SPDX-License-Identifier: GPL-3.0-only
// Factory for WhatsNewModel (src/whats_new_model.rs); defined in src/whats_new_model.cpp.
#pragma once

#include <QtCore/QString>

class WhatsNewModel;
WhatsNewModel* gremlin_ui_new_whats_new_model(const QString& current, const QString& last_run,
                                              const QString& notes_dir);
