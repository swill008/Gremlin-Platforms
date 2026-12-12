from gremlin.error import GremlinError, KeyboardError
import gremlin.keyboard as kb

# From the built-in table (no layout call): F1.
f1 = kb.key_from_code(0x3B, False)
assert (f1.name, f1.virtual_code, f1.lookup_name) == ("F1", 0x70, "f1"), f1
assert kb.key_from_name("F 1").scan_code == 0x3B

# From the layout: scan 0x1E is "A" (virtual key 0x41) on the test layout.
a = kb.key_from_code(0x1E, False)
assert (a.name, a.scan_code, a.is_extended, a.virtual_code) == ("A", 0x1E, False, 0x41), a
assert kb.key_from_name("a").scan_code == 0x1E

try:
    kb.key_from_code(0x7F, False)
except KeyboardError as e:
    assert "Invalid scan code specified: (127, False)" in str(e), e
else:
    raise AssertionError("an unknown scan code must fail")
try:
    kb.key_from_name("no such key")
except KeyboardError as e:
    assert "Invalid key name specified: no such key." in str(e), e
else:
    raise AssertionError("an unknown name must fail")

# Python's class tree: a script may catch the base class too.
try:
    kb.key_from_name("no such key")
except GremlinError as e:
    assert isinstance(e, KeyboardError) and e.value == "Invalid key name specified: no such key.", e
else:
    raise AssertionError("an unknown name must fail")
