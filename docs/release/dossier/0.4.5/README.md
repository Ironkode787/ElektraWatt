<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.4.5

The record of the sixth release: its candidates, each candidate's filled checklist and the go. It is kept at an
early alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.4.5.md`](../../../release-notes/0.4.5.md); what the release holds and how each part was
shown is the log of [`docs/plan/m4.5.md`](../../../plan/m4.5.md). People are named by their role only.

0.4.5 is the release of M4.5: fixes and hygiene after 0.4.0, no feature. Two audits written as tests (a part is
saved and placed as it was typed; a preview says what its command then does), the open rows a person meets at the
window, and the build and test loop made cheaper. Its gate is the owner's test and his go.

## 1. The owner's items

The items on file for 0.1.0 stand ([its dossier](../0.1.0/README.md) §1). No new item is asked for 0.4.5. The
owner's own test of 0.4.0, the first step of the milestone's plan, was not made; his test of this candidate stands
for both.

## 2. The candidates

| Candidate | Cut from | Checklist | State |
|---|---|---|---|
| `v0.4.5-rc.1` | `release/0.4`, the commit the tag names | [`checklist-rc.1.md`](checklist-rc.1.md) | Cut on 2026-12-05. Its release build passed (run 30 of `release.yml`: verify, the guide in ten and a half minutes, the Linux and the Windows package, the sums and the draft). Waits for the owner's test and go |

Before the cut, on the tip that the release branch was moved to:

- **Reviews.** Each lane's work was read and checked on the merged tip before it was pushed. Two reviews then read
  everything the milestone changed in the program, by area (parts and replacing; the pages, the window and the
  build loop): no major finding, sixteen minor ones and nits, each mended by its reviewer, with two faults met on
  the way (several devices of one rail replaced in one step; Move to page of one level of a terminal).
- **The gate.** The whole workspace with the deep run passed on the tree of the code and the notes
  (`cargo xtask check --deep`), with `cargo xtask gen`, `api-guard`, `book-po --check`, `gen-maps` and
  `cargo deny check`. Its first run was red in the deep run's long fuzz alone; the checklist's RC-02 says what it
  found and what was done.
- **No persona pass.** The pass by simulated users that 0.4.0 had before its candidates was dropped for this
  candidate on the owner's word (2026-12-05), to get the candidate out; the job sheets written for it were not
  run. Nobody has used this build by hand before the cut.

## 3. What the candidate leaves open

The release notes' section 7 lists what is known not to work yet. Of the milestone's own plan these are open: the
revision overview's Pages column (it needs a design), the lines through three tags on the sample's pneumatics page,
a terminal placed outside the drawing area by Terminal…, whether a wire drawn again takes its old number (the
owner's ruling), and the Linux counterparts of the window's pictures.
