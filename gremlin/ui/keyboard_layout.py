# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""The Keyboard page's names (05 S128, CF-Q7).

The page's row model is Rust: `KeyboardLayoutModel` in
native/crates/ui/src/keyboard_layout_model.rs (QML: `import Gremlin.Backend`),
its rules in binding_pages/keyboard_layout.rs, its Python side
`gremlin.ui.rust_install._KeyboardBackend`. This module keeps what other code
names: the Keyboard device's id, its module file's name and the row key of a
key.
"""

from __future__ import annotations

import dill
from gremlin.modules.claim import key_id
from gremlin.types import InputType

GUID = dill.UUID_Keyboard
# The store takes the device id as text.
GUID_TEXT = str(GUID)
DEVICE_NAME = "Keyboard"
KEY_PREFIX = "key:"


def key_row(code: tuple) -> str:
    """The parent row key of a key ((scan code, extended))."""
    from gremlin.ui.control_layout import parent_key

    return parent_key(InputType.Keyboard, key_id(code[0], bool(code[1])))
