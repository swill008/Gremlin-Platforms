// SPDX-License-Identifier: GPL-3.0-only
// The Live Log Reader, Trace tab, Save Diagnostics and red debug mode models' Qt helpers
// (src/live_debug_model.rs, src/trace_model.rs, src/diagnostics_model.rs,
// src/debug_mode_model.rs); defined in src/live_log.cpp.
#pragma once

#include <memory>

#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QString>
#include <QtCore/QVariant>

class TraceView;
class TraceSwitch;
class TraceTree;
class TraceLines;
class DebugMode;

// The Debug view's document (a QQuickTextDocument), held weakly: it goes with its view.
struct GremlinDocHandle
{
    QPointer<QObject> document;
};

std::unique_ptr<GremlinDocHandle> gremlin_ui_doc_handle(const QVariant& document);
bool gremlin_ui_doc_available(const GremlinDocHandle& handle);
void gremlin_ui_doc_append(const GremlinDocHandle& handle, bool had, const QString& html);
void gremlin_ui_doc_drop(const GremlinDocHandle& handle, int count);

void gremlin_ui_set_clipboard(const QString& text);
void gremlin_ui_open_local(const QString& path);
QString gremlin_ui_file_url(const QString& path);
QString gremlin_ui_local_file(const QString& url);

// TraceView's own list models, made with the view as their Qt parent.
TraceTree* gremlin_ui_trace_tree(const TraceView& view);
TraceLines* gremlin_ui_trace_lines(const TraceView& view);
TraceTree& gremlin_ui_trace_tree_mut(TraceView& view);
TraceLines& gremlin_ui_trace_lines_mut(TraceView& view);
void gremlin_ui_make_trace_children(TraceView& view);

// The trace owner and the debug mode sources changed (any thread): the models follow
// through Qt connections, at once on their own thread, queued from another.
void gremlin_ui_follow_trace_switch(TraceSwitch& model);
void gremlin_ui_follow_trace_view(TraceView& model);
void gremlin_ui_follow_debug_mode(DebugMode& model);
void gremlin_ui_notify_trace();
void gremlin_ui_notify_debug_mode();
