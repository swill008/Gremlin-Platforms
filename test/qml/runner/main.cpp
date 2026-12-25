// SPDX-License-Identifier: GPL-3.0-only
// The Qt Quick Test runner for test/qml: QUICK_TEST_MAIN with the stand-ins that QML
// alone cannot make:
//   * the platform is "offscreen", set before Qt starts and asserted once it has: nothing
//     is ever shown on screen, no real clipboard, printer or input is touched;
//   * the singleton `Gremlin.Style` (qml/Style.qml, the real file) and the context
//     property `backend` it reads (`backend.uiScale`, a fixed 100 here);
//   * the type `WindowPlacement` of `Gremlin.Backend` (the search box's Tag tick, a tool
//     window's ToolWindowMemory): its kept states are in memory, no settings file, and no
//     window size or place is kept;
//   * the program's own leave-text filter (native/crates/ui/src/leave_text.cpp),
//     installed on the application as the program does.
// Needs GREMLIN_ROOT (the repository folder). Run: gremlin_qml_tests -input <folder>.
#include <QtCore/QDir>
#include <QtCore/QHash>
#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtCore/QUrl>
#include <QtGui/QGuiApplication>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/qqml.h>
#include <QtQuickTest/quicktest.h>

#include <cstdio>
#include <cstdlib>

#include "gremlin_ui_leave_text.h"

namespace {

// Set before QGuiApplication exists (a static initialiser runs before main).
[[maybe_unused]] const bool kPlatformSet = [] {
    qputenv("QT_QPA_PLATFORM", "offscreen");
    if (qEnvironmentVariableIsEmpty("QT_QPA_FONTDIR")) {
        qputenv("QT_QPA_FONTDIR",
                (qEnvironmentVariable("WINDIR", "C:/Windows") + "/Fonts").toUtf8());
    }
    return true;
}();

// What the program's `backend` gives the pieces: the UI scale.
class StandInBackend : public QObject {
    Q_OBJECT
    Q_PROPERTY(int uiScale READ uiScale CONSTANT)
public:
    int uiScale() const { return 100; }
};

// What the pieces keep through the program's WindowPlacement: one memory for every
// object, as the program's settings are.
class StandInPlacement : public QObject {
    Q_OBJECT
public:
    Q_INVOKABLE QString toolRowState(const QString& name) const
    {
        return states().value(name, QStringLiteral("{}"));
    }
    Q_INVOKABLE void saveToolRowState(const QString& name, const QString& json)
    {
        states().insert(name, json);
    }
    // A tool window's size and place (ToolWindowMemory): none kept, the window's own size.
    Q_INVOKABLE bool hasTool(const QString&) const { return false; }
    Q_INVOKABLE void restoreTool(QObject*, const QString&, int, int) const {}
    Q_INVOKABLE void saveTool(QObject*, const QString&) const {}

private:
    static QHash<QString, QString>& states()
    {
        static QHash<QString, QString> kept;
        return kept;
    }
};

QString root()
{
    const QString value = qEnvironmentVariable("GREMLIN_ROOT");
    if (value.isEmpty()) {
        std::fprintf(stderr, "GREMLIN_ROOT is not set\n");
        std::exit(2);
    }
    return QDir::fromNativeSeparators(value);
}

class Setup : public QObject {
    Q_OBJECT
public slots:
    void applicationAvailable()
    {
        if (QGuiApplication::platformName() != QStringLiteral("offscreen")) {
            std::fprintf(stderr, "refusing to run: the platform is not offscreen\n");
            std::exit(2);
        }
        gremlin_ui_leave_text_install(
            static_cast<uint64_t>(reinterpret_cast<uintptr_t>(
                static_cast<QObject*>(QGuiApplication::instance()))));
        qmlRegisterSingletonType(QUrl::fromLocalFile(root() + "/qml/Style.qml"),
                                 "Gremlin.Style", 1, 0, "Style");
        qmlRegisterType<StandInPlacement>("Gremlin.Backend", 1, 0, "WindowPlacement");
    }

    void qmlEngineAvailable(QQmlEngine* engine)
    {
        engine->addImportPath(root() + "/theme");
        engine->rootContext()->setContextProperty("backend", new StandInBackend);
        engine->rootContext()->setContextProperty(
            "qmlDir", QUrl::fromLocalFile(root() + "/qml").toString());
    }
};
} // namespace

QUICK_TEST_MAIN_WITH_SETUP(gremlin_qml_tests, Setup)

#include "main.moc"
