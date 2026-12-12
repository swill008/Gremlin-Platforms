// SPDX-License-Identifier: GPL-3.0-only
// Factory for InputListenerModel (src/input_listener_model.rs).
#include "gremlin_ui_input_listener.h"
#include "gremlin_ui/src/input_listener_model.cxxqt.h"

InputListenerModel* gremlin_ui_new_input_listener_model()
{
    return new InputListenerModel();
}
