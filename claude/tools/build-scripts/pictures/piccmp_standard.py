# Picture STANDARD for the picture compare (PICFIX2, 2026-12-24). Scratch only, never the repo.
# The user, 2026-12-24 ~18:35: "the current images of the program will be the standard. the program has changed alot
# since then. so lets update the tests to accpet the current images." Question 50 a ("agreed" ~18:40): "the install
# pauses and you get a side-by-side of each difference, with live areas masked; what you accept becomes the new
# standard; what you reject goes on the fix list." Question 48: the standard is the program's own screens, taken from
# the trial 9 build and accepted by the user after the live check.
#
# Usage: python piccmp_standard.py [--std DIR] <command> ...     (DIR: $PICCMP_STANDARD or E:/RustBuild/picture-standard)
#   take    --run OUT --mode MODE [--since EPOCH] [--build NAME] [--verdict V] [--ids a b ...]
#           copy the run's fresh shots (OUT/*.png) into a new CANDIDATE set DIR/candidates/<mode>-<run>/ with
#           candidate.json and one contact sheet per window group (sheets/<group>-contact.png). Never deletes.
#   accept  <ids|all> --words "<the user's words>" [--by user] [--mode MODE] [--set NAME] [--force]
#           promote candidates into the standard (DIR/<mode>/<id>.png; a replaced standard shot is kept in
#           DIR/<mode>/replaced/), recording the words, who and when in DIR/standard.json. Refuses candidates of a
#           FAIL run unless --force.
#   reject  <ids> --words "<the user's words>" [--mode MODE] [--set NAME] [--fix-list PATH]
#           write each id with its side-by-side path to the fix list (E:/RustBuild/tmp/check-stage1/PICTURE-REJECTS.md).
#   compare --run OUT --mode MODE --since EPOCH [--build NAME]   (piccmp_verdict.py calls compare_run() itself)
#   status  [--mode MODE]
# Compare: every standard shot of the mode against OUT/<id>.png after masking live areas (masks.json beside this file,
# or DIR/masks.json if present), with a small tolerance for anti-aliasing. A difference makes OUT/diffs/<id>-diff.png
# (standard LEFT, new RIGHT, changed regions outlined red, masks outlined blue). Statuses: same, masked-only (the only
# differences were inside masks), DIFF, NEW (a shot the standard does not have), MISSING (a standard shot this run did
# not write: the verdict counts it as FAIL). DIFF and NEW shots go into a candidate set so accept/reject work on them.
import argparse
import fnmatch
import json
import os
import shutil
import sys
import time

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.setdefault("QT_QPA_FONTDIR", "C:/Windows/Fonts")   # offscreen has no fonts of its own (labels were boxes)
from PySide6.QtCore import QRect, Qt  # noqa: E402
from PySide6.QtGui import QColor, QFont, QFontDatabase, QGuiApplication, QImage, QPainter, QPen  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_STD = os.environ.get("PICCMP_STANDARD", "E:/RustBuild/picture-standard")
FIX_LIST = "E:/RustBuild/tmp/check-stage1/PICTURE-REJECTS.md"
CELL = 16          # region cells, pixels
_app = None
_family = ""


def _qt():
    global _app, _family
    if _app is None:
        _app = QGuiApplication.instance() or QGuiApplication([])
        assert QGuiApplication.platformName() == "offscreen", QGuiApplication.platformName()
        for f in ("C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"):   # read only
            fid = QFontDatabase.addApplicationFont(f) if os.path.isfile(f) else -1
            if fid >= 0 and QFontDatabase.applicationFontFamilies(fid):
                _family = QFontDatabase.applicationFontFamilies(fid)[0]
                break
    return _app


def now():
    return time.strftime("%Y-%m-%d %H:%M")


def jload(path, default):
    if os.path.isfile(path):
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    return default


def jsave(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=1, ensure_ascii=False)
    os.replace(tmp, path)


# ---------- shots, windows, groups ----------

def run_shots(out, since=None):
    """{id: path} of the PNG shots in OUT's root written in this run (mtime >= since, not empty)."""
    shots = {}
    for name in sorted(os.listdir(out)):
        p = os.path.join(out, name)
        if not name.lower().endswith(".png") or not os.path.isfile(p) or os.path.getsize(p) == 0:
            continue
        if since is not None and os.path.getmtime(p) < since:
            continue
        shots[name[:-4]] = p
    return shots


