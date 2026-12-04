<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.4.0-rc.3

[The release checklist](../../checklist.md) for the third candidate of 0.4.0. The third candidate is the second
with one change, in the release workflow and not in the program: the job that builds the guide for the installers
has forty-five minutes where it had twenty. The second candidate's release build ended there: the guide was built
in nineteen and a half minutes and the job was ended before it was uploaded, so no package was built and no draft
was made.

**Candidate:** `v0.4.0-rc.3` · **Commit:** the commit of `release/0.4` that the tag names · **Draft:** the draft
prerelease `v0.4.0-rc.3` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-04

Every item stands as [the second candidate's checklist](checklist-rc.2.md) fills it: the program, its content, its
notes and its texts are the same tree. What is this candidate's own:

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met as for the second candidate.** Its exit's run stands (8,689 tests, the deep run 11 of 11, on the tree of the code and the notes). This candidate's commit changes one line of `.github/workflows/package.yml` and adds documents (this checklist, the dossier's row); the repository rules ran on it. The workflow's change is proven only by this candidate's own release build |
| RC-05 | The manual tests | — | **Not run for this candidate,** as for the second |
