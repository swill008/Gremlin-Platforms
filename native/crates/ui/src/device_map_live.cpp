// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the mapped-control models (src/mapped_model.rs).
#include "gremlin_ui_device_map.h"
#include "gremlin_ui/src/device_map_options_model.cxxqt.h"
#include "gremlin_ui/src/device_photo_model.cxxqt.h"
#include "gremlin_ui/src/hardware_profile_model.cxxqt.h"
#include "gremlin_ui/src/mapped_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>
#include <QtQml/QJSValue>
#include <QtGui/QImage>
#include <cstring>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
struct Entry {
    QPointer<QObject> object;
    uint64_t id;
};

std::mutex g_lock;

std::vector<Entry>& live()
{
    static std::vector<Entry> list;
    return list;
}

std::vector<Entry>& hp_live()
{
    static std::vector<Entry> list;
    return list;
}

std::vector<Entry>& photo_live()
{
    static std::vector<Entry> list;
    return list;
}

std::vector<Entry>& options_live()
{
    static std::vector<Entry> list;
    return list;
}

void add(QObject* object, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    live().push_back({QPointer<QObject>(object), id});
}

// The listed objects still there, in order (the gone ones dropped).
std::vector<Entry> snapshot(std::vector<Entry>& list)
{
    std::lock_guard<std::mutex> hold(g_lock);
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const Entry& e) { return e.object.isNull(); }),
               list.end());
    return list;
}

bool on_qt_thread()
{
    auto* app = QCoreApplication::instance();
    return app != nullptr && QThread::currentThread() == app->thread();
}
} // namespace

void gremlin_ui_mapped_register_axis(const MappedAxisModel& model, uint64_t id)
{
    add(const_cast<MappedAxisModel*>(&model), id);
}

void gremlin_ui_mapped_register_button(const MappedButtonModel& model, uint64_t id)
{
    add(const_cast<MappedButtonModel*>(&model), id);
}

void gremlin_ui_mapped_register_hat(const MappedHatModel& model, uint64_t id)
{
    add(const_cast<MappedHatModel*>(&model), id);
}

bool gremlin_ui_mapped_deliver(uint64_t skip)
{
    if (!on_qt_thread()) {
        return false;
    }
    std::vector<Entry> copy = snapshot(live());
    for (const auto& entry : copy) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.object.data();
        if (object == nullptr || entry.id == skip) {
            continue;
        }
        QMetaObject::invokeMethod(object, "_reload", Qt::DirectConnection);
    }
    return true;
}

void gremlin_ui_options_register(const DeviceMapOptions& model, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    options_live().push_back({QPointer<QObject>(const_cast<DeviceMapOptions*>(&model)), id});
}

namespace {
const char* options_method(int32_t kind)
{
    static const char* const methods[] = {"_on_config", "panelsChanged", "favouritesChanged"};
    return methods[(kind >= 0 && kind <= 2) ? kind : 0];
}
} // namespace

int32_t gremlin_ui_options_deliver(int32_t kind, uint64_t stop)
{
    if (!on_qt_thread()) {
        return -1;
    }
    const char* method = options_method(kind);
    std::vector<Entry> copy = snapshot(options_live());
    for (const auto& entry : copy) {
        if (entry.id == stop) {
            return 1;
        }
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.object.data();
        if (object != nullptr) {
            QMetaObject::invokeMethod(object, method, Qt::DirectConnection);
        }
    }
    return 0;
}

void gremlin_ui_options_deliver_after(int32_t kind, uint64_t id)
{
    if (!on_qt_thread()) {
        return;
    }
    const char* method = options_method(kind);
    std::vector<Entry> copy = snapshot(options_live());
    bool after = false;
    for (const auto& entry : copy) {
        if (entry.id == id) {
            after = true;
            continue;
        }
        QObject* object = entry.object.data();
        if (after && object != nullptr) {
            QMetaObject::invokeMethod(object, method, Qt::DirectConnection);
        }
    }
}

HardwareProfile* gremlin_ui_new_hardware_profile()
{
    return new HardwareProfile();
}

QVariant gremlin_ui_plain_variant(const QVariant& value)
{
    if (value.metaType() == QMetaType::fromType<QJSValue>()) {
        return value.value<QJSValue>().toVariant();
    }
    return value;
}

void gremlin_ui_hp_register(const HardwareProfile& model, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    hp_live().push_back({QPointer<QObject>(const_cast<HardwareProfile*>(&model)), id});
}

namespace {
QObject* hp_object(uint64_t id)
{
    if (!on_qt_thread()) {
        return nullptr;
    }
    for (const auto& entry : snapshot(hp_live())) {
        if (entry.id == id) {
            return entry.object.data();
        }
    }
    return nullptr;
}
} // namespace

