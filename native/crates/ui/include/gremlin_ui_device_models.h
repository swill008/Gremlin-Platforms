// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of Python's device signals to the live DeviceListModels
// (src/device_list_model.rs); defined in src/device_models.cpp.
#pragma once

#include <cstddef>

class DeviceListModel;

// A new, parentless DeviceListModel as a QObject address (the caller owns it), or one owned by
// the QObject at `parent` (0: none).
DeviceListModel* gremlin_ui_new_device_list_model(std::size_t parent);

// Lists a model so signals reach it now.
void gremlin_ui_device_list_register(const DeviceListModel& model);

// Calls the model slot for `kind` (0 device change event, 1 profile changed, 2 device names
// changed) on every listed model, as the Python connection did (a queued call from another
// thread, a direct one in the model's own).
void gremlin_ui_device_list_deliver(int kind);
