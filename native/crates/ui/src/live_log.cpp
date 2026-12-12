// SPDX-License-Identifier: GPL-3.0-only
// Qt helpers for the Live Log Reader, Trace tab and red debug mode models
// (include/gremlin_ui_live_log.h).
#include "gremlin_ui_live_log.h"

#include <atomic>

#include <QtCore/QCoreApplication>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtGui/QDesktopServices>
#include <QtGui/QGuiApplication>
#include <QtGui/QTextCursor>
#include <QtGui/QTextDocument>
#include <QtQuick/QQuickTextDocument>

#include "gremlin_ui/src/debug_mode_model.cxxqt.h"
#include "gremlin_ui/src/trace_model.cxxqt.h"

namespace {

QTextDocument* text_document(const GremlinDocHandle& handle)
{
    auto* doc = qobject_cast<QQuickTextDocument*>(handle.document.data());
    return doc ? doc->textDocument() : nullptr;
}

// One notifier for the whole program, made on the Qt thread by the first model that
// follows it; emitting it is safe from any thread.
std::atomic<GremlinUiNotifier*> g_notifier{nullptr};

GremlinUiNotifier* notifier_here()
{
    GremlinUiNotifier* found = g_notifier.load();
    if (found == nullptr) {
        found = new GremlinUiNotifier();
        g_notifier.store(found);
    }
    return found;
}

} // namespace

std::unique_ptr<GremlinDocHandle> gremlin_ui_doc_handle(const QVariant& document)
{
    auto handle = std::make_unique<GremlinDocHandle>();
    handle->document = qvariant_cast<QObject*>(document);
    return handle;
}

bool gremlin_ui_doc_available(const GremlinDocHandle& handle)
{
    return text_document(handle) != nullptr;
}

void gremlin_ui_doc_append(const GremlinDocHandle& handle, bool had, const QString& html)
{
    QTextDocument* doc = text_document(handle);
    if (doc == nullptr)
        return;
    QTextCursor cursor(doc);
    cursor.movePosition(QTextCursor::End);
    if (had)
        cursor.insertBlock();
    cursor.insertHtml(html);
}

void gremlin_ui_doc_drop(const GremlinDocHandle& handle, int count)
{
    QTextDocument* doc = text_document(handle);
    if (doc == nullptr)
        return;
    QTextCursor cursor(doc);
    cursor.movePosition(QTextCursor::Start);
    cursor.movePosition(QTextCursor::NextBlock, QTextCursor::KeepAnchor, count);
    cursor.removeSelectedText();
}

void gremlin_ui_set_clipboard(const QString& text)
{
    QClipboard* clipboard = QGuiApplication::clipboard();
    if (clipboard != nullptr)
        clipboard->setText(text);
}

void gremlin_ui_open_local(const QString& path)
{
    QDesktopServices::openUrl(QUrl::fromLocalFile(path));
}

QString gremlin_ui_file_url(const QString& path)
{
    return QUrl::fromLocalFile(path).toString();
}

QString gremlin_ui_local_file(const QString& url)
{
    return QUrl(url).toLocalFile();
}

TraceTree* gremlin_ui_trace_tree(const TraceView& view)
{
    return view.findChild<TraceTree*>(QString(), Qt::FindDirectChildrenOnly);
}

TraceLines* gremlin_ui_trace_lines(const TraceView& view)
{
    return view.findChild<TraceLines*>(QString(), Qt::FindDirectChildrenOnly);
}

void gremlin_ui_make_trace_children(TraceView& view)
{
    // Qt frees them with the view, as the Python models with the view as parent were.
    if (gremlin_ui_trace_tree(view) == nullptr)
        (new TraceTree())->setParent(&view);
    if (gremlin_ui_trace_lines(view) == nullptr)
        (new TraceLines())->setParent(&view);
}

TraceTree& gremlin_ui_trace_tree_mut(TraceView& view)
{
    gremlin_ui_make_trace_children(view);
    return *gremlin_ui_trace_tree(view);
}

TraceLines& gremlin_ui_trace_lines_mut(TraceView& view)
{
    gremlin_ui_make_trace_children(view);
    return *gremlin_ui_trace_lines(view);
}

void gremlin_ui_follow_trace_switch(TraceSwitch& model)
{
    QObject::connect(notifier_here(), &GremlinUiNotifier::traceChanged, &model,
                     &TraceSwitch::changed);
}

void gremlin_ui_follow_trace_view(TraceView& model)
{
    QObject::connect(notifier_here(), &GremlinUiNotifier::traceChanged, &model,
                     &TraceView::_switched);
}

void gremlin_ui_follow_debug_mode(DebugMode& model)
{
    GremlinUiNotifier* notifier = notifier_here();
    QObject::connect(notifier, &GremlinUiNotifier::traceChanged, &model,
                     &DebugMode::activeChanged);
    QObject::connect(notifier, &GremlinUiNotifier::debugModeChanged, &model,
                     &DebugMode::activeChanged);
}

void gremlin_ui_notify_trace()
{
    if (GremlinUiNotifier* notifier = g_notifier.load())
        Q_EMIT notifier->traceChanged();
}

void gremlin_ui_notify_debug_mode()
{
    if (GremlinUiNotifier* notifier = g_notifier.load())
        Q_EMIT notifier->debugModeChanged();
}
