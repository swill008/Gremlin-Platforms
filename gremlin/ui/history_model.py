# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The History window (Tools > History): every saved change, newest first,
grouped by day, with what it was before and after, and Restore.

Restore puts a version back through the normal save paths. What it saves
is kept as one entry linked to the entry restored ("of"), which the window
doesn't list: the restored entry shows a tag instead ("Restored · 19:47",
"Reapplied · 19:48"), so the list stays as it is. An input's actions go
back into the open profile as an unsaved change (save it to keep it). A
module file or a setting is saved at once, as its editor does. A whole
profile is written as a copy next to the profile, to open with File > Load
Profile. The list never reloads under the user: changes recorded meanwhile
wait as "N new changes" until Show (showNew).
"""

from __future__ import annotations

import json

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin import history, history_restore

QML_IMPORT_NAME = "Gremlin.UI"
QML_IMPORT_MAJOR_VERSION = 1

_ROLES = (
    "entryId",
    "when",
    "areaName",
    "title",
    "danger",
    "day",
    "time",
    "groupKey",
    "groupSize",
    "groupFirst",
    "groupOpen",
    "tag",
    "effect",
)


@ta.QmlElement
class HistoryModel(QtCore.QAbstractListModel):
    """The entries for the History window, filtered, grouped by day, with
    repeated changes to one thing folded into one row. The rows never change
    under the user: a restore tags its entry in place, and changes recorded
    meanwhile wait (newCount) until showNew()."""

    filterChanged = QtCore.Signal()
    # The change detail() last read: its rows and blocks changed.
    diffChanged = QtCore.Signal()
    newCountChanged = QtCore.Signal()
    # From the History writer thread: an entry was written.
    _written = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._diff_rows: list[dict] = []
        self._diff_blocks: list[int] = []
        # Every entry read, restores too.
        self._all: list[dict] = []
        # What the list shows (filtered, no restores), each with its run.
        self._shown: list[dict] = []
        self._runs: dict[str, dict] = {}
        self._open: set[str] = set()
        self._rows: list[dict] = []
        self._tags: dict[str, str] = {}
        # Each row's effect, worked out once (describe() reads the sides).
        self._effects: dict[str, str] = {}
        self._new = 0
        self._filter: dict = {}
        self._search = ""
        # History writes come in bursts: read once they settle.
        self._later = QtCore.QTimer(self)
        self._later.setSingleShot(True)
        self._later.setInterval(300)
        self._later.timeout.connect(self.refresh)
        self._written.connect(
            self._later.start, QtCore.Qt.ConnectionType.QueuedConnection
        )
        self._listener = self._written.emit
        history.add_written_listener(self._listener)
        self.destroyed.connect(
            lambda *_: history.remove_written_listener(self._listener)
        )

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return {
            QtCore.Qt.ItemDataRole.UserRole + i: QtCore.QByteArray(name.encode())
            for i, name in enumerate(_ROLES, start=1)
        }

    def _role(self, name: str) -> int:
        return QtCore.Qt.ItemDataRole.UserRole + _ROLES.index(name) + 1

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._rows)

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> object:
        if not index.isValid() or not 0 <= index.row() < len(self._rows):
            return None
        entry = self._rows[index.row()]
        name = (
            _ROLES[role - QtCore.Qt.ItemDataRole.UserRole - 1]
            if role > QtCore.Qt.ItemDataRole.UserRole
            and role - QtCore.Qt.ItemDataRole.UserRole <= len(_ROLES)
            else ""
        )
        entry_id = str(entry.get("id", ""))
        run = self._runs.get(entry_id) or {}
        if name == "entryId":
            return entry_id
        if name == "when":
            return history_restore._when(entry.get("at", 0))
        if name == "areaName":
            return history_restore._area_name(entry)
        if name == "danger":
            return entry.get("kind") == history.CLEARED_KIND
        if name == "title":
            return history_restore._title(entry)
        if name == "day":
            return history_restore._day(entry.get("at", 0))
        if name == "time":
            return history_restore._time(entry.get("at", 0))
        if name == "groupKey":
            return run.get("key", entry_id)
        if name == "groupSize":
            return run.get("size", 1)
        if name == "groupFirst":
            return run.get("first", True)
        if name == "groupOpen":
            return run.get("key", entry_id) in self._open
        if name == "tag":
            return self._tags.get(entry_id, "")
        if name == "effect":
            if entry_id not in self._effects:
                self._effects[entry_id] = history_restore.describe(entry)["effect"]
            return self._effects[entry_id]
        return None

    # --- what shows ----------------------------------------------------------

    def _visible(self) -> list[dict]:
        words = self._search.lower().split()
        return [
            e
            for e in self._all
            if not history.is_restore(e)
            and history_restore._matches(e, self._filter)
            and all(
                w
                in (
                    history_restore._title(e) + " " + json.dumps(e.get("subject"))
                ).lower()
                for w in words
            )
        ]

    def _set_shown(self, shown: list[dict]) -> None:
        """shown and its runs: next to each other, the same day and the same
        thing (_thing) fold into one run keyed by its newest entry's id."""
        self._shown = shown
        self._runs = {}
        head: dict | None = None
        for entry in shown:
            entry_id = str(entry.get("id", ""))
            thing = history_restore._thing(entry)
            day = history_restore._day(entry.get("at", 0))
            if (
                head is not None
                and thing
                and head["thing"] == thing
                and head["day"] == day
            ):
                head["size"] += 1
                self._runs[entry_id] = {"run": head, "first": False}
                continue
            head = {"key": entry_id, "thing": thing, "day": day, "size": 1}
            self._runs[entry_id] = {"run": head, "first": True}
        for entry_id, place in self._runs.items():
            run = place["run"]
            self._runs[entry_id] = {
                "key": run["key"],
                "size": run["size"],
                "first": place["first"],
            }
        keys = {run["key"] for run in self._runs.values()}
        self._open &= keys

    def _row_list(self) -> list[dict]:
        rows = []
        for entry in self._shown:
            run = self._runs[str(entry.get("id", ""))]
            if run["first"] or run["key"] in self._open:
                rows.append(entry)
        return rows

    def _set_new(self, count: int) -> None:
        if count != self._new:
            self._new = count
            self.newCountChanged.emit()

    @QtCore.Slot()
    def reload(self) -> None:
        """Reads History and shows it all again (on open, after a filter
        or a clearing)."""
        self._all = history.entries()
        self._apply()

    def _apply(self) -> None:
        self.beginResetModel()
        self._tags = history_restore._tags(self._all)
        self._set_shown(self._visible())
        self._rows = self._row_list()
        self.endResetModel()
        self._set_new(0)

    @QtCore.Slot()
    def refresh(self) -> None:
        """Reads History again without changing the rows: tags change in
        place, and newCount counts what waits for showNew()."""
        self._all = history.entries()
        tags = history_restore._tags(self._all)
        changed, self._tags = self._tags, tags
        role = self._role("tag")
        for row, entry in enumerate(self._rows):
            entry_id = str(entry.get("id", ""))
            if changed.get(entry_id, "") != tags.get(entry_id, ""):
                index = self.index(row, 0)
                self.dataChanged.emit(index, index, [role])
        shown = {str(e.get("id", "")) for e in self._shown}
        self._set_new(
            sum(1 for e in self._visible() if str(e.get("id", "")) not in shown)
        )

    @QtCore.Slot()
    def showNew(self) -> None:
        """The changes waiting (newCount) join the top of the list. The rows
        already there stay as they are when the new ones only go above
        them; a new change to the thing of the top row regroups (reset)."""
        old_rows = [str(e.get("id", "")) for e in self._rows]
        old_runs = {key: dict(value) for key, value in self._runs.items()}
        shown = self._visible()
        known = {str(e.get("id", "")) for e in self._shown}
        if not any(str(e.get("id", "")) not in known for e in shown):
            self._set_new(0)
            return
        self._set_shown(shown)
        rows = self._row_list()
        ids = [str(e.get("id", "")) for e in rows]
        added = len(ids) - len(old_rows)
        same = (
            added > 0
            and ids[added:] == old_rows
            and all(self._runs[i] == old_runs.get(i) for i in old_rows)
        )
        if same:
            self.beginInsertRows(QtCore.QModelIndex(), 0, added - 1)
            self._rows = rows
            self.endInsertRows()
        else:
            self.beginResetModel()
            self._rows = rows
            self.endResetModel()
        self._set_new(0)

    @QtCore.Slot(str)
    def toggleGroup(self, key: str) -> None:
        """Opens or closes the run with this groupKey: its other changes
        show under its first row, or go."""
        head = next(
            (row for row, e in enumerate(self._rows) if str(e.get("id")) == key),
            -1,
        )
        if head < 0 or self._runs.get(key, {}).get("size", 1) < 2:
            return
        members = [
            e
            for e in self._shown
            if self._runs[str(e.get("id", ""))]["key"] == key
            and not self._runs[str(e.get("id", ""))]["first"]
        ]
        if key in self._open:
            self.beginRemoveRows(QtCore.QModelIndex(), head + 1, head + len(members))
            self._open.discard(key)
            del self._rows[head + 1 : head + 1 + len(members)]
            self.endRemoveRows()
        else:
            self.beginInsertRows(QtCore.QModelIndex(), head + 1, head + len(members))
            self._open.add(key)
            self._rows[head + 1 : head + 1] = members
            self.endInsertRows()
        index = self.index(head, 0)
        self.dataChanged.emit(index, index, [self._role("groupOpen")])

    def _new_count(self) -> int:
        return self._new

    newCount = QtCore.Property(int, fget=_new_count, notify=newCountChanged)

    @QtCore.Slot(str)
    def setFilter(self, text: str) -> None:
        """Which entries show: {"area", "device", "inputType", "inputId",
        "mode", "ofDevice", "deviceId" (with "deviceName" for module-file
        entries from before device folders)}, each optional."""
        try:
            wanted = json.loads(text) if text else {}
        except (ValueError, RecursionError):
            wanted = {}
        self._filter = wanted if isinstance(wanted, dict) else {}
        self._apply()
        self.filterChanged.emit()

    @QtCore.Slot(str)
    def setSearch(self, text: str) -> None:
        self._search = str(text or "")
        self._apply()

    @QtCore.Slot(str, result=str)
    def detail(self, entry_id: str) -> str:
        entry = next((e for e in self._all if e.get("id") == entry_id), None)
        shown = history_restore.describe(entry) if entry else {}
        if entry:
            shown["tag"] = self._tags.get(entry_id, "")
            shown["time"] = history_restore._time(entry.get("at", 0))
            shown["day"] = history_restore._day(entry.get("at", 0))
        # Kept for diffRows / diffBlocks, the same rows as in the text.
        self._diff_rows = list(shown.get("diffRows") or [])
        self._diff_blocks = list(shown.get("diffBlocks") or [])
        self.diffChanged.emit()
        return json.dumps(shown)

    @QtCore.Slot(str, str, result=str)
    def restore(self, entry_id: str, which: str) -> str:
        """{"ok", "message"}; with "ask": true nothing was written and the
        message is the question for restoreOutside (AD6). The entry's tag
        changes in place; no row is added."""
        result = history_restore.restore(entry_id, which)
        if result.get("ok"):
            self.refresh()
        return json.dumps(result)

    @QtCore.Slot(str, str, result=str)
    def restoreOutside(self, entry_id: str, which: str) -> str:
        """restore() after the user said yes to writing a profile copy
        outside the profiles folder (AD6)."""
        result = history_restore.restore(entry_id, which, outside_ok=True)
        if result.get("ok"):
            self.refresh()
        return json.dumps(result)

    @QtCore.Slot(result=str)
    def summary(self) -> str:
        """What Clear History would delete (08 S12b): {"entries", "bytes",
        "size"} with size in words ("38 MB")."""
        found = history.summary()
        return json.dumps(
            {**found, "size": history_restore._size_text(int(found["bytes"]))}
        )

    @QtCore.Slot(result=str)
    def clearAll(self) -> str:
        """Clear History (08 S12b): {"ok", "error", "entries", "bytes"}; the
        list is read again."""
        result = history.clear_all()
        self.reload()
        return json.dumps(result)

    def _filter_text(self) -> str:
        return json.dumps(self._filter)

    filterText = QtCore.Property(str, fget=_filter_text, notify=filterChanged)

    def _rows_of_diff(self) -> list:
        return self._diff_rows

    def _blocks_of_diff(self) -> list:
        return self._diff_blocks

    # The change detail() last read, aligned row for row (text_diff.rows),
    # and the first row of each change block (text_diff.blocks).
    diffRows = QtCore.Property(list, fget=_rows_of_diff, notify=diffChanged)
    diffBlocks = QtCore.Property(list, fget=_blocks_of_diff, notify=diffChanged)
