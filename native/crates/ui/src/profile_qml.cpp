// SPDX-License-Identifier: GPL-3.0-only
// Gremlin.Profile: registration, the factory, and direct delivery of the program's notices to
// the models (src/profile_qml_model.rs).
#include "gremlin_ui_profile_qml.h"
#include "gremlin_ui/src/profile_qml_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>
#include <QtGui/QGuiApplication>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/qqml.h>

#include <algorithm>
#include <memory>
#include <mutex>
#include <vector>

namespace {
const char* const kUri = "Gremlin.Profile";

template <typename T> void reg(const char* name, const char* why)
{
    qmlRegisterUncreatableType<T>(kUri, 1, 0, name, QString::fromLatin1(why));
}

std::mutex g_follow_lock;

std::vector<QPointer<QObject>>& followers()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}

// The parent is set through QObject (ModeHierarchyModel's own setParent(mode, parent) hides
// QObject's in that class).
QObject* adopt(QObject* made, QObject* parent)
{
    made->setParent(parent);
    return made;
}

QObject* make(const QString& name, QObject* parent)
{
    if (name == QLatin1String("ModeListModel")) return adopt(new ModeListModel(), parent);
    if (name == QLatin1String("ModeHierarchyModel")) return adopt(new ModeHierarchyModel(), parent);
    if (name == QLatin1String("StartupModeModel")) return adopt(new StartupModeModel(), parent);
    if (name == QLatin1String("ProfileSettingsModel")) return adopt(new ProfileSettingsModel(), parent);
    if (name == QLatin1String("VJoyInputOrOutputModel")) return adopt(new VJoyInputOrOutputModel(), parent);
    if (name == QLatin1String("OutputVJoyListModel")) return adopt(new OutputVJoyListModel(), parent);
    return nullptr;
}

QObject* make_any(const QString& name, QObject* parent)
{
    if (QObject* made = make(name, parent)) return made;
    if (name == QLatin1String("OutputVJoyInitialValuesModel"))
        return adopt(new OutputVJoyInitialValuesModel(), parent);
    if (name == QLatin1String("LabelValueSelectionModel"))
        return adopt(new LabelValueSelectionModel(), parent);
    if (name == QLatin1String("VirtualButtonModel")) return adopt(new VirtualButtonModel(), parent);
    if (name == QLatin1String("HatDirectionModel")) return adopt(new HatDirectionModel(), parent);
    if (name == QLatin1String("InputItemModel")) return adopt(new InputItemModel(), parent);
    if (name == QLatin1String("InputItemBindingModel")) return adopt(new InputItemBindingModel(), parent);
    if (name == QLatin1String("ActionModel")) return adopt(new ActionModel(), parent);
    return nullptr;
}
} // namespace

void gremlin_ui_profile_register_types()
{
    static std::once_flag once;
    std::call_once(once, [] {
        const char* factory = "made by ModelFactory: ModelFactory.create(\"<type>\", parent, {...})";
        const char* program = "made by the program, not in QML";
        reg<ActionModel>("ActionModel", program);
        reg<HatDirectionModel>("HatDirectionModel", program);
        reg<InputItemBindingModel>("InputItemBindingModel", program);
        reg<InputItemModel>("InputItemModel", program);
        reg<LabelValueSelectionModel>("LabelValueSelectionModel", program);
        reg<ModeHierarchyModel>("ModeHierarchyModel", factory);
        reg<ModeListModel>("ModeListModel", factory);
        reg<OutputVJoyInitialValuesModel>("OutputVJoyInitialValuesModel", program);
        reg<OutputVJoyListModel>("OutputVJoyListModel", factory);
        reg<ProfileSettingsModel>("ProfileSettingsModel", factory);
        reg<StartupModeModel>("StartupModeModel", factory);
        reg<VJoyInputOrOutputModel>("VJoyInputOrOutputModel", factory);
        reg<VirtualButtonModel>("VirtualButtonModel", program);
    });
}

QObject* gremlin_ui_profile_make(const QString& name, const QObject& parent)
{
    return make(name, const_cast<QObject*>(&parent));
}

std::size_t gremlin_ui_profile_make_at(const QString& name, std::size_t parent)
{
    QObject* made = make_any(name, reinterpret_cast<QObject*>(parent));
    return reinterpret_cast<std::size_t>(made);
}

QVariant gremlin_ui_profile_object(std::size_t address)
{
    return QVariant::fromValue(reinterpret_cast<QObject*>(address));
}

std::size_t gremlin_ui_profile_address(const QVariant& value)
{
    return reinterpret_cast<std::size_t>(value.value<QObject*>());
}

void gremlin_ui_profile_follow_object(const QObject* model)
{
    std::lock_guard<std::mutex> hold(g_follow_lock);
    followers().push_back(QPointer<QObject>(const_cast<QObject*>(model)));
}

bool gremlin_ui_profile_notice(const QString& name, std::int32_t index)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr) {
        return false;
    }
    if (QThread::currentThread() != app->thread()) {
        QMetaObject::invokeMethod(
            app, [name, index] { gremlin_ui_profile_notice(name, index); }, Qt::QueuedConnection);
        return true;
    }
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_follow_lock);
        auto& list = followers();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const QPointer<QObject>& p) { return p.isNull(); }),
                   list.end());
        copy = list;
    }
    // Creation order, as the Python models' connections to the signal hub were made.
    for (const auto& entry : copy) {
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, "_onProfileNotice", Qt::DirectConnection,
                                      Q_ARG(QString, name), Q_ARG(int, index));
        }
    }
    return true;
}

QString gremlin_ui_profile_qml_check(const QString& qml, const QStringList& names,
                                    const QList<QVariant>& objects)
{
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr) {
        return QStringLiteral("refused: no application");
    }
    const QString platform = QGuiApplication::platformName();
    if (platform != QLatin1String("offscreen")) {
        return QStringLiteral("refused: ") + platform;
    }
    QQmlEngine engine;
    for (qsizetype i = 0; i < names.size() && i < objects.size(); ++i) {
        engine.rootContext()->setContextProperty(names.at(i), objects.at(i));
    }
    QQmlComponent component(&engine);
    component.setData(qml.toUtf8(), QUrl(QStringLiteral("qrc:/profile_qml_check.qml")));
    if (component.isError()) {
        return QStringLiteral("error: ") + component.errorString();
    }
    std::unique_ptr<QObject> root(component.create());
    if (!root) {
        return QStringLiteral("error: ") + component.errorString();
    }
    return root->property("result").toString();
}
