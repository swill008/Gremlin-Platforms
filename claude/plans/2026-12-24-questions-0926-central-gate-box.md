# Questions 2026-12-24 09:26: shared gates as one central box (Binding Flow Editor, Stage 2)

Asked after pictures proposal-D-5 and proposal-D-6
(claude/plans/2026-12-24-edit-on-screen-mockups/), which the user asked for at
about 09:15: "i was thinking all paths would go to one central box and they
would be a single box and no line passing though it. can you draw that?"

The user's answer, 09:26: "lets try that. approves as recommendedd"
(all five questions: a).

1. Which way shared gates are drawn: **a) D-6**, one central box per shared
   gate, with numbered ports (1-6 on each side), nothing drawn inside. It was
   chosen over b) D-5 (the lines converge, and the mapping shows only on
   hover), c) D-3 (a band through the box for each row) and d) today's gate
   on every path.
2. The outline: **a) the central boxes keep the dashed outline** of today's
   gates (drawn by the editor, never saved or edited, 16 S72).
3. Rows whose gate states differ: **a) the box's header shows what most rows
   have, and a row that differs gets a short label beside its port**
   ("4 · not active"). The box doesn't split by state.
4. Live lights, "not run" reasons and Pause: **a) a row's lights run along its
   own lines and port, and its "not run: …" reason sits beside its port. While
   paused, a central Pause box of the same kind appears after the Claim box.**
5. A lane with rows from two devices: **a) one central Mode box for the lane,
   and one central Claim box per device** (a Claim box is about one device,
   and its double-click opens that device's Module Setup, 16 S72). The rows
   are drawn grouped by device.

Spec impact (change control): 16 S70, S72, S75, S107 and S109 change, so the
spec is updated first (spec/stage2-answers), then the Stage 2 contract and
code. It is Stage 2 work, written on side branches and merged only after
Stage 1 is installed and checked.