def window_of(shot_png):
    j = shot_png[:-4] + ".json"
    try:
        return str(jload(j, {}).get("title") or "")
    except (OSError, ValueError):
        return ""


def group_of(window, sid):
    if not window:
        return sid.split("-")[0]
    first = window.split(" - ")[0].strip()
    if first.lower().endswith(".xml") or first == "Untitled":
        return "Main window"
    return first


def size_of(png):
    _qt()
    img = QImage(png)
    return [img.width(), img.height()]


# ---------- standard.json ----------

def std_json(std):
    return jload(os.path.join(std, "standard.json"), {"version": 1, "about": "Picture standard (PICFIX2 2026-12-24): "
                 "the program's own screens accepted by the user. Shots in <mode>/<id>.png.", "modes": {}})


def std_shots(std, mode):
    return std_json(std).get("modes", {}).get(mode, {})


# ---------- masks ----------

def masks_file(std):
    p = os.path.join(std, "masks.json")
    return p if os.path.isfile(p) else os.path.join(HERE, "masks.json")


def load_masks(std):
    return jload(masks_file(std), {"tolerance": {"channel": 40, "pixels": 25}, "masks": []})


def rects_for(masks, sid, w, h):
    out = []
    for m in masks.get("masks", []):
        if not any(fnmatch.fnmatchcase(sid, pat) for pat in m.get("ids", [])):
            continue
        for x, y, rw, rh in m.get("rects", []):
            x0 = x + w if x < 0 else x
            y0 = y + h if y < 0 else y
            x1 = w if rw <= 0 else x0 + rw
            y1 = h if rh <= 0 else y0 + rh
            x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w, x1), min(h, y1)
            if x1 > x0 and y1 > y0:
                out.append((x0, y0, x1, y1))
    return out


# ---------- pixel compare ----------

def _rgb32(path):
    img = QImage(path)
    if img.isNull():
        return None
    return img.convertToFormat(QImage.Format.Format_RGB32)


def diff_map(a, b, tol):
    """bytearray W*H, 1 where a channel differs by more than tol (a, b same size, Format_RGB32)."""
    d = QImage(a)
    p = QPainter(d)
    p.setCompositionMode(QPainter.CompositionMode.CompositionMode_Difference)
    p.drawImage(0, 0, b)
    p.end()
    w, h = d.width(), d.height()
    bpl = d.bytesPerLine()
    raw = bytes(d.constBits())[: bpl * h]
    if bpl != 4 * w:
        raw = b"".join(raw[y * bpl: y * bpl + 4 * w] for y in range(h))
    table = bytes(0 if v <= tol else 1 for v in range(256))
    n = w * h
    m = 0
    for ch in (0, 1, 2):                       # B, G, R (alpha byte 3 ignored)
        m |= int.from_bytes(raw[ch::4].translate(table), "big")
    return bytearray(m.to_bytes(n, "big"))


