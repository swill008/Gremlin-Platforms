// SPDX-License-Identifier: GPL-3.0-only
// The QML object census (01 S218, 13 S133): Qt's object hooks count the objects made and
// ended by type and by the QML file that made them, from a mark. Defined in
// src/qml_census.cpp, called from src/qml_census.rs.
//
// The hooks (Qt's `qtHookData` AddQObject / RemoveQObject, the ones GammaRay uses) run on
// every thread that makes or ends a QObject: they only note the object's address under a
// lock (no QObject is made and no Qt call is made inside a hook) and then call the hook that
// was there before. The type and file are read later on the window thread, when its event
// loop is about to wait and before every mark and read. Objects of other threads are counted
// without reading their type. Off (never started, or stopped): no hook of the census is
// called and nothing is kept.
#pragma once

#include <cstdint>

#include <QtCore/QString>

// Window thread. Starts counting (the mark is the start) and puts the census's hooks in
// front of the hooks already there, which it keeps calling. False, and nothing changes, when
// Qt's hook data is not the version this was written for (3, Qt 6.11) or has no object
// hooks. True when already counting (the counts stay).
bool gremlin_ui_census_start();
// Window thread. Stops counting, gives the earlier hooks back (when a later tool put its own
// in front of the census's, the census's stay in its chain and only pass calls on) and lets
// go of everything kept. Nothing when off.
void gremlin_ui_census_stop();
// Window thread. Reads the types of the objects waiting, then sets the mark: every count
// starts again from 0. Nothing when off.
void gremlin_ui_census_mark();
// Whether the census is counting (any thread).
bool gremlin_ui_census_counting();
// Window thread. The counts since the mark as JSON (core's CensusRead, the same field names):
// {"counting", "since_start", "mark_age_s", "types": [{"type_name", "file", "made", "ended",
// "alive"}], "unclassified_made", "unclassified_ended", "other_threads"}; `types` holds every
// type made or ended since the mark, most alive first, at most `top`.
//   type_name: the class name without the `_QMLTYPE_<n>` / `_QML_<n>` Qt adds to QML types;
//   file: the path below the `qml` folder of the creating context's base URL ("" for objects
//     made without a QML context);
//   unclassified_made: made since the mark and ended before their type was read;
//   unclassified_ended: ended on the window thread since the mark, made before the census
//     started (or on another thread);
//   other_threads: made since the mark on another thread, or found living on one.
QString gremlin_ui_census_read(int32_t top);
// Window thread, works always (no hooks): every object in every top-level window and under
// the root objects of the windows' engines, counted now:
// {"total", "windows", "took_ms", "types": [{"type_name", "file", "count"}]}, most first, at
// most `top`.
QString gremlin_ui_census_now(int32_t top);
