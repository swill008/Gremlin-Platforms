# BINDING-FLOW Stage 1: questions for the user (2026-12-23)

**Answered 21:15: "all approved as recommended"** (questions 1-8 as written here, and two asked in the chat:
9 a) overnight, take each new question's recommended option, mark it "taken as recommended overnight" in the spec and
this file, list them for the user in the morning; questions that would remove a feature or change a safety rule wait;
10 a) install on the user's PC overnight once the end-of-stage build passes its suites and the picture compare,
with the data folder backed up first and the previous installer kept).

The building agents and the helper box's reviews raised these points. Each one touches what you see or a rule in the
spec, so the lead did not decide them. Questions 2, 3 and 4 are being built the recommended way for now (so the work
does not stop); choosing another option means a small fix (timings.md: agent fix, 3-8 min each). The others wait for
your answer. The wave 2 addendum's questions will be added below as 9, 10, 11 ... when it is finished.

"All a" is fine, or name the exceptions.

## From wave 1 (the converter and the engine)

1. **Converted bindings and the label "Root": drop the default label?**

    Old profiles gave every binding's top action the default label "Root". When the converter turns an old profile into
    the new format, that label would become the binding's Note, so every converted binding would show the Note "Root"
    (102 of the test files have it). Nobody typed it: it is the old program's default.

    - a) (recommended) Drop the label when it is exactly the default "Root"; keep any other label as the Note. Effort:
      agent fix, 3-8 min (timings.md).
    - b) Keep it as the Note "Root" on every converted binding. Effort: none.

2. **Library actions no binding uses: keep them as boxes nothing reaches?**

    An old profile can hold library actions that no binding uses. The converter now keeps each one as a box nothing
    reaches (it shows in the editor where it was placed, with the "nothing reaches this box" hint) and lists it in the
    converter's report. A builder checked the engine's code: such a box never runs (not at Run, not at Stop, not at a
    mode change), because the engine only builds what a binding reaches.

    - a) (recommended) Keep them and list them in the report (built this way now). Nothing from the old file is lost.
      Effort: none.
    - b) Leave them out and list them in the report as "not carried over" (the original file in the Old layout folder
      still holds them). Effort: agent fix, 3-8 min.

3. **Wait rounds in the Path row and the editor's lights: number only the rounds of a loop?**

    The spec says each round of a Wait LOOP is its own record, marked "round N" (06 S196), and a box in a Wait loop shows
    "round 3" (16 S108). It does not say what a plain Wait delay (no loop) shows when its delayed send goes out later.

    - a) (recommended) Only a Wait box in a loop numbers its rounds. A plain delay's later send is its own record with
      no number. (Built this way now.) Effort: none.
    - b) Number every delayed send from a Wait box, loop or not. Effort: agent fix, 3-8 min.

4. **Inputs that have a name but no binding: list them in the converter's report?**

    The file writer never writes an input that has no binding (04 S68). So when the converter meets an input whose
    bindings reach nothing, the input's name and OSC id cannot be kept without changing every normal save as well.

    - a) (recommended) The writer stays as it is; the converter lists each such input by name in its report as not
      carried over (built this way now). Nothing is lost silently, and normal saves do not change. Effort: none.
    - b) Change the writer so an input with a name or OSC id is saved even with no binding. Normal saves change too: an
      input whose last binding you remove would keep its name. Effort: agent fix, 3-8 min, plus a spec change to 04 S68.

## From wave 3 (test data, guards, the map)

5. **Tests that compare with answers the old Python program recorded, where the answer shows the old format.**

    Many tests compare the new program with answers the old Python program recorded. After the test files are
    converted, the inputs are in the new format, but some recorded answers still show the old format (old action lists
    or the old top action), because Python never gave an answer in the new format. Your answer 21 dropped whole tests of
    this kind for two groups. The known files: the window placement answers (690 cases, where every case also holds the
    two pane settings that are being removed), the unknown-sections answer (question 6), and 6 cases of the History
    description answers. Others are found when the test data is converted.

    - a) (recommended) Make the new program give the affected answers again, and check that each change touches only the
      old-format parts. Any other change is reported as a fault and never accepted. The tests are renamed, since they no
      longer hold only Python's answers. Every case is kept. This is how the 8 stored action outputs were redone today.
      Effort: no timing data; rough guess one small generate-and-check step per file.
    - b) Drop only the cases whose answer depends on the old format, and keep the rest. Against: some files would lose
      all their cases (every window placement case holds the pane settings). Effort: rough guess, small per file.
    - c) Drop each such test whole, as answer 21 did. Against: it also drops the cases that still hold. Effort: small.

6. **The saved answer for "unknown sections are dropped on save": change only its version number?**

    A test loads an old file with a comment, a namespace and an unknown section, saves it, and compares the result byte
    for byte with what Python saved. The new program always saves version 17, so Python's recorded `version="16"` can
    never match. Nothing else in that file changes in the new format.

    - a) (recommended) Keep Python's recorded text and change only the version number to 17. If anything else then
      differs, it is reported as a fault in the new program. Effort: agent fix, 3-8 min.
    - b) Make the new program write the answer again and check that only the version line changed. Against: if the new
      program is wrong, the new answer would pin the fault. Effort: the same.
    - c) Drop the test. Against: it is the only test that unknown sections, comments and namespaces are dropped on
      save. Effort: none.

7. **Map to Mouse in a box nothing reaches: which settings should its dialog show?**

    Map to Mouse shows its Button mode and its Motion settings by the type of the input it is on (button, axis or hat).
    In the new editor a box takes the type of the connections that reach it (16 S6). A box nothing reaches (after a
    delete, or an unused action kept by the converter, question 2) has no type, and the spec does not say what its
    settings show. In the old tree editor every action sat under a binding, so this never came up.

    - a) (recommended) Show the Button mode and all three Motion parts (button, axis and hat) until a connection gives
      the box a type; then only that type's part. The box's saved settings stay visible and can be changed before it is
      connected. Effort: part of the wave 2 forms work (no extra step).
    - b) Show none of the type parts until a connection gives the box a type. Against: settings the box holds cannot be
      seen or changed until it is connected. Effort: the same.

8. **A word in the glossary that differs from the word the built program shows: which wins?**

    The glossary rows for Stage 1 were approved before the build. At the end of the stage, the map keeper checks the
    built program's words and the Help against them. No rule says what happens when they differ.

    - a) (recommended) The glossary wins: the program text or the Help is changed to the glossary's word in the end-of-
      stage fix round, and every difference is listed for you in the stage report, so you can ask for a glossary change
      where the built word is better. Effort: part of the end-of-stage fix round.
    - b) Each difference comes to you as a spec change first, and the code waits for your answer. Against: one question
      per word, and the build waits. Effort: the same, plus the waits.

## Taken as recommended overnight (question 9 a)

(none yet)
