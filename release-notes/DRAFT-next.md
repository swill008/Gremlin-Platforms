DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

**This version lets you set the Sensitivity of every axis on a controller from one window, shows your unplugged controllers on Home, and gives the Sensitivity window a clearer layout.** The Response Curve action editor also fits its pane now.

### ✨ New Features

- **Show Disconnected**: a new tick box on Home, right after Compact view, keeps the cards of controllers that aren't plugged in. Each one appears greyed out with Not connected on it, in the place it had before, so your card order and stacks stay as you left them. It is ticked by default and the program remembers your choice. A Not connected card's menu still holds the items that make sense for it, such as Sensitivity…, Module Setup… (view only), the picture items, Hide Card, Stack and Unstack, Reset Size and Reset Card Layout, and the other items are greyed out with a tooltip saying why. Ticking or unticking Show disconnected is a step you can undo on Home, like Compact view.
- **Sensitivity for a Whole Controller**: right-click an input module card on Home and choose Sensitivity… to set every axis of that controller in one window, with the list of axes on the left. Each axis keeps its changes while you look at another axis, until you click Save or Cancel, and Save writes every axis you changed. The same window still opens from a single axis row on Device Bindings.
- **Copy to Other Axes**: in the Sensitivity window, the Copy to other axes… button opens a list of the controller's other axes. You tick the ones you want, and Copy gives them the same settings. A note tells you when an axis's own settings will be replaced, and the copied axes count as edited until you click Save.
- **Edited Marks in the Axis List**: the axis list marks every axis that has changes you haven't saved yet, separately from the dot that shows an axis already has a sensitivity. The mark goes away after Save or Cancel, or when the axis is back to its saved settings.

### 🔧 Improvements

- **Sensitivity Window Layout**: the window now reads from top to bottom in three steps: Control style, Curve, and Precision mode. Above them, a header shows the axis name and a one-line summary of its settings.
- **Advanced Curve and Precision Mode Folds**: the settings you need less often sit in two sections that open and close. Advanced curve holds the Basic or Advanced choice, the curve type, the Chosen Point and the Deadzone. Precision mode holds its switch, its button, Hold or Toggle, and the Normal and Precision choices. Precision mode opens by itself when it is on.
- **Stick Position Table**: the table beside the chart now has the heading Stick Position, and its rows are just Stick and Output, or Stick, Normal and Precision when Precision mode is on.
- **Room in the Sensitivity Window**: the chart now fits the height of the window as well as its width, so more of the steps fit on screen. A scrollbar appears whenever the content is taller than the window, and the window remembers the size and place you leave it at. It only fits itself to its content the first time you open it.
- **Notes as Tooltips**: the small grey helper texts in the Sensitivity window are now tooltips on the thing they explain, so the window is less crowded. The headings, row labels, the summary line, the colour key and the warning about replaced settings are still shown.
- **Response Curve Editor Fit**: in the action editor, the chart has a largest size, the Chosen Point boxes sit under the chart, and the Deadzone rows sit below them, so nothing is cut off at the right or bottom edge any more. The pane scrolls only when there really isn't enough room.

### 🔄 Changed

- **Remove from Axis**: the Sensitivity window's button for taking its settings off an axis is now named for the axis, for example Remove from X Axis, and it is shown in the neutral button look.
- **Copy to Other Axes Replaces Apply to Other Axes**: the row of tick boxes headed Apply to other axes is gone. Copying is now done with the Copy to other axes… button in the window's header.
- **Stick Position Replaces What the Stick Gives**: the heading What the stick gives is replaced by Stick Position, and the first row label is now Stick.
