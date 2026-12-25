# Strict verdict for one picture compare run (PICFIX, 2026-12-24). Scratch only.
# Usage: python piccmp_verdict.py --mode NAME --out OUTDIR --since EPOCH --modules m1=rc1,m2=rc2
#                                 --pairs a.json [b.json ...] [--allow-needs T9]
# Reads each module's junit file OUTDIR/junit-<module>.xml (pytest --junitxml) and the pairs files
# ([approved or null, shot, name] or [approved, shot, name, {"needs": "T9", "note": "..."}]).
# A shot is looked for as OUTDIR/<basename of the pair's shot path>, and only counts when it was written in this run
# (mtime >= --since) and is not empty: stale shots of an earlier run never pass.
# FAIL when: a module's exit code is not 0 or its junit is missing; a test failed, errored or was SKIPPED (a skip
# means nothing was compared, e.g. the second-copy check); a pair's shot is missing; an approved picture is missing.
# --allow-needs T9 (older deploys only, the smoke): failures of tests named *_t9_* and missing shots of pairs marked
# {"needs": "T9"} are listed as EXPECTED (NEEDS T9), not FAIL. Never pass it for the trial 9 run.
# Picture differences are judged by eye on the sheets; the known ones are in EXPECTED-DIFFS.md and their notes are
# written beside each pair in OUTDIR/sheets/VERDICT.md so the reader does not report them as new.
# Writes OUTDIR/pairs-run.json (the pairs with this run's shot paths, for make_sheets.py) and OUTDIR/VERDICT.md;
# prints one line "PICCMP VERDICT <mode>: PASS|FAIL|PAUSE|NEW-STANDARD ..." last.
#
# STANDARD (PICFIX2 2026-12-24; the user ~18:35 "the current images of the program will be the standard", question
# 50 a "agreed" ~18:40): with --standard DIR the drawn (approved) pictures are RETIRED: they are not checked or
# compared. The pairs only say which shots must exist (missing or stale shot = FAIL, as before). Every fresh shot is
# then compared with the standard shot of the same id (piccmp_standard.compare_run: masks.json live areas, small
# anti-aliasing tolerance). Verdicts and exit codes:
#   PASS 0          every standard shot written and the same (or different only inside masks), no new shots
#   FAIL 1          a module failed/skipped, a shot is missing or stale, a standard shot was not written
#   PAUSE 3         no failure, but N shots differ from the standard or are new: side-by-sides in OUT/diffs, the
#                   shots in a candidate set; prints "PICCMP PAUSE: N differences, see OUT/diffs". Stop and ask.
#   NEW-STANDARD 4  no failure and no standard yet for this mode: every shot taken as candidates with contact sheets;
#                   nothing compared. Stop and ask the user to look (and accept).
# Without --standard (or --standard none) the old drawn-picture verdict runs (retired; kept for reference).
import argparse
import json
import os
import sys
import xml.etree.ElementTree as ET

EXIT = {"PASS": 0, "FAIL": 1, "PAUSE": 3, "NEW-STANDARD": 4}

# Known differences by pair-name prefix (EXPECTED-DIFFS.md, section "Trial 9"); a pair's own "note" is added to these.
PREFIX_NOTES = {
    "03-": "Picture 03 was drawn WITH mode bands; trial 9 has none (no band strip, lane titles or lane scroll). "
           "View/Insert menus have new rows (EXPECTED-DIFFS.md Trial 9).",
    "05-": "Picture 05 was drawn WITH mode bands; trial 9 has none (band strip, lane titles, lane scroll).",
    "07-": "Picture 07 was drawn WITH mode bands; trial 9 has none (band strip, lane titles, lane scroll).",
}


