# Next features: Sensitivity from the input module card; disconnected device cards

Recorded 2026-12-11 (user: "lets save this as the next set of features in the
program map"). Planning only: no spec statements, decisions or code until the
user answers the questions below and says build. Map entries: 03 sections 9
and 10 (DISCONNECTED-CARDS), 05 sections 9 and 10 (SENSITIVITY-FROM-CARD).

## Feature 1: Sensitivity from the input module card (SENSITIVITY-FROM-CARD)

User, 2026-12-08: "I want the gui to be with the input modules and to allow
the rightclick on the bindings as we have it now ... right click on the module
then selected sensitivity, this will allow to configure the full controller
axis."

Today: **Sensitivity…** opens only from one axis row's right-click menu on the
bindings page (05 S126); the window edits that axis, with "Apply to other axes
on <device>" for the rest; Save writes Axis Sensitivity actions (and a
Condition for Precision) into each axis binding of the profile (05 S156).

Proposal: keep the binding right-click; add **Sensitivity…** to the input
module card's right-click menu (03, StatusCard menu), opening the same window
with a list of the device's axes on the left (a dot on axes that already have
sensitivity). Both ways in edit and save the same thing.

Sketch (window opened from the card):

```
┌ Sensitivity — VKB Gladiator ─────────────────────────────┐
│ Axes            │  Control style  ● Center  ○ One end    │
│ ▸ X       ●     │  Gentle at  ...  Curvature  ...        │
│   Y       ●     │  [ chart ]                             │
│   Rz            │  Precision ...                         │
│   Slider        │                                        │
│ ● = has sensitivity           [Remove]  [Cancel] [Save]  │
└──────────────────────────────────────────────────────────┘
```

Open questions (option a recommended):

1. Where the settings are kept: a) in the profile bindings, as today (the card
   is a second way in; one owner); b) in the input module, applied to every
   profile before the bindings (new layer; Precision moves or stays
   profile-only; a rule for an axis also shaped in a binding).
2. How the window shows the device's axes when opened from the card: a) axis
   list on the left with a dot on axes that have sensitivity, "Apply to other
   axes" kept; b) all axes stacked in one scrolling page; c) one tab per axis.
3. Edits when switching axes in the window: a) each axis keeps its edits until
   Save or Cancel; Save writes every changed axis, one Undo step each
   (as D-05-KEPT-EDITS); b) ask "Save changes to X?" on switch.

Spec it would touch: 05 S126, S155, S156, S157; 03 card menu (S88 list).

## Feature 2: Disconnected device cards with a show/hide filter (DISCONNECTED-CARDS)

User, 2026-12-08: "I want to show disconnected devices module cards, with a
filter to show them or hide them on the main home screen."

Today: an unplugged device's card goes (03 S96); its place in the card order
is kept so it returns in the same spot (S81); stacks drop cards that are not
showing (03 Q10). Upstream (R13 and develop, checked with git 2026-12-08)
lists connected devices only; its 2026-11-23 commit c479d342 only fixes input
names of disconnected devices in Conditions.

Open questions (option a recommended):

4. Which disconnected devices get a card: a) every device with a module folder
   (seen before); b) only devices the open profile uses.
5. Look and behaviour: a) greyed with a "Not connected" tag; menu keeps
   Sensitivity, Module Setup (view only, Save already refused by S46), Image
   and Delete Device, the rest greyed with a reason; keeps its place in order
   and stacks (closes Q10); b) same look as a connected card with a small tag.
6. The filter: a) a "Show disconnected" switch on the Home band, on by
   default, remembered across restarts; b) the same, off by default; c) inside
   the existing Home filter or menu.

Spec it would change (needs the user's sign-off first): 03 S96 (unplugged card
goes), Q10 (stacks), S81 wording, S90a callers, Home band statements.

## Effort (claude/timings.md)

- Feature 1 with 1a: 10-20 min of agents (row "Sensitivity window stage 2",
  agent feature, took 22 min); 1b: no timing data yet, rough guess 60-90 min
  plus a design round.
- Feature 2: ~10 min (agent feature batch).
- Plus lead checks and map ~5 min, quick tests, build and install, CI ~25 min
  in the background.
