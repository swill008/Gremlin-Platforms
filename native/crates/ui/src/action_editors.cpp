// SPDX-License-Identifier: GPL-3.0-only
// Factory and pointer helpers for the action editor models (src/action_editor_models.rs).
#include "gremlin_ui_action_editors.h"
#include "gremlin_ui/src/action_editor_models.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/response_curve.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/condition_model.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/reference_model.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/group_b.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/simple_editors.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/effect_editors.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/map_editors.cxxqt.h"
#include "gremlin_ui/src/action_editor_models/macro_editor/bridge.cxxqt.h"

#include <QtCore/QPointer>
#include <QtCore/QMetaMethod>
#include <QtCore/QTimer>

#include <vector>

namespace {

template <typename Model>
std::size_t made(std::uint64_t handle, std::size_t parent)
{
    auto* model = new Model();
    // Qt frees it with its parent, as a Python model with a parent was freed.
    model->setParent(reinterpret_cast<QObject*>(parent));
    const auto address = reinterpret_cast<std::size_t>(static_cast<QObject*>(model));
    model->setHandle(handle, address);
    return address;
}

} // namespace

std::size_t gremlin_ui_new_action_editor(const QString& tag, std::uint64_t handle,
                                         std::size_t parent)
{
    // BEGIN FACTORY
    if (tag == QStringLiteral("response-curve")) {
        return made<ResponseCurveModel>(handle, parent);
    }
    if (tag == QStringLiteral("axis-delta")) {
        return made<AxisDeltaModel>(handle, parent);
    }
    if (tag == QStringLiteral("smart-toggle")) {
        return made<SmartToggleModel>(handle, parent);
    }
    if (tag == QStringLiteral("load-profile")) {
        return made<LoadProfileModel>(handle, parent);
    }
    if (tag == QStringLiteral("description")) {
        return made<DescriptionModel>(handle, parent);
    }
    if (tag == QStringLiteral("pause-resume")) {
        return made<PauseResumeModel>(handle, parent);
    }
    if (tag == QStringLiteral("split-axis")) {
        return made<SplitAxisModel>(handle, parent);
    }
    if (tag == QStringLiteral("double-tap")) {
        return made<DoubleTapModel>(handle, parent);
    }
    if (tag == QStringLiteral("tempo")) {
        return made<TempoModel>(handle, parent);
    }
    if (tag == QStringLiteral("play-sound")) {
        return made<PlaySoundModel>(handle, parent);
    }
    if (tag == QStringLiteral("run-command")) {
        return made<RunCommandModel>(handle, parent);
    }
    if (tag == QStringLiteral("text-to-speech")) {
        return made<TextToSpeechModel>(handle, parent);
    }
    if (tag == QStringLiteral("root")) {
        return made<RootModel>(handle, parent);
    }
    if (tag == QStringLiteral("map-to-vjoy")) {
        return made<MapToVjoyModel>(handle, parent);
    }
    if (tag == QStringLiteral("axis-sensitivity")) {
        return made<AxisSensitivityModel>(handle, parent);
    }
    if (tag == QStringLiteral("change-mode")) {
        return made<ChangeModeModel>(handle, parent);
    }
    if (tag == QStringLiteral("hat-buttons")) {
        return made<HatButtonsModel>(handle, parent);
    }
    if (tag == QStringLiteral("chain")) {
        return made<ChainModel>(handle, parent);
    }
    if (tag == QStringLiteral("map-to-xbox")) {
        return made<MapToXboxModel>(handle, parent);
    }
    if (tag == QStringLiteral("map-to-mouse")) {
        return made<MapToMouseModel>(handle, parent);
    }
    if (tag == QStringLiteral("map-to-keyboard")) {
        return made<MapToKeyboardModel>(handle, parent);
    }
    if (tag == QStringLiteral("send-osc")) {
        return made<SendOscModel>(handle, parent);
    }
    if (tag == QStringLiteral("merge-axis")) {
        return made<MergeAxisModel>(handle, parent);
    }
    if (tag == QStringLiteral("dual-axis-deadzone")) {
        return made<DualAxisDeadzoneModel>(handle, parent);
    }
    if (tag == QStringLiteral("macro")) {
        return made<MacroModel>(handle, parent);
    }
    if (tag == QStringLiteral("map-to-logical-device")) {
        return made<MapToLogicalDeviceModel>(handle, parent);
    }
    if (tag == QStringLiteral("reference")) {
        return made<ReferenceModel>(handle, parent);
    }
    if (tag == QStringLiteral("condition")) {
        return made<ConditionModel>(handle, parent);
    }
    // END FACTORY
    // An action of a type this program doesn't have (`UnknownActionData.tag`).
    if (tag == QStringLiteral("unknown")) {
        return made<UnknownActionModel>(handle, parent);
    }
    return 0;
}

