// Small C++ helpers the spike needs that cxx-qt-lib does not bind.
#include <QtCore/QCoreApplication>
#include <QtCore/QThread>
#include <QtCore/QVariant>
#include <QtCore/QMetaObject>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <windows.h>
#include <cstring>

#include "gremlin_spike/src/spike.cxxqt.h"

static size_t copy_out(const QByteArray& s, unsigned char* out, size_t len)
{
    size_t n = static_cast<size_t>(s.size());
    if (n > len) n = len;
    std::memcpy(out, s.constData(), n);
    return n;
}

extern "C" {

bool spike_on_qt_main_thread()
{
    auto* app = QCoreApplication::instance();
    return app != nullptr && QThread::currentThread() == app->thread();
}

size_t spike_qt_version(unsigned char* out, size_t len)
{
    return copy_out(QByteArray(qVersion()), out, len);
}

// Path of the Qt6Core.dll this extension's code is actually bound to.
size_t spike_qtcore_path(unsigned char* out, size_t len)
{
    HMODULE mod = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                           GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                       reinterpret_cast<LPCWSTR>(&qVersion), &mod);
    wchar_t path[1024] = {0};
    GetModuleFileNameW(mod, path, 1024);
    return copy_out(QString::fromWCharArray(path).toUtf8(), out, len);
}

size_t spike_variant_describe(const void* value, unsigned char* out, size_t len)
{
    const QVariant& v = *static_cast<const QVariant*>(value);
    QByteArray s = QByteArray(v.typeName() ? v.typeName() : "invalid");
    if (QObject* obj = v.value<QObject*>()) {
        s += " class=" + QByteArray(obj->metaObject()->className());
        s += " objectName=" + obj->objectName().toUtf8();
        s += " pyValue=" + obj->property("pyValue").toString().toUtf8();
    } else {
        s += " value=" + v.toString().toUtf8();
        if (v.metaType().id() == QMetaType::QVariantMap)
            s += " keys=" + v.toMap().keys().join(",").toUtf8();
        if (v.metaType().id() == QMetaType::QVariantList)
            s += " len=" + QByteArray::number(v.toList().size());
    }
    return copy_out(s, out, len);
}

void* spike_new_object()
{
    return static_cast<QObject*>(new SpikeObject());
}

// engine: the QQmlApplicationEngine* that PySide6 made (shiboken6.getCppPointer).
bool spike_set_context_property(void* engine, const char* name, void* obj)
{
    auto* e = static_cast<QQmlApplicationEngine*>(engine);
    if (!e) return false;
    e->rootContext()->setContextProperty(QString::fromUtf8(name),
                                         static_cast<QObject*>(obj));
    return true;
}

// A Python-made QObject passed in by pointer.
size_t spike_qobject_info(void* obj, unsigned char* out, size_t len)
{
    auto* o = static_cast<QObject*>(obj);
    QByteArray s = QByteArray(o->metaObject()->className()) + " objectName=" +
                   o->objectName().toUtf8() + " pyValue=" +
                   o->property("pyValue").toString().toUtf8();
    // Set a property from the C++/Rust side so Python can read it back.
    o->setProperty("fromRust", QStringLiteral("hello from rust"));
    return copy_out(s, out, len);
}

int spike_qml_type_id(const char* uri, const char* name)
{
    return qmlTypeId(uri, 1, 0, name);
}

}
