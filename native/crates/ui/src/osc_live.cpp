// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the OSC Module Setup models (server, feedback). The Monitor and card
// models are in osc_monitor_live.cpp.
#include "gremlin_ui_osc.h"
#include "gremlin_ui/src/osc_feedback_model.cxxqt.h"
#include "gremlin_ui/src/osc_server_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>

#include <algorithm>
#include <mutex>
#include <utility>
#include <vector>

namespace {
std::mutex g_lock;

std::vector<std::pair<uint64_t, QPointer<QObject>>>& servers()
{
    static std::vector<std::pair<uint64_t, QPointer<QObject>>> list;
    return list;
}

std::vector<std::pair<uint64_t, QPointer<QObject>>>& feedbacks()
{
    static std::vector<std::pair<uint64_t, QPointer<QObject>>> list;
    return list;
}

QObject* find_model(std::vector<std::pair<uint64_t, QPointer<QObject>>>& list, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    for (const auto& entry : list) {
        if (entry.first == id) {
            return entry.second.data();
        }
    }
    return nullptr;
}

bool on_qt_thread()
{
    auto* app = QCoreApplication::instance();
    return app != nullptr && QThread::currentThread() == app->thread();
}

} // namespace

void gremlin_ui_osc_server_register(const OscServerModel& model, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    servers().push_back({id, QPointer<QObject>(const_cast<OscServerModel*>(&model))});
}

bool gremlin_ui_osc_server_deliver(int32_t kind, uint64_t id)
{
    if (!on_qt_thread()) {
        return false;
    }
    if (QObject* object = find_model(servers(), id)) {
        QMetaObject::invokeMethod(object, kind == 0 ? "reload" : "refreshFound",
                                  Qt::AutoConnection);
    }
    return true;
}

void gremlin_ui_osc_feedback_register(const OscFeedbackModel& model, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    feedbacks().push_back({id, QPointer<QObject>(const_cast<OscFeedbackModel*>(&model))});
}

bool gremlin_ui_osc_feedback_deliver(uint64_t id)
{
    if (!on_qt_thread()) {
        return false;
    }
    if (QObject* object = find_model(feedbacks(), id)) {
        QMetaObject::invokeMethod(object, "reload", Qt::AutoConnection);
    }
    return true;
}