QVariant gremlin_ui_editor_object_variant(std::size_t address)
{
    return QVariant::fromValue(reinterpret_cast<QObject*>(address));
}

std::size_t gremlin_ui_editor_variant_object(const QVariant& value)
{
    return reinterpret_cast<std::size_t>(qvariant_cast<QObject*>(value));
}

void gremlin_ui_editor_emit(std::size_t address, const QString& name)
{
    auto* object = reinterpret_cast<QObject*>(address);
    // "<child>.<signal>": a signal of the editor's child object of that name (Map to
    // Logical Device's picker, made by Python).
    const qsizetype dot = name.indexOf(QLatin1Char('.'));
    if (dot > 0) {
        auto* child = object->findChild<QObject*>(name.left(dot), Qt::FindDirectChildrenOnly);
        if (child != nullptr) {
            QMetaObject::invokeMethod(child, name.mid(dot + 1).toUtf8().constData(),
                                      Qt::DirectConnection);
        }
        return;
    }
    QMetaObject::invokeMethod(object, name.toUtf8().constData(), Qt::DirectConnection);
}

void gremlin_ui_editor_delete_later(std::size_t address)
{
    if (address != 0) {
        reinterpret_cast<QObject*>(address)->deleteLater();
    }
}

void gremlin_ui_editor_emit_double(std::size_t address, const QString& name, double value)
{
    QMetaObject::invokeMethod(reinterpret_cast<QObject*>(address), name.toUtf8().constData(),
                              Qt::DirectConnection, Q_ARG(double, value));
}

namespace {

template <typename Model>
std::size_t made_ref(std::size_t parent, std::uint64_t handle, std::int64_t key)
{
    auto* model = new Model();
    model->setParent(reinterpret_cast<QObject*>(parent));
    model->setRef(handle, key);
    return reinterpret_cast<std::size_t>(static_cast<QObject*>(model));
}

} // namespace

std::size_t gremlin_ui_new_cond_editor(std::int32_t kind, std::size_t parent,
                                       std::uint64_t handle, std::int64_t key)
{
    switch (kind) {
    case 0:
        return made_ref<JoystickConditionModel>(parent, handle, key);
    case 1:
        return made_ref<KeyboardConditionModel>(parent, handle, key);
    case 2:
        return made_ref<CurrentInputConditionModel>(parent, handle, key);
    case 3:
        return made_ref<VJoyConditionModel>(parent, handle, key);
    case 4:
        return made_ref<LogicalDeviceConditionModel>(parent, handle, key);
    default:
        return 0;
    }
}

std::size_t gremlin_ui_new_cmp_editor(std::int32_t kind, std::size_t parent,
                                      std::uint64_t handle, std::int64_t key)
{
    switch (kind) {
    case 0:
        return made_ref<RangeComparatorModel>(parent, handle, key);
    case 1:
        return made_ref<PressedComparatorModel>(parent, handle, key);
    case 2:
        return made_ref<DirectionComparatorModel>(parent, handle, key);
    default:
        return 0;
    }
}

std::size_t gremlin_ui_new_cond_hat(std::size_t parent, std::uint64_t handle, std::int64_t key)
{
    return made_ref<HatDirections>(parent, handle, key);
}

