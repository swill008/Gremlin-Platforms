// SPDX-License-Identifier: GPL-3.0-only
//
// The control box dialog's binding model as the pieces see it: Treat as is held until OK
// (`ok()` writes it and removes the connections, `cancel()` drops it), `actionCount()` counts
// the connections still to go (0 while a change is pending), `refusal` is "" unless an edit
// is refused.
import QtQuick

QtObject {
    id: _model

    property string inputType: "axis"
    property string committed: "axis"
    property string pending: ""
    property int connections: 1
    property string refusal: ""
    property string note: ""
    property bool _dropping: false
    property string behavior: "axis"

    onBehaviorChanged: {
        if (!_dropping && behavior !== committed)
            pending = behavior
    }

    function actionCount() { return pending !== "" ? 0 : connections }

    function ok() {
        if (pending === "")
            return
        committed = pending
        pending = ""
        connections = 0
    }

    function cancel() {
        _dropping = true
        behavior = committed
        pending = ""
        _dropping = false
    }
}
