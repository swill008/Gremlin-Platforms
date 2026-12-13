# Sensitivity window: a better flow (planning, 2026-12-13)

The user, on a screenshot of the batch NF2 build ("we need to fix the gui for sensitivy. use this image to edit a better flow",
then "edit my image and give me a better look. you can do it"). Not approved to build yet.

Problems in the NF2 build's window (from the user's screenshot): the axis list's highlight runs under "Gentle at"; the
has-sensitivity dots are drawn in the settings area, not beside the axis names; the key at the bottom left overlaps the
"Apply to other axes" checkboxes; the empty "Chosen Point" column pushes the chart right; greyed rows (precision button,
Hold/Toggle, Normal/Precision, Deadzone, the Precision table row) clutter the window; "Apply to other axes" repeats the
axis list; Fine-tune sits far below the chart.

mockup-1.png (drawn by mockup-1.py with Pillow, user's OK): axis list in its own box with ● and "edited" in the rows and
the key under it; header with the axis name, a one-line summary and "Copy to… ▾"; three numbered steps: 1 Control style,
2 Curve (presets, chart with the live gold dot, Stick/Output bars, "What the stick gives" table beside it, Curvature and
Output range under the chart, "Advanced curve" folded), 3 Precision mode (folded); bottom bar Remove from X Axis, Cancel,
Save.

mockup-2-copy-open.png (user: "there is no copy to other axis"): the header button now reads "Copy to other axes… ▾"; open, it lists the other axes with tick boxes ("Copy X Axis's settings to:"), notes an axis whose own settings would be replaced (●) or that is edited, "Copied axes become edited until Save.", and a Copy button. Same script: `python mockup-1.py <out.png> open`.