void gremlin_ui_editor_emit_variant(std::size_t address, const QString& name,
                                 const QVariant& value)
{
    QMetaObject::invokeMethod(reinterpret_cast<QObject*>(address), name.toUtf8().constData(),
                              Qt::DirectConnection, Q_ARG(QVariant, value));
}

std::size_t gremlin_ui_new_rc_deadzone(std::size_t parent, std::uint64_t handle)
{
    auto* deadzone = new Deadzone();
    deadzone->setParent(reinterpret_cast<QObject*>(parent));
    deadzone->setHandle(handle);
    return reinterpret_cast<std::size_t>(static_cast<QObject*>(deadzone));
}

std::size_t gremlin_ui_new_rc_point(std::size_t parent, std::uint64_t handle, std::uint64_t id)
{
    auto* point = new ControlPoint();
    point->setParent(reinterpret_cast<QObject*>(parent));
    point->setPoint(handle, id);
    return reinterpret_cast<std::size_t>(static_cast<QObject*>(point));
}

void gremlin_ui_editor_later(std::size_t address, std::int32_t ms, const QString& name)
{
    auto* object = reinterpret_cast<QObject*>(address);
    const QByteArray method = name.toUtf8();
    // The object is the timer's context: nothing runs once it is gone.
    QTimer::singleShot(ms, object, [object, method]() {
        QMetaObject::invokeMethod(object, method.constData(), Qt::DirectConnection);
    });
}

QVariant gremlin_ui_editor_invoke(std::size_t address, const QString& name,
                                  const QList<QVariant>& args, bool& found)
{
    // By the method's own parameter types (cxx-qt names an i32 `::std::int32_t`, which a
    // call by signature text never matches; QML calls by type too).
    auto* object = reinterpret_cast<QObject*>(address);
    const QMetaObject* meta = object->metaObject();
    const QByteArray wanted = name.toUtf8();
    for (int i = meta->methodOffset(); i < meta->methodCount(); ++i) {
        const QMetaMethod method = meta->method(i);
        if (method.methodType() == QMetaMethod::Signal || method.name() != wanted
            || method.parameterCount() != args.size()) {
            continue;
        }
        QList<QVariant> values = args;
        std::vector<void*> argv(static_cast<std::size_t>(args.size()) + 1, nullptr);
        const QMetaType returns = method.returnMetaType();
        QVariant result;
        if (returns.isValid() && returns.id() != QMetaType::Void) {
            result = QVariant(returns);
            argv[0] = result.data();
        }
        for (int j = 0; j < values.size(); ++j) {
            const QMetaType type = method.parameterMetaType(j);
            if (type.id() == QMetaType::QVariant) {
                argv[static_cast<std::size_t>(j) + 1] = &values[j];
            } else {
                values[j].convert(type);
                argv[static_cast<std::size_t>(j) + 1] = values[j].data();
            }
        }
        QMetaObject::metacall(object, QMetaObject::InvokeMetaMethod, method.methodIndex(),
                              argv.data());
        found = true;
        return result;
    }
    found = false;
    return QVariant();
}

std::int32_t gremlin_ui_editor_int_property(std::size_t address, const QString& name)
{
    auto* object = reinterpret_cast<QObject*>(address);
    const QVariant value = object->property(name.toUtf8().constData());
    return value.isValid() ? value.toInt() : -1;
}

std::size_t gremlin_ui_new_macro_list(std::size_t parent, std::uint64_t handle)
{
    auto* list = new MacroStepList();
    list->setParent(reinterpret_cast<QObject*>(parent));
    const auto address = reinterpret_cast<std::size_t>(static_cast<QObject*>(list));
    list->setList(handle, address);
    return address;
}

std::size_t gremlin_ui_new_macro_step(std::size_t parent, std::uint64_t handle, std::uint64_t key,
                                      const QString& tag)
{
    auto* step = new MacroStep();
    step->setParent(reinterpret_cast<QObject*>(parent));
    const auto address = reinterpret_cast<std::size_t>(static_cast<QObject*>(step));
    step->setStep(handle, address, key, tag);
    return address;
}
