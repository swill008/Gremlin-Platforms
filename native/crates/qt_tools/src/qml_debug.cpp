// SPDX-License-Identifier: GPL-3.0-only
// The QML debug server, Qt half (see include/gremlin_qml_debug.h; 01 S220).
#include "gremlin_qml_debug.h"
#include "gremlin_ui_shim/src/qml_debug_ffi.cxx.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtQml/qqmldebug.h>

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <mutex>
#include <string>

namespace gremlin_qml_debug {

namespace {

// The one host the TCP server listens on: fixed here, never taken from an argument.
constexpr char kHost[] = "127.0.0.1";
// How long the start waits for Qt's own line saying whether the port was taken.
constexpr auto kListenLimit = std::chrono::seconds(2);

QString text(rust::Str value) {
    return QString::fromUtf8(value.data(), static_cast<qsizetype>(value.size()));
}

// Qt's TCP connection listens on its own thread after `startTcpDebugServer` returns (which
// returns true whether or not the port could be taken), and says which in one line:
// "QML Debugger: Waiting for connection on port %d..." or "... Unable to listen to port %d.".
// The watch reads that line from Qt's message stream (every message still goes on to the
// handler before it: qt.log) while the start waits for it.
struct ListenWatch {
    std::mutex mutex;
    std::condition_variable answered;
    int port = 0;
    // 0 no line yet, 1 listening on `port`, -1 not listening.
    int answer = 0;
};

ListenWatch g_watch;
std::atomic<QtMessageHandler> g_previous{nullptr};

void watch_messages(QtMsgType type, const QMessageLogContext& context, const QString& message) {
    static const QString waiting = QStringLiteral("QML Debugger: Waiting for connection on port ");
    static const QString unable = QStringLiteral("QML Debugger: Unable to listen to port");
    const bool listening = message.startsWith(waiting);
    if (listening || message.startsWith(unable)) {
        std::lock_guard<std::mutex> lock(g_watch.mutex);
        if (listening) {
            bool ok = false;
            const int port = message.mid(waiting.size()).section(u'.', 0, 0).toInt(&ok);
            g_watch.answer = (ok && port == g_watch.port) ? 1 : -1;
        } else {
            g_watch.answer = -1;
        }
        g_watch.answered.notify_all();
    }
    QtMessageHandler previous = g_previous.load();
    if (previous == nullptr) {
        // Installed a moment ago on the start's thread, which holds the lock until `previous`
        // is kept.
        std::lock_guard<std::mutex> lock(g_watch.mutex);
        previous = g_previous.load();
    }
    if (previous != nullptr) {
        previous(type, context, message);
    }
}

bool start_tcp(std::uint16_t port) {
    if (port == 0) {
        return false;  // Qt would say "port 0" and the address would not be known
    }
    // A port this PC already uses never reaches Qt. After Qt's "Unable to listen" its server
    // thread ends and Qt moves the server object back to this thread, and no later start moves
    // it into the server's thread again (QQmlDebugServerImpl::removeThread and open). The first
    // QQmlEngine made after that (Qt opens the server again for it) then waits, with no limit,
    // for a wake queued to this same thread (QQmlDebugServerImpl::addEngine): the window thread
    // would hang for ever. Checked just before Qt's listen; a port taken in between still fails.
    if (!loopback_port_free(port)) {
        return false;
    }
    {
        std::lock_guard<std::mutex> lock(g_watch.mutex);
        g_watch.port = port;
        g_watch.answer = 0;
        g_previous.store(qInstallMessageHandler(watch_messages));
    }
    const bool opened = QQmlDebuggingEnabler::startTcpDebugServer(
        port, QQmlDebuggingEnabler::DoNotWaitForClient, QString::fromLatin1(kHost));
    int answer = 0;
    if (opened) {
        std::unique_lock<std::mutex> lock(g_watch.mutex);
        g_watch.answered.wait_for(lock, kListenLimit, [] { return g_watch.answer != 0; });
        answer = g_watch.answer;
    }
    const QtMessageHandler current = qInstallMessageHandler(g_previous.load());
    if (current != watch_messages) {
        // A handler was put on top of the watch while the server started (the messages service
        // chains its own when it loads): that chain stays whole, the watch in it passing every
        // message on.
        qInstallMessageHandler(current);
    }
    // No line within the limit (an outside logging rule hid Qt's debug lines): Qt took the one
    // port it was given or said it couldn't, and it didn't say it couldn't.
    return opened && answer >= 0;
}

}  // namespace

rust::String gremlin_qml_debug_start(rust::Str services, rust::Str transport,
                                     std::uint16_t port) {
#if QT_CONFIG(qml_debug)
    if (QCoreApplication::instance() == nullptr) {
        return rust::String();
    }
    QQmlDebuggingEnabler::enableDebugging(true);
    const QString kind = text(transport);
    if (kind == QLatin1String("qt-argument")) {
        return rust::String("qt-argument");
    }
    const QString keys = text(services);
    if (!keys.isEmpty()) {
        QQmlDebuggingEnabler::setServices(keys.split(u',', Qt::SkipEmptyParts));
    }
    if (kind == QLatin1String("tcp")) {
        if (!start_tcp(port)) {
            return rust::String();
        }
        return rust::String(std::string(kHost) + ":" + std::to_string(port));
    }
    if (kind.startsWith(QLatin1String("local:"))) {
        const QString name = kind.mid(6);
        if (name.isEmpty() ||
            !QQmlDebuggingEnabler::connectToLocalDebugger(
                name, QQmlDebuggingEnabler::DoNotWaitForClient)) {
            return rust::String();
        }
        return rust::String(kind.toStdString());
    }
    if (kind == QLatin1String("native")) {
        if (!QQmlDebuggingEnabler::startDebugConnector(
                QStringLiteral("QQmlNativeDebugConnector"))) {
            return rust::String();
        }
        return rust::String("native");
    }
    return rust::String();
#else
    (void)services;
    (void)transport;
    (void)port;
    return rust::String();
#endif
}

}  // namespace gremlin_qml_debug
