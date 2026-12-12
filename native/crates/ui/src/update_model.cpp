// SPDX-License-Identifier: GPL-3.0-only
// Factory for UpdateModel (src/update_model.rs).
#include "gremlin_ui_update.h"
#include "gremlin_ui/src/update_model.cxxqt.h"

UpdateModel* gremlin_ui_new_update_model()
{
    return new UpdateModel();
}
