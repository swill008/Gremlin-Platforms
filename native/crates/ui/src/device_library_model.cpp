// SPDX-License-Identifier: GPL-3.0-only
// Factory for DeviceLibraryModel (src/device_library_model.rs).
#include "gremlin_ui_device_library.h"
#include "gremlin_ui/src/device_library_model.cxxqt.h"

DeviceLibraryModel* gremlin_ui_new_device_library_model()
{
    return new DeviceLibraryModel();
}
