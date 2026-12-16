<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.4.5

The record of the sixth release: its candidates, each candidate's filled checklist and the go. It is kept at an
early alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.4.5.md`](../../../release-notes/0.4.5.md); what the release holds and how each part was
shown is the log of [`docs/plan/m4.5.md`](https://github.com/Ironkode787/ElektraWatt/blob/992989e2fda6651b7c7280a17c89f0557702bcb8/docs/plan/m4.5.md). People are named by their role only.

0.4.5 is the release of M4.5: fixes and hygiene after 0.4.0, no feature. Two audits written as tests (a part is
saved and placed as it was typed; a preview says what its command then does), the open rows a person meets at the
window, and the build and test loop made cheaper. After its first candidate the window's code was taken apart by
area, a fix round ran, and what a pass by simulated users found was mended or designed anew and built. Its gate is
the owner's test and his go.

## 1. The owner's items

The items on file for 0.1.0 stand ([its dossier](../0.1.0/README.md) §1). No new item is asked for 0.4.5. The
owner's own test of 0.4.0, the first step of the milestone's plan, was not made; his test of the first candidate
stood for it, and the release's gate is his go (§4).

## 2. The candidates

| Candidate | Cut from | Checklist | State |
|---|---|---|---|
| `v0.4.5-rc.1` | `release/0.4`, the commit the tag names | [`checklist-rc.1.md`](checklist-rc.1.md) | Cut on 2026-12-05. Its release build passed (run 30 of `release.yml`: verify, the guide in ten and a half minutes, the Linux and the Windows package, the sums and the draft). Tested by the owner; superseded by the second candidate |
| `v0.4.5-rc.2` | `release/0.4`, the commit the tag names | [`checklist-rc.2.md`](checklist-rc.2.md) | Cut on 2026-12-16. Its release build failed (run 31 of `release.yml`): verify and the guide passed; the Linux and the Windows package both ended at the release compile, on four functions and an import that only a release build refuses; no package and no draft. Superseded by the third candidate |
| `v0.4.5-rc.3` | `release/0.4`, the commit the tag names | [`checklist-rc.3.md`](checklist-rc.3.md) | Cut on 2026-12-16: the second candidate with that compile mended. Its release build passed (run 32 of `release.yml`: verify, the guide in eleven minutes, the Linux and the Windows package, the sums and the draft). Promoted to `v0.4.5` on the owner's go |

**Before the first cut** (2026-12-05), on the tip that the release branch was moved to: two reviews read everything
the milestone had changed in the program, by area, with no major finding; the whole workspace with the deep run
passed after its first run was red in the long fuzz alone ([its checklist](checklist-rc.1.md), RC-02); the pass by
simulated users was dropped on the owner's word, to get the candidate out.

**Between the two.** The owner tested the first candidate; what he found was mended in two rounds. The structure of
the code between the project and the window (the milestone's step 4a) closed on 2026-12-12, each of its packages
after its own review. A fix round of four lanes and their follow-ups closed on 2026-12-13 with a green deep run.

**Before the second cut** (2026-12-16):

- **No reviews by area.** On the owner's word the exit ran none: every lane since the first candidate had its own
  review. Each of the exit's eight builds had one that read the code, ran the built program and looked at the
  rendered screens at 1920 × 1080 and 2560 × 1440 in English and Dutch; a major finding went back to its builder, the
  minor ones were mended by the reviewer. Two builders whose work failed its third review were replaced by a fresh
  builder on a stronger model, as the owner's rule asks.
- **The pass by simulated users ran.** Four runs, each a person of a trade with a job sheet, on the build of the fix
  round's tip: grades 5, 4, 6 and 5 out of 10, no crash and no work lost. Its findings were sorted by the owner's rule
  into four classes: easy to mend; a cause to find first, then mended or designed; a redesign by a separate designer
  before any building; a limit of the simulated user or its harness, not addressed. Three lanes mended the easy ones
  and those whose cause proved small. Eleven designs were written with pictures and decided: the owner's questions as
  recommended, the title block by his choice of the wider column; the cabinet's own stored size was built before this
  candidate on his word. Seven builds made them: sections and dividers; the strips table with a part's accessory
  kind; the PLC card over pages; the job at New project and the layout's move; added parts on Replace; the cabinet's
  own size; the title block's wider column. What the pass wished for and what the reviews met older than their lanes
  are rows (FT-2578 to FT-2602).
- **The gates.** Before each merge the whole workspace check passed on the build machine, with `cargo xtask gen`,
  `api-guard` ("0 breaking, 658 additive" at the last) and `book-po --check`; the last ran 9,585 tests, all passed,
  5 skipped. Two gates' first runs failed only because a test passed its 120-second limit while other builds loaded
  the machine; each passed whole on its rerun (FT-2595).
- **The deep run.** The first deep run with the eight builds together, on the PC, was red: the long command fuzz
  failed at three seeds, and one window test passed the time limit of a test with nothing beside it. Two lanes found
  the causes, each with its own review ([the checklist](checklist-rc.2.md), RC-02): two faults older than 0.4.0 (an
  earth bond's wire alone at its pin stood in no wire list; a stepped box on the imported grid refused a side drag)
  and two expectations of the fuzz that had not followed a decision. The faults are mended with tests; the fuzz's
  laws were made exact and shown to catch faults planted on purpose; the slow test was cut into parts. On the code of
  the candidate the whole check with the deep run then passed on the PC (9,588 tests; 5 of 5 deep tests) and the
  whole check on the build machine (9,585 tests); the commit that writes this changes documents only.

## 3. What the candidate leaves open

The release notes' section 7 lists what is known not to work yet. Of the milestone's own plan these are open: the
revision overview's Pages column (it needs a design), the lines through three tags on the sample's pneumatics page,
and whether a wire drawn again takes its old number (the owner's ruling). From the fix round: a damaged project's
findings shown only as a count, a PLC module's part use typed rather than chosen, and two rules for a valve
terminal's supply. From the exit, as rows: the six wishes of the simulated users (a note on a layout page, a picture
of a page, the plate's tags and hole measures, zoom in the print preview, the Order number column, cores by colour);
faults older than their lanes that the reviews met (PLC cards after a move or a removal, an older project's cover,
small faults of the window, English left in a Dutch window, the Replace card's list rows, Properties after an Undo of
Change its cabinet…, two kinds of wire that no list holds); what a build left for later (a strip's Renumber, a
filter by accessory kind, a check of a plate outside its cabinet, first lines on the strips' and the cabinet's
cards); two questions for a decision (a script that gives a part the window greys; Apply without a plan from the
part dialog); and two of the build loop (a gate beside other builds, a guide page that pins a growing count).

## 4. The go

Given by the owner on 2026-12-16 for `v0.4.5-rc.3`, after its release build had passed (run 32 of
`release.yml`). The release manager fast-forwarded `main` to the working branch, one commit of documents past the
candidate's, and dispatched the promote from it the same day: its dry run listed the tag, the commit and the
candidate's five files and changed nothing; the real one created the tag `v0.4.5` on the candidate's commit and
published the release `v0.4.5`, marked latest, with the five files and the summary of the notes, and verified
the published files against `SHA256SUMS`. The release manager then read the published release back: not a draft,
not a prerelease, the setup, the AppImage, the two archives of `ew` and `SHA256SUMS`.

What the owner's own test of the candidate covered is not on record here, and the manual tests (the installers on
a real desktop, a printer, a screen reader) are not on record as run. What stood before the go is on record
above: each lane's review, the pass by simulated users, the gates, the deep run, and what the candidate leaves
open (§3). What his use of the release finds becomes rows of the backlog; none of the rows open at the cut was
held to be a reason not to release.
