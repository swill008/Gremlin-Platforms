// SPDX-License-Identifier: GPL-3.0-only
// The `signal` QML context property (gremlin/signal.py `Signal`): one QObject with the 27
// signals QML connects to and emits. Defined in src/signal_object.cpp; the rules are in
// src/signal_object.rs.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>

#include <cstddef>

class GremlinSignal : public QObject
{
    Q_OBJECT

public:
    explicit GremlinSignal(QObject* parent = nullptr);

    // Emits the signal `name` with the notice's arguments (`number` for the int ones, `a` and
    // `b` for the text ones, as the signal takes them): false for a name that is no signal.
    // What the Rust side calls for a notice from the hub; the echo through `forward` is
    // dropped.
    bool emitNotice(const QString& name, int number, const QString& a, const QString& b);

Q_SIGNALS:
    void reloadCurrentInputItem();
    void inputItemChanged(int index);
    void setInputIndex(int index);
    void modesChanged();
    void modeRenamed(const QString& oldName, const QString& newName);
    void modeDeleted(const QString& name);
    void profileChanged();
    void logicalDeviceModified();
    void logicalDeviceReloaded();
    void oscDeviceModified();
    void oscDeviceReloaded();
    void oscServerSettingsChanged();
    void cantSendChanged();
    void bindingsChanged();
    void deviceNamesChanged();
    void moduleFilesChanged();
    void xboxPadsChanged();
    void openOscModuleSetup();
    void openOscModuleSetupAt(const QString& tab);
    void openOscPage();
    void oscFeedbackChanged();
    void oscDevicesFound();
    void actionsChanged();
    void configChanged();
    void uiScaleChanged();
    void showError(const QString& message, const QString& details);
    void showNotification(const QString& title, const QString& text);
    void goToBindingAt(const QString& json);

private:
    // Every emit (QML's or the hub's) reaches the hub once: the first slot of each signal.
    void forward(const char* name, int number, const QString& a, const QString& b);

    // The signal `emitNotice` is emitting: its forwarder is the echo and sends nothing.
    const char* m_echo = nullptr;
};

// The program's one `signal` object (made on first call, on the main thread; parented to the
// application). The address of a `QObject*`, 0 off the main thread or with no application.
std::size_t gremlin_ui_signal_object();

// `GremlinSignal::emitNotice` on the program's object; a call from another thread is queued
// to the main thread. False without the object or for an unknown name.
bool gremlin_ui_signal_emit(const QString& name, int number, const QString& a, const QString& b);
