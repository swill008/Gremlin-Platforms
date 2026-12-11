# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Layout-insensitive comparison of saved files (golden-file tests).

The Rust port keeps the MEANING of the saved files, not their layout
(claude/plans/rust-port.md, decision 3a). These helpers say whether two files
mean the same thing and, if not, list every difference.

    same_xml(a_path, b_path) -> list[str]    differences, empty when equal
    same_json(a, b) -> list[str]             a and b are parsed JSON values

What counts as the same:

XML
  - same elements in the same order (child order is meaningful), same tag
    names, same attributes with the same values (attribute ORDER is not
    meaningful), same text.
  - Indentation and line breaks between elements do not matter, nor does the
    header form (``<?xml version="1.0" ?>`` or any other), a byte order mark,
    ``<x/>`` against ``<x></x>``, or the quoting of attributes.
  - Text of an element with no children is compared exactly (no trimming:
    ``"  a "`` differs from ``"a"``); None and "" are the same.
  - Text and tails of an element that has children (mixed content, only seen
    in unknown actions kept as raw XML) are compared with white space
    collapsed, because a pretty printer cannot keep it.

JSON
  - Objects: same keys, key order does not matter. Arrays: same order.
  - Numbers by value (``1`` and ``1.0`` are the same, as in any JSON
    reader); True/False are not numbers; strings exactly; NaN equals NaN.
"""

from __future__ import annotations

import math
import pathlib
from typing import Any
from xml.etree import ElementTree

_MAX_DIFFS = 50


def _norm(text: str | None) -> str:
    return " ".join((text or "").split())


def _element_diffs(
    a: ElementTree.Element, b: ElementTree.Element, path: str, out: list[str]
) -> None:
    if len(out) >= _MAX_DIFFS:
        return
    if a.tag != b.tag:
        out.append(f"{path}: tag {a.tag!r} != {b.tag!r}")
        return
    if a.attrib != b.attrib:
        out.append(f"{path}: attributes {dict(a.attrib)!r} != {dict(b.attrib)!r}")
    kids_a, kids_b = list(a), list(b)
    if kids_a or kids_b:
        if _norm(a.text) != _norm(b.text):
            out.append(f"{path}: text {_norm(a.text)!r} != {_norm(b.text)!r}")
    elif (a.text or "") != (b.text or ""):
        out.append(f"{path}: text {a.text or ''!r} != {b.text or ''!r}")
    if len(kids_a) != len(kids_b):
        out.append(
            f"{path}: {len(kids_a)} children {[k.tag for k in kids_a]} != "
            f"{len(kids_b)} children {[k.tag for k in kids_b]}"
        )
    seen: dict[str, int] = {}
    for ka, kb in zip(kids_a, kids_b, strict=False):
        seen[ka.tag] = seen.get(ka.tag, 0) + 1
        child_path = f"{path}/{ka.tag}[{seen[ka.tag]}]"
        _element_diffs(ka, kb, child_path, out)
        # Tails matter only in mixed content (pretty printing cannot keep them).
        if (kids_a or kids_b) and _norm(ka.tail) != _norm(kb.tail):
            out.append(f"{child_path}: tail {_norm(ka.tail)!r} != {_norm(kb.tail)!r}")


def same_xml_trees(a: ElementTree.Element, b: ElementTree.Element) -> list[str]:
    """Differences between two parsed XML roots (empty when the same)."""
    out: list[str] = []
    _element_diffs(a, b, f"/{a.tag}", out)
    return out


def _root(path: pathlib.Path | str) -> ElementTree.Element:
    # Bytes, so a byte order mark and the XML header are handled by the parser.
    return ElementTree.fromstring(pathlib.Path(path).read_bytes())


def same_xml(a_path: pathlib.Path | str, b_path: pathlib.Path | str) -> list[str]:
    """Differences in meaning between two XML files (empty when the same)."""
    return same_xml_trees(_root(a_path), _root(b_path))


def _json_diffs(a: Any, b: Any, path: str, out: list[str]) -> None:  # noqa: ANN401
    if len(out) >= _MAX_DIFFS:
        return
    a_num = isinstance(a, (int, float)) and not isinstance(a, bool)
    b_num = isinstance(b, (int, float)) and not isinstance(b, bool)
    if a_num and b_num:
        both_nan = (
            isinstance(a, float)
            and isinstance(b, float)
            and math.isnan(a)
            and math.isnan(b)
        )
        if not both_nan and a != b:
            out.append(f"{path}: {a!r} != {b!r}")
        return
    if isinstance(a, dict) and isinstance(b, dict):
        for key in sorted(set(a) - set(b), key=str):
            out.append(f"{path}.{key}: only in the first")
        for key in sorted(set(b) - set(a), key=str):
            out.append(f"{path}.{key}: only in the second")
        for key in a:
            if key in b:
                _json_diffs(a[key], b[key], f"{path}.{key}", out)
        return
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            out.append(f"{path}: {len(a)} items != {len(b)} items")
        for i, (x, y) in enumerate(zip(a, b, strict=False)):
            _json_diffs(x, y, f"{path}[{i}]", out)
        return
    if type(a) is not type(b) or a != b:
        out.append(f"{path}: {a!r} != {b!r}")


def same_json(a: Any, b: Any) -> list[str]:  # noqa: ANN401
    """Differences in meaning between two parsed JSON values (empty when the same)."""
    out: list[str] = []
    _json_diffs(a, b, "$", out)
    return out
