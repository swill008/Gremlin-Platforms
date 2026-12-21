import os
import sys

os.environ["QT_QPA_PLATFORM"] = "offscreen"
from PySide6.QtCore import QTimer
from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine

case = sys.argv[1]
qml = {
# 1: ordinary delegate replaces the JS-array model and forceLayout() inside its own handler
"row": """
import QtQuick
Window { width: 300; height: 300; visible: true
  property var rows: ["a","b","c"]
  ListView { id: v; anchors.fill: parent; model: rows
    delegate: Rectangle { width: 300; height: 30; required property var modelData
      MouseArea { id: m; objectName: "m"; anchors.fill: parent
        onClicked: { rows = ["x","y"]; v.model = rows; v.forceLayout(); console.log("after", parent) } } } }
  Timer { interval: 50; running: true; onTriggered: { v.itemAtIndex(0).children[0].clicked(null); console.log("SURVIVED") } }
}""",
# 2: ListModel.clear() + forceLayout from a row delegate
"lm": """
import QtQuick
Window { width: 300; height: 300; visible: true
  ListModel { id: lm; ListElement { g: "A" } ListElement { g: "B" } }
  ListView { id: v; anchors.fill: parent; model: lm
    delegate: Rectangle { width: 300; height: 30
      MouseArea { anchors.fill: parent
        onClicked: { lm.clear(); lm.append({g: "C"}); v.forceLayout(); console.log("after") } } } }
  Timer { interval: 50; running: true; onTriggered: { v.itemAtIndex(0).children[0].clicked(null); console.log("SURVIVED") } }
}""",
"lm50": """
import QtQuick
Window { width: 300; height: 40; visible: true
  ListModel { id: lm; Component.onCompleted: { for (var i=0;i<60;i++) append({g: "G"+i}) } }
  ListView { id: v; anchors.fill: parent; model: lm
    delegate: Rectangle { width: 300; height: 4
      MouseArea { anchors.fill: parent
        onClicked: { lm.clear(); lm.append({g: "C"}); v.forceLayout(); console.log("after") } } } }
  Timer { interval: 50; running: true; onTriggered: { v.itemAtIndex(0).children[0].clicked(null); console.log("SURVIVED") } }
}""",
"rep": """
import QtQuick
Window { width: 300; height: 40; visible: true
  ListModel { id: lm; Component.onCompleted: { for (var i=0;i<60;i++) append({g: "G"+i}) } }
  Column { id: v; Repeater { model: lm
    delegate: Rectangle { width: 300; height: 4
      MouseArea { anchors.fill: parent
        onClicked: { lm.clear(); lm.append({g: "C"}); console.log("after") } } } } }
  Timer { interval: 50; running: true; onTriggered: { v.children[0].children[0].clicked(null); console.log("SURVIVED") } }
}""",
# 3: section delegate does the same (the Elite crash)
"section20": """
import QtQuick
Window { width: 300; height: 300; visible: true
  ListModel { id: lm; Component.onCompleted: { for (var i=0;i<20;i++) append({g: "G"+i}) } }
  property var head: null
  ListView { id: v; anchors.fill: parent; model: lm
    section.property: "g"
    section.delegate: Rectangle { width: 300; height: 10; required property string section
      Component.onCompleted: if (!head) head = ma
      MouseArea { id: ma; anchors.fill: parent
        onClicked: { lm.clear(); lm.append({g: "C"}); v.forceLayout(); console.log("after") } } }
    delegate: Rectangle { width: 300; height: 4 } }
  Timer { interval: 50; running: true; onTriggered: { head.clicked(null); console.log("SURVIVED") } }
}""",
}[case]
from PySide6.QtCore import qInstallMessageHandler

qInstallMessageHandler(lambda t, c, m: print("QT:", m, flush=True))
app = QGuiApplication(sys.argv)
e = QQmlApplicationEngine()
e.loadData(qml.encode())
QTimer.singleShot(500, app.quit)
app.exec()
print("EXIT OK", case)
