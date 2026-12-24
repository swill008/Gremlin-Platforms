# Lights questions, 2026-12-24 ~13:50 (pc-lead), answered by the user

The user's check (~13:45): "the row lights the input button and the output button do not. same as wehn the profile is not
running. if the profile is running the chain lights up, just not the input/output o fit." and the picture "this is me
pulling the left evo trigger button 1 and 2". Cause (qml/FlowBox.qml:72-80): a lit box gets Style.okFillDeep (near-black
green) with a bright edge, a lit gate Style.okFill; a found control while stopped gets the same bright edge.

1. The user: "give the input and output a diffrent color so it stands out." Lead's pick (look detail, adjustable): while
   lit, the control box and the output boxes get a solid bright green fill (Style.okBright) with dark text; gates and middle
   boxes keep Style.okFill; a found control while stopped keeps only the edge.
2. The user: "each control and rows should light up to show both being activated, since button 1 and 2 are active." Each
   control's chart path and its Setup tree row light on their own and fade 2 s after that control's last event; the
   status bar names the newest press or release. 16 S107 "a new event should replace the lights of the earlier one"
   becomes "a new event on the same control replaces that control's lights".
FIX-LIST item 46; writer LIGHTS2 after GATES-MOVE.
3. The user (~13:55): "also, lets make an option at the top row for fading highlights. I want to disable that 2 second
   fade." Lead's detail: a check item **View › Fade Highlights** in the editor's menu bar (on by default, saved with the
   editor's settings like Follow Presses); off, a lit path stays lit until that control's next event. 16 S107's "with no
   setting for the time" changes. Joins LIGHTS2.
4. The user (~14:50, with a picture of the Setup tree): "when I press a button the list should go to the button here". The
   Setup tree scrolls the found control's row into view; 16 S105 adds "and scroll the tree to show it". Joins LIGHTS2
   (FIX-LIST item 51).
5. The user (~15:00): "the lit row should also stay highlighted while held": a lit Setup row stays lit while its control is held; the fade starts at the release (FIX-LIST item 52, LIGHTS2).
6. The user (PC clock ~14:40): "I would like the axis and any activation of control to count for movement." then answer a): an axis counts as active when it moves at least 5% of its range within 1 second, measured the way Screen Saver Mode measures controller use (global/screen-saver-mode/controller-movement-pct, 5%); it stays lit while it keeps moving and its fade starts when it stops; buttons and hats count the moment they're activated. Replaces the 60%/30% find rule for the Setup scroll/light and the held rule. Writer AXISMOVE on pf9/lightsa (FIX-LIST item 55).
7. The user (PC clock ~14:35), after the lead found three different axis rules: "we need to have one rule and it should be the Significance, the joy press was to highlight and select functions. not the same thing." So the ONE rule for an axis counting as moved in highlighting is Significance (ui/src/input_listener/significance.rs: moved more than a third of its travel from where it was last seen; forgotten after 5 s), used by Listen, the Device Bindings page and now the Binding Flow Editor (find, Setup scroll and light, held light); AXISMOVE's 5%-in-1 s rule is replaced; Module Setup's joy_press (35% from centre) stays, because it highlights AND selects (claims) a control: a different job. Writer AXIS2 on pf9/lightsa (FIX-LIST item 55 changed).
