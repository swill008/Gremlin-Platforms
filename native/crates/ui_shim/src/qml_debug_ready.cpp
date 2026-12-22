// SPDX-License-Identifier: GPL-3.0-only
// The QML debug server in a running copy, Qt half (see include/gremlin_qml_debug_ready.h;
// 13 S157). The listen itself is the restart start's (`gremlin_qml_debug_start`,
// gremlin_qt_tools' src/qml_debug.cpp).
#include "gremlin_qml_debug_ready.h"
#include "gremlin_qt_tools/gremlin_qml_debug.h"
#include "gremlin_qt_tools/src/qml_debug.cxx.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QSet>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQml/QJSEngine>
#include <QtQml/QQmlEngine>
#include <QtQml/qqml.h>
#include <QtQml/qqmldebug.h>

#if QT_CONFIG(qml_debug)
// The one Qt internal this start needs (`private/qjsengine_p.h`, exported by Qt6Qml): an engine
// made before the server started was never given to it (Qt gives an engine to the server only
// when the engine is made), and Qt's public QQmlDebuggingEnabler has no call for that. This is
// the call Qt itself makes when an engine is made with the server on (Qt's qjsengine.cpp, not
// in the installed Qt: it opens the server if needed and adds the engine unless it has it).
// Declared here so the build needs no private include path.
// Read in Qt 6.11.2. The guard test (`app/src/qml_debug/tests.rs`) fails when the pinned Qt
// (`tools/package_native.py`) moves, so a Qt upgrade reads `private/qjsengine_p.h` and Qt's
// `QJSEnginePrivate::addToDebugServer` again before moving that version.
QT_BEGIN_NAMESPACE
class Q_QML_EXPORT QJSEnginePrivate {
public:
    static void addToDebugServer(QJSEngine* q);
};
QT_END_NAMESPACE
#endif

namespace gremlin_qml_debug {

namespace {

// `gremlin_qml_debug_ready` ran before the first engine (window thread only).
bool g_ready = false;
// Qt was asked to listen and could not: its server object is back on this thread, and adding an
// engine then waits, with no limit, for a wake queued to this same thread (qml_debug.cpp,
// `start_tcp`): the window thread would hang for ever. No later start is tried.
bool g_qt_refused = false;

// The engines made so far (the program's one QML engine), through the windows they made.
QSet<QJSEngine*> engines_now() {
    QSet<QJSEngine*> engines;
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr) {
        return engines;
    }
    for (QWindow* window : QGuiApplication::topLevelWindows()) {
        if (QQmlEngine* engine = qmlEngine(window)) {
            engines.insert(engine);
        }
    }
    return engines;
}

}  // namespace

bool gremlin_qml_debug_ready() {
#if QT_CONFIG(qml_debug)
    if (QCoreApplication::instance() == nullptr) {
        return false;
    }
    QQmlDebuggingEnabler::enableDebugging(true);
    g_ready = true;
    return true;
#else
    return false;
#endif
}

rust::String gremlin_qml_debug_start_now(rust::Str services, std::uint16_t port) {
#if QT_CONFIG(qml_debug)
    if (!g_ready || g_qt_refused || QCoreApplication::instance() == nullptr) {
        return rust::String();
    }
    // A port this PC already uses never reaches Qt (the start checks it again just before Qt's
    // listen; a port taken in between counts as Qt's refusal, the safe side).
    if (!loopback_port_free(port)) {
        return rust::String();
    }
    rust::String address = gremlin_qml_debug_start(services, rust::Str("tcp"), port);
    if (address.empty()) {
        g_qt_refused = true;
        return address;
    }
    for (QJSEngine* engine : engines_now()) {
        QJSEnginePrivate::addToDebugServer(engine);
    }
    return address;
#else
    (void)services;
    (void)port;
    return rust::String();
#endif
}

}  // namespace gremlin_qml_debug
