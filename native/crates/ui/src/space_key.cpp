// SPDX-License-Identifier: GPL-3.0-only
// The application-wide key filter of DeviceMapSpaceKey (src/space_key_model.rs).
#include "gremlin_ui_space_key.h"
#include "gremlin_ui/src/space_key_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtGui/QKeyEvent>

namespace {
// Seen by the application's filters like Python's `app.installEventFilter(self)`: every event
// of every object on the Qt thread, key presses and releases of any object included.
class SpaceKeyFilter : public QObject {
public:
    explicit SpaceKeyFilter(QObject* model) : QObject(model), m_model(model) {}

    bool eventFilter(QObject*, QEvent* event) override
    {
        const QEvent::Type kind = event->type();
        int key = 0;
        bool repeat = false;
        if (kind == QEvent::KeyPress || kind == QEvent::KeyRelease) {
            const auto* press = static_cast<QKeyEvent*>(event);
            key = press->key();
            repeat = press->isAutoRepeat();
        } else if (kind != QEvent::ApplicationDeactivate) {
            return false;
        }
        QMetaObject::invokeMethod(m_model, "_onEvent", Qt::DirectConnection,
                                  Q_ARG(int, static_cast<int>(kind)), Q_ARG(int, key),
                                  Q_ARG(bool, repeat));
        return false;
    }

private:
    QObject* m_model;
};
} // namespace

void gremlin_ui_space_key_install(DeviceMapSpaceKey& model)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr) {
        return;
    }
    auto* self = static_cast<QObject*>(&model);
    app->installEventFilter(new SpaceKeyFilter(self));
}
