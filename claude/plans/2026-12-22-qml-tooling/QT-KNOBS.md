# QML / Qt Quick diagnostic knobs in the installed Qt 6.11.2 (Q-QT study)

Started 04:35, ended about 04:38. Read-only study. Evidence: strings found by regex in the DLLs under C:\Qt\6.11.2\msvc2022_64\bin (Qt6Qml, Qt6Quick, Qt6Gui, Qt6QmlModels, Qt6QuickControls2, Qt6QmlCompiler), ASCII and UTF-16. "Found" means the name is a string in that DLL. Meanings come from Qt documentation knowledge and are labelled "from docs, unverified" (the DLL proves the name exists, not the behaviour). "Release build" = whether the knob is compiled into this shipped release DLL (a name present as a string means yes, though some may only act when a debug layer exists).

## 1. Environment variables

### Qt6Qml.dll (memory / speed relevant first)
| Name | What it does (from docs, unverified) | Memory / speed use |
|---|---|---|
| QV4_MM_AGGRESSIVE_GC | Run the JavaScript garbage collector (GC) at every allocation | Leak hunting: if memory still grows, objects are truly referenced. Very slow. |
| QV4_GC_TIMELIMIT | Time slice for incremental GC | Tune GC pause length |
| QV4_MM_CROSS_VALIDATE_INCREMENTAL_GC | Cross-checks incremental GC against full GC | Correctness only |
| QV4_GC_MAX_STACK_SIZE, QV4_JS_MAX_STACK_SIZE, QV4_STACK_SOFT_LIMIT, QV4_MAX_CALL_DEPTH, QV4_CRASH_ON_STACKOVERFLOW | JS stack limits | Runaway recursion |
| QV4_FORCE_INTERPRETER, QV4_JIT_CALL_THRESHOLD | Disable or delay the JIT | Compare speed and JIT memory |
| QV4_SHOW_BYTECODE, QV4_SHOW_ASM, QV4_SHOW_ESCAPING_VARS | Dump bytecode / machine code | Speed analysis of one function |
| QML_DISABLE_DISK_CACHE | Do not read or write compiled-QML (.qmlc) cache | Shows true cold compile cost and memory |
| QML_FORCE_DISK_CACHE, QML_DISK_CACHE, QML_DISK_CACHE_PATH | Force or place the cache | Speed at start |
| QML_SHOW_UNIT_STATS | Print compilation-unit statistics | Which units cost most |
| QML_IMPORT_TRACE | Log import resolution | Wrong-module loads |
| QML_DUMP_ERRORS, QML_CHECK_TYPES, QML_XHR_DUMP, QML_ANIMATION_TICK_DUMP | Diagnostics | Minor |
| QML_DISABLE_INTERNAL_DEFERRED_PROPERTIES | Turn off deferred property creation | Test whether deferral hides cost |
Also found: QML_IMPORT_PATH, QML_PLUGIN_PATH, QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT, QML_XHR_ALLOW_FILE_READ/WRITE (not diagnostics).

### Qt6Quick.dll (scene graph)
| Name | What it does (from docs, unverified) | Use |
|---|---|---|
| QSG_INFO | Print the graphics backend, adapter and limits at start (also in Qt6Gui) | Confirms device per window |
| QSG_RENDER_LOOP | basic / threaded / windows | Threaded loop = one render thread and device per window (our ~72 threads); "basic" is a test to compare memory |
| QSG_RHI_BACKEND | d3d11 / d3d12 / vulkan / opengl / software | Try another backend for memory |
| QSG_RHI_PREFER_SOFTWARE_RENDERER | Pick a software adapter | Compare GPU memory |
| QSG_RHI_PROFILE | Rendering Hardware Interface (RHI) profiling | Per-resource memory in the log (from docs) |
| QSG_RHI_DEBUG_LAYER | Direct3D debug layer | Slow, needs graphics tools |
| QSG_RHI_DISABLE_DISK_CACHE, QSG_RHI_PIPELINE_CACHE_SAVE/LOAD, QT_DISABLE_SHADER_DISK_CACHE | Shader/pipeline caches | Start speed |
| QSG_RENDER_TIMING | Print frame timing | Same data as qt.scenegraph.time.* |
| QSG_RENDERER_DEBUG | Values like render, build, change, upload, roots, dump, noalpha, noopaque, noclip, nopaint | Batching statistics (from docs) |
| QSG_VISUALIZE | batches / clip / changes / overdraw | Overlay for redraw and overdraw; shows what repaints |
| QSG_ATLAS_WIDTH, QSG_ATLAS_HEIGHT, QSG_ATLAS_SIZE_LIMIT, QSG_ATLAS_OVERLAY, QSG_ATLAS_TRANSIENT_IMAGE_THRESHOLD, QSG_ENABLE_COMPRESSED_ATLAS, QSG_TRANSIENT_IMAGES | Texture atlas sizing and overlay | Atlas memory and which images are atlased |
| QSG_RENDERER_BUFFER_POOL_LIMIT, QSG_RENDERER_SRB_POOL_THRESHOLD, QSG_RENDERER_BATCH_NODE_THRESHOLD, QSG_RENDERER_BATCH_VERTEX_THRESHOLD | Pool and batch tuning | Memory/speed tuning |
| QSG_NO_DEPTH_BUFFER, QSG_NO_STENCIL_BUFFER, QSG_SAMPLES, QSG_ANTIALIASING_METHOD | Buffers and antialiasing | Lower GPU memory per window (try these) |
| QSG_NO_VSYNC, QSG_USE_SIMPLE_ANIMATION_DRIVER, QSG_FIXED_ANIMATION_STEP | Pacing | Speed measurements |
| QML_FORCE_THREADED_RENDERER, QML_BAD_GUI_RENDER_LOOP | Loop selection | |
| QML_DISABLE_DISTANCEFIELD, QML_USE_GLYPHCACHE_WORKAROUND, QSG_PREFER_FULLSIZE_GLYPHCACHE_TEXTURES | Text rendering | Glyph cache memory |
| QML_VISUAL_TOUCH_DEBUGGING, QML_NO_TOUCH_COMPRESSION, QT_QUICK_BACKEND (e.g. software), QSG_OPENGL_DEBUG | Input / backend | |
Also: QT_QUICKSHAPES_*, QT_QUICK_FLICKABLE_WHEEL_DECELERATION, QT_QUICK_ALLOW_SYNTHETIC_RIGHT_CLICK, QT_QUICK_TABLEVIEW_COMPAT_VERSION, QSG_RHI_HDR, QSG_RHI_UINT32_INDEX, QSG_RHI_SHADEREFFECT_DEBUG, QSG_SOFTWARE_RENDERER_FORCE_PARTIAL_UPDATES.

