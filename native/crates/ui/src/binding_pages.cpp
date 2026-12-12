// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the binding pages' objects (src/binding_catalog.rs,
// src/control_layout_model.rs).
#include "gremlin_ui_binding_pages.h"
#include "gremlin_ui/src/binding_catalog.cxxqt.h"
#include "gremlin_ui/src/control_layout_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QCoreApplication>
#include <QtCore/QThread>

#include <algorithm>
#include <mutex>
#include <vector>

// The connection Python's EditLock made at construction:
// Backend.instance.activityChanged -> lockedChanged (direct, so QML hears Run and Stop at once).
bool gremlin_ui_edit_lock_follow(EditLock& lock, std::size_t owner)
{
    auto* sender = reinterpret_cast<QObject*>(owner);
    return static_cast<bool>(
        QObject::connect(sender, SIGNAL(activityChanged()), &lock, SIGNAL(lockedChanged())));
}

ControlLayoutModel* gremlin_ui_new_control_layout_model()
{
    return new ControlLayoutModel();
}

bool gremlin_ui_layout_emit(ControlLayoutModel& model, const QString& name)
{
    const QByteArray method = name.toUtf8();
    return QMetaObject::invokeMethod(&model, method.constData(), Qt::DirectConnection);
}

bool gremlin_ui_layout_emit_text(ControlLayoutModel& model, const QString& name,
                                 const QString& text)
{
    const QByteArray method = name.toUtf8();
    return QMetaObject::invokeMethod(&model, method.constData(), Qt::DirectConnection,
                                     Q_ARG(QString, text));
}

QObject* gremlin_ui_layout_pane(std::size_t address)
{
    return reinterpret_cast<QObject*>(address);
}

namespace {
std::mutex g_models_lock;

std::vector<QPointer<QObject>>& live_models()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}
} // namespace

void gremlin_ui_layout_register(const ControlLayoutModel& model)
{
    std::lock_guard<std::mutex> hold(g_models_lock);
    live_models().push_back(QPointer<QObject>(const_cast<ControlLayoutModel*>(&model)));
}

bool gremlin_ui_layout_notice(const QString& name, const QString& a, const QString& b)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr || QThread::currentThread() != app->thread()) {
        return false;
    }
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_models_lock);
        auto& list = live_models();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const QPointer<QObject>& p) { return p.isNull(); }),
                   list.end());
        copy = list;
    }
    // Creation order, as the Python models' connections to the signal hub were made.
    for (const auto& entry : copy) {
        QObject* object = entry.data();
        if (object != nullptr) {
            QMetaObject::invokeMethod(object, "onProgramNotice", Qt::DirectConnection,
                                      Q_ARG(QString, name), Q_ARG(QString, a),
                                      Q_ARG(QString, b));
        }
    }
    return true;
}
