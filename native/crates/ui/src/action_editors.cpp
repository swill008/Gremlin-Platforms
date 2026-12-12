// SPDX-License-Identifier: GPL-3.0-only
// Factory and pointer helpers for the action editor models (src/action_editor_models.rs).
#include "gremlin_ui_action_editors.h"
#include "gremlin_ui/src/action_editor_models.cxxqt.h"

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
    if (tag == QStringLiteral("response-curve")) {
        return made<ResponseCurveModel>(handle, parent);
    }
    return 0;
}

QVariant gremlin_ui_editor_object_variant(std::size_t address)
{
    return QVariant::fromValue(reinterpret_cast<QObject*>(address));
}

void gremlin_ui_editor_emit(std::size_t address, const QString& name)
{
    QMetaObject::invokeMethod(reinterpret_cast<QObject*>(address), name.toUtf8().constData(),
                              Qt::DirectConnection);
}

void gremlin_ui_editor_emit_double(std::size_t address, const QString& name, double value)
{
    QMetaObject::invokeMethod(reinterpret_cast<QObject*>(address), name.toUtf8().constData(),
                              Qt::DirectConnection, Q_ARG(double, value));
}
