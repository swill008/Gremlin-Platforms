// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// What every window that declares actions (13 S119) does the same way.
//
//   import "window_actions.js" as WindowActions
//   WindowActions.act(_own, _runs, "options.logLevel.set", { level: "debug" })
//   _actions = WindowActions.closeWindow(_actions)

// Runs an action of an options or settings page: through the command
// registry once the page's window has an owner (so a click and `action.run`
// cannot drift), straight from the page's own table before that.
function act(own, runs, id, args)
{
    if (own !== "")
        Menus.Commands.runOwn(own, id, args || {})
    else
        runs[id](args || {})
}

// Closes the declared actions of a window and answers "", the value for the
// window's `_actions` property (an id of "" is already closed).
function closeWindow(id)
{
    if (id !== "")
        Menus.Commands.closeWindow(id)
    return ""
}
