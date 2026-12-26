<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.5.0

The record of the seventh release: its candidates, each candidate's checklist and the go. It is kept at an early
alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.5.0.md`](../../../release-notes/0.5.0.md); what the release holds and how each part was
shown is the log of [`docs/plan/m5.md`](https://github.com/Ironkode787/ElektraWatt/blob/a475d4dac132018858b0c149b10dc7cf20360a51/docs/plan/m5.md). People are named by their role only.

0.5.0 is the release of M5, fluid power: the pneumatics of a machine designed, not only drawn (parts by kind, valve
terminals of a chosen size and over several pages, a cylinder driven in one step, sensors tied to their inputs, air
and force, tubes with their fittings, cut list and labels), with the mends that whole jobs worked through with the
program asked for. Hydraulics and simulation are not in it. Its gate is the owner's test and his go.

## 1. The owner's items

The items on file for 0.1.0 stand ([its dossier](../0.1.0/README.md) §1).

## 2. The candidates

| Candidate | Cut from | Checklist | State |
|---|---|---|---|
| `v0.5.0-rc.1` | `release/0.5`, the commit the tag names | [`checklist-rc.1.md`](checklist-rc.1.md) | Cut on 2026-12-25; its release build passed (verify, the guide, Windows x86_64, Linux x86_64, the sums, the draft prerelease) |
| `v0.5.0-rc.2` | `release/0.5`, the commit the tag names | [`checklist-rc.2.md`](checklist-rc.2.md) | Cut on 2026-12-26; its release build passed (verify, the guide, Windows x86_64, Linux x86_64, the sums, the draft prerelease). Promoted to `v0.5.0` on the owner's go |

The second candidate carries the mends that six new persona rounds and the reviews of the first candidate asked for.
Its list of mends was closed, and what was known and not mended is recorded in the release notes' known limitations.

Before each cut the whole check with the deep run passed on the PC and the whole check on the build machine, and
the release compile passed on both. Each checklist has the numbers and what was not run; the first also has a red
deep run before them.

## 3. What the candidate leaves open

The release notes' section 7 lists what is known not to work yet. The rows that M5 left are in
[the backlog](../../../plan/backlog.md), under "What 0.5.0 left".

Of the checklist, a review of the threat model (RC-01), SQLite's own list (RC-03) and the manual tests (RC-05) are not
done. Of the milestone's acceptance test, one criterion of the intake is not met as worded (the checklist of the
second candidate says what is left, FT-3042 to FT-3044) and the comparison of the air per double stroke is not made.

## 4. The go

Given by the owner on 2026-12-26 for `v0.5.0-rc.2`, after its release build had passed and the intake's last
criterion had been run on the candidate's code. The release manager fast-forwarded `main` to the working
branch, three commits of documents and of the guide's Dutch text past the candidate's, and dispatched the
promote from it the same day: its dry run listed the tag, the commit and the candidate's five files and changed
nothing; the real one created the tag `v0.5.0` on the candidate's commit and published the release `v0.5.0`,
marked latest, with the five files and the summary of the notes, and verified the published files against
`SHA256SUMS`. The release manager then read the published release back: not a draft, not a prerelease, the
setup, the AppImage, the two archives of `ew` and `SHA256SUMS`.

The released files are the candidate's. In the Dutch text of their guide three paragraphs of the tutorials
are English: the candidate's commit fails the repository's `translations` rule, which the release manager
read too late. The mend is on the branches and comes with 0.5.5.

What the owner's own test of the candidate covered is not on record here, and the manual tests (RC-05) are
not on record as run. What stood before the go is on record above and in the checklists, and what the
candidate leaves open is §3. What his use of the release finds becomes rows of the backlog.
