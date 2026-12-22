// SPDX-License-Identifier: GPL-3.0-only
// 01 S231: Qt's own graphics statistics per window, for the Trace tab's Memory > Windows lines;
// defined in src/graphics_stats.cpp, called from src/graphics_stats.rs (`QtGraphicsStats`, core's
// `GraphicsStatsSource`). Window (Qt) thread only.
#pragma once

#include <QtCore/QString>

// Every visible top-level QQuickWindow's `QRhi::statistics()` read now, as a JSON list
// [{"title", "stats"}] where "stats" has core's GraphicsStats field names (trace_memory.rs):
// reported, allocators [{name, bytes}], blocks, buffers, used_bytes, unused_bytes. "reported" is
// false when Qt gave nothing (no graphics interface, or only zeros: Direct3D 11 keeps no
// allocator statistics). "[]" off the window thread or without an application. Nothing is
// connected or kept between calls.
QString gremlin_ui_graphics_stats();
