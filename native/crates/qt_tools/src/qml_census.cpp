// SPDX-License-Identifier: GPL-3.0-only
// The QML object census (01 S218, 13 S133); see include/gremlin_ui_qml_census.h. The Rust
// side is src/qml_census.rs.
#include "gremlin_ui_qml_census.h"

#include <QtCore/QAbstractEventDispatcher>
#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QElapsedTimer>
#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QSet>
#include <QtCore/QThread>
#include <QtCore/QUrl>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <mutex>
#include <thread>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

// Qt's hook data (`private/qhooks_p.h`), exported by Qt6Core. Declared here so the build
// needs no private include path; the version check below guards the layout.
QT_BEGIN_NAMESPACE
extern Q_CORE_EXPORT quintptr qtHookData[];
QT_END_NAMESPACE

namespace {

// qhooks_p.h's HookIndex. Qt 6.11.2's Qt6Core.dll exports {3, 7, 0x060B02, 0, 0, 0, 22}.
constexpr int kVersionIndex = 0;
constexpr int kSizeIndex = 1;
constexpr int kAddIndex = 3;
constexpr int kRemoveIndex = 4;
constexpr quintptr kHookVersion = 3;

using HookFn = void (*)(QObject*);

struct Counts {
    quint64 made = 0;
    quint64 ended = 0;
};

// Everything the census keeps. Made once and never deleted: a hook can run while the
// program's last objects end, after the program's own statics are gone.
struct Census {
    std::atomic<bool> on{false};
    // Window-thread only (start, stop).
    bool installed = false; // the census's hooks are in qtHookData
    HookFn earlier_add = nullptr;
    HookFn earlier_remove = nullptr;
    QMetaObject::Connection idle;
    // Under `mutex` (hooks on any thread, the window thread's reads).
    std::mutex mutex;
    std::thread::id window_thread;
    std::unordered_set<QObject*> pending;     // made on the window thread, type not read yet
    std::unordered_map<QObject*, int> known;  // type read: index into keys / counts
    std::vector<std::pair<QString, QString>> keys; // (type name, file)
    std::vector<Counts> counts;               // per key, since the mark
    QHash<QString, int> key_index;            // "type\nfile" -> index
    quint64 unclassified_made = 0;
    quint64 unclassified_ended = 0;
    quint64 other_threads = 0;
    bool since_start = true;
    std::chrono::steady_clock::time_point mark{};
};

Census& census()
{
    static Census* const kept = new Census();
    return *kept;
}

// The window thread is reading types: a hook it causes itself passes the call on only.
thread_local bool t_inside = false;

void on_add(QObject* object)
{
    Census& c = census();
    if (c.on.load(std::memory_order_acquire) && !t_inside) {
        const std::lock_guard<std::mutex> lock(c.mutex);
        if (c.on.load(std::memory_order_relaxed)) {
            if (std::this_thread::get_id() == c.window_thread) {
                c.pending.insert(object);
            } else {
                ++c.other_threads;
            }
        }
    }
    if (c.earlier_add != nullptr) {
        c.earlier_add(object);
    }
}

void on_remove(QObject* object)
{
    Census& c = census();
    if (c.on.load(std::memory_order_acquire) && !t_inside) {
        const std::lock_guard<std::mutex> lock(c.mutex);
        if (c.on.load(std::memory_order_relaxed)) {
            if (c.pending.erase(object) > 0) {
                ++c.unclassified_made;
            } else if (const auto found = c.known.find(object); found != c.known.end()) {
                ++c.counts[static_cast<size_t>(found->second)].ended;
                c.known.erase(found);
            } else if (std::this_thread::get_id() == c.window_thread) {
                ++c.unclassified_ended;
            }
        }
    }
    if (c.earlier_remove != nullptr) {
        c.earlier_remove(object);
    }
}

// "StatusCard_QMLTYPE_12" -> "StatusCard", "QQuickRectangle_QML_5" -> "QQuickRectangle".
QString type_name_of(const char* class_name)
{
    QString name = QString::fromLatin1(class_name);
    const qsizetype at = name.lastIndexOf(QLatin1String("_QML"));
    if (at > 0) {
        QStringView rest = QStringView(name).mid(at + 4);
        if (rest.startsWith(QLatin1String("TYPE"))) {
            rest = rest.mid(4);
        }
        if (rest.size() > 1 && rest.at(0) == u'_'
            && std::all_of(rest.begin() + 1, rest.end(), [](QChar ch) { return ch.isDigit(); })) {
            name.truncate(at);
        }
    }
    return name;
}

// The path below the last `qml` folder of a context's base URL; the file name when there is
// no `qml` folder in it.
QString qml_relative(const QUrl& url)
{
    if (url.isEmpty()) {
        return {};
    }
    const QString path =
        url.isLocalFile() ? QDir::fromNativeSeparators(url.toLocalFile()) : url.path();
    const qsizetype at = path.lastIndexOf(QLatin1String("/qml/"), -1, Qt::CaseInsensitive);
    if (at >= 0) {
        return path.mid(at + 5);
    }
    return path.mid(path.lastIndexOf(u'/') + 1);
}

// What one pass that reads types keeps between its objects: names by meta-object, files by
// context. Never kept past the pass: a QML type's meta-object and a context can end (the
// memory release trims the component cache) and a new one take the same address.
struct Describer {
    QHash<const QMetaObject*, QString> type_names;
    QHash<const QQmlContext*, QString> files;

