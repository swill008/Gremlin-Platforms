// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// Small pure helpers that several pages and windows had a copy of.

// A Qt color as the CSS text rich text understands, "rgba(r,g,b,a)".
function cssColor(c)
{
    return "rgba(" + Math.round(c.r * 255) + "," + Math.round(c.g * 255) + ","
        + Math.round(c.b * 255) + "," + c.a.toFixed(3) + ")"
}

// The keys of an object whose value is true, in the object's order.
function trueKeys(map)
{
    var out = []
    for (var k in map)
        if (map[k])
            out.push(k)
    return out
}

// Two group names are the same group when they differ only in case or in
// the spaces between words.
function sameGroup(first, second)
{
    var clean = (text) => String(text || "").split(/\s+/).filter(Boolean).join(" ").toLowerCase()
    return clean(first) === clean(second)
}
