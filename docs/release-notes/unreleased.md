<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.4.0, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-variant` or `text-change`; a fix is a
`behaviour-change`. `cargo xtask api-guard` reads the `format-variant` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- `behaviour-change`: two identical auxiliary blocks added to one device both stand in the cabinet: an added part that mounts by itself waits in Unplaced devices on a row of its own, Place puts the blocks one after the other, and each block's contacts take their pins at its own placement. A placement records the block's number in the new optional member `added` of `placement`; a placement saved before realises the part it names as it did. An added part that mounts by itself and has no placement is now listed in Unplaced devices and reported by EW-LAY-001, in a project saved before as well.
- `behaviour-change`: where a device uses one part more than once, its added parts read apart by their number ("-101F1 · EW-GEN-MCB-4 · added part 2"): in Unplaced devices, in EW-LAY-001 and EW-LAY-003, in the assembly list's note and in a placement's Realised part and its choices; dragging or picking a row places the block it names, and the placement made is selected.
- `behaviour-change`: an added part taken off its device takes its placement out of the cabinet layout in the same step, which the toast says; undo brings both back. The device's own placement is its place in the cabinet: Choose part and every replacement carry it to the new part, also where a block uses the same part, clearing the own part leaves it in place without a part, and it never takes over a block. No part use has two placements, whatever the file holds: a placement left without one (a file edited by hand, or an own placement a part change did not carry before) realises nothing (no pins), EW-LAY-003 names it, and offers "Realise the primary part" only where that part use is free.
- `behaviour-change`: what a placement stands for and whether a device is placed are each answered once. A device's place without a part (its own part cleared) stays the unknown square with an empty Realised part when a part is added after: the added part waits in Unplaced devices as a part of the device, EW-LAY-001 names that part and never says the device is not placed, Replace part… on the place chooses the device's part, and once the added part is placed beside the place the legend lists it once. A second placement without a part of a device that has its place is reported by EW-LAY-003 as a second place. Two parts of one device without an added-part number (a table import) keep their placements by their part when they are swapped or one is taken off, and the toast names the part that left.
- `api-add`: `layout.place` and `layout.move` take `added`, the number of the added part to realise; `tool.place_layout` takes `added` as well.
- `behaviour-change`: a project made from a basic project, a copy of pages and a macro keep both of two PLC channels of one module with one number (data an import or a script left, which EW-CORE-008 reports) instead of giving both one ID: the channel holding the derived ID keeps it and the other takes one of its own, the same on every replay; a project made from a basic project keeps two stored ways of one wire so as well.

- `text-change`: every row the layout makes of a placement, a rail or duct, a mounting surface and a hole has its explanation in the tooltip of its label, the heading over one item of a list is its own name or the list's singular with its number ("Party 5" for "Parties 5"), the numbering scheme and the Libraries group "In this project" read in the window's language, and a row's label follows a language switch.
- `text-change`: what an importer keeps of its source reads in words that name it ("QET title block", "EPLAN part") in Properties, the project's drawing and frame settings and default for wires read in words, and the company's logo is a row of its own beside its notice; none reads by its stored name.
- `text-change`: a value's chip names the library copy it comes from by its part number and version, not by two identifiers, and a generated page's block by its title ("untitled" without one).
- `behaviour-change`: a command log recorded with `--record` writes each command in its struct's form (docs/design/17-commands-cli.md §2.1): a move by drag or arrow keys records `"delta":[0,0]`, a usual medium `"discipline":"pneumatic"`; the log replays as before.
- `behaviour-change`: the sentence after Update library, after an EPLAN set's update and after the paste's update counts the library copies the update changed ("1 library copy updated." where a part drawn otherwise said "3"), and says "No library copy needed updating." where it changed none, not "1".
- `behaviour-change`: the Find card counts the distinct records its replace changes: a record with two replaced fields is one record, not two, and a count of one is said in the singular ("2 results on 1 record").