    std::pair<QString, QString> operator()(const QObject* object)
    {
        const QMetaObject* meta = object->metaObject();
        auto name = type_names.constFind(meta);
        if (name == type_names.constEnd()) {
            name = type_names.insert(meta, type_name_of(meta->className()));
        }
        QString file;
        if (const QQmlContext* context = QQmlEngine::contextForObject(object)) {
            auto known = files.constFind(context);
            if (known == files.constEnd()) {
                known = files.insert(context, qml_relative(context->baseUrl()));
            }
            file = known.value();
        }
        return {name.value(), file};
    }
};

int key_of(Census& c, const QString& type, const QString& file)
{
    const QString key = type + QChar(u'\n') + file;
    const auto found = c.key_index.constFind(key);
    if (found != c.key_index.constEnd()) {
        return found.value();
    }
    const int index = static_cast<int>(c.keys.size());
    c.keys.emplace_back(type, file);
    c.counts.emplace_back();
    c.key_index.insert(key, index);
    return index;
}

// Window thread, `mutex` held: reads the type of every object waiting. One that lives on
// another thread now is counted there, its type unread.
void classify_pending(Census& c)
{
    if (c.pending.empty()) {
        return;
    }
    t_inside = true;
    const QThread* here = QThread::currentThread();
    Describer describe;
    for (QObject* object : c.pending) {
        if (object->thread() != here) {
            ++c.other_threads;
            continue;
        }
        const auto [type, file] = describe(object);
        const int index = key_of(c, type, file);
        ++c.counts[static_cast<size_t>(index)].made;
        c.known[object] = index;
    }
    c.pending.clear();
    t_inside = false;
}

void classify_now()
{
    Census& c = census();
    if (!c.on.load(std::memory_order_acquire)) {
        return;
    }
    const std::lock_guard<std::mutex> lock(c.mutex);
    classify_pending(c);
}

// `mutex` held: lets go of everything (the memory too).
void clear(Census& c)
{
    std::unordered_set<QObject*>().swap(c.pending);
    std::unordered_map<QObject*, int>().swap(c.known);
    std::vector<std::pair<QString, QString>>().swap(c.keys);
    std::vector<Counts>().swap(c.counts);
    c.key_index = QHash<QString, int>();
    c.unclassified_made = 0;
    c.unclassified_ended = 0;
    c.other_threads = 0;
    c.since_start = true;
}

double seconds_since(std::chrono::steady_clock::time_point at)
{
    return std::chrono::duration<double>(std::chrono::steady_clock::now() - at).count();
}

QJsonValue count(quint64 value)
{
    return QJsonValue(static_cast<qint64>(value));
}

QString to_text(const QJsonObject& object)
{
    return QString::fromUtf8(QJsonDocument(object).toJson(QJsonDocument::Compact));
}

} // namespace

