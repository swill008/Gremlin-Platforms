// SPDX-License-Identifier: GPL-3.0-only
// Factory for WhatsNewModel (src/whats_new_model.rs).
#include "gremlin_ui_whats_new.h"
#include "gremlin_ui/src/whats_new_model.cxxqt.h"

WhatsNewModel* gremlin_ui_new_whats_new_model(const QString& current, const QString& last_run,
                                              const QString& notes_dir)
{
    return new WhatsNewModel(current, last_run, notes_dir);
}
