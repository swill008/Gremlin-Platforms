# Leaders build gripe list (installed 2026-12-25 07:06, pf9/leaders 9a3278ce1)

The user (07:15): "lets make a gripe list, no codeing yet, we can do research on it if you want to find out why, but dont code".

| # | The user's words | Known so far | Status |
|---|---|---|---|
| LG1 | (pictures LG1-gates-apart*.png) "these are broken apart the mode and claim. the x axis, mode and cliam. I can not make connections unless I drag them back togeher. I can redraw any lines etc. what I expect to happen is this line to be broken, but it appears to work. I would like to make this to where I can draw the connection and if the connection is broken, it doesnt work. thoughts?" | Verified in the spec: the Mode and Claim gates are status drawings, not connections (16 S70-S72: "drawn ... from the profile's modes, the claims in Module Setup ... They can be selected and moved like boxes; they can't be deleted or given connections"). The Run follows the binding's real connection from the control to its first box; the gates only show whether the mode is active and the device claimed. So moving them apart leaves stub lines but changes nothing in the Run, and no leader can be drawn to or from a gate. | Question 27 (design) open |
