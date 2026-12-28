<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.5.5

The record of the eighth release: its candidate, the candidate's checklist and the go. It is kept at an early
alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.5.5.md`](../../../release-notes/0.5.5.md); what the release holds is the plan of
[M5.5](https://github.com/Ironkode787/ElektraWatt/blob/581de672ea5ad54d033f82ffc3030079dc9b86c3/docs/plan/m5.5.md). People are named by their role only.

0.5.5 is the release of M5.5, a hygiene pass with no new functions: a number that can be read two ways is refused
or asked about, lists and pages are right in more cases, the program's words are plainer and the Dutch window
has one word for one thing. Its gate is the review round before the candidate and the owner's go.

## 1. The owner's items

The items on file for 0.1.0 stand ([the procedure](../../README.md) §2).

## 2. The candidate

| Candidate | Cut from | Checklist | State |
|---|---|---|---|
| `v0.5.5-rc.1` | `release/0.5`, the commit the tag names | [`checklist-rc.1.md`](checklist-rc.1.md) | Cut on 2026-12-28; its release build passed (verify, the guide, Windows x86_64, Linux x86_64, the sums, the draft prerelease). Promoted to `v0.5.5` |

Before the cut the candidate was reviewed in four areas (the window, a work session, the documents, the screens
at the second size and in Dutch), and each sentence of the known limitations was tried in the program. What the
reviews found was sorted once and the list then closed: the faults a person meets in ordinary work were mended
and judged again by the reviewer that found them, and the rest is a row of the backlog or a known limitation.

The whole check with the deep run ran on the PC and the whole check on the build machine, and the release compile
passed on both. The checklist has the numbers, the one deep test that was red and why, and what was not run.

## 3. What the candidate leaves open

The release notes' section 7 lists what is known not to work yet. The rows that M5.5 left are in
[the backlog](../../../plan/backlog.md), and the plan of [M5.6](../../../plan/m5.6.md) takes the most pressing.

Of the checklist, a review of the threat model (RC-01), SQLite's own list (RC-03) and the manual tests (RC-05) are
not done. One advisory is waived with a date (RC-03).

## 4. The go

Given by the owner on 2026-12-27, before the cut: the candidate is released as 0.5.5 once it is done. The owner
did not test this candidate by hand before the release. What stood before the release is on record above and in
the checklist, and what his use of the release finds becomes rows of the backlog.

The release manager fast-forwarded `main` to the candidate's commit and dispatched the promote from it on
2026-12-28: its dry run listed the tag, the commit and the candidate's five files and changed nothing; the
real one created the tag `v0.5.5` on the candidate's commit and published the release `v0.5.5`, marked
latest, with the five files and the summary of the notes, and verified the published files against
`SHA256SUMS`. The release manager then read the published release back: not a draft, not a prerelease, the
setup, the AppImage, the two archives of `ew` and `SHA256SUMS`.
