<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.6-rc.2

[The release checklist](../../checklist.md), copied and filled for the second candidate of 0.5.6. There is no CI
until 1.0 and the release workflow has an early alpha's size, so each item says what was run by hand and what was
not. An item that is not met is on record here; it is not hidden by a passing suite. Where nothing changed since
the first candidate, the item says so and [its checklist](checklist-rc.1.md) holds the evidence.

**Candidate:** `v0.5.6-rc.2` · **Commit:** the commit of `release/0.5` that the tag names · **Draft:** the draft
prerelease `v0.5.6-rc.2` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-31

"The candidate's code" below is the commit before this checklist: the commit that adds it changes no other file.

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Not done as a review of its own,** as for the first candidate. Looked at for this one: the lines added since `v0.5.6-rc.1` hold no network code and no new `unsafe`, and the lock file is unchanged, so no package came or went. The reader of an EPLAN parts file reads more of a part's pins than before (a block's name before the pin, a PLC's line); it takes no new kind of entry out of the archive |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met by the fuzz the deep run carries.** On the candidate's code the whole workspace with the deep run ran on the PC: format, the lint, 10,913 tests (32 of them slow), the doctests, the 16 deep tests (9 of them slow), the job sheets, the generated reference and the repository rules passed. On the build machine the same run passed on the same tree (10,910 tests and the 16 deep tests) |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | The release manager | **Met without a waiver; SQLite's own list was not read.** `cargo deny check` on the candidate's tree on the build machine on 2026-12-31: "advisories ok, bans ok, licenses ok, sources ok" |
| RC-04 | `SECURITY.md` names the release and its support end | The release manager | **Met,** unchanged since the first candidate |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Not run for this candidate.** They are the owner's to try on a real desktop |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | The release manager | **Met for the window and the papers; the guide is English in large part.** `cargo xtask book-po` on the candidate's tree changes nothing and leaves no message marked; the paragraphs this candidate changed in the guide are brought up to date in Dutch, and `cargo xtask rules` passes with its rule `translations`. The window's new texts were looked at in Dutch by their reviewers. The guide's folder in the installers was not looked at by hand |
| RC-07 | The content audit of the bundled assets | The release manager | **Met.** Since `v0.5.6-rc.1` no file under `content`, `fixtures` or `assets` changed, and `NOTICE` is unchanged. The test `content_audit` is part of the whole check of RC-02 |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | The release manager | **Met.** `docs/release-notes/0.5.6.md` holds this candidate's one change to the format (section 4: a release records its tubes, an optional member that an older build keeps), its new warning for a supply line that a device not fitted cuts (sections 3 and 6) and the upgrade step for parts read from an EPLAN file that have pins on two or more blocks (section 6). The summary has 25 bullets |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | The release manager | **Present,** unchanged since the first candidate. Not screenshotted for this candidate |
| RC-10 | LG-1 on file | The owner | **Met.** The owner's statement on file for 0.1.0 stands: no employer is involved |

## The release compile

[The release procedure](../../README.md) §3 asks for it before the tag. `cargo build --release --locked -p elektrawatt
-p ew` with warnings refused passed on the candidate's tree, on the build machine and on the PC.

## What the second candidate holds

| Part | Result |
|---|---|
| The rows this release itself found | Built in six bundles: the checks of a device not fitted (a new warning for a supply line it cuts), the parts list and the parts sheet, numbers that come back and tubes in a release, the pins of an EPLAN parts file, contact blocks numbered on after the device's contacts, and the routing of an added block's wires. Each bundle had its own review of two passes at most. One fault the reviews left, a contact drawn into a released wire giving two rows of the rework list with one number, is a row of the backlog and a known limitation |
| The round of testers | Three testers who see only pictures of the window did a job each on the merged state: a designer made parts of his own with a contact block and changed a relay's part, a drawer added an option to a finished machine in two rounds, and a fitter read the papers and the rework list. All three finished, and every check their job sheets decide by the project was met. What they met was sorted; what was small is mended in this candidate in three bundles (the papers, the parts window, things not found in the window), each reviewed and accepted. The rest are ten rows of the backlog and three known limitations, the first of them the names a numbered-on contact block prints against its housing |
| The known limitations tried in the program | **Not done for this release** |
| The owner's own test | **Not made before the cut.** No tester can release a revision, so a number that comes back after a release, and Import… in Parts with the owner's own files through the file dialog of Windows, are his to try |
