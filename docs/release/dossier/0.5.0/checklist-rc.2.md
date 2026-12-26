<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.0-rc.2

[The release checklist](../../checklist.md), copied for the second candidate of 0.5.0. There is no CI until 1.0 and
the release workflow has an early alpha's size, so each item records what was run by hand and what was not. Only the
advisory check of RC-03 and the release-notes check of RC-08 are filled in while the candidate is being prepared. The
release manager fills and signs the rest before the cut.

**Candidate:** `v0.5.0-rc.2` · **Commit:** pending · **Draft:** pending · **Filled by:** pending · **Date:** pending

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Open.** Evidence will be the threat model's review entry for 0.5.0, covering parsers, extension points, `unsafe`, network code and privacy checks since `v0.5.0-rc.1` |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | — | **Open.** Evidence will be the whole-workspace and deep run on the PC (including `fuzz_long` and the hostile corpus), the build-machine check and the count of quarantined tests |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | — | **Open (advisories and `Cargo.lock` checked; SQLite's own list waits for the release manager).** `deny.toml` and `.cargo/audit.toml` are unchanged since `v0.5.0-rc.1` and hold no waiver (`ignore = []`). `cargo deny check` on this PC on 2026-12-26 passed: "advisories ok, bans ok, licenses ok, sources ok" (36 duplicate-version warnings). `git diff v0.5.0-rc.1 -- Cargo.lock` shows no outside crate added, removed or changed in version (three internal workspace edges added and one dev-dependency edge from `ew-scene` to `insta` removed, while `insta` stays at 1.49.0). `libsqlite3-sys` stays at 0.39.1. Evidence still needed: the date SQLite's own vulnerability list was read |
| RC-04 | `SECURITY.md` names the release and its support end | — | **Open.** Evidence will be the supported-versions rows of `SECURITY.md` on the candidate's tree |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Open.** Evidence will be the owner's manual test reports, one per test, with the build they ran on |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | — | **Open.** Evidence will be `cargo xtask book-po` and `cargo xtask rules` (`translations`) on the candidate's tree, and the guide's folder in the installed trees |
| RC-07 | The content audit of the bundled assets | — | **Open.** Evidence will be the diff of `content/`, `fixtures/`, `assets/` and `NOTICE` since `v0.5.0-rc.1` and the `content_audit` test result |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | — | **Open (notes and guard verified; release manager sign-off pending).** `docs/release-notes/0.5.0.md` holds the format (section 4), command-line, commands and library API changes (section 5) and upgrade notes (section 6). From `docs/release-notes/unreleased.md`, 210 lines went in: 2 `format-variant` (0 `format-removed`), 1 CLI (`ew export terminals`, plus 6 behaviour lines also touching `ew`), 7 `api-add`, 1 `api-break` (plus 1 `part.assign` command behaviour change), 182 other `behaviour-change` (plus 5 unprefixed) and 10 `text-change` (plus 1 unprefixed), with 15 known limitations reconciled into section 7. `cargo xtask api-guard` reports "0 breaking, 9 declared, 733 additive". `python -I ci/release-verify.py tag v0.5.0-rc.2` passes (`version=0.5.0`, 29 summary bullets, longest 135 characters). `docs/release-notes/unreleased.md` holds no line |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | — | **Open.** Evidence will be a screenshot of About, the guide's page and the release report |
| RC-10 | LG-1 on file | — | **Open.** Evidence will be confirmation that the owner's copyright statement on file for 0.1.0 still stands |

## The release compile

**Open.** Evidence will be `RUSTFLAGS=-Dwarnings cargo build --release --locked -p elektrawatt -p ew` passing on the
build machine and on the PC.

## The milestone's own acceptance test

| Check | Result |
|---|---|
| The intake of a maker's catalogue files | **Open.** Evidence will be the re-run of the sixth criterion on this candidate |
| The air per double stroke against the calculator of a cylinder's maker | **Open.** Evidence will be the comparison against the maker's calculator |
| The pass by simulated users after the milestone's review | **Open.** Evidence will be the result of the candidate's persona rounds and reviews |
