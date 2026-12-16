<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.4.5-rc.3

[The release checklist](../../checklist.md) for the third candidate of 0.4.5. The third candidate is the second
with one change that no person meets: four setters that tests use, and one import, are now compiled in a debug build
only. The second candidate's release build ended at its compile step on both systems (run 31 of `release.yml`), so
no package was built and no draft was made. The window's state has setters for tests that exist in a debug build
only; since the rework of the window's state (2026-12-10, after the first candidate) four functions that pass a call
on to them were compiled always, and in a release build each found only itself, which the compiler refuses. No local
check compiles the release profile; the release procedure now names that compile as a step before the tag
([its section 3](../../README.md)). The repository rule on such functions refused every attribute on them, the
debug-only mark among them; it now takes that mark and asks for it wherever the setter has it, so the same fault
fails the local check.

**Candidate:** `v0.4.5-rc.3` · **Commit:** the commit of `release/0.4` that the tag names · **Draft:** the draft
prerelease `v0.4.5-rc.3` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-16

Every item stands as [the second candidate's checklist](checklist-rc.2.md) fills it: the program a person meets, its
content, its notes and its texts are the same. What is this candidate's own:

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met as for the second candidate.** Its deep run stands (9,588 tests, 5 of 5 deep tests, on the PC): this candidate's change touches no code a debug build compiles differently. On this candidate's code the whole check passed on the build machine (9,586 tests passed, 5 skipped; the repository rules among its stages), and the release compile the workflow runs (`cargo build --release --locked -p elektrawatt -p ew` with warnings refused) passed on the build machine and, with the static C runtime, on the PC |
| RC-05 | The manual tests | — | **Not run for this candidate,** as for the second |