### Qt6Gui.dll
QT_RHI_LEAK_CHECK (report RHI resources not freed at exit: leak finder), QT_D3D_ADAPTER_INDEX (choose graphics adapter), QT_D3D_MAX_FRAME_LATENCY, QT_D3D_NO_FLIP, QT_D3D_FLIP_DISCARD, QT_D3D_NO_SUBALLOC (no sub-allocation of video memory: changes memory shape), QT_D3D_NO_VBLANK_THREAD (removes a helper thread), QT_D3D_DEBUG_BREAK, QT_D3D_STABLE_POWER_STATE, QT_SCALE_FACTOR, QT_ENABLE_HIGHDPI_SCALING, QT_QPA_UPDATE_IDLE_TIME, QT_QPA_PLATFORM, QSG_INFO, QSG_RHI_PROFILE, QSG_RHI_PREFER_SOFTWARE_RENDERER. Meanings from docs, unverified.

### Other DLLs
Qt6QmlModels: no environment names; category qt.qml.delegatemodel.recycling. Qt6QuickControls2: QT_QUICK_CONTROLS_STYLE, _FALLBACK_STYLE, _CONF (style choice; style affects per-control cost). Qt6QmlCompiler: QV4_DUMP_BASIC_BLOCKS, QV4_VALIDATE_BASIC_BLOCKS, QV4_BASIC_BLOCK_VALIDATION_FAILED (compiler internals).

## 2. Logging categories (switch on with QT_LOGGING_RULES="qt.qml.gc.statistics=true", or QLoggingCategory::setFilterRules; from docs, unverified)
Qt6Qml: qt.qml.gc.statistics (heap size and GC counts; best memory category), qt.qml.gc.allocatorStats, qt.qml.gc.stateTransitions, qt.qml.gc.stepExecution, qt.qml.gc.forcedRuns, qt.qml.diskcache, qt.qml.import, qt.qml.context, qt.qml.propertybinding (binding loops), qt.qml.binding.removal, qt.qml.qmlcomponent, qt.qml.typeregistration, qt.qml.typecompiler, qt.qml.v4.asm, qt.qml.js.globals, qt.qml.signalhandler, qt.qml.object.connect, qt.qml.property, qt.qml.invalid, qt.qml.coercing, qt.qml.defaultmethod, qt.qml.injectedparameter, qt.qml.listvalueconversion, qt.qml.list.incompatible, qt.qml.method.behavior, qt.qml.overloadresolution, qt.qml.root, qt.qml.typeresolution.cycle, qt.qml.usedbeforedeclared.
Qt6Quick scenegraph: qt.scenegraph.time.renderloop, .time.renderer, .time.texture, .time.glyph, .time.compilation (stage timings), qt.scenegraph.leaks, qt.scenegraph.general, qt.scenegraph.renderloop, qt.scenegraph.text, .text.glyphcache, qt.scenegraph.textureio.
Qt6Quick items: qt.quick.image, qt.quick.canvas, qt.quick.itemview.lifecycle, qt.quick.itemview.count, qt.quick.tableview.lifecycle, qt.quick.listview.events, qt.quick.dirty, qt.quick.window, qt.quick.window.container, qt.quick.window.transient, qt.quick.effectiveclip, qt.quick.item.changelisteners, qt.quick.textdocument, qt.quick.textedit, qt.quick.text, qt.quick.focus, qt.quick.viewport, plus input categories (qt.quick.mouse*, touch*, pointer*, handler.*, hover.*, flickable*, wheel.target, tablet, contextmenu).
Qt6QmlModels: qt.qml.delegatemodel.recycling. Qt6Gui: qt.rhi.general, qt.rhi.rub, qt.rhi.vma (video memory allocator), qt.qpa.backingstore, qt.qpa.screen.updates, qt.qpa.fonts, qt.qpa.plugin and others. Qt6QuickControls2: qt.quick.controls.style*. Qt6QmlCompiler: qt.qml.compiler, .compiler.aot, .compiler.typeresolver.
Not found in these DLLs: QV4_MM_STATS and QV4_GC_TIMING (the older names are gone in 6.11.2; use qt.qml.gc.statistics instead), QSG_VISUALIZE values are read at run time so only the variable name is a string.

