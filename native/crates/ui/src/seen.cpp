// SPDX-License-Identifier: GPL-3.0-only
// Which live models' windows can be seen (gremlin_ui_seen.h, 01 S207).
#include "gremlin_ui_seen.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtGui/QWindow>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

#include <unordered_map>
#include <utility>
#include <vector>

namespace {
using Sight = std::shared_ptr<GremlinSight>;

std::mutex g_lock;

std::unordered_map<const QObject*, Sight>& sights()
{
    static std::unordered_map<const QObject*, Sight> all;
    return all;
}

void set_seen(QObject* object, const Sight& sight, bool seen)
{
    {
        std::lock_guard<std::mutex> hold(sight->lock);
        if (sight->seen.exchange(seen) == seen) {
            return;
        }
        if (!seen) {
            return;
        }
        // Posted inside the lock, so a newer value can't overtake a held one.
        for (const auto& [key, send] : sight->held) {
            send();
        }
        sight->held.clear();
    }
    if (object->metaObject()->indexOfMethod("_seenAgain()") >= 0) {
        QMetaObject::invokeMethod(object, "_seenAgain", Qt::QueuedConnection);
    }
}

bool shows(const QWindow* window)
{
    const auto v = window->visibility();
    return v != QWindow::Hidden && v != QWindow::Minimized;
}

// Follows `window` from now on instead of the one before (null: no window, seen).
void follow_window(QObject* object, const Sight& sight, const std::shared_ptr<QMetaObject::Connection>& link,
         QWindow* window)
{
    QObject::disconnect(*link);
    if (window == nullptr) {
        set_seen(object, sight, true);
        return;
    }
    *link = QObject::connect(window, &QWindow::visibilityChanged, object,
                             [object, sight, window]() { set_seen(object, sight, shows(window)); });
    set_seen(object, sight, shows(window));
}

void attach(QObject* object, const Sight& sight)
{
    auto link = std::make_shared<QMetaObject::Connection>();
    for (QObject* p = object->parent(); p != nullptr; p = p->parent()) {
        if (auto* window = qobject_cast<QWindow*>(p)) {
            follow_window(object, sight, link, window);
            return;
        }
        if (auto* item = qobject_cast<QQuickItem*>(p)) {
            QObject::connect(item, &QQuickItem::windowChanged, object,
                             [object, sight, link](QQuickWindow* window) {
                                 follow_window(object, sight, link, window);
                             });
            follow_window(object, sight, link, item->window());
            return;
        }
    }
}
} // namespace

std::shared_ptr<GremlinSight> gremlin_ui_sight_watch(QObject* object)
{
    auto sight = std::make_shared<GremlinSight>();
    {
        std::lock_guard<std::mutex> hold(g_lock);
        sights()[object] = sight;
    }
    QObject::connect(object, &QObject::destroyed, [object]() {
        std::lock_guard<std::mutex> hold(g_lock);
        sights().erase(object);
    });
    // The model gets its parent after it is made: one loop turn later.
    QMetaObject::invokeMethod(
        object, [object, sight]() { attach(object, sight); }, Qt::QueuedConnection);
    return sight;
}

void gremlin_ui_sight_send(GremlinSight& sight, const std::function<QString()>& key,
                           const std::function<void()>& send)
{
    if (!sight.seen.load()) {
        std::lock_guard<std::mutex> hold(sight.lock);
        if (!sight.seen.load()) {
            sight.held[key()] = send;
            return;
        }
    }
    send();
}

bool gremlin_ui_sight_of(const QObject* object)
{
    std::lock_guard<std::mutex> hold(g_lock);
    const auto at = sights().find(object);
    return at == sights().end() || at->second->seen.load();
}

namespace {
// One window's walk for the test below: "" or what went wrong.
QString check_window(QQuickWindow& window, QObject* model, const QString& where)
{
    window.resize(200, 100);
    window.show();
    const Sight sight = gremlin_ui_sight_watch(model);
    QCoreApplication::processEvents();
    std::vector<int> got;
    const auto send = [&](int value) {
        gremlin_ui_sight_send(
            *sight, []() { return QStringLiteral("stick/axis/1"); },
            [&got, value]() { got.push_back(value); });
    };
    const auto is = [&](const std::vector<int>& want) { return got == want; };
    send(1);
    if (!is({1})) return where + QStringLiteral(": a shown window didn't get its value");
    window.showMinimized();
    QCoreApplication::processEvents();
    send(2);
    send(3);
    if (!is({1})) return where + QStringLiteral(": a minimized window got a value");
    if (gremlin_ui_sight_of(model)) return where + QStringLiteral(": minimized counts as seen");
    window.showNormal();
    QCoreApplication::processEvents();
    if (!is({1, 3})) return where + QStringLiteral(": shown again: not the newest value, once");
    window.hide();
    QCoreApplication::processEvents();
    send(4);
    if (!is({1, 3})) return where + QStringLiteral(": a hidden window got a value");
    window.show();
    QCoreApplication::processEvents();
    if (!is({1, 3, 4})) return where + QStringLiteral(": shown after hiding: no value");
    return QString();
}
} // namespace

// Tests: a model on an item and one directly on the window (the two ways QML makes them),
// each with its window shown, minimized, hidden and shown again.
QString gremlin_ui_sight_check()
{
    QQuickWindow first;
    auto* page = new QQuickItem(first.contentItem());
    auto* on_item = new QObject(page);
    if (const QString bad = check_window(first, on_item, QStringLiteral("item")); !bad.isEmpty()) {
        return bad;
    }
    QQuickWindow second;
    auto* on_window = new QObject(&second);
    if (const QString bad = check_window(second, on_window, QStringLiteral("window"));
        !bad.isEmpty()) {
        return bad;
    }
    delete page;
    return gremlin_ui_sight_of(on_item) ? QString()
                                        : QStringLiteral("an ended model is still listed");
}
