<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.4.5-rc.1

[The release checklist](../../checklist.md), copied and filled for the first candidate of 0.4.5. There is no CI
until 1.0 and the release workflow has an early alpha's size, so each item says what was run by hand and what was
not. An item that is not met is on record here for the owner's go; it is not hidden by a passing suite.

**Candidate:** `v0.4.5-rc.1` · **Commit:** the commit of `release/0.4` that the tag names · **Draft:** the draft
prerelease `v0.4.5-rc.1` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-05

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Not done as a review of its own.** No review entry for 0.4.5. The release adds no network code, no `unsafe` block, no reader of a file from outside and no writer of a new kind of file; it stores nothing that 0.4.0 does not (the schemas differ in six descriptions) |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met for what runs by hand, after one red run.** The first run of the gate was red in the long command fuzz (`fuzz_long`) alone. What it reached, each older than this release and none made by it: a list cell's link before the printed lines (an underflow that a release build does not check), a hang of the text placer on a page with a one-nanometre grid, a typed length kept on a wire that became an earth bond's; and two expectations of the fuzz itself that were wrong (a paste that puts a symbol into a wire adds the split's piece; a turned bus symbol's centre). Each fault is mended with a test of its own. On the mended tree the gate passed, nothing else building: the whole workspace with the deep run (`cargo xtask check --deep`), 8,732 tests and 5 of 5 deep tests, `fuzz_long` among them (seeds 1 to 14 within its 300 seconds), with the persona briefs replayed, the repository rules and the generated files checked; the candidate's commit adds documents to that tree (this dossier, a line of the notes, the plan's log), and the repository rules ran on it. No fuzz campaign runs before 1.0; no test is quarantined |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | The release manager | **Met.** `deny.toml` and `.cargo/audit.toml` are unchanged since 0.4.0 and hold no waiver. `cargo deny check` on the gate's tree says "advisories ok, bans ok, licenses ok, sources ok". No third-party dependency changed since 0.4.0: `Cargo.lock` differs in the workspace's own version alone. SQLite's own list was not read again |
| RC-04 | `SECURITY.md` names the release and its support end | The release manager | **Met.** The supported-versions rows stand as for 0.4.0: "0.4.x — Yes, until the next minor release (0.5.0)", "0.3.x — No" |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Not run for this candidate.** The installers, a printer and a screen reader are the owner's to try on a real desktop. What 0.4.0's checklist left stands |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | The release manager | **Met for the window, the papers and the tutorials.** The rule `translations` of `cargo xtask rules` passes on the candidate's tree, and `cargo xtask book-po --check` passes. The guide beyond its introduction and tutorials is English in large part. The guide's folder in the installers was not looked at by hand |
| RC-07 | The content audit of the bundled assets | The release manager | **Met: nothing changed.** The shipped content and the sample project are the files of 0.4.0, byte for byte |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | The release manager | **Met.** `docs/release-notes/0.4.5.md`, sections 4, 5 and 6. No new derivation profile. `cargo xtask api-guard`: "0 breaking, 610 additive". The summary has 30 bullets, none over 160 characters. `docs/release-notes/unreleased.md` held no line for this release: the notes were written from the commits |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | The release manager | **Present in About's source and in the release notes' section 1.** Not screenshotted for this candidate |
| RC-10 | LG-1 on file | The owner | **Met.** The owner's statement on file for 0.1.0 stands: no employer is involved |
