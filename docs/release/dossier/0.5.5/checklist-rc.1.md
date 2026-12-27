<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.5-rc.1

[The release checklist](../../checklist.md), copied and filled for the candidate of 0.5.5. There is no CI until 1.0
and the release workflow has an early alpha's size, so each item says what was run by hand and what was not. An
item that is not met is on record here; it is not hidden by a passing suite.

**Candidate:** `v0.5.5-rc.1` · **Commit:** the commit of `release/0.5` that the tag names · **Draft:** the draft
prerelease `v0.5.5-rc.1` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-28

"The candidate's code" below is the commit that moves `serde`: the commits after it change one test, the two
advisory files and documents.

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Not done as a review of its own.** The threat model's review log has no entry for 0.5.5. What was looked at for this checklist: the lines added since `v0.5.0` hold no network code and no reader of a new kind of outside file. `unsafe` is new in one place, the crate `ew-sysprobe`, which calls the Win32 process-query functions to ask whether the program that holds a project's lock on this computer still runs, so that a lock left by a crash is taken over. The imports that were there read more of their files (a language mark in an EPLAN text, a title row above a table's column names) through the readers and the limits they had. The gap the checklists of 0.5.0 name stands: the hostile corpus has no file for the macro that a part's archive names |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met by the fuzz the deep run carries, after one stale test was mended.** On the commit that sets the version the whole workspace with the deep run ran on the PC: format, lint, 10,733 tests (31 of them slow), the doctests, the briefs, the generated reference and the repository rules passed, and 15 of the 16 deep tests. The one that failed walks every start card and counts the lines that say a piece came in. It counted them by the words "comes in", and this release's plain-words pass had made the sentence "Piece … is added". The program said the right thing. The test's line was mended, and the deep tests then ran alone on the PC on the candidate's last commit, with the private corpus and the 26 QElectroTech example projects given: 16 of 16 passed, 9 of them slow. On the candidate's code the whole check passed on the build machine: 10,730 tests, with format, lint, the doctests, the briefs, the generated reference and the repository rules. The fuzz's seeds and steps are not on record. No fuzz campaign runs before 1.0. No test is quarantined: the attribute `ignore` stands on the deep run's tests alone. No lane ran the deep tests during the milestone, which is why the stale test was found at the gate |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | The release manager | **Met with one dated waiver; SQLite's own list was not read.** `cargo deny check` on the release's tree first failed twice. `serde`, `serde_core` and `serde_derive` 1.0.229 had been yanked from the registry since 0.5.0, and the lock file took 1.0.230. `zbus` 5.13.2 is named by RUSTSEC-2026-0724 (a peer on the bus can make it stop reading); the mend is in zbus 6.9.0 alone, and `accesskit_unix` 0.23 and `ashpd` 0.13 hold zbus 5. 0.5.0 shipped the same zbus. The advisory is waived in `deny.toml` and `.cargo/audit.toml` with its reason, its owner (the release manager) and the expiry 2027-03-20, 82 days after this checklist. The backlog has the row to move on, and the notes' section 7 says what a person on Linux can meet. With the waiver `cargo deny check` on the PC on 2026-12-28 passed: "advisories ok, bans ok, licenses ok, sources ok". `git diff v0.5.0 -- Cargo.lock` shows the three `serde` crates and the new workspace crate `ew-sysprobe`, whose `windows-sys` 0.61.2 was in the graph already; no other outside crate was added, removed or changed in version. `libsqlite3-sys` stays at 0.39.1 |
| RC-04 | `SECURITY.md` names the release and its support end | The release manager | **Met.** The supported-versions rows: "0.5.x — Yes, until the next minor release (0.6.0)", "0.4.x — No" |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Not run for this candidate.** They are the owner's to try on a real desktop |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | The release manager | **Met for the window and the papers; the guide is English in large part.** `cargo xtask book-po` was run on the release's tree before the tag this time: it wrote the template and the Dutch file anew and marked one paragraph to be looked at again, which quoted a label by its old Dutch word and was mended. After it: 535 of the guide's 1,817 messages translated, none marked, 1,282 not translated, and `cargo xtask rules` passes with its rule `translations`. The whole window was looked at once in Dutch at 2560×1440 in the review round, and what it found there is mended. The guide's folder in the installers was not looked at by hand |
| RC-07 | The content audit of the bundled assets | The release manager | **Met; the shipped content changed little.** Since `v0.5.0` (`git diff v0.5.0..HEAD -- content fixtures assets NOTICE`): 38 files. They are starter symbols and their copies in the older format, each with a raised version, five files of the starter parts, one file of the profiles, and the sample project with its release fixture (all CC0-1.0). No third-party asset was added; `assets/` and `NOTICE` are unchanged. The test `content_audit` is part of the whole check of RC-02 |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | The release manager | **Met.** `docs/release-notes/0.5.5.md` holds the format (section 4, unchanged), the command line, the commands and the libraries' interfaces (section 5) and the upgrade steps (section 6). All 175 lines of `docs/release-notes/unreleased.md` went in, and the file holds no line. `cargo xtask api-guard` reports "0 breaking, 9 declared, 733 additive". `python -I ci/release-verify.py tag v0.5.5-rc.1` passes (`version=0.5.5`, 27 summary bullets, longest 133 characters). Section 7 was written anew: each sentence of a known limitation was tried in the program by one of two trials before it was printed |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | The release manager | **Present in the source of About and of the report, in the guide's introduction and in the release notes' section 1,** as in 0.5.0. Not screenshotted for this candidate |
| RC-10 | LG-1 on file | The owner | **Met.** The owner's statement on file for 0.1.0 stands: no employer is involved |

## The release compile

[The release procedure](../../README.md) §3 asks for it before the tag. `cargo build --release --locked -p elektrawatt
-p ew` with warnings refused passed on the candidate's code, on the build machine and, with the static C runtime, on
the PC.

## The milestone's own gate

| Check | Result |
|---|---|
| The review round before the candidate | Four reviews of the whole program (the window, a work session, the documents, the screens at 2560×1440 and in Dutch) found nine faults that their reviewers rated as met in ordinary work. Six are mended and were judged again by the reviewer that found them. One was sorted as a smaller fault and mended by its reviewer. One, the rework list for a device that gains or loses its part between two revisions, needs a design first and is a known limitation. One is mended for the keyboard, and its rest, a click on Undo while a tool's field holds a typed text, is a known limitation. The smaller findings were mended by their reviewers or are rows of the backlog |
| The known limitations tried in the program | Two trials tried all 48 sentences that were to be printed. One fault was gone and its sentence left out, and the sentences that no longer matched the program were written as the trial found it |
| The owner's own test | **Not made before the release.** The owner gave the go before the cut |
