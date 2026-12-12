// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the Screen Saver Mode models (src/screen_saver_model.rs).
#include "gremlin_ui_screen_saver.h"
#include "gremlin_ui/src/screen_saver_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
struct Entry {
    QPointer<QObject> object;
    uint64_t id;
};

std::mutex g_lock;

std::vector<Entry>& live()
{
    static std::vector<Entry> list;
    return list;
}
} // namespace

void gremlin_ui_ssm_register(const ScreenSaverModeModel& model, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    live().push_back({QPointer<QObject>(const_cast<ScreenSaverModeModel*>(&model)), id});
}

bool gremlin_ui_ssm_deliver(int32_t kind, const QString& id, const QString& what, double now,
                            uint64_t skip)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr || QThread::currentThread() != app->thread()) {
        return false;
    }
    std::vector<Entry> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        auto& list = live();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const Entry& e) { return e.object.isNull(); }),
                   list.end());
        copy = list;
    }
    for (const auto& entry : copy) {
        QObject* object = entry.object.data();
        if (object == nullptr || entry.id == skip) {
            continue;
        }
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        switch (kind) {
        case 0:
            QMetaObject::invokeMethod(object, "_onConfig", Qt::AutoConnection);
            break;
        case 1:
            QMetaObject::invokeMethod(object, "_onDevicesChanged", Qt::AutoConnection);
            break;
        case 2:
            QMetaObject::invokeMethod(object, "_onPress", Qt::AutoConnection,
                                      Q_ARG(QString, id), Q_ARG(QString, what),
                                      Q_ARG(double, now));
            break;
        default:
            QMetaObject::invokeMethod(object, "_onActivity", Qt::AutoConnection,
                                      Q_ARG(QString, id), Q_ARG(double, now));
            break;
        }
    }
    return true;
}
