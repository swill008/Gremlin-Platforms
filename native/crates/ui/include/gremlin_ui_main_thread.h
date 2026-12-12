// SPDX-License-Identifier: GPL-3.0-only
// The notice hub's way to the Qt main thread (src/main_thread_qt.rs); defined in
// src/main_thread_qt.cpp.
#pragma once

#include "rust/cxx.h"

struct MainJob;

// Whether the calling thread is Qt's main thread (the one QCoreApplication was made on).
bool gremlin_ui_is_main_thread();

// Queues `job` to the main thread, after every call queued to it before (one queued call on
// the application object, as a queued Qt connection posts). False (the job is dropped, not
// run) when there is no application.
bool gremlin_ui_post_to_main(rust::Box<MainJob> job);

// Runs `job` on the main thread at the event loop's next turn: a zero-length single-shot
// timer, which comes after the calls already queued (gremlin_ui_post_to_main). Called on the
// main thread. False (the job is dropped, not run) when there is no application.
bool gremlin_ui_next_turn(rust::Box<MainJob> job);
