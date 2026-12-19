# Writing guide (APPROVED 2026-12-18, user: "Im good with the guide")

How everything the reader sees is written: on-screen text (buttons, menus,
messages, warnings, tooltips, empty lists), Help, and What's New. The
**words** for things come from `claude/glossary.md`; this guide is about how
the **sentences** are put together.

It replaced `claude/help-style.md` (deleted 2026-12-18) and the voice, length
and words parts (sections 1-3) of `claude/plans/help-style-guide.md` (that
plan's links, page template, look and decisions stay).

Choices approved by the user, 2026-12-18:
1a one guide for screen text, Help and What's New; 2a everyday contractions,
negative ones included; 3a "we" in What's New only; 4b the published release
notes (1.0.30 to 2.0.4) are rewritten to this guide too.

Drawn from: Microsoft Writing Style Guide (brand voice), Google developer
documentation style guide (voice and tone), Apple Human Interface Guidelines
(writing) and its UX writing team, Chromium "10 steps to better user-facing
strings", GOV.UK clear language and sentence length, Mailchimp content style
guide, and release-note guides from ProductPlan, Appcues and Monday.com.

## 1. The voice

Write like **a knowledgeable friend who uses the program too**, sitting next
to the reader. Friendly, calm and clear. Never a manual, never a salesperson.

- The voice stays the same everywhere. The **tone** changes with the moment:
  - Help and What's New: relaxed and helpful.
  - Empty lists and tips: light and encouraging.
  - Warnings: calm and direct.
  - Errors: calm, sorry-free, and focused on what to do next.
- No slang, no jokes, no exclamation marks.
- No filler: please, simply, just, easily, basically, note that, in order to.

## 2. The method (do this for every line)

1. **Say it out loud first**, as you'd tell a friend at the desk. Write that
   down.
2. **Make the reader the subject** where it fits: "You can undo this", not
   "This can be undone".
3. **Lead with what matters most** to the reader: the result, the next step
   or the reason, not the program's inner workings.
4. **Say what they can do**, not only what failed or isn't allowed.
5. **Read it aloud again.** If you stumble, run out of breath or it sounds
   like a telegram, rewrite it.

## 3. Sentences

- **Vary the length.** Most sentences under 20 words; none over 25. A short
  sentence after a longer one reads well.
- **Join ideas that belong together** with and, so, but, when, until, because.
  Don't chop a thought into two-word fragments.
- **Keep the little words**: the, a, it, is, there. Dropping them makes text
  sound clipped ("Nothing is open afterward." "Input stays.").
- **Active voice, present tense.** "The program keeps a copy", not "A copy
  will be kept".
- **Contractions are welcome**: you'll, it's, there's, can't, don't, isn't,
  won't. Avoid the awkward ones: should've, could've, it'd, there'll.
- **Positive wording**: "Stop the profile to import" rather than "Import is
  not possible while running".
- Paragraphs: at most 3 sentences on screen and in Help.
- US English (color, center), as the glossary says.

## 4. Who's talking

- **You** is the reader, everywhere.
- **We** only in What's New ("We fixed a freeze when…"). Never in the program
  or Help.
- **The program** in sentences, **Gremlin-Platforms** in titles (glossary).
- Never "the user", "I" or "our".

## 5. By kind of text

### Buttons and menu items

- A verb and its object, 1 to 3 words, Title Case: **Export Device…**,
  **Save Module**, **Restore Import**.
- Confirmation boxes name the outcome, not Yes / No / OK, where the program
  can: **Replace**, **Keep Both**, **Discard Changes**.
- "…" when the item opens a window that asks something more.

### Messages and warnings

Three parts, in this order, each only when it's needed:

1. **What happened**, in the reader's terms.
2. **Why**, when it helps them.
3. **What to do now**.

No blame ("You entered…"), no code names, no bare error numbers. Sentence
case, a full stop at the end of full sentences.

### Errors

Same three parts. Say sorry only when the program itself failed badly
(a lost file), and never more than once. Give the file name or the device
name, so the reader knows which one.

### Tooltips

- One sentence, at most two, saying what the control does or why it's grey.
- Exception (D-PROGRAM-PLUGINS, 2026-12-19): the "?" on a section heading of a plugin window may hold up to three short sentences: what the section is for and what to do.
- Never the only place an essential fact lives: if the reader must know it,
  it goes on the screen.
- No full stop after a fragment; a full stop after a full sentence.

### Empty lists and first-time screens

Say what will appear here and how to get it, in one friendly line:
"No keys yet. Choose **Add Key…** or press a key to add it."

### Help

- Keep `claude/plans/help-style-guide.md` sections 4a (links) and 5 (page
  template): heading, what it's for, how to, what you see, good to know.
- Task headings start with a verb: "Copy a setup to another stick".
- Open each topic with one or two sentences on **why you'd want this**.
- Steps: one action per step, but written as a sentence ("Double-click your
  stick to open **Device Bindings**."), not a command fragment.
- Explain a term the reader can't avoid the first time, in plain words:
  "vJoy (a virtual joystick that games read like a real stick)".
- On-screen words in **bold**, exactly as on screen; menu paths with "›";
  keys as **Ctrl+Z**.

### What's New

- **Summary**: two or three sentences on what this version means for the
  reader, starting with the biggest change. Written to the reader ("you").
- **Sections** stay as they are: ✨ New Features, 🔧 Improvements,
  🔄 Changed, 🐛 Fixes.
- **Each entry**: a **bold heading in sentence case that says what the
  reader gains or what's fixed**, then one or two sentences in plain words.
  - New and Improved headings start with a verb, as a benefit: **See the
    real size before you export**.
  - Fixes say what went wrong, from the reader's side: **No more freeze when
    importing a Logical Device file**.
  - "We" is allowed: "We fixed…", "We moved…".
- Never: "various improvements", code names, internal names (wires, module
  file, claim) unless the reader sees them on screen.
- Read the entry aloud to someone who has never seen the code. If they ask
  "so what?", the benefit is missing.

## 6. Before and after (real text)

### Messages and warnings

| Today | Following this guide | Why |
|---|---|---|
| Every action of this input in this mode goes. The input stays. | This removes all of this input's actions in this mode. The input itself stays. | Clipped; "goes" is unclear |
| Run did not stop, so nothing was started. | The profile is still running, so the new one didn't start. Stop it, then try again. | Says what to do next |
| Its bindings send to no vJoy in the ticked profiles. | None of the profiles you ticked use a vJoy for this stick. | Reader's terms, plain order |
| Importing "name.gmap" would change nothing on the device | "name.gmap" matches what's already on this device, so there's nothing to import. | Leads with the reason |
| No profile has bindings for it: there is nothing to save. | None of your profiles use this device yet, so there's nothing to save. | Natural joining word |
| No profile is open, so the file will have no wires. | No profile is open, so the file won't include any actions. Open a profile first if you want them. | No internal word; next step |
| Not written. It is still only on this screen. | This isn't saved yet. It's only on this screen until you save. | Fragment made whole |
| Nothing is saved yet: to undo, load the profile again without saving. | Nothing is saved yet. To undo this, reload the profile without saving. | Two clear sentences |
| No stick is plugged in now: plug one in to copy onto it. | No stick is plugged in right now. Plug one in to copy onto it. | Colon used as a joint |
| Nothing to add: no image found. | There's no image here to add. | Says it once |
| The action editor has changes that are not saved. | You have unsaved changes in the action editor. | Reader as subject |
| Checks, names, and the device image on this screen are not saved. Close without saving and they will be lost. | You haven't saved the ticks, names or device image on this screen. If you close now, they'll be lost. | Reader as subject, contractions |
| HidHide update not finished: devices aren't hidden | HidHide didn't finish updating, so your devices aren't hidden yet. | Whole sentence |
| Couldn't clear the trace file: (reason) | The program couldn't clear the trace file: (reason). Close any program that has it open, then try again. | Adds what to do |
| No controls reported. For a stick, check that Windows sees it (Set up USB game controllers). | This device isn't reporting any controls. If it's a stick, check that Windows can see it in **Set up USB game controllers**. | Leads with the device |

### Tooltips and hints

| Today | Following this guide |
|---|---|
| Undo (Ctrl+Z) in this window puts it back until the profile is saved or closed. | You can undo this with Ctrl+Z until you save or close the profile. |
| Tick the outputs this module may use; clear a check box to let it go. | Tick each output this module can use. Untick one to free it. |
| Press a control on the device to claim it for this module; clear its check box to let it go. | Press a control on the device to add it to this module. Untick it to remove it. |
| Pick a line to see why it is listed and what you can do. | Pick a line to see why it's here and what you can do about it. |
| Inputs the running profile handles, as they happen | Shows each input the running profile handles, as it happens |

### Empty lists

| Today | Following this guide |
|---|---|
| No connected device sends to vJoy. | None of your connected devices send to vJoy yet. |
| No other stick is plugged in now. | There's no other stick plugged in right now. |
| No templates yet. File › Templates › Save Layout as Template… keeps the current layout. | No templates yet. To keep this layout as one, choose **File › Templates › Save Layout as Template…**. |

### Help

| Today | Following this guide |
|---|---|
| Opened any other way, it opens on the device you used last in it. When that device is gone, the list starts with nothing selected. | If you open it from the menu, it shows the device you used last. If that device is gone, nothing is selected. |
| Help is one book in chapters. It explains every window and setting, and can point you to them. | Help explains every window and setting, chapter by chapter, and can take you straight to them. |
| The Device Library keeps every device the program has known, with copies of their settings and bindings. You can always go back to an earlier copy. | The Device Library remembers every device you've used, with copies of its settings and bindings, so you can always go back to an earlier setup. |
| Press each control you will use (or tick it), then choose Save Module. | Press each control you'll use, or tick it, then choose **Save Module**. |

### What's New

| Today | Following this guide |
|---|---|
| This version makes Export / Import Device safe to rely on and fixes Undo in the Device Library. | You can now count on Export and Import to move a device's whole setup, and Undo in the Device Library puts back exactly what changed. |
| **Honest File Size**: the size shown for Export now counts the module file, images, output modules and actions for the modes you tick, and it changes when you tick or untick a mode. | **See the real size before you export.** The size now includes everything that goes into the file, and it updates as you tick or untick modes. |
| **Import Ignored Wording**: the popup now reads … | **Imports that change nothing now say so.** The message tells you the file already matches the device, so you know nothing went wrong. |
| **Stop the Profile to Import**: while a profile runs, Import and Restore Import are grey, and a tooltip says … | **Importing waits until you stop the profile.** While a profile runs, Import and Restore Import are greyed out and tell you why. If an import is refused, nothing is written. |
| **Freezes When Importing**: importing the OSC file … froze the program and lost unsaved work. | **No more freezes when importing.** Importing an OSC or Logical Device file, or importing onto a stick with unsaved changes, could freeze the program and lose your work. We fixed it. |
| **Imported Actions Follow the Stick**: an action in the file that names the exported stick now names the stick you import onto. | **Actions follow the stick you import onto.** Actions that pointed at the original stick now point at the new one. Actions for other devices stay as they were, and the warning tells you about them. |

## 7. Checklist before text is committed

- Read aloud: does it sound like a person talking?
- Is the reader the subject where it fits?
- Does a message say what to do next?
- No sentence over 25 words, no paragraph over 3 sentences.
- Words match the glossary and the screen.
- No filler words, no exclamation marks, no internal words.

## 8. Automatic check (after the rewrite)

The guard test planned in `claude/plans/help-style-guide.md` section 7 is
widened to on-screen text and What's New: it fails on a sentence over 25
words, a paragraph over 3 sentences, a spec or decision number, a filler
word, an exclamation mark, or a glossary "instead of" word.
