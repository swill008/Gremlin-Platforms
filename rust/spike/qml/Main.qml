import QtQuick
import Gremlin.Spike
import Gremlin.PySpike

// Uses a Rust (cxx-qt) object from QML inside a PySide6 engine.
Item {
    id: root
    property alias rustAlias: rust
    property QtObject rustObj: rust
    property int addResult: rust.add(2, 3)
    property int ctxAddResult: rustCtx.add(4, 5)
    property string counterText: "counter=" + rust.counter
    property int lastBumped: -1
    property string threadText: ""
    property bool threadOnMain: false
    property int threadSignals: 0
    property var described: []

    SpikeObject {
        id: rust
        onBumped: (value) => root.lastBumped = value
        onThreadDone: (text, onMain) => {
            root.threadText = text
            root.threadOnMain = onMain
            root.threadSignals += 1
        }
    }

    // Mixed screen: a PySide6 (Python) QML type and Rust types bound to each other.
    PyCounter { id: pyc; objectName: "pyc"; value: rust.counter }
    SpikeObject { id: rust2; counter: pyc.doubled }
    property int mixedRust2: rust2.counter

    Text { id: label; objectName: "label"; text: root.counterText }

    function bumpFromQml() { rust.bump() }
    function setFromQml(v) { rust.counter = v }
    function startThread() { rust.startThreadEmit() }
    function describeAll() {
        described = [
            rust.describeVariant(pyObj),
            rust.describeVariant({ "b": 2, "a": 1 }),
            rust.describeVariant([1, "two", 3.5]),
            rust.describeVariant("text"),
            rust.describeVariant(42),
            rust.describeVariant(rustCtx),
            rust.describeVariant(pyList),
            rust.describeVariant(pyDict),
            rust.describeMap({ "b": 2, "a": 1 }),
            rust.describeList([1, "two", 3.5]),
            rust.describeMap(pyDict),
            rust.describeList(pyList)
        ]
        return described
    }
}
