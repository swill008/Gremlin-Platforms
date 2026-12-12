// SPDX-License-Identifier: GPL-3.0-only
// Factory, object handles and direct delivery for UIState (src/ui_state_model.rs).
#include "gremlin_ui_ui_state.h"
#include "gremlin_ui/src/input_identifier_model.cxxqt.h"
#include "gremlin_ui/src/ui_state_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtQml/QQmlEngine>

#include <algorithm>
#include <mutex>
#include <unordered_map>
#include <vector>

namespace {
std::mutex g_lock;

std::vector<QPointer<QObject>>& live()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}

std::unordered_map<std::uint64_t, QPointer<QObject>>& kept()
{
    static std::unordered_map<std::uint64_t, QPointer<QObject>> map;
    return map;
}

std::uint64_t g_next = 1;
} // namespace

UIState* gremlin_ui_new_ui_state(std::size_t parent)
{
    auto* state = new UIState();
    if (parent != 0) {
        state->setParent(reinterpret_cast<QObject*>(parent));
    }
    return state;
}

void gremlin_ui_ui_state_register(const UIState& state)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = live();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& e) { return e.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(const_cast<UIState*>(&state)));
}

void gremlin_ui_ui_state_deliver(int kind)
{
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        copy = live();
    }
    const char* slot = kind == 0 ? "deviceChange" : "profileChanged";
    for (const auto& entry : copy) {
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, slot, Qt::AutoConnection);
        }
    }
}

void gremlin_ui_ui_state_call(std::size_t address, int slot, const QString& text, int index,
                              std::size_t object)
{
    auto* state = reinterpret_cast<QObject*>(address);
    switch (slot) {
    case 0:
        QMetaObject::invokeMethod(state, "setCurrentDevice", Qt::DirectConnection,
                                  Q_ARG(QString, text));
        break;
    case 1:
        QMetaObject::invokeMethod(state, "setCurrentInput", Qt::DirectConnection,
                                  Q_ARG(QVariant, object == 0
                                                      ? QVariant()
                                                      : QVariant::fromValue(
                                                            reinterpret_cast<QObject*>(object))),
                                  Q_ARG(int, index));
        break;
    case 2:
        QMetaObject::invokeMethod(state, "clearKeyboardInput", Qt::DirectConnection);
        break;
    case 3:
        QMetaObject::invokeMethod(state, "setCurrentMode", Qt::DirectConnection,
                                  Q_ARG(QString, text));
        break;
    case 4:
        QMetaObject::invokeMethod(state, "setCurrentTab", Qt::DirectConnection,
                                  Q_ARG(QString, text));
        break;
    case 5:
        QMetaObject::invokeMethod(state, "setCurrentRoom", Qt::DirectConnection,
                                  Q_ARG(QString, text));
        break;
    default:
        break;
    }
}

std::uint64_t gremlin_ui_keep_object(std::size_t address)
{
    if (address == 0) {
        return 0;
    }
    std::lock_guard<std::mutex> hold(g_lock);
    const std::uint64_t handle = g_next++;
    kept()[handle] = QPointer<QObject>(reinterpret_cast<QObject*>(address));
    return handle;
}

QVariant gremlin_ui_kept_variant(std::uint64_t handle)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto found = kept().find(handle);
    if (found == kept().end() || found->second.isNull()) {
        return QVariant::fromValue(static_cast<QObject*>(nullptr));
    }
    return QVariant::fromValue(found->second.data());
}

// gremlin_ui_variant_object is defined in scripts.cpp (the same helper).

QStringList gremlin_ui_object_fields(std::size_t address)
{
    auto* object = reinterpret_cast<QObject*>(address);
    if (object == nullptr) {
        return QStringList();
    }
    return object->property("fields").toStringList();
}

QVariant gremlin_ui_fresh_identifier()
{
    auto* identifier = new InputIdentifier();
    QQmlEngine::setObjectOwnership(identifier, QQmlEngine::JavaScriptOwnership);
    return QVariant::fromValue(static_cast<QObject*>(identifier));
}