## 3. Release-build usability
All the names above are plain strings in the shipped release DLLs, so they are usable without a debug build, except that the Direct3D debug layer (QSG_RHI_DEBUG_LAYER) needs the Windows graphics tools and QV4_SHOW_ASM / bytecode dumps may print only in debug builds (unverified). Variables must be set before the program starts (the control plan can set them for a child start); logging rules can be changed while running through QLoggingCategory (unverified in our shim).

## 4. The 12 qmltooling plugins (plugins\qmltooling and app\qmltooling both hold qmldbg_*.dll; the "d" copies are debug builds, not shipped)
Found 12 names (the brief said 11): debugger, inspector, local, messages, native, nativedebugger, preview, profiler, quickeventreplay, quickprofiler, server, tcp. Roles from docs, unverified:
- debugger: JavaScript debugger (breakpoints, stepping) and expression evaluation: runs code in the program.
- inspector: selects items on screen, reads and edits properties live, and in Qt Creator shows the item tree.
- profiler: QML engine events (compiling, creating, binding, handling signal, JavaScript, memory allocation, pixmap cache, debug messages).
- quickprofiler: Qt Quick scene graph and animation timings.
- messages: forwards qDebug/qWarning output to the client.
- native / nativedebugger: native (C++) debugger hooks (breakpoint and variable access through the engine) .
- preview: live reload of changed QML files.
- quickeventreplay: records and replays mouse/key input.
- local, tcp: transports (local socket, TCP). server: the connector that waits for clients. Enabler functions verified in qqmldebug.h by the lead.
For memory the services that matter are profiler (memory, pixmapcache) and quickprofiler; debugger and inspector are for state inspection.

## 5. Command-line tools in C:\Qt\6.11.2\msvc2022_64\bin (first --help lines read tonight)
- qmlprofiler.exe: "The QML Profiler retrieves QML tracing data from an application" (records to a file Qt Creator opens; --help also lists which --record features).
- qmlpreview.exe: watches QML/JS files and updates the app live.
- qmllint.exe: "QML syntax verifier and analyzer" (warnings at three levels).
- qmlcachegen.exe: compiles QML to cache/bytecode. qmltc.exe: QML to C++ compiler.
- qmlformat.exe: formats to QML Coding Conventions. qmlls.exe: language server. qmldom.exe: "QML dom tool".
- qmlcontextpropertydump.exe: finds context properties (feeds qmllint).
- qmlaotstats.exe: "Internal development tool": aggregates ahead-of-time compile statistics (shows how much QML compiled natively; speed).
- qml.exe and qmlscene.exe: run a QML file standalone (useful to load one page alone and measure its memory).
- qmlplugindump.exe, qmlimportscanner.exe, qmltime.exe: present; they rejected --help or printed nothing (qmltime is a timing helper, from docs unverified). qmleasing, qmljsrootgen, qmltestrunner, qmltyperegistrar also present (not diagnostics).
Not present: qmlsc (the name is not in bin; qmltc and qmlcachegen are).

## 6. Suggested memory set for the plan (unverified until run)
1. QT_LOGGING_RULES=qt.qml.gc.statistics=true;qt.scenegraph.leaks=true;qt.qml.diskcache=true plus QSG_INFO=1 on request.
2. QT_RHI_LEAK_CHECK=1 and qt.rhi.vma at exit for graphics.
3. A one-run experiment table: QSG_RENDER_LOOP=basic, QSG_NO_DEPTH_BUFFER, QSG_NO_STENCIL_BUFFER, QT_D3D_NO_SUBALLOC, QML_DISABLE_DISK_CACHE: compare private bytes against M1/M2 numbers.
4. qmlprofiler with memory, pixmapcache, creating, compiling to find which of the 16 device modules build the ~100 MiB of pages.
5. QV4_MM_AGGRESSIVE_GC as an on-request leak test only.
