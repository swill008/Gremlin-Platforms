// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the OSC Monitor and the Home OSC card models.
#include "gremlin_ui_osc_monitor.h"
#include "gremlin_ui/src/osc_card_model.cxxqt.h"
#include "gremlin_ui/src/osc_monitor_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
std::mutex g_lock;

std::vector<QPointer<QObject>>& monitors()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}

std::vector<QPointer<QObject>>& cards()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}

bool on_qt_thread()
{
    auto* app = QCoreApplication::instance();
    return app != nullptr && QThread::currentThread() == app->thread();
}

std::vector<QPointer<QObject>> snapshot(std::vector<QPointer<QObject>>& list)
{
    std::lock_guard<std::mutex> hold(g_lock);
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& p) { return p.isNull(); }),
               list.end());
    return list;
}
} // namespace

void gremlin_ui_osc_monitor_register(const OscMonitorModel& model)
{
    std::lock_guard<std::mutex> hold(g_lock);
    monitors().push_back(QPointer<QObject>(const_cast<OscMonitorModel*>(&model)));
}

void gremlin_ui_osc_card_register(const OscCardStatus& model)
{
    std::lock_guard<std::mutex> hold(g_lock);
    cards().push_back(QPointer<QObject>(const_cast<OscCardStatus*>(&model)));
}

bool gremlin_ui_osc_monitor_deliver(const QString& entry_json)
{
    if (!on_qt_thread()) {
        return false;
    }
    for (const auto& object : snapshot(monitors())) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        if (object != nullptr) {
            QMetaObject::invokeMethod(object.data(), "_onNote", Qt::AutoConnection,
                                      Q_ARG(QString, entry_json));
        }
    }
    return true;
}

bool gremlin_ui_osc_card_deliver(int32_t kind, const QString& text)
{
    if (!on_qt_thread()) {
        return false;
    }
    for (const auto& object : snapshot(cards())) {
        if (object == nullptr) {
            continue;
        }
        if (kind == 0) {
            QMetaObject::invokeMethod(object.data(), "_onListen", Qt::AutoConnection);
        } else {
            QMetaObject::invokeMethod(object.data(), "_onMessage", Qt::AutoConnection,
                                      Q_ARG(QString, text));
        }
    }
    return true;
}
