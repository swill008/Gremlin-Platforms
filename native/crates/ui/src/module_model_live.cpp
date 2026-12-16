// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the module models (src/module_model.rs): a Python signal handler calls
// the model slot at once, as Python's own connection did.
#include "gremlin_ui_modules.h"
#include "gremlin_ui_seen.h"
#include "gremlin_ui/src/module_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>
#include <QtGui/QGuiApplication>
#include <QtQml/QQmlEngine>

#include <algorithm>
#include <mutex>
#include <unordered_map>
#include <utility>
#include <vector>

namespace {
struct Entry {
    QPointer<QObject> object;
    int32_t cls;
    uint64_t id;
};

std::mutex g_lock;

std::vector<Entry>& live()
{
    static std::vector<Entry> list;
    return list;
}

// What is known of each Home model's window (01 S207).
std::unordered_map<uint64_t, std::shared_ptr<GremlinSight>>& home_sights()
{
    static std::unordered_map<uint64_t, std::shared_ptr<GremlinSight>> all;
    return all;
}

void add(QObject* object, int32_t cls, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    live().push_back({QPointer<QObject>(object), cls, id});
}
} // namespace

void gremlin_ui_modules_register_home(const ModuleListModel& model, uint64_t id)
{
    add(const_cast<ModuleListModel*>(&model), 0, id);
    auto sight = gremlin_ui_sight_watch(const_cast<ModuleListModel*>(&model));
    std::lock_guard<std::mutex> hold(g_lock);
    home_sights()[id] = std::move(sight);
}

bool gremlin_ui_modules_home_seen(uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    const auto at = home_sights().find(id);
    return at == home_sights().end() || at->second->seen.load();
}

void gremlin_ui_modules_home_gone(uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    home_sights().erase(id);
}

void gremlin_ui_modules_register_input(const DriverInputModel& model, uint64_t id)
{
    add(const_cast<DriverInputModel*>(&model), 1, id);
}

void gremlin_ui_modules_register_watch(const ModuleFileWatch& model, uint64_t id)
{
    add(const_cast<ModuleFileWatch*>(&model), 2, id);
}

void gremlin_ui_modules_throw(const ModuleListModel& model)
{
    // PySide's failed slot left QML a bare Error ("<Unknown File>:0: Error").
    if (QQmlEngine* engine = qmlEngine(&model)) {
        engine->throwError(QString());
    }
}

void gremlin_ui_modules_clear()
{
    std::lock_guard<std::mutex> hold(g_lock);
    live().clear();
}

bool gremlin_ui_modules_deliver(int32_t cls, const QString& kind, const QString& a,
                                const QString& b, double n)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr || QThread::currentThread() != app->thread()) {
        return false;
    }
    std::vector<Entry> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        auto& list = live();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const Entry& e) { return e.object.isNull(); }),
                   list.end());
        copy = list;
    }
    for (const auto& entry : copy) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.object.data();
        if (object == nullptr || entry.cls != cls) {
            continue;
        }
        QMetaObject::invokeMethod(object, "_gremlinNotice", Qt::DirectConnection,
                                  Q_ARG(QString, kind), Q_ARG(QString, a), Q_ARG(QString, b),
                                  Q_ARG(double, n));
    }
    return true;
}

bool gremlin_ui_modules_typing()
{
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr) {
        return false;
    }
    QObject* focus = QGuiApplication::focusObject();
    if (focus == nullptr) {
        return false;
    }
    return focus->inherits("QQuickTextInput") || focus->inherits("QQuickTextEdit");
}
