/* SPDX-License-Identifier: GPL-3.0-only */

/*
 * Gremlin-Platforms plugin interface, version 1.
 *
 * A plugin is a Windows DLL (64-bit) that exports exactly these four functions, all
 * with the C calling convention (cdecl), no name decoration (use extern "C"). Every
 * string is UTF-8 and NUL-terminated.
 *
 * Rules Gremlin keeps:
 *  - Gremlin calls gremlin_plugin_interface_version first. If it is not the version
 *    Gremlin knows, the plugin shows as "Needs update" and nothing else is called.
 *  - Gremlin calls the plugin from one thread only, never the user-interface thread,
 *    and never two calls at the same time.
 *  - Gremlin never frees memory the plugin returned. It copies the reply and then
 *    calls gremlin_plugin_free with the same pointer, exactly once.
 *  - The first request after loading is "start", the last is "stop"; after "stop"
 *    Gremlin calls gremlin_plugin_shutdown and then unloads the DLL.
 *  - Gremlin never unloads the DLL while a call is running.
 *
 * Requests and replies are JSON:
 *   request: {"id": 17, "method": "list_commands", "args": {...}}
 *   success: {"id": 17, "ok": true, "result": {...}}
 *   failure: {"id": 17, "ok": false,
 *             "error": {"code": "not_found", "text": "Plain sentence for the user."}}
 * "start" args: {"interface": 1, "dataFolder": "<absolute path>", "testMode": false,
 *                "programVersion": "x.y.z"}
 *
 * Keep the plugin's own dependencies (other DLLs) in the plugin's folder: Gremlin
 * searches that folder when it loads the plugin.
 */

#ifndef GREMLIN_PLUGIN_H
#define GREMLIN_PLUGIN_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define GREMLIN_PLUGIN_INTERFACE_VERSION 1

#ifdef _WIN32
#define GREMLIN_PLUGIN_EXPORT __declspec(dllexport)
#else
#define GREMLIN_PLUGIN_EXPORT
#endif

/* Returns GREMLIN_PLUGIN_INTERFACE_VERSION. */
GREMLIN_PLUGIN_EXPORT uint32_t gremlin_plugin_interface_version(void);

/*
 * Handles one request and returns the reply. The reply is owned by the plugin and stays
 * valid until it is passed to gremlin_plugin_free. Never return NULL: answer with an
 * "ok": false reply instead (a NULL counts as a failed call).
 */
GREMLIN_PLUGIN_EXPORT const char* gremlin_plugin_call(const char* request_json);

/* Frees a reply returned by gremlin_plugin_call. */
GREMLIN_PLUGIN_EXPORT void gremlin_plugin_free(const char* reply);

/* Last call before the DLL is unloaded: stop threads, release everything. */
GREMLIN_PLUGIN_EXPORT void gremlin_plugin_shutdown(void);

#ifdef __cplusplus
}
#endif

#endif /* GREMLIN_PLUGIN_H */
