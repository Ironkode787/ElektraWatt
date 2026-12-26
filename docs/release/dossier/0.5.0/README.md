<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.5.0

The record of the seventh release: its candidates, each candidate's checklist and the go. It is kept at an early
alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.5.0.md`](../../../release-notes/0.5.0.md); what the release holds and how each part was
shown is the log of [`docs/plan/m5.md`](../../../plan/m5.md). People are named by their role only.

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
| `v0.5.0-rc.2` | `release/0.5`, the commit the tag names | [`checklist-rc.2.md`](checklist-rc.2.md) | Cut on 2026-12-26; its release build passed (verify, the guide, Windows x86_64, Linux x86_64, the sums, the draft prerelease) |

The second candidate carries the mends that six new persona rounds and the reviews of the first candidate asked for.
Its list of mends was closed, and what was known and not mended is recorded in the release notes' known limitations.

Before each cut the whole check with the deep run passed on the PC and the whole check on the build machine, and
the release compile passed on both. Each checklist has the numbers and what was not run; the first also has a red
deep run before them.

## 3. What the candidate leaves open

The release notes' section 7 lists what is known not to work yet. The rows that M5 left are in
[the backlog](../../../plan/backlog.md), under "What 0.5.0 left".

Two places wait for 0.5.0 to be out, as they did for 0.4.5: the front page (`README.md`: the download links, the file
names, the release notes' link and the row Released) and the latest dossier named in
[the release procedure](../../README.md) §6. `SECURITY.md` names 0.5.x as the supported line already.

Of the checklist, a review of the threat model (RC-01), SQLite's own list (RC-03) and the manual tests (RC-05) are not
done. Of the milestone's acceptance test, one criterion of the intake is not met as worded (the checklist of the
second candidate says what is left, FT-3042 to FT-3044) and the comparison of the air per double stroke is not made.

## 4. The go

Not given yet.
