<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.0-rc.2

[The release checklist](../../checklist.md), copied for the second candidate of 0.5.0. There is no CI until 1.0 and
the release workflow has an early alpha's size, so each item records what was run by hand and what was not. An item that is
not met is on record here for the owner's go; it is not hidden by a passing suite.

**Candidate:** `v0.5.0-rc.2` · **Commit:** the commit of `release/0.5` that the tag names · **Draft:** the draft
prerelease `v0.5.0-rc.2` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-26

"The candidate's code" below is the commit under the release notes: the commits after it change documents only.

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Not done as a review of its own.** The threat model's review log has no entry for 0.5.0. What was looked at for this checklist: the lines added since `v0.5.0-rc.1` hold no `unsafe` and no network code, and no reader of a new kind of outside file. The DXF import, which was there, now also makes a symbol from a block or an outline, through the reader and the limits it had. The gap the first candidate's checklist names stands: the hostile corpus has no file for the macro that a part's archive names |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met by the fuzz the deep run carries.** On the candidate's code the whole workspace with the deep run passed on the PC, with the private corpus and the 26 QElectroTech example projects given: 10,631 tests passed, 32 of them slow, and 16 of 16 deep tests, with format, lint, the doctests, the briefs, the generated reference and the repository rules among its stages. On the tree with the release notes the whole check passed on the build machine: 10,628 tests. The fuzz's seeds and steps are not on record. No fuzz campaign runs before 1.0. No test is quarantined: the attribute `ignore` stands on the deep run's tests alone |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | The release manager | **Met for the advisories; SQLite's own list was not read.** `deny.toml` and `.cargo/audit.toml` are unchanged since `v0.5.0-rc.1` and hold no waiver (`ignore = []`). `cargo deny check` on this PC on 2026-12-26 passed: "advisories ok, bans ok, licenses ok, sources ok" (36 duplicate-version warnings). `git diff v0.5.0-rc.1 -- Cargo.lock` shows no outside crate added, removed or changed in version (three internal workspace edges added and one dev-dependency edge from `ew-scene` to `insta` removed, while `insta` stays at 1.49.0). `libsqlite3-sys` stays at 0.39.1. |
| RC-04 | `SECURITY.md` names the release and its support end | The release manager | **Met.** The supported-versions rows: "0.5.x — Yes, until the next minor release (0.6.0)", "0.4.x — No" |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Not run for this candidate.** They are the owner's to try on a real desktop |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | The release manager | **Met for the window and the papers; the guide is English in large part.** `cargo xtask book-po --check` failed at the exit, as it did before the first candidate: the guide's template and its Dutch file had fallen behind the pages. Both were written again and the check passes, as does `cargo xtask rules` with its rule `translations`. `cargo xtask book-po`: 530 of the guide's 1,817 messages are translated, 5 are marked to be looked at again and show in English until then, 1,282 are not translated. The whole candidate was looked at once in Dutch at 1920×1080: two English texts stand where Dutch belongs (the basis sentence of the current-carrying profile, and two key names), and the Dutch wording that was found wanting is in the backlog. The guide's folder in the installers was not looked at by hand |
| RC-07 | The content audit of the bundled assets | The release manager | **Met; the shipped content changed little.** Since `v0.5.0-rc.1` (`git diff v0.5.0-rc.1..HEAD -- content fixtures assets NOTICE`): 16 files: the starter parts 0.34.0 to 0.35.2 (CC0-1.0), the function definition of a heater, the symbols' README, the sample project and the release fixture. No third-party asset was added; `assets/` and `NOTICE` are unchanged. The test `content_audit` is part of the whole check of RC-02 |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | The release manager | **Met.** `docs/release-notes/0.5.0.md` holds the format (section 4), command-line, commands and library API changes (section 5) and upgrade notes (section 6). From `docs/release-notes/unreleased.md`, 210 lines went in: 2 `format-variant` (0 `format-removed`), 1 CLI (`ew export terminals`, plus 6 behaviour lines also touching `ew`), 7 `api-add`, 1 `api-break` (plus 1 `part.assign` command behaviour change), 182 other `behaviour-change` (plus 5 unprefixed) and 10 `text-change` (plus 1 unprefixed), with 15 known limitations reconciled into section 7. `cargo xtask api-guard` reports "0 breaking, 9 declared, 733 additive". `python -I ci/release-verify.py tag v0.5.0-rc.2` passes (`version=0.5.0`, 29 summary bullets, longest 135 characters). `docs/release-notes/unreleased.md` holds no line |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | The release manager | **Present in the source of About and of the report, in the guide's introduction and in the release notes' section 1,** unchanged since the first candidate. Not screenshotted for this candidate |
| RC-10 | LG-1 on file | The owner | **Met.** The owner's statement on file for 0.1.0 stands: no employer is involved |

## The release compile

[The release procedure](../../README.md) §3 asks for it before the tag. `cargo build --release --locked -p elektrawatt
-p ew` with warnings refused passed on the candidate's code, on the build machine and, with the static C runtime, on
the PC.

## The milestone's own acceptance test

| Check | Result |
|---|---|
| The intake of a maker's catalogue files | **Not met as worded.** Five of its six criteria were met on an earlier build. The sixth, that each part form asks only its kind's fields, in the data sheet's words, was run on this candidate's code: all six parts were made from their data sheets and saved, and no value written the sheet's way was refused. Three of the four faults that decided the earlier run are mended (a fitting is no longer asked a terminal accessory's kind, a sensor with a moulded cable no clamps, and a valve takes its port thread). Left, as FT-3042 to FT-3044: a valve for a terminal opens with the cabinet's warnings, two kinds show values of Technical data that their sheets do not give, and thirteen labels differ from the sheet's word without showing it under the pointer |
| The air per double stroke against the calculator of a cylinder's maker | **Not made.** The program's value equals a calculation by hand |
| The pass by simulated users after the milestone's review | Six new rounds by simulated users and the reviews of the first candidate were sorted; what they found is mended in this candidate or stands in the notes' known limitations. The candidate was then looked at once as a whole at 2560×1440 and in Dutch, and the two faults that would stop a person were mended |