def needs_test(name, allow):
    return allow and f"_{allow.lower()}_" in name


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--since", type=float, required=True)
    ap.add_argument("--modules", required=True)
    ap.add_argument("--pairs", nargs="+", required=True)
    ap.add_argument("--allow-needs", default="")
    ap.add_argument("--standard", default="", help="picture standard folder; none/empty = retired drawn pictures")
    ap.add_argument("--build", default="", help="build name recorded with candidates (e.g. trial9 <hash>)")
    a = ap.parse_args()
    std = "" if a.standard.strip().lower() in ("", "none") else a.standard.strip()
    allow = a.allow_needs.strip()
    fails, expected, lines = [], [], []

    # 1. modules
    for part in [x for x in a.modules.split(",") if x]:
        mod, rc = part.rsplit("=", 1)
        junit = os.path.join(a.out, f"junit-{mod}.xml")
        if not os.path.isfile(junit) or os.path.getmtime(junit) < a.since:
            fails.append(f"module {mod}: no junit file from this run (rc {rc}; crashed or never started)")
            continue
        root = ET.parse(junit).getroot()
        cases = root.iter("testcase")
        n = bad_here = 0
        for case in cases:
            n += 1
            name = case.get("name", "?")
            for kind in ("failure", "error", "skipped"):
                el = case.find(kind)
                if el is None:
                    continue
                msg = (el.get("message") or el.text or "").strip().replace("\n", " ")[:300]
                what = f"{mod}::{name} {kind.upper()}: {msg}"
                if needs_test(name, allow):
                    expected.append(what)
                else:
                    fails.append(what)
                    bad_here += 1
        lines.append(f"- module {mod}: rc {rc}, {n} tests, {bad_here} counted as failures")
        if n == 0:
            fails.append(f"module {mod}: no tests ran (rc {rc})")
        elif rc != "0" and bad_here == 0 and not any(e.startswith(mod + "::") for e in expected):
            fails.append(f"module {mod}: exit code {rc} with no failing test in its junit")

    # 2. pairs
    run_pairs, rows = [], []
    total = ok = 0
    for pf in a.pairs:
        for entry in json.load(open(pf, encoding="utf-8")):
            appr, shot, name = entry[0], entry[1], entry[2]
            meta = entry[3] if len(entry) > 3 and isinstance(entry[3], dict) else {}
            total += 1
            here = os.path.join(a.out, os.path.basename(shot))
            run_pairs.append([appr, here, name])
            note = " ".join(v for k, v in PREFIX_NOTES.items() if name.startswith(k))
            note = (note + " " + meta.get("note", "")).strip()
            if std:
                note = ""                      # drawn pictures retired: their known-difference notes no longer apply
            if appr and not std and not os.path.isfile(appr):
                fails.append(f"pair {name}: approved picture missing: {appr}")
                rows.append((name, "FAIL (no approved picture)", note))
                continue
            fresh = os.path.isfile(here) and os.path.getsize(here) > 0 and os.path.getmtime(here) >= a.since
            if fresh:
                ok += 1
                rows.append((name, "shot ok" + ("" if std else ": compare by eye"), note))
            elif allow and meta.get("needs") == allow:
                expected.append(f"pair {name}: no shot (NEEDS {allow})")
                rows.append((name, f"EXPECTED: no shot (NEEDS {allow})", note))
            else:
                why = "stale (earlier run)" if os.path.isfile(here) else "missing"
                fails.append(f"pair {name}: shot {why}: {here}")
                rows.append((name, f"FAIL: shot {why}", note))

    json.dump(run_pairs, open(os.path.join(a.out, "pairs-run.json"), "w", encoding="utf-8"), indent=1)

    # 3. the standard (drawn pictures retired)
    sc = None
    if std:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import piccmp_standard as ps
        sc = ps.compare_run(std, a.out, a.mode, a.since, a.build, "FAIL" if fails else "PASS")
        for sid in sc["missing"]:
            fails.append(f"standard shot {sid}: not written by this run")
    if fails:
        verdict = "FAIL"
    elif sc and sc["state"] == "NEW-STANDARD":
        verdict = "NEW-STANDARD"
    elif sc and (sc["counts"].get("DIFF", 0) + sc["counts"].get("NEW", 0)):
        verdict = "PAUSE"
    else:
        verdict = "PASS"
    std_part = ""
    if sc:
        c = sc["counts"]
        std_part = (f", standard: new {c.get('new', 0)}" if sc["state"] == "NEW-STANDARD" else
                    f", standard: same {c.get('same', 0)}, masked-only {c.get('masked-only', 0)}, "
                    f"differ {c.get('DIFF', 0)}, new {c.get('NEW', 0)}, missing {c.get('MISSING', 0)}")
    head = (f"PICCMP VERDICT {a.mode}: {verdict} (pairs {total}, shots ok {ok}, failures {len(fails)}, "
            f"expected NEEDS {allow or '-'} {len(expected)}{std_part}) report {os.path.join(a.out, 'VERDICT.md')}")
    if std:
        intro = ["Standard: " + std + " (the program's own screens accepted by the user; the drawn pictures are "
                 "retired and not compared). Masks: " + (sc["masks_file"].replace("\\", "/") if sc else "-") + "."]
    else:
        intro = ["Sheets: " + os.path.join(a.out, "sheets") + " (approved picture LEFT, built shot RIGHT; pictures "
                 "set scope, not pixels). A difference not covered by the notes below or EXPECTED-DIFFS.md stops the "
                 "install."]
    md = [f"# Picture compare verdict: {a.mode}", "", head, "", *intro, "",
          "## Modules", *lines, "", "## Failures", *(["- " + f for f in fails] or ["- none"]), "",
          f"## Expected (NEEDS {allow or '-'})", *(["- " + e for e in expected] or ["- none"]), ""]
    if sc:
        tool = os.path.join(os.path.dirname(os.path.abspath(__file__)), "piccmp_standard.py").replace("\\", "/")
        py = sys.executable.replace("\\", "/")           # the poetry venv python (PySide6), never "poetry run"
        md += ["## Standard compare (" + sc["state"] + ")", ""]
        if sc.get("candidates"):
            md += ["Candidates: " + sc["candidates"] + " (contact sheets in its sheets/ folder)", ""]
        if verdict in ("PAUSE", "NEW-STANDARD"):
            md += ["What the user decides (the lead runs it with the user's words):",
                   f"- accept: `{py} {tool} --std {std} accept <ids|all> --mode {a.mode} --words \"<the user's "
                   "words>\"`",
                   f"- reject: `{py} {tool} --std {std} reject <ids> --mode {a.mode} --words \"<the user's "
                   "words>\"` (goes to E:/RustBuild/tmp/check-stage1/PICTURE-REJECTS.md, the fix list)", ""]
        md += ["| Shot | Status | Detail | Side-by-side (standard left, new right) |", "|---|---|---|---|",
               *[f"| {i} | {st} | {d or '-'} | {p or '-'} |" for i, st, d, p in sc["rows"]], ""]
    md += ["## Pairs (which shots must exist)" if std else "## Pairs",
           "| Pair | Status | Known differences (do not report as new) |", "|---|---|---|",
           *[f"| {n} | {s} | {t or '-'} |" for n, s, t in rows]]
    open(os.path.join(a.out, "VERDICT.md"), "w", encoding="utf-8").write("\n".join(md) + "\n")
    for f in fails:
        print("PICCMP FAIL", f)
    for e in expected:
        print("PICCMP EXPECTED", e)
    if sc:
        for i, st, d, p in sc["rows"]:
            if st in ("DIFF", "NEW", "MISSING"):
                print(f"PICCMP STANDARD {st} {i}: {d}" + (f" -> {p}" if p else ""))
    if verdict == "PAUSE":
        n = sc["counts"].get("DIFF", 0) + sc["counts"].get("NEW", 0)
        print(f"PICCMP PAUSE: {n} differences, see {sc['diff_dir']} (candidates {sc['candidates']})")
    elif verdict == "NEW-STANDARD":
        print(f"PICCMP NEW-STANDARD: {sc['counts'].get('new', 0)} shots taken, see {sc['candidates']}/sheets")
    print(head)
    return EXIT[verdict]


if __name__ == "__main__":
    sys.exit(main())
