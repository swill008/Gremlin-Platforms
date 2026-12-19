// SPDX-License-Identifier: GPL-3.0-only
// The `signal` QML context property (src/signal_object.rs, include/gremlin_ui_signal.h).
#include "gremlin_ui_signal.h"
#include "gremlin_ui/src/signal_object.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>

#include <cstring>
#include <functional>
#include <vector>

// Every signal of `gremlin/signal.py`, in its order: P no argument, N one int, S one text,
// T two texts.
#define GREMLIN_SIGNALS(P, N, S, T)                                                           \
    P(reloadCurrentInputItem)                                                                 \
    N(inputItemChanged)                                                                       \
    N(setInputIndex)                                                                          \
    P(modesChanged)                                                                           \
    T(modeRenamed)                                                                            \
    S(modeDeleted)                                                                            \
    P(profileChanged)                                                                         \
    P(logicalDeviceModified)                                                                  \
    P(logicalDeviceReloaded)                                                                  \
    P(oscDeviceModified)                                                                      \
    P(oscDeviceReloaded)                                                                      \
    P(oscServerSettingsChanged)                                                               \
    P(cantSendChanged)                                                                        \
    P(bindingsChanged)                                                                        \
    P(deviceNamesChanged)                                                                     \
    P(moduleFilesChanged)                                                                     \
    P(xboxPadsChanged)                                                                        \
    P(openOscModuleSetup)                                                                     \
    S(openOscModuleSetupAt)                                                                   \
    P(openOscPage)                                                                            \
    P(oscFeedbackChanged)                                                                     \
    P(oscDevicesFound)                                                                        \
    P(actionsChanged)                                                                         \
    P(configChanged)                                                                          \
    P(uiScaleChanged)                                                                         \
    T(showError)                                                                              \
    T(showNotification)                                                                       \
    S(goToBindingAt)

namespace {

QPointer<GremlinSignal> g_object;

using Emitter = std::function<void(GremlinSignal*, int, const QString&, const QString&)>;

struct Entry
{
    const char* name;
    Emitter call;
};

const std::vector<Entry>& entries()
{
#define GREMLIN_P(n) \
    {#n, [](GremlinSignal* s, int, const QString&, const QString&) { emit s->n(); }},
#define GREMLIN_N(n) \
    {#n, [](GremlinSignal* s, int v, const QString&, const QString&) { emit s->n(v); }},
#define GREMLIN_S(n) \
    {#n, [](GremlinSignal* s, int, const QString& a, const QString&) { emit s->n(a); }},
#define GREMLIN_T(n) \
    {#n, [](GremlinSignal* s, int, const QString& a, const QString& b) { emit s->n(a, b); }},
    static const std::vector<Entry> table = {GREMLIN_SIGNALS(GREMLIN_P, GREMLIN_N, GREMLIN_S,
                                                              GREMLIN_T)};
#undef GREMLIN_P
#undef GREMLIN_N
#undef GREMLIN_S
#undef GREMLIN_T
    return table;
}

} // namespace

GremlinSignal::GremlinSignal(QObject* parent) : QObject(parent)
{
    // The forwarders are the first slot of each signal (connected here, before anyone else
    // can connect), called on the emitting thread, as `gremlin/signal.py` connected its own.
    const auto direct = Qt::DirectConnection;
#define GREMLIN_P(n) \
    connect(this, &GremlinSignal::n, this, [this] { forward(#n, 0, QString(), QString()); }, \
            direct);
#define GREMLIN_N(n) \
    connect(this, &GremlinSignal::n, this, [this](int v) { forward(#n, v, QString(), QString()); }, \
            direct);
#define GREMLIN_S(n) \
    connect(this, &GremlinSignal::n, this, \
            [this](const QString& a) { forward(#n, 0, a, QString()); }, direct);
#define GREMLIN_T(n) \
    connect(this, &GremlinSignal::n, this, \
            [this](const QString& a, const QString& b) { forward(#n, 0, a, b); }, direct);
    GREMLIN_SIGNALS(GREMLIN_P, GREMLIN_N, GREMLIN_S, GREMLIN_T)
#undef GREMLIN_P
#undef GREMLIN_N
#undef GREMLIN_S
#undef GREMLIN_T
}

void GremlinSignal::forward(const char* name, int number, const QString& a, const QString& b)
{
    if (m_echo != nullptr && std::strcmp(m_echo, name) == 0) {
        // The hub's own notice, emitted here by `emitNotice`: the hub has it already.
        m_echo = nullptr;
        return;
    }
    gremlin_ui_signal_forward(QString::fromLatin1(name), number, a, b);
}

bool GremlinSignal::emitNotice(const QString& name, int number, const QString& a,
                               const QString& b)
{
    const QByteArray latin = name.toLatin1();
    for (const Entry& entry : entries()) {
        if (latin == entry.name) {
            const char* previous = m_echo;
            m_echo = entry.name;
            entry.call(this, number, a, b);
            // The forwarder cleared the mark; an outer emit's mark (none today) comes back.
            m_echo = previous;
            return true;
        }
    }
    return false;
}

std::size_t gremlin_ui_signal_object()
{
    if (!QThread::isMainThread()) {
        return 0;
    }
    if (g_object.isNull()) {
        QCoreApplication* app = QCoreApplication::instance();
        if (app == nullptr) {
            return 0;
        }
        g_object = new GremlinSignal(app);
    }
    return reinterpret_cast<std::size_t>(static_cast<QObject*>(g_object.data()));
}

bool gremlin_ui_signal_emit(const QString& name, int number, const QString& a, const QString& b)
{
    GremlinSignal* object = g_object.data();
    if (object == nullptr) {
        return false;
    }
    if (QThread::currentThread() != object->thread()) {
        QMetaObject::invokeMethod(
            object, [object, name, number, a, b] { object->emitNotice(name, number, a, b); },
            Qt::QueuedConnection);
        return true;
    }
    return object->emitNotice(name, number, a, b);
}
