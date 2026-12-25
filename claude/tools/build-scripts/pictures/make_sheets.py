# Side-by-side sheets: left = approved picture, right = built shot, one PNG per pair.
# Usage: python make_sheets.py pairs.json outdir     (pairs: [[approved.png, shot.png, name(, {needs, note})], ...])
# 2026-12-24 PICFIX: a 4th item (a dict) is allowed and ignored here (piccmp_verdict.py reads it).
# Needs PySide6 (poetry venv). Offscreen, no window.
import json, os, sys
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtGui import QGuiApplication, QImage, QPainter, QColor
app = QGuiApplication([])
pairs, out = json.load(open(sys.argv[1])), sys.argv[2]
os.makedirs(out, exist_ok=True)
for entry in pairs:
    a, b, name = entry[0], entry[1], entry[2]
    A, B = (QImage(a) if a else QImage(1, 1, QImage.Format_RGB32)), QImage(b)   # a = null: screenshot only
    if (a and A.isNull()) or B.isNull():
        print("MISSING", name, a, b); continue
    h = max(A.height(), B.height()); w = A.width() + B.width() + 30
    S = QImage(w, h, QImage.Format_RGB32); S.fill(QColor("#888"))
    p = QPainter(S); p.drawImage(0, 0, A); p.drawImage(A.width() + 30, 0, B); p.end()
    S.save(os.path.join(out, name + "-sheet.png")); print("ok", name, A.size().toTuple(), B.size().toTuple())