bool gremlin_ui_hp_emit(uint64_t id, const QString& name)
{
    QObject* object = hp_object(id);
    if (object == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(object, name.toUtf8().constData(), Qt::DirectConnection);
}

bool gremlin_ui_hp_emit_text(uint64_t id, const QString& name, const QString& text)
{
    QObject* object = hp_object(id);
    if (object == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(object, name.toUtf8().constData(), Qt::DirectConnection,
                                     Q_ARG(QString, text));
}

QByteArray gremlin_ui_image_raw(const QImage& image)
{
    if (image.isNull()) {
        return QByteArray();
    }
    const qint32 head[4] = {static_cast<qint32>(image.width()),
                            static_cast<qint32>(image.height()),
                            static_cast<qint32>(image.bytesPerLine()),
                            static_cast<qint32>(image.format())};
    QByteArray out(reinterpret_cast<const char*>(head), sizeof(head));
    out.append(reinterpret_cast<const char*>(image.constBits()),
               static_cast<qsizetype>(image.sizeInBytes()));
    return out;
}

uint64_t gremlin_ui_object_address(const QVariant& value)
{
    QObject* object = value.value<QObject*>();
    return reinterpret_cast<uint64_t>(object);
}

bool gremlin_ui_hp_deliver(const QString& method)
{
    if (!on_qt_thread()) {
        return false;
    }
    const QByteArray name = method.toUtf8();
    for (const auto& entry : snapshot(hp_live())) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.object.data();
        if (object != nullptr) {
            QMetaObject::invokeMethod(object, name.constData(), Qt::DirectConnection);
        }
    }
    return true;
}

bool gremlin_ui_hp_emit_bool_text(uint64_t id, const QString& name, bool flag,
                                  const QString& text)
{
    QObject* object = hp_object(id);
    if (object == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(object, name.toUtf8().constData(), Qt::DirectConnection,
                                     Q_ARG(bool, flag), Q_ARG(QString, text));
}

DevicePhotoMaker* gremlin_ui_new_device_photo_maker()
{
    return new DevicePhotoMaker();
}

void gremlin_ui_photo_register(const DevicePhotoMaker& model, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    photo_live().push_back({QPointer<QObject>(const_cast<DevicePhotoMaker*>(&model)), id});
}

void gremlin_ui_photo_follow(uint64_t maker, uint64_t parent, uint64_t signal)
{
    auto* made = reinterpret_cast<QObject*>(static_cast<uintptr_t>(maker));
    auto* owner = reinterpret_cast<QObject*>(static_cast<uintptr_t>(parent));
    auto* sender = reinterpret_cast<QObject*>(static_cast<uintptr_t>(signal));
    if (made == nullptr) {
        return;
    }
    if (owner != nullptr) {
        made->setParent(owner);
    }
    if (sender == nullptr) {
        return;
    }
    const QMetaObject* sent = sender->metaObject();
    const QMetaObject* wanted = made->metaObject();
    const int signal_index = sent->indexOfSignal("moduleFilesChanged()");
    const int method_index = wanted->indexOfMethod("check_all()");
    if (signal_index >= 0 && method_index >= 0) {
        QObject::connect(sender, sent->method(signal_index), made, wanted->method(method_index));
    }
}

void gremlin_ui_photo_unregister(uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = photo_live();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [id](const Entry& e) { return e.id == id; }),
               list.end());
}

namespace {
QObject* photo_object(uint64_t id)
{
    if (!on_qt_thread()) {
        return nullptr;
    }
    for (const auto& entry : snapshot(photo_live())) {
        if (entry.id == id) {
            return entry.object.data();
        }
    }
    return nullptr;
}
} // namespace

bool gremlin_ui_photo_render_wanted(uint64_t id, const QString& token, const QString& nodes,
                                    const QString& pictures, int32_t side, const QString& out)
{
    QObject* object = photo_object(id);
    if (object == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(object, "renderWanted", Qt::DirectConnection,
                                     Q_ARG(QString, token), Q_ARG(QString, nodes),
                                     Q_ARG(QString, pictures), Q_ARG(int, side),
                                     Q_ARG(QString, out));
}

bool gremlin_ui_photo_host_ready_changed(uint64_t id)
{
    QObject* object = photo_object(id);
    if (object == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(object, "hostReadyChanged", Qt::DirectConnection);
}

bool gremlin_ui_photo_want(const QString& name, const QString& guid)
{
    if (!on_qt_thread()) {
        return false;
    }
    auto list = snapshot(photo_live());
    if (list.empty()) {
        return false;
    }
    // The running maker: the last one made that is not closed.
    QObject* object = list.back().object.data();
    if (object == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(object, "request", Qt::DirectConnection,
                                     Q_ARG(QString, name), Q_ARG(QString, guid));
}
