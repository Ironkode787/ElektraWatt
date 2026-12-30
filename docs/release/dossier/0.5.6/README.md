<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.5.6

The record of the ninth release: its candidate, the candidate's checklist and the go. It is kept at an early
alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.5.6.md`](../../../release-notes/0.5.6.md); what the release holds is the plan of
[M5.6](../../../plan/m5.6.md). People are named by their role only.

0.5.6 is the release of M5.6, papers one can build from: four places where a paper for the workshop was quietly
wrong are right, what the owner met at the window in his test of 0.5.5 is mended, and a part holds its documents.
Its gate is the review round before the candidate and the owner's go.

## 1. The owner's items

The items on file for 0.1.0 stand ([the procedure](../../README.md) §2).

## 2. The candidate

| Candidate | Cut from | Checklist | State |
|---|---|---|---|
| `v0.5.6-rc.1` | `release/0.5`, the commit the tag names | [`checklist-rc.1.md`](checklist-rc.1.md) | Cut on 2026-12-30 |

Before the cut the candidate was reviewed in three areas: the papers, on a project made from nothing, released,
changed and released again; parts, contacts and a part's documents; and the window, with the owner's eleven
items done as he would do them, at both sizes and in Dutch. What the reviews found was sorted once and the list
then closed: the faults a person meets in ordinary work were mended and looked at again by the reviewer that
found them, and the rest is a row of the backlog or a known limitation.

The whole check with the deep run ran on the PC and on the build machine, and the release compile passed on
both. The checklist has the numbers, the one lint that was red on the PC and why, and what was not run.

## 3. What the candidate leaves open

The release notes' section 7 lists what is known not to work yet. The rows that M5.6 left are in
[the backlog](../../../plan/backlog.md).

Of the checklist, a review of the threat model (RC-01), SQLite's own list (RC-03) and the manual tests (RC-05) are
not done. No advisory is waived. No sentence of the known limitations was tried in the program for this
release, and no reviewer read a real maker's parts file or used the file dialog of Windows: the owner's own test
is the one that counts for a part's documents.

## 4. The go

Not given yet. The candidate is a draft that nobody outside the project sees. The owner's go promotes it.