bool gremlin_ui_census_start()
{
    Census& c = census();
    if (c.on.load(std::memory_order_acquire)) {
        return true;
    }
    if (qtHookData[kVersionIndex] != kHookVersion
        || qtHookData[kSizeIndex] <= static_cast<quintptr>(kRemoveIndex)) {
        return false;
    }
    {
        const std::lock_guard<std::mutex> lock(c.mutex);
        clear(c);
        c.window_thread = std::this_thread::get_id();
        c.mark = std::chrono::steady_clock::now();
    }
    if (!c.installed) {
        c.earlier_add = reinterpret_cast<HookFn>(qtHookData[kAddIndex]);
        c.earlier_remove = reinterpret_cast<HookFn>(qtHookData[kRemoveIndex]);
        qtHookData[kAddIndex] = reinterpret_cast<quintptr>(&on_add);
        qtHookData[kRemoveIndex] = reinterpret_cast<quintptr>(&on_remove);
        c.installed = true;
    }
    if (QAbstractEventDispatcher* dispatcher = QAbstractEventDispatcher::instance()) {
        c.idle = QObject::connect(dispatcher, &QAbstractEventDispatcher::aboutToBlock, dispatcher,
                                  [] { classify_now(); });
    }
    c.on.store(true, std::memory_order_release);
    return true;
}

void gremlin_ui_census_stop()
{
    Census& c = census();
    if (!c.on.load(std::memory_order_acquire)) {
        return;
    }
    c.on.store(false, std::memory_order_release);
    QObject::disconnect(c.idle);
    if (qtHookData[kAddIndex] == reinterpret_cast<quintptr>(&on_add)
        && qtHookData[kRemoveIndex] == reinterpret_cast<quintptr>(&on_remove)) {
        qtHookData[kAddIndex] = reinterpret_cast<quintptr>(c.earlier_add);
        qtHookData[kRemoveIndex] = reinterpret_cast<quintptr>(c.earlier_remove);
        c.installed = false;
    }
    const std::lock_guard<std::mutex> lock(c.mutex);
    clear(c);
}

void gremlin_ui_census_mark()
{
    Census& c = census();
    if (!c.on.load(std::memory_order_acquire)) {
        return;
    }
    const std::lock_guard<std::mutex> lock(c.mutex);
    classify_pending(c);
    std::fill(c.counts.begin(), c.counts.end(), Counts{});
    c.unclassified_made = 0;
    c.unclassified_ended = 0;
    c.other_threads = 0;
    c.since_start = false;
    c.mark = std::chrono::steady_clock::now();
}

bool gremlin_ui_census_counting()
{
    return census().on.load(std::memory_order_acquire);
}

QString gremlin_ui_census_read(int32_t top)
{
    struct Row {
        QString type;
        QString file;
        quint64 made;
        quint64 ended;
        qint64 alive() const { return static_cast<qint64>(made) - static_cast<qint64>(ended); }
    };
    Census& c = census();
    QJsonObject out;
    std::vector<Row> rows;
    quint64 unclassified_made = 0;
    quint64 unclassified_ended = 0;
    quint64 other_threads = 0;
    bool since_start = true;
    double mark_age = 0.0;
    const bool on = c.on.load(std::memory_order_acquire);
    if (on) {
        const std::lock_guard<std::mutex> lock(c.mutex);
        classify_pending(c);
        for (size_t i = 0; i < c.keys.size(); ++i) {
            const Counts& n = c.counts[i];
            if (n.made > 0 || n.ended > 0) {
                rows.push_back({c.keys[i].first, c.keys[i].second, n.made, n.ended});
            }
        }
        unclassified_made = c.unclassified_made;
        unclassified_ended = c.unclassified_ended;
        other_threads = c.other_threads;
        since_start = c.since_start;
        mark_age = seconds_since(c.mark);
    }
    std::sort(rows.begin(), rows.end(), [](const Row& a, const Row& b) {
        if (a.alive() != b.alive()) {
            return a.alive() > b.alive();
        }
        if (a.made != b.made) {
            return a.made > b.made;
        }
        return a.type != b.type ? a.type < b.type : a.file < b.file;
    });
    rows.resize(std::min(rows.size(), static_cast<size_t>(std::max(top, 0))));
    QJsonArray types;
    for (const Row& row : rows) {
        types.append(QJsonObject{{QStringLiteral("type_name"), row.type},
                                 {QStringLiteral("file"), row.file},
                                 {QStringLiteral("made"), count(row.made)},
                                 {QStringLiteral("ended"), count(row.ended)},
                                 {QStringLiteral("alive"), QJsonValue(row.alive())}});
    }
    out.insert(QStringLiteral("counting"), on);
    out.insert(QStringLiteral("since_start"), since_start);
    out.insert(QStringLiteral("mark_age_s"), mark_age);
    out.insert(QStringLiteral("types"), types);
    out.insert(QStringLiteral("unclassified_made"), count(unclassified_made));
    out.insert(QStringLiteral("unclassified_ended"), count(unclassified_ended));
    out.insert(QStringLiteral("other_threads"), count(other_threads));
    return to_text(out);
}

