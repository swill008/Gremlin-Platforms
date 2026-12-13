// SPDX-License-Identifier: GPL-3.0-only
// The program's QML types under Python's URIs and ModelFactory (src/program_types.rs).
#include "gremlin_ui_program_types.h"
#include "gremlin_ui_model_factory.h"
#include "gremlin_ui/src/program_types.cxxqt.h"
#include "gremlin_ui/src/folder_memory_model.cxxqt.h"
#include "gremlin_ui/src/input_tester_link_model.cxxqt.h"
#include "gremlin_ui/src/osc_setup_link_model.cxxqt.h"
#include "gremlin_ui/src/output_devices_model.cxxqt.h" // MH-OUTDEV
#include "gremlin_ui/src/device_names_model.cxxqt.h" // QML-TYPES
#include "gremlin_ui/src/osc_device_model_qt.cxxqt.h" // QML-TYPES

#include <QtCore/QThread>
#include <QtCore/QVariant>
#include <QtQml/QJSValueIterator>
#include <QtQml/QQmlEngine>
#include <QtQml/qqml.h>

#include <utility>
#include <vector>

namespace {

template <typename T>
T* made(std::size_t parent)
{
    auto* object = new T();
    if (parent != 0) {
        object->setParent(reinterpret_cast<QObject*>(parent));
    }
    return object;
}

QString repr(const QString& text)
{
    return gremlin_ui_py_repr(text);
}

// `model_factory.UNCREATABLE_REASON`.
QString uncreatable(const char* name)
{
    return QString("made by ModelFactory: ModelFactory.create(\"%1\", parent, {...}) "
                   "(gremlin/ui/model_factory.py)")
        .arg(QString::fromLatin1(name));
}

} // namespace

FolderMemory* gremlin_ui_new_folder_memory(std::size_t parent)
{
    return made<FolderMemory>(parent);
}

InputTesterLink* gremlin_ui_new_input_tester_link(std::size_t parent)
{
    return made<InputTesterLink>(parent);
}

OscModuleSetupLink* gremlin_ui_new_osc_setup_link(std::size_t parent)
{
    return made<OscModuleSetupLink>(parent);
}

// MH-OUTDEV
OutputModuleDevices* gremlin_ui_new_output_devices(std::size_t parent)
{
    return made<OutputModuleDevices>(parent);
}

// QML-TYPES
DeviceNames* gremlin_ui_new_device_names(std::size_t parent)
{
    return made<DeviceNames>(parent);
}

OscDeviceManagementModel* gremlin_ui_new_osc_device_model(std::size_t parent)
{
    return made<OscDeviceManagementModel>(parent);
}

OscBulkCapture* gremlin_ui_new_osc_bulk_capture(std::size_t parent)
{
    return made<OscBulkCapture>(parent);
}

void gremlin_ui_osc_bulk_start(const QVariant& model, const QVariant& settings)
{
    auto* object = model.value<QObject*>();
    if (object == nullptr) {
        return;
    }
    QMetaObject::invokeMethod(object, "startBulk", Qt::DirectConnection,
                              Q_ARG(QVariant, settings));
}

GremlinModelFactory::GremlinModelFactory(QObject* parent) : QObject(parent) {}

QObject* GremlinModelFactory::fail(const QString& text)
{
    gremlin_ui_log_system_error(text);
    if (QQmlEngine* engine = qmlEngine(this)) {
        engine->throwError(text);
    }
    return nullptr;
}

QObject* GremlinModelFactory::create(const QString& typeName, QObject* parent)
{
    return create(typeName, parent, QJSValue());
}

QObject* GremlinModelFactory::create(const QString& typeName, QObject* parent,
                                     const QJSValue& props)
{
    // `_props_from_js`: QVariantMap would sort the keys; the iterator keeps the literal's
    // order.
    std::vector<std::pair<QString, QVariant>> values;
    if (!props.isUndefined() && !props.isNull()) {
        if (!props.isObject()) {
            return fail(QStringLiteral("ModelFactory.create: props must be an object literal"));
        }
        QJSValueIterator it(props);
        while (it.next()) {
            values.emplace_back(it.name(), it.value().toVariant());
        }
    }
    // `make`.
    if (!QThread::isMainThread()) {
        return fail(QString("ModelFactory.create(%1) must run on the main thread, not on %2")
                        .arg(repr(typeName), gremlin_ui_thread_name()));
    }
    if (!gremlin_ui_factory_has(typeName)) {
        return fail(QString("ModelFactory: unknown type %1 (not a ta.QmlElement type)")
                        .arg(repr(typeName)));
    }
    if (parent == nullptr) {
        return fail(QString("ModelFactory.create(%1): parent is required").arg(repr(typeName)));
    }
    auto* object = reinterpret_cast<QObject*>(
        gremlin_ui_factory_make(typeName, reinterpret_cast<std::size_t>(parent)));
    QQmlEngine::setObjectOwnership(object, QQmlEngine::CppOwnership);
    const QMetaObject* meta = object->metaObject();
    for (const auto& [name, value] : values) {
        if (meta->indexOfProperty(name.toUtf8().constData()) < 0) {
            object->setParent(nullptr);
            object->deleteLater();
            return fail(QString("ModelFactory.create(%1): %2 has no property %3")
                            .arg(repr(typeName), QString::fromLatin1(meta->className()),
                                 repr(name)));
        }
        object->setProperty(name.toUtf8().constData(), value);
    }
    return object;
}

void gremlin_ui_register_program_types()
{
    static bool done = false;
    if (done) {
        return;
    }
    done = true;
    // `import Gremlin.Device` resolves without a type of its own (DeviceModuleMarker's job).
    qmlRegisterModule("Gremlin.Device", 1, 0);
    qmlRegisterModule("Gremlin.UI", 1, 0);
    qmlRegisterModule("Gremlin.Config", 1, 0);
    qmlRegisterSingletonType<GremlinModelFactory>(
        "Gremlin.UI", 1, 0, "ModelFactory",
        [](QQmlEngine*, QJSEngine*) -> QObject* { return new GremlinModelFactory(); });
    qmlRegisterUncreatableType<FolderMemory>("Gremlin.UI", 1, 0, "FolderMemory",
                                             uncreatable("FolderMemory"));
    qmlRegisterUncreatableType<InputTesterLink>("Gremlin.UI", 1, 0, "InputTesterLink",
                                                uncreatable("InputTesterLink"));
    qmlRegisterUncreatableType<OscModuleSetupLink>("Gremlin.Config", 1, 0,
                                                   "OscModuleSetupLink",
                                                   uncreatable("OscModuleSetupLink"));
    // MH-OUTDEV: `Gremlin.Device`'s one type (VJoySelector.qml).
    qmlRegisterUncreatableType<OutputModuleDevices>("Gremlin.Device", 1, 0, "OutputModuleDevices",
                                                    uncreatable("OutputModuleDevices"));
    // QML-TYPES: the three more `Gremlin.Device` types the ModelFactory makes.
    qmlRegisterUncreatableType<DeviceNames>("Gremlin.Device", 1, 0, "DeviceNames",
                                            uncreatable("DeviceNames"));
    qmlRegisterUncreatableType<OscDeviceManagementModel>("Gremlin.Device", 1, 0,
                                                         "OscDeviceManagementModel",
                                                         uncreatable("OscDeviceManagementModel"));
    qmlRegisterUncreatableType<OscBulkCapture>("Gremlin.Device", 1, 0, "OscBulkCapture",
                                               uncreatable("OscBulkCapture"));
}
