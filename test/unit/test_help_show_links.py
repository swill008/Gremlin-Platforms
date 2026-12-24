# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Help's "Show me ›" links must point at something that exists.

Every ``show:<kind>/<target>`` link in qml/help/*.js is checked against the
owner of its targets, the way MainHelp.linkCheck resolves it:

- ``show:option/<label>``: a setting label Options shows (the names come from
  layout.rs: LAYOUT, ENTRY_TITLES, KEY_TITLES, and registered settings the
  layout does not place), matched lowercased and trimmed like findSetting;
- ``show:menu/<Menu>/<Item>/...``: a menu row of qml/MainMenuBar.qml, its text
  from qml/main_commands.js, matched without "…", "&" and case (MainHelp.norm);
- ``show:toolbar/<name>``: a caption or tooltip in qml/MainToolbar.qml;
- ``show:modebar[/<name>]``: "", "mode" or "manage modes";
- ``show:optionpage/<id>``: help_links.js _optionPages;
- ``show:devicemappingeditor/<name>``: MainHelp.qml deviceMappingEditorTargets.

Any other show: kind fails, so a new kind needs a checker here.
"""

import json
import re
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
HELP_DIR = ROOT / "qml" / "help"
LAYOUT_RS = ROOT / "native/crates/ui/src/backends/options_window/layout.rs"
OPTIONS_GOLDEN = ROOT / "test/golden_files/options_backend.json"

Link = tuple[str, int, str]  # (file name, line, href)
Broken = tuple[str, int, str, str]  # (file name, line, href, kind)
Menus = set[tuple[str, ...]]  # normalised menu paths


def _read(path: Path | str) -> str:
    return Path(path).read_text(encoding="utf-8")


def _unescape(text: str) -> str:
    """Decode the JS/QML string escapes that appear in titles and hrefs."""
    text = re.sub(r"\\u([0-9a-fA-F]{4})", lambda m: chr(int(m.group(1), 16)), text)
    return text.replace('\\"', '"').replace("\\'", "'").replace("\\\\", "\\")


def _norm(text: str) -> str:
    """MainHelp.norm: no "…", "..." or "&", trimmed, lowercase."""
    return text.replace("…", "").replace("...", "").replace("&", "").strip().lower()


# ---- the links -------------------------------------------------------------

_HREF = re.compile(r'href=\\?"(show:[^"\\]*)\\?"')
# osc.js builds its links with _show("menu/Tools/History").
_SHOW_CALL = re.compile(r'\b_show\("([^"]*)"\)')


def help_links() -> list[Link]:
    """[(file name, line, href)] for every show: link in qml/help/*.js."""
    out = []
    for path in sorted(HELP_DIR.glob("*.js")):
        for number, line in enumerate(_read(path).splitlines(), 1):
            if '"show:" +' in line:
                continue  # the builder itself; its callers are _show(...) below
            for m in _HREF.finditer(line):
                out.append((path.name, number, _unescape(m.group(1))))
            for m in _SHOW_CALL.finditer(line):
                out.append((path.name, number, "show:" + _unescape(m.group(1))))
    return out


def split_link(href: str) -> tuple[str, str]:
    """("option", "Dark mode") for "show:option/Dark mode"."""
    rest = href[len("show:"):]
    kind, _, target = rest.partition("/")
    return kind, target


# ---- option labels (layout.rs) ----------------------------------------------

def _rust_table(text: str, name: str) -> list[tuple[str, str]]:
    """The pairs of strings in `const NAME: ... = &[ ... ];`."""
    body = re.search(r"const %s\b.*?\n\];" % name, text, re.S).group(0)
    return re.findall(r'\(\s*"([^"]*)",\s*"([^"]*)",?\s*\)', body)


def _spaced_title(name: str) -> tuple[str, str]:
    name = re.sub(r"^[0-9]+-", "", name)
    return re.sub(r"[_-]+", " ", name).capitalize(), name


def option_labels(
    layout_text: str | None = None,
    golden: dict[str, Any] | None = None,
) -> set[str]:
    """Every label Options may show (lowercased, trimmed), from their owners."""
    text = layout_text if layout_text is not None else _read(LAYOUT_RS)
    entry_titles = dict(_rust_table(text, "ENTRY_TITLES"))
    key_titles = dict(_rust_table(text, "KEY_TITLES"))

    layout = re.search(r"const LAYOUT\b.*?\n\];", text, re.S).group(0)
    hidden_body = re.search(r"const HIDDEN\b.*?\n\];", text, re.S).group(0)
    triple = r'\(\s*"([\w-]+)",\s*"([\w-]+)",\s*"([\w-]+)"\s*\)'
    hidden = set(re.findall(triple, hidden_body))

    tokens = []  # (position, "head", title) or (position, "key", (s, g, n))
    for m in re.finditer(r'\(\s*"([^"]+)",\s*&\[', layout):
        tokens.append((m.start(), "head", m.group(1)))
    for m in re.finditer(triple, layout):
        tokens.append((m.start(), "key", m.groups()))
    tokens.sort(key=lambda t: t[0])
    placed = []  # (group heading, key)
    group = ""
    for i, (_pos, kind, value) in enumerate(tokens):
        if kind == "head":
            # A group heading is followed by a key; a section heading by a heading.
            if i + 1 < len(tokens) and tokens[i + 1][1] == "key":
                group = value
        else:
            placed.append((group, value))

    def title_of(name: str) -> str:
        shown = re.sub(r"^[0-9]+-", "", name)
        if shown in entry_titles:
            return entry_titles[shown]
        return _spaced_title(name)[0]

    def row_name(key: tuple[str, ...]) -> str:
        return key_titles.get("/".join(key)) or title_of(key[2])

    names = {}
    for _group, key in placed:
        names[key[2]] = names.get(key[2], 0) + 1

    labels = set()
    for group, key in placed:
        if key in hidden:
            continue
        labels.add(row_name(key))
        if names[key[2]] >= 2:
            # A repeated name also by its group: "Tempo duration".
            title = title_of(key[2])
            if not (len(title) > 1 and title[0].isupper() and title[1].isupper()):
                title = title[:1].lower() + title[1:]
            labels.add("%s %s" % (group, title))

    # Registered settings the layout does not place show under "Other".
    data = golden if golden is not None else json.loads(_read(OPTIONS_GOLDEN))
    placed_keys = {key for _g, key in placed}
    for reg in data["registrations"]:
        key = tuple(reg["key"])
        if (not reg.get("expose", True) or key in placed_keys or key in hidden
                or key[0] == "device-mapping-editor"):
            continue
        labels.add(row_name(key))

    return {label.strip().lower() for label in labels}


# ---- menus (MainMenuBar.qml + main_commands.js) -------------------------------

def command_texts() -> dict[str, str]:
    """{command id: menu text} from qml/main_commands.js."""
    out = {}
    for m in re.finditer(r'\bid:\s*"([\w.]+)",\s*text:\s*"((?:[^"\\]|\\.)*)"',
                         _read(ROOT / "qml" / "main_commands.js")):
        out[m.group(1)] = _unescape(m.group(2))
    return out


def menu_paths(
    menubar_text: str | None = None,
    texts: dict[str, str] | None = None,
) -> Menus:
    """The set of normalised menu paths, e.g. ("tools", "device setup", "hidhide")."""
    source = (
        menubar_text
        if menubar_text is not None
        else _read(ROOT / "qml/MainMenuBar.qml")
    )
    texts = texts if texts is not None else command_texts()
    paths = set()
    stack = []  # (brace depth at the opening, title)
    depth = 0
    pending = None  # a ThemedMenu { just opened, waiting for its title
    for line in source.splitlines():
        code = line.split("//")[0]
        if re.search(r"\bThemedMenu\s*\{", code):
            pending = depth
        title = re.search(r'\btitle:\s*qsTr\("((?:[^"\\]|\\.)*)"\)', code)
        if title and pending is not None and depth == pending + 1:
            stack.append((pending, _norm(_unescape(title.group(1)))))
            pending = None
        item = re.search(r'ThemedMenuItem\s*\{\s*command:\s*"([\w.]+)"', code)
        if item and stack and item.group(1) in texts:
            paths.add(tuple(t for _d, t in stack) + (_norm(texts[item.group(1)]),))
        depth += code.count("{") - code.count("}")
        while stack and depth <= stack[-1][0]:
            top = stack.pop()
            # A submenu is itself a row of its parent.
            paths.add(tuple(t for _d, t in stack) + (top[1],))
            if stack == []:
                pass
    # Every prefix of a path is a menu too.
    for path in list(paths):
        for n in range(1, len(path)):
            paths.add(path[:n])
    return paths


# ---- toolbar, modebar, option pages, Device Mapping Editor ---------------------

def toolbar_names() -> set[str]:
    names = {"run", "stop", "run the profile", "stop the profile"}
    for line in _read(ROOT / "qml/MainToolbar.qml").splitlines():
        if re.match(r"\s*(caption|tooltip):", line):
            for s in re.findall(r'"((?:[^"\\]|\\.)*)"', line):
                names.add(_norm(_unescape(s)))
    return names


def modebar_names() -> set[str]:
    text = _read(ROOT / "qml/MainHelp.qml")
    body = re.search(r"function modeBarControl.*?\n    \}", text, re.S).group(0)
    return {_norm(s) for s in re.findall(r'want === "([^"]*)"', body)}


def option_pages() -> set[str]:
    body = re.search(
        r"var _optionPages = \[([^\]]*)\]", _read(ROOT / "qml/help_links.js")
    )
    return set(re.findall(r'"([^"]+)"', body.group(1)))


def dme_targets() -> set[str]:
    body = re.search(
        r"deviceMappingEditorTargets: \[([^\]]*)\]", _read(ROOT / "qml/MainHelp.qml")
    )
    return set(re.findall(r'"([^"]+)"', body.group(1)))


# ---- the check ----------------------------------------------------------------

def broken_links(
    links: list[Link],
    labels: set[str],
    menus: Menus,
    toolbar: set[str],
    modebar: set[str],
    pages: set[str],
    dme: set[str],
) -> list[Broken]:
    """[(file, line, href, why)] for the links that name nothing real."""
    broken = []
    for fname, number, href in links:
        kind, target = split_link(href)
        if kind == "option":
            ok = target.strip().lower() in labels
        elif kind == "menu":
            ok = tuple(_norm(p) for p in target.split("/")) in menus and "/" in target
        elif kind == "toolbar":
            ok = _norm(target) in toolbar
        elif kind == "modebar":
            ok = _norm(target) in modebar
        elif kind == "optionpage":
            ok = target in pages
        elif kind == "devicemappingeditor":
            ok = target in dme
        else:
            ok = False
        if not ok:
            broken.append((fname, number, href, kind))
    return broken


def _nearest(target: str, candidates: set[str]) -> str:
    import difflib
    close = difflib.get_close_matches(
        target.strip().lower(), sorted(candidates), n=1, cutoff=0.4
    )
    return close[0] if close else "(none)"


def _all_broken() -> tuple[list[Broken], set[str], Menus]:
    labels = option_labels()
    menus = menu_paths()
    args = (
        labels,
        menus,
        toolbar_names(),
        modebar_names(),
        option_pages(),
        dme_targets(),
    )
    return broken_links(help_links(), *args), labels, menus


def _describe(broken: list[Broken], labels: set[str], menus: Menus) -> str:
    lines = []
    for fname, number, href, kind in broken:
        target = split_link(href)[1]
        pool = labels if kind == "option" else {"/".join(p) for p in menus}
        lines.append(
            "%s:%d  %s  (nearest: %s)" % (fname, number, href, _nearest(target, pool))
        )
    return "\n".join(lines)


def test_there_are_links_of_every_known_kind() -> None:
    kinds = {split_link(h)[0] for _f, _n, h in help_links()}
    assert {"option", "menu", "toolbar", "modebar", "optionpage",
            "devicemappingeditor"} <= kinds


def test_owners_were_read() -> None:
    # Guards the readers: an empty owner would make every link look broken
    # (or, worse, a stale reader pass nothing).
    assert "refresh axes when the profile starts" in option_labels()
    assert ("file", "save profile") in menu_paths()
    assert ("tools", "device setup", "hidhide") in menu_paths()
    assert "run" in toolbar_names()
    assert "manage modes" in modebar_names()
    assert "vjoy" in option_pages()
    assert "chipsSide" in dme_targets()


def test_the_flow_editor_ways_in_can_be_shown_by_help() -> None:
    """16 S139, S143 (stage 1 item), S149: Help's "Show me" and "Open" links can
    name the Binding Flow Editor's three ways in, so the new Help text
    (device_bindings_actions.js) checks against real owners. Fails today:
    the toolbar has no Flow Editor button, Tools > Mapping has no Binding Flow
    Editor row and help_links.js does not allow tools.bindingFlowEditor."""
    assert "flow editor" in toolbar_names()
    mapping = {p for p in menu_paths() if p[:2] == ("tools", "mapping")}
    assert ("tools", "mapping", "binding flow editor") in mapping
    # Stage 2: Action Library sits in the same menu (16 S143; 01 S258), so Help may point at it.
    assert ("tools", "mapping", "action library") in mapping
    allowed = _read(ROOT / "qml" / "help_links.js")
    assert '"tools.bindingFlowEditor"' in allowed
    assert '"tools.actionLibrary"' in allowed


def test_every_show_link_names_something_real() -> None:
    broken, labels, menus = _all_broken()
    report = _describe(broken, labels, menus)
    assert not broken, "Help links that name nothing real:\n" + report


def test_a_wrong_label_fails() -> None:
    labels = option_labels()
    menus = menu_paths()
    args = (
        labels,
        menus,
        toolbar_names(),
        modebar_names(),
        option_pages(),
        dme_targets(),
    )
    good = [("t.js", 1, "show:option/Refresh axes when the profile starts"),
            ("t.js", 2, "show:menu/File/Save Profile"),
            ("t.js", 3, "show:toolbar/Run")]
    assert broken_links(good, *args) == []
    bad = [("t.js", 1, "show:option/Refresh axes on profile start"),
           ("t.js", 2, "show:menu/File/Save Profil"),
           ("t.js", 3, "show:toolbar/Runn"),
           ("t.js", 4, "show:optionpage/nope"),
           ("t.js", 5, "show:devicemappingeditor/nope"),
           ("t.js", 6, "show:modebar/nope"),
           ("t.js", 7, "show:newkind/x")]
    assert [b[1] for b in broken_links(bad, *args)] == [1, 2, 3, 4, 5, 6, 7]