def regions(mp, w, h, gap=1):
    """Bounding boxes (x0, y0, x1, y1, pixels) of groups of CELLxCELL cells that hold a differing pixel."""
    cells = {}
    for y in range(h):
        row0 = y * w
        if mp.find(1, row0, row0 + w) < 0:
            continue
        cy = y // CELL
        for cx in range(0, w, CELL):
            e = min(row0 + cx + CELL, row0 + w)
            cnt = mp.count(1, row0 + cx, e) if mp.find(1, row0 + cx, e) >= 0 else 0
            if cnt:
                k = (cx // CELL, cy)
                cells[k] = cells.get(k, 0) + cnt
    seen, boxes = set(), []
    for start in cells:
        if start in seen:
            continue
        stack, seen_here = [start], []
        seen.add(start)
        while stack:
            c = stack.pop()
            seen_here.append(c)
            for dx in range(-gap, gap + 1):
                for dy in range(-gap, gap + 1):
                    nb = (c[0] + dx, c[1] + dy)
                    if nb in cells and nb not in seen:
                        seen.add(nb)
                        stack.append(nb)
        xs = [c[0] for c in seen_here]
        ys = [c[1] for c in seen_here]
        boxes.append((min(xs) * CELL, min(ys) * CELL, min(w, (max(xs) + 1) * CELL), min(h, (max(ys) + 1) * CELL),
                      sum(cells[c] for c in seen_here)))
    return sorted(boxes, key=lambda b: (b[1], b[0]))


def compare_pair(std_png, new_png, sid, masks):
    """Return dict: status same|masked-only|DIFF, sizes, pixel counts, regions, mask rects."""
    tol = masks.get("tolerance", {})
    ch_tol, px_tol = int(tol.get("channel", 40)), int(tol.get("pixels", 25))
    _qt()
    a, b = _rgb32(std_png), _rgb32(new_png)
    if a is None or b is None:
        return {"status": "DIFF", "why": "unreadable image", "regions": [], "masks": []}
    if a.size() != b.size():
        return {"status": "DIFF", "why": f"size changed {a.width()}x{a.height()} -> {b.width()}x{b.height()}",
                "regions": [], "masks": [], "size_std": [a.width(), a.height()], "size_new": [b.width(), b.height()]}
    w, h = a.width(), a.height()
    mp = diff_map(a, b, ch_tol)
    raw = mp.count(1)
    mrects = rects_for(masks, sid, w, h)
    for x0, y0, x1, y1 in mrects:
        z = bytes(x1 - x0)
        for y in range(y0, y1):
            mp[y * w + x0: y * w + x1] = z
    left = mp.count(1)
    res = {"pixels_raw": raw, "pixels": left, "masks": mrects, "size": [w, h], "tolerance": [ch_tol, px_tol]}
    if left <= px_tol:
        res["status"] = "same" if raw <= px_tol else "masked-only"
        res["regions"] = []
    else:
        res["status"] = "DIFF"
        res["regions"] = regions(mp, w, h)
        res["why"] = f"{left} pixels differ outside masks in {len(res['regions'])} region(s)"
    return res


# ---------- drawing ----------

def _font(px):
    f = QFont(_family) if _family else QFont()
    f.setPixelSize(px)
    return f


def side_by_side(std_png, new_png, res, out_png, title_l, title_r):
    _qt()
    a, b = QImage(std_png), QImage(new_png)
    head, gap = 44, 30
    w = a.width() + b.width() + gap
    h = max(a.height(), b.height()) + head
    s = QImage(w, h, QImage.Format.Format_RGB32)
    s.fill(QColor("#888"))
    p = QPainter(s)
    p.drawImage(0, head, a)
    p.drawImage(a.width() + gap, head, b)
    p.setFont(_font(22))
    p.setPen(QColor("#000"))
    p.drawText(QRect(6, 0, a.width() - 12, head), int(Qt.AlignmentFlag.AlignVCenter), title_l)
    p.drawText(QRect(a.width() + gap + 6, 0, b.width() - 12, head), int(Qt.AlignmentFlag.AlignVCenter), title_r)
    for ox in (0, a.width() + gap):
        p.setPen(QPen(QColor(40, 110, 255), 1, Qt.PenStyle.DashLine))
        for x0, y0, x1, y1 in res.get("masks", []):
            p.drawRect(ox + x0, head + y0, x1 - x0 - 1, y1 - y0 - 1)
        p.setPen(QPen(QColor(230, 0, 0), 3))
        for x0, y0, x1, y1, _n in res.get("regions", []):
            p.drawRect(ox + x0 - 3, head + y0 - 3, x1 - x0 + 5, y1 - y0 + 5)
    p.end()
    os.makedirs(os.path.dirname(out_png), exist_ok=True)
    s.save(out_png)
    return out_png.replace("\\", "/")


def contact_sheets(items, sheets_dir, header):
    """items: [(id, png, group)] -> one <group>-contact.png per group (thumbnails 500 px wide, 3 per row)."""
    _qt()
    os.makedirs(sheets_dir, exist_ok=True)
    groups = {}
    for sid, png, grp in items:
        groups.setdefault(grp, []).append((sid, png))
    made = []
    tw, cols, lab, pad, scale = 600, 3, 30, 14, 0.3   # one scale for all: a narrow shot stays narrow
    for grp, lst in sorted(groups.items()):
        thumbs = []
        for sid, png in lst:
            img = QImage(png)
            if img.isNull():
                continue
            t = img.scaledToWidth(min(tw, max(1, int(img.width() * scale))), Qt.TransformationMode.SmoothTransformation)
            thumbs.append((sid, t, img.width(), img.height()))
        if not thumbs:
            continue
        rows = [thumbs[i:i + cols] for i in range(0, len(thumbs), cols)]
        rh = [max(t[1].height() for t in r) + lab + pad for r in rows]
        W, H = cols * (tw + pad) + pad, 50 + sum(rh)
        s = QImage(W, H, QImage.Format.Format_RGB32)
        s.fill(QColor("#ddd"))
        p = QPainter(s)
        p.setPen(QColor("#000"))
        p.setFont(_font(24))
        p.drawText(QRect(pad, 0, W - 2 * pad, 50), int(Qt.AlignmentFlag.AlignVCenter), f"{grp}  ({len(thumbs)})  {header}")
        p.setFont(_font(17))
        y = 50
        for r, hh in zip(rows, rh):
            for i, (sid, t, ow, oh) in enumerate(r):
                x = pad + i * (tw + pad)
                p.drawText(QRect(x, y, tw, lab), int(Qt.AlignmentFlag.AlignVCenter), f"{sid}  {ow}x{oh}")
                p.drawImage(x, y + lab, t)
            y += hh
        p.end()
        safe = "".join(ch if ch.isalnum() or ch in "-_ " else "_" for ch in grp).strip().replace(" ", "-")
        path = os.path.join(sheets_dir, f"{safe}-contact.png").replace("\\", "/")
        s.save(path)
        made.append(path)
    return made


# ---------- candidates ----------

def latest_set(std, mode):
    p = os.path.join(std, "candidates", f"latest-{mode}.txt")
    return open(p, encoding="utf-8").read().strip() if os.path.isfile(p) else ""


def take(std, out, mode, since=None, build="", verdict="", ids=None, diffs=None, compare=None):
    """Copy the run's fresh shots (or only `ids`) into a new candidate set; returns (set_dir, candidate dict)."""
    shots = run_shots(out, since)
    if ids is not None:
        shots = {k: v for k, v in shots.items() if k in set(ids)}
    stamp = time.strftime("%H%M%S", time.localtime(since if since else time.time()))   # tour's OUT is reused
    name = f"{mode}-{os.path.basename(os.path.normpath(out))}-{stamp}"
    cdir = os.path.join(std, "candidates", name).replace("\\", "/")
    os.makedirs(cdir, exist_ok=True)
    cand = {"mode": mode, "run": out, "build": build, "run_verdict": verdict, "taken_at": now(), "shots": {}}
    items = []
    for sid, png in shots.items():
        dst = os.path.join(cdir, sid + ".png")
        shutil.copy2(png, dst)
        js = png[:-4] + ".json"
        if os.path.isfile(js):
            shutil.copy2(js, os.path.join(cdir, sid + ".json"))
        win = window_of(png)
        grp = group_of(win, sid)
        e = {"file": dst, "window": win, "group": grp, "size": size_of(png), "status": "candidate"}
        if diffs and sid in diffs:
            e["side_by_side"] = diffs[sid]
        if compare and sid in compare:
            e["compare"] = compare[sid]
        cand["shots"][sid] = e
        items.append((sid, dst, grp))
    cand["sheets"] = contact_sheets(items, os.path.join(cdir, "sheets"), f"candidates {name} ({build or '-'})")
    jsave(os.path.join(cdir, "candidate.json"), cand)
    with open(os.path.join(std, "candidates", f"latest-{mode}.txt"), "w", encoding="utf-8") as f:
        f.write(name + "\n")
    return cdir, cand


def _pick(cand, ids):
    if ids == ["all"]:
        return list(cand["shots"])
    missing = [i for i in ids if i not in cand["shots"]]
    if missing:
        raise SystemExit(f"not in the candidate set: {', '.join(missing)}")
    return ids


def _open_set(std, mode, set_name):
    name = set_name or latest_set(std, mode)
    if not name:
        raise SystemExit(f"no candidate set for mode {mode} in {std}/candidates")
    cdir = os.path.join(std, "candidates", name)
    cand = jload(os.path.join(cdir, "candidate.json"), None)
    if cand is None:
        raise SystemExit(f"no candidate.json in {cdir}")
    return cdir, cand


def accept(std, mode, ids, words, by="user", set_name="", force=False):
    cdir, cand = _open_set(std, mode, set_name)
    if cand.get("run_verdict") == "FAIL" and not force:
        raise SystemExit(f"candidate set {cdir} comes from a FAIL run; fix the failure first (or --force)")
    data = std_json(std)
    shots = data.setdefault("modes", {}).setdefault(mode, {})
    when = now()
    done = []
    for sid in _pick(cand, ids):
        c = cand["shots"][sid]
        dst = os.path.join(std, mode, sid + ".png")
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        if os.path.isfile(dst):                    # keep the replaced standard shot (never deleted)
            rep = os.path.join(std, mode, "replaced", f"{sid}-{time.strftime('%Y%m%d-%H%M%S')}.png")
            os.makedirs(os.path.dirname(rep), exist_ok=True)
            shutil.move(dst, rep)
            shots.get(sid, {}).setdefault("replaced", []).append(rep)
        shutil.copy2(c["file"], dst)
        js = c["file"][:-4] + ".json"
        if os.path.isfile(js):
            shutil.copy2(js, dst[:-4] + ".json")
        prev = shots.get(sid, {}).get("replaced", [])
        shots[sid] = {"file": os.path.relpath(dst, std).replace("\\", "/"), "window": c["window"], "group": c["group"],
                      "size": c["size"], "build": cand.get("build", ""), "run": cand.get("run", ""),
                      "taken_at": cand.get("taken_at", ""), "accepted_by": by, "accepted_at": when, "words": words}
        if prev:
            shots[sid]["replaced"] = prev
        c["status"] = f"accepted {when}"
        done.append(sid)
    data["masks"] = masks_file(std)
    jsave(os.path.join(std, "standard.json"), data)
    jsave(os.path.join(cdir, "candidate.json"), cand)
    print(f"PICSTD accepted {len(done)} into {std}/{mode}: {' '.join(done)}")
    return done


def reject(std, mode, ids, words, set_name="", fix_list=FIX_LIST):
    cdir, cand = _open_set(std, mode, set_name)
    when = now()
    new_file = not os.path.isfile(fix_list)
    os.makedirs(os.path.dirname(fix_list), exist_ok=True)
    lines = []
    if new_file:
        lines += ["# Picture rejects (fix list)", "",
                  "Written by pictures/piccmp_standard.py reject (PICFIX2, 2026-12-24). Each row is a shot the user "
                  "rejected at the picture pause: the program must be fixed, the shot is NOT in the standard.", "",
                  "| When | Mode | Shot id | Window | Side-by-side (standard left, new right) | Build / run | User's words |",
                  "|---|---|---|---|---|---|---|"]
    for sid in _pick(cand, ids):
        c = cand["shots"][sid]
        sbs = c.get("side_by_side") or c["file"]
        lines.append(f"| {when} | {mode} | {sid} | {c['window'] or '-'} | {sbs} | {cand.get('build') or '-'} / "
                     f"{cand.get('run')} | {words.replace('|', '/')} |")
        c["status"] = f"rejected {when}"
    with open(fix_list, "a", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    jsave(os.path.join(cdir, "candidate.json"), cand)
    print(f"PICSTD rejected {len(ids) if ids != ['all'] else len(cand['shots'])} -> {fix_list}")


# ---------- the run compare (called by piccmp_verdict.py) ----------

def compare_run(std, out, mode, since, build="", verdict_so_far="PASS"):
    """Compare a run with the standard. Returns a dict:
    {"state": "NEW-STANDARD"|"COMPARED", "rows": [(id, status, detail, side_by_side)], "counts": {...},
     "missing": [ids], "candidates": dir or "", "diff_dir": dir}"""
    masks = load_masks(std)
    shots = run_shots(out, since)
    std_set = std_shots(std, mode)
    res = {"rows": [], "counts": {}, "missing": [], "candidates": "", "diff_dir": os.path.join(out, "diffs").replace("\\", "/"),
           "masks_file": masks_file(std), "standard": std}
    if not std_set:
        cdir, cand = take(std, out, mode, since, build, verdict_so_far)
        res["state"] = "NEW-STANDARD"
        res["candidates"] = cdir
        res["sheets"] = cand["sheets"]
        res["rows"] = [(sid, "NEW", "first run: no standard yet", "") for sid in sorted(cand["shots"])]
        res["counts"] = {"new": len(cand["shots"])}
        return res
    res["state"] = "COMPARED"
    counts = {"same": 0, "masked-only": 0, "DIFF": 0, "NEW": 0, "MISSING": 0}
    diffs, detail = {}, {}
    for sid, e in sorted(std_set.items()):
        sp = os.path.join(std, e["file"])
        if sid not in shots:
            counts["MISSING"] += 1
            res["missing"].append(sid)
            res["rows"].append((sid, "MISSING", "a standard shot this run did not write", ""))
            continue
        r = compare_pair(sp, shots[sid], sid, masks)
        detail[sid] = {k: v for k, v in r.items() if k != "regions"} | {"regions": [list(x) for x in r["regions"]]}
        counts[r["status"]] += 1
        if r["status"] == "DIFF":
            sbs = side_by_side(sp, shots[sid], r, os.path.join(res["diff_dir"], sid + "-diff.png"),
                               f"STANDARD {sid}  ({e.get('build') or '-'}, accepted {e.get('accepted_at', '-')})",
                               f"NEW  ({build or os.path.basename(out)})  {r.get('why', '')}")
            diffs[sid] = sbs
            res["rows"].append((sid, "DIFF", r.get("why", ""), sbs))
        else:
            info = f"{r['pixels_raw']} px differ raw, {r['pixels']} outside masks" if r["pixels_raw"] else "identical"
            res["rows"].append((sid, r["status"], info, ""))
    for sid in sorted(set(shots) - set(std_set)):
        counts["NEW"] += 1
        res["rows"].append((sid, "NEW", "not in the standard yet", shots[sid]))
    pause_ids = [r[0] for r in res["rows"] if r[1] in ("DIFF", "NEW")]
    if pause_ids:
        cdir, cand = take(std, out, mode, since, build, verdict_so_far, ids=pause_ids, diffs=diffs, compare=detail)
        res["candidates"] = cdir
        res["sheets"] = cand["sheets"]
    res["counts"] = counts
    jsave(os.path.join(out, "standard-compare.json"), {"standard": std, "mode": mode, "masks": masks_file(std),
                                                         "counts": counts, "detail": detail,
                                                         "rows": [list(r) for r in res["rows"]]})
    return res


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--std", default=DEFAULT_STD)
    sub = ap.add_subparsers(dest="cmd", required=True)
    t = sub.add_parser("take")
    t.add_argument("--run", required=True)
    t.add_argument("--mode", required=True)
    t.add_argument("--since", type=float)
    t.add_argument("--build", default="")
    t.add_argument("--verdict", default="")
    t.add_argument("--ids", nargs="*")
    a_ = sub.add_parser("accept")
    a_.add_argument("ids", nargs="+")
    a_.add_argument("--words", required=True)
    a_.add_argument("--by", default="user")
    a_.add_argument("--mode", default="stage1")
    a_.add_argument("--set", default="")
    a_.add_argument("--force", action="store_true")
    r_ = sub.add_parser("reject")
    r_.add_argument("ids", nargs="+")
    r_.add_argument("--words", required=True)
    r_.add_argument("--mode", default="stage1")
    r_.add_argument("--set", default="")
    r_.add_argument("--fix-list", default=FIX_LIST)
    c_ = sub.add_parser("compare")
    c_.add_argument("--run", required=True)
    c_.add_argument("--mode", required=True)
    c_.add_argument("--since", type=float, required=True)
    c_.add_argument("--build", default="")
    s_ = sub.add_parser("status")
    s_.add_argument("--mode", default="")
    a = ap.parse_args(argv)
    std = a.std
    if a.cmd == "take":
        cdir, cand = take(std, a.run, a.mode, a.since, a.build, a.verdict, a.ids)
        print(f"PICSTD candidates {len(cand['shots'])} -> {cdir}")
        for s in cand["sheets"]:
            print("PICSTD sheet", s)
    elif a.cmd == "accept":
        accept(std, a.mode, a.ids, a.words, a.by, a.set, a.force)
    elif a.cmd == "reject":
        reject(std, a.mode, a.ids, a.words, a.set, a.fix_list)
    elif a.cmd == "compare":
        r = compare_run(std, a.run, a.mode, a.since, a.build)
        for row in r["rows"]:
            print("PICSTD", *row)
        print("PICSTD", r["state"], json.dumps(r["counts"]), "candidates", r["candidates"] or "-")
    elif a.cmd == "status":
        data = std_json(std)
        for mode, shots in data.get("modes", {}).items():
            if a.mode and mode != a.mode:
                continue
            print(f"PICSTD {mode}: {len(shots)} shots")
            for sid, e in sorted(shots.items()):
                print(f"  {sid}  {e['size'][0]}x{e['size'][1]}  {e['window']}  build {e['build'] or '-'}  accepted "
                      f"{e['accepted_at']} by {e['accepted_by']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
