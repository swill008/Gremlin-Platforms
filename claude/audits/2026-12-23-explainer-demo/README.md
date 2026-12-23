# The binding explainer, shown on a test copy (2026-12-23, tour list T6)

Asked by the user: "what exactly is the explainer and how do I see it?". EXPLAIN-DEMO ran it on an off-screen test-mode copy (pretend Test Stick, fake vJoy), 08:15-08:16, with the test profile condition_untimed.xml. In that profile, button 1 has a Condition on button 2: its true actions map to vJoy 1 button 1, its false actions to vJoy 1 button 2.

- explain-button2-up.json: `binding.explain {device: "Test Stick", control: "button 1", value: 1}` with button 2 up. It ran: actions "Condition (false actions)", "Map to vJoy"; output vJoy 1 button 2.
- explain-button2-down.json: the same with button 2 held. It ran: actions "Condition (true actions)", "Map to vJoy"; output vJoy 1 button 1.
- trace-path-highlighted.png: the Trace tab with the Path row and button 1 selected and Tracing on. The highlighted PATH lines give the same reasons, one per press.
- demo.py: the script (it uses test/behaviour's harness against the installed exe).

Notes from the run: each PATH line wraps onto two lines in the detail column, and the Path tick row sat below the visible part of the left list (T8 and T10 fix that).
