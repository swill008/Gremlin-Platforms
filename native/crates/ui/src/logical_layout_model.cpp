// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the Logical Device page's object (src/logical_layout_model.rs).
#include "gremlin_ui_logical.h"

#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QTimer>

bool gremlin_ui_logical_emit_text(std::size_t address, const QString& name, const QString& text)
{
    auto* object = reinterpret_cast<QObject*>(address);
    if (object == nullptr) {
        return false;
    }
    const QByteArray method = name.toUtf8();
    return QMetaObject::invokeMethod(
        object, method.constData(), Qt::DirectConnection, Q_ARG(QString, text));
}

bool gremlin_ui_logical_invoke(std::size_t address, const QString& name, const QString& a,
                               const QString& b, int count)
{
    auto* object = reinterpret_cast<QObject*>(address);
    if (object == nullptr) {
        return false;
    }
    const QByteArray method = name.toUtf8();
    if (count == 0) {
        return QMetaObject::invokeMethod(object, method.constData(), Qt::DirectConnection);
    }
    if (count == 1) {
        return QMetaObject::invokeMethod(
            object, method.constData(), Qt::DirectConnection, Q_ARG(QString, a));
    }
    return QMetaObject::invokeMethod(
        object, method.constData(), Qt::DirectConnection, Q_ARG(QString, a), Q_ARG(QString, b));
}

void gremlin_ui_logical_start_axis_timer(std::size_t address)
{
    auto* object = reinterpret_cast<QObject*>(address);
    if (object == nullptr) {
        return;
    }
    auto* timer = object->findChild<QTimer*>(
        QStringLiteral("gremlinAxisTimer"), Qt::FindDirectChildrenOnly);
    if (timer == nullptr) {
        // As Python's QTimer(self): 33 ms, single shot, default (coarse) timer type.
        timer = new QTimer(object);
        timer->setObjectName(QStringLiteral("gremlinAxisTimer"));
        timer->setInterval(33);
        timer->setSingleShot(true);
        QObject::connect(timer, &QTimer::timeout, object, [object]() {
            QMetaObject::invokeMethod(object, "axisTimerFired", Qt::DirectConnection);
        });
    }
    timer->start();
}
