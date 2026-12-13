// SPDX-License-Identifier: GPL-3.0-only
// Red debug mode's frame on every program window (gremlin/ui/debug_mode.py `_Installer`):
// DebugFrame.qml is added to each QQuickWindow when it gets focus and by a 1500 ms scan.
#include "gremlin_app_shim.h"
#include "gremlin_debug_frame.h"

#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

namespace gremlin_app_shim {

namespace {

// Adds the frame component to every program window. Lives as long as the application.
class Installer : public QObject {
public:
    Installer(QGuiApplication* app, const QString& qml_file)
        : QObject(app), m_file(qml_file)
    {
        connect(app, &QGuiApplication::focusWindowChanged, this, [this]() { scan(); });
        auto* timer = new QTimer(this);
        timer->setInterval(1500);
        connect(timer, &QTimer::timeout, this, [this]() { scan(); });
        timer->start();
    }

    void scan()
    {
        for (QWindow* window : QGuiApplication::topLevelWindows()) {
            if (auto* quick = qobject_cast<QQuickWindow*>(window))
                add(quick);
        }
    }

private:
    void add(QQuickWindow* window)
    {
        QQuickItem* root = window->contentItem();
        if (root == nullptr || gremlin_debug_frame::frame_of(window) != nullptr)
            return;
        QQmlEngine* engine = qmlEngine(window);
        if (engine == nullptr)
            return;
        // One component per engine, as Python's.
        if (m_component.isNull() || m_component->engine() != engine) {
            delete m_component.data();
            m_component = new QQmlComponent(engine, QUrl::fromLocalFile(m_file), this);
        }
        QObject* created = m_component->create(qmlContext(window));
        auto* frame = qobject_cast<QQuickItem*>(created);
        if (frame == nullptr) {
            delete created;
            return;
        }
        frame->setObjectName(QString::fromLatin1(gremlin_debug_frame::kFrameName));
        // Owned by the window from now on.
        QQmlEngine::setObjectOwnership(frame, QQmlEngine::CppOwnership);
        frame->setParent(root);
        frame->setParentItem(root);
    }

    QString m_file;
    QPointer<QQmlComponent> m_component;
};

QPointer<Installer> g_installer;

}  // namespace

bool debug_frame_install(rust::Str qml_file)
{
    auto* app = qobject_cast<QGuiApplication*>(QCoreApplication::instance());
    if (app == nullptr || !g_installer.isNull())
        return false;
    g_installer = new Installer(
        app, QString::fromUtf8(qml_file.data(), static_cast<qsizetype>(qml_file.size())));
    g_installer->scan();
    return true;
}

}  // namespace gremlin_app_shim
