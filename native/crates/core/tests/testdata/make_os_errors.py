# SPDX-License-Identifier: GPL-3.0-only
# Prints the Rust table in library.rs (OS_ERRORS): per Windows error code, Python's
# OSError texts: winerror text (no final period), mapped errno and its strerror.
import ctypes
import os

CODES = [2, 3, 4, 5, 6, 15, 19, 21, 29, 30, 32, 33, 39, 53, 64, 67, 80, 82, 87, 112,
         121, 123, 161, 183, 206, 225, 267, 1224]
for c in CODES:
    e = OSError(0, "x", None, c)
    text = ctypes.FormatError(c).rstrip(". \r\n")
    print(f'    ({c}, "{text}", {e.errno}, "{os.strerror(e.errno)}"),')
print("//", str(e))
