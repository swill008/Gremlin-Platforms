// SPDX-License-Identifier: GPL-3.0-only
// The Sensitivity window's Qt side (src/sensitivity_world.rs) and its model's pointer helper
// (src/sensitivity_model.rs).
#include "gremlin_ui_sensitivity.h"
#include "gremlin_ui_action_editors.h"
#include "gremlin_ui/src/sensitivity_world.cxxqt.h"
#include "gremlin_ui/src/action_editor_response_curve_bridge.cxxqt.h"
#include "gremlin_ui/src/control_layout_model.cxxqt.h"
#include "gremlin_ui/src/backend_model.cxxqt.h"
#include "gremlin_ui/src/sensitivity_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QPointer>

#include <map>

namespace {

// What Qt holds for one window model: its page and the connections made to it.
struct State {
    QPointer<QObject> layout;
    QMetaObject::Connection pane;
    QMetaObject::Connection activity;
    // The Run starting and stopping (Python: code_runner.run_control()'s runStarted and
    // runStopped), as the Backend re-announces them.
    QMetaObject::Connection started;
    QMetaObject::Connection stopped;
};

std::map<std::size_t, State>& states()
{
    static std::map<std::size_t, State> all;
    return all;
}

QObject* model_object(std::size_t model)
{
    return states().count(model) != 0 ? reinterpret_cast<QObject*>(model) : nullptr;
}

} // namespace

QObject* gremlin_ui_sensitivity_object(std::size_t address)
{
    return reinterpret_cast<QObject*>(address);
}

void gremlin_ui_sens_watch(std::size_t model, std::uint64_t handle)
{
    auto* object = reinterpret_cast<QObject*>(model);
    states()[model];
    // The signal comes from the QObject destructor: nothing of the model itself is used.
    QObject::connect(object, &QObject::destroyed, [model, handle](QObject*) {
        states().erase(model);
        gremlin_ui_sens_model_gone(handle);
    });
}

bool gremlin_ui_sens_alive(std::size_t model)
{
    return states().count(model) != 0;
}

bool gremlin_ui_sens_set_layout(std::size_t model, std::size_t layout)
{
    auto* object = model_object(model);
    if (object == nullptr) {
        return false;
    }
    auto& state = states()[model];
    QObject::disconnect(state.pane);
    state.pane = QMetaObject::Connection();
    state.layout = reinterpret_cast<QObject*>(layout);
    if (state.layout.isNull()) {
        return true;
    }
    auto* page = qobject_cast<ControlLayoutModel*>(state.layout.data());
    if (page == nullptr) {
        return false;
    }
    // Function pointers, so a wrong name fails to compile; the model is the receiver, so the
    // connection goes with it.
    state.pane = QObject::connect(page, &ControlLayoutModel::settingsHaveEditsChanged,
                                  static_cast<SensitivityWindowModel*>(object),
                                  &SensitivityWindowModel::onSettingsHaveEditsChanged);
    return static_cast<bool>(state.pane);
}

bool gremlin_ui_sens_follow_activity(std::size_t model, std::size_t owner)
{
    auto* object = model_object(model);
    if (object == nullptr || owner == 0) {
        return false;
    }
    auto& state = states()[model];
    QObject::disconnect(state.activity);
    QObject::disconnect(state.started);
    QObject::disconnect(state.stopped);
    auto* backend = qobject_cast<Backend*>(reinterpret_cast<QObject*>(owner));
    if (backend == nullptr) {
        return false;
    }
    // Function pointers, not SIGNAL()/SLOT() text: `refresh` is an invokable, not a slot (the
    // text form warned "non-slot function" each time), and a wrong name fails to compile.
    auto* window = static_cast<SensitivityWindowModel*>(object);
    state.activity =
        QObject::connect(backend, &Backend::activityChanged, window, &SensitivityWindowModel::refresh);
    // Python also refreshed on the Run's own start and stop signals, before the Backend's
    // `activityChanged`: here the Backend re-announces them as `runStartHandled` and
    // `runStopHandled` (a stop met while a start is pending is announced only by the latter).
    state.started = QObject::connect(backend, &Backend::runStartHandled, window,
                                     &SensitivityWindowModel::refresh);
    state.stopped = QObject::connect(backend, &Backend::runStopHandled, window,
                                     &SensitivityWindowModel::refresh);
    return static_cast<bool>(state.activity) && static_cast<bool>(state.started) &&
           static_cast<bool>(state.stopped);
}

QVariant gremlin_ui_sens_page_invoke(std::size_t model, const QString& name,
                                     const QList<QVariant>& args, bool& found)
{
    const auto it = states().find(model);
    if (it == states().end() || it->second.layout.isNull()) {
        found = false;
        return QVariant();
    }
    return gremlin_ui_editor_invoke(reinterpret_cast<std::size_t>(it->second.layout.data()),
                                    name, args, found);
}

QVariant gremlin_ui_sens_page_property(std::size_t model, const QString& name)
{
    const auto it = states().find(model);
    if (it == states().end() || it->second.layout.isNull()) {
        return QVariant();
    }
    return it->second.layout->property(name.toUtf8().constData());
}

QString gremlin_ui_sens_variant_text(const QVariant& value)
{
    return value.toString();
}

bool gremlin_ui_sens_wire_editor(std::size_t editor, std::size_t model, const QString& slot)
{
    auto* object = model_object(model);
    if (object == nullptr || editor == 0) {
        return false;
    }
    auto* curve = static_cast<ResponseCurveModel*>(reinterpret_cast<QObject*>(editor));
    // The model is the context: the connection goes with it.
    QObject::connect(curve, &ResponseCurveModel::edited, object, [object, slot]() {
        QMetaObject::invokeMethod(object, "onCurveEdited", Qt::DirectConnection,
                                  Q_ARG(QString, slot));
    });
    curve->property("deadzone");
    return true;
}
