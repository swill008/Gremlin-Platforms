// SPDX-License-Identifier: GPL-3.0-only
// 01 S216: the Trace tab's Memory › Windows walk, its Qt part; defined in src/memory_walk.cpp,
// called from src/memory_walk.rs (`QtWindowWalk`, core's `WindowSource`). Main (Qt) thread only.
#pragma once

#include <cstdint>

#include <QtCore/QString>

// Every visible top-level QQuickWindow walked now, as JSON:
// {"took_ms": f, "windows": [WindowMemory]} with core's field names (trace_memory.rs, contract
// 3.3): title, device ("own" | "shared" | "software" | "not drawn" | "unknown"), api, screen,
// drawn [w, h], items, texts, types [{type_name, count}] (the `top_types` most common),
// pictures [{file, decoded [w, h], shown [w, h], uses}], devices [{device, items, pictures,
// decoded_bytes}], data_copies [{name, chars}]. {"error": text} off the main thread or
// without an application. Nothing is connected or kept between calls.
QString gremlin_ui_mem_walk(int32_t top_types);
