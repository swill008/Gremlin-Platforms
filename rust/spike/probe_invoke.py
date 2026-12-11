"""Probe: calling Rust invokables straight from Python (shows the ::std::int32_t limit)."""
import os, sys
os.environ["QT_QPA_PLATFORM"] = "offscreen"
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # run run_spike.py once first (copies the .pyd)
from PySide6 import QtCore, QtGui
import PySide6, shiboken6
os.add_dll_directory(os.path.dirname(PySide6.__file__))
import gremlin_spike
print("rust Qt6Core:", gremlin_spike.qtcore_path())
app = QtGui.QGuiApplication([])
o = shiboken6.wrapInstance(gremlin_spike.new_object(), QtCore.QObject)
for label, fn in [
    ("invokeMethod add(int,int)", lambda: QtCore.QMetaObject.invokeMethod(o, "add", QtCore.Q_RETURN_ARG(int), QtCore.Q_ARG(int, 2), QtCore.Q_ARG(int, 3))),
    ("getattr add(2,3)", lambda: getattr(o, "add")(2, 3)),
    ("describeVariant('x') via invokeMethod", lambda: QtCore.QMetaObject.invokeMethod(o, "describeVariant", QtCore.Q_RETURN_ARG(str), QtCore.Q_ARG("QVariant", "x"))),
]:
    try:
        print(label, "->", fn())
    except Exception as e:
        print(label, "-> ERROR", type(e).__name__, e)
shiboken6.delete(o)