QString gremlin_ui_census_now(int32_t top)
{
    QElapsedTimer took;
    took.start();
    QSet<const QObject*> seen;
    std::vector<const QObject*> stack;
    const auto push = [&](const QObject* object) {
        if (object != nullptr && !seen.contains(object)) {
            seen.insert(object);
            stack.push_back(object);
        }
    };
    int windows = 0;
    QSet<QQmlEngine*> engines;
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) != nullptr) {
        for (QWindow* window : QGuiApplication::topLevelWindows()) {
            ++windows;
            push(window);
            if (QQmlEngine* engine = qmlEngine(window)) {
                engines.insert(engine);
            }
            if (auto* quick = qobject_cast<QQuickWindow*>(window)) {
                push(quick->contentItem());
            }
        }
    }
    for (QQmlEngine* engine : std::as_const(engines)) {
        if (auto* app_engine = qobject_cast<QQmlApplicationEngine*>(engine)) {
            for (QObject* root : app_engine->rootObjects()) {
                push(root);
            }
        }
    }
    while (!stack.empty()) {
        const QObject* object = stack.back();
        stack.pop_back();
        for (const QObject* child : object->children()) {
            push(child);
        }
        if (const auto* item = qobject_cast<const QQuickItem*>(object)) {
            for (const QQuickItem* child : item->childItems()) {
                push(child);
            }
        }
    }
    Describer describe;
    QHash<QString, int> index;
    std::vector<std::pair<std::pair<QString, QString>, qint64>> rows;
    for (const QObject* object : std::as_const(seen)) {
        auto key = describe(object);
        const QString text = key.first + QChar(u'\n') + key.second;
        const auto found = index.constFind(text);
        if (found != index.constEnd()) {
            ++rows[static_cast<size_t>(found.value())].second;
        } else {
            index.insert(text, static_cast<int>(rows.size()));
            rows.emplace_back(std::move(key), 1);
        }
    }
    std::sort(rows.begin(), rows.end(), [](const auto& a, const auto& b) {
        if (a.second != b.second) {
            return a.second > b.second;
        }
        return a.first < b.first;
    });
    rows.resize(std::min(rows.size(), static_cast<size_t>(std::max(top, 0))));
    QJsonArray types;
    for (const auto& row : rows) {
        types.append(QJsonObject{{QStringLiteral("type_name"), row.first.first},
                                 {QStringLiteral("file"), row.first.second},
                                 {QStringLiteral("count"), QJsonValue(row.second)}});
    }
    QJsonObject out;
    out.insert(QStringLiteral("total"), QJsonValue(static_cast<qint64>(seen.size())));
    out.insert(QStringLiteral("windows"), windows);
    out.insert(QStringLiteral("took_ms"), static_cast<double>(took.nsecsElapsed()) / 1e6);
    out.insert(QStringLiteral("types"), types);
    return to_text(out);
}
