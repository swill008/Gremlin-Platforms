// SPDX-License-Identifier: GPL-3.0-only
// Helper for the Sensitivity window's object (src/sensitivity_model.rs).
#include "gremlin_ui_sensitivity.h"

QObject* gremlin_ui_sensitivity_object(std::size_t address)
{
    return reinterpret_cast<QObject*>(address);
}
