// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the Keyboard page models (src/keyboard_layout_model.rs).
#include "gremlin_ui_keyboard.h"
#include "gremlin_ui/src/keyboard_layout_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
std::mutex g_lock;

std::vector<QPointer<QObject>>& live()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}
} // namespace

void gremlin_ui_keyboard_register(const KeyboardLayoutModel& model)
{
    std::lock_guard<std::mutex> hold(g_lock);
    live().push_back(QPointer<QObject>(const_cast<KeyboardLayoutModel*>(&model)));
}

namespace {
std::vector<QPointer<QObject>> live_copy()
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = live();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& p) { return p.isNull(); }),
               list.end());
    return list;
}

bool on_app_thread()
{
    auto* app = QCoreApplication::instance();
    return app != nullptr && QThread::currentThread() == app->thread();
}
} // namespace

bool gremlin_ui_keyboard_notice(const QString& name, const QString& a, const QString& b)
{
    if (!on_app_thread()) {
        return false;
    }
    for (const auto& entry : live_copy()) {
        QObject* object = entry.data();
        if (object != nullptr) {
            QMetaObject::invokeMethod(object, "onNotice", Qt::DirectConnection,
                                      Q_ARG(QString, name), Q_ARG(QString, a),
                                      Q_ARG(QString, b));
        }
    }
    return true;
}

bool gremlin_ui_keyboard_deliver(int32_t kind, int64_t ident, bool pressed, bool synthetic)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr || QThread::currentThread() != app->thread()) {
        return false;
    }
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        auto& list = live();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const QPointer<QObject>& p) { return p.isNull(); }),
                   list.end());
        copy = list;
    }
    for (const auto& entry : copy) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.data();
        if (object == nullptr) {
            continue;
        }
        if (kind == 0) {
            QMetaObject::invokeMethod(object, "onKey", Qt::DirectConnection,
                                      Q_ARG(qint64, static_cast<qint64>(ident)),
                                      Q_ARG(bool, pressed), Q_ARG(bool, synthetic));
        } else {
            QMetaObject::invokeMethod(object, "onPending", Qt::DirectConnection);
        }
    }
    return true;
}
