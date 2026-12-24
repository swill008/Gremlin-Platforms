# Map fragments

An agent that changes program code does not edit the map pages. It writes
its lines for sections 2, 3, 4, 5, 10 and 11 as one fragment file here and
commits it on its own branch. The map owner runs `tools/apply_map_fragments.py`
after the merge; it puts each entry at the end of its section and deletes the
fragment files. Section 8 (statements) and 12 (decisions) are the spec, not
fragments: they change only through the change-control rule.

## File name

`<branch name with / replaced by ->.md`, for example the branch `act/stage2`
is `act-stage2.md`. This README is the only other file here.

## Format

One entry per block. A block is:

    page: <NN>
    section: <2|3|4|5|10|11>
    <the entry text, exactly as it will go on the page>

Blocks are separated by a blank line, so an entry has no blank line inside it
(an entry is normally one bullet line). The entry is appended after the last
line of that section, in file order, with the page's own line endings.

## Example

    page: 06
    section: 2
    - `native/crates/core/src/example.rs` (new, 120 lines; branch act-stage2): what it owns, in one line.

    page: 06
    section: 10
    - **EXAMPLE-GAP** (2026-12-24, open; S196): what is missing and where it is tracked.

## What the tool refuses

- an entry line that looks like `page: N` or `section: N` (a blank line is missing between blocks), or that starts with `#`;
- an entry already on the page as the same run of lines;
- a page number with no `NN-*.md` page, or a section the page does not have;
- a section other than 2, 3, 4, 5, 10, 11;
- an entry that appears twice in the fragments, or is already in that
  section of the page.

If anything is refused nothing is written. `python -I tools/apply_map_fragments.py --check`
lists what would be done and writes nothing. After applying, the tool prints the
S and Q recount (`tools/count_s_q.py`) and any README table cell that differs;
`python -I tools/count_s_q.py --update-readme` rewrites those cells.

The guard test `test_program_map_covers_files.py` also counts the section 2 entries in these
files, so a branch passes before the map owner applies them.
