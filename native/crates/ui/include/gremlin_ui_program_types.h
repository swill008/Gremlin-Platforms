// SPDX-License-Identifier: GPL-3.0-only
// The QML types the Rust program registers under Python's URIs (src/program_types.rs);
// defined in src/program_types.cpp.
#pragma once

#include <cstddef>

class FolderMemory;
class InputTesterLink;
class OscModuleSetupLink;
class OutputModuleDevices; // MH-OUTDEV

// Registers Gremlin.UI, Gremlin.Device and Gremlin.Config and the program's types in them,
// and the ModelFactory singleton (Gremlin.UI). Main thread, once, before an engine loads.
void gremlin_ui_register_program_types();

FolderMemory* gremlin_ui_new_folder_memory(std::size_t parent);
InputTesterLink* gremlin_ui_new_input_tester_link(std::size_t parent);
OscModuleSetupLink* gremlin_ui_new_osc_setup_link(std::size_t parent);
OutputModuleDevices* gremlin_ui_new_output_devices(std::size_t parent); // MH-OUTDEV
