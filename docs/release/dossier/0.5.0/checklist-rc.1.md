<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.0-rc.1

[The release checklist](../../checklist.md), copied for the first candidate of 0.5.0. There is no CI until 1.0 and the
release workflow has an early alpha's size, so each item says what was run by hand and what was not. The last two
columns are the release manager's to fill.

**Candidate:** `v0.5.0-rc.1` · **Commit:** open · **Draft:** open · **Filled by:** open · **Date:** open

| Item | Check | Evidence asked for | Signed by | Result and evidence |
|---|---|---|---|---|
| RC-01 | The threat model (WP-S6.04) is reviewed for the parsers and extension points added since its last review (NFR-SEC-01); the review also finds no analytics, install identifier, feature counter, AI or translation call (NFR-PRIV-02, NFR-PRIV-08; WP-S6.05 D18) | The threat model's review entry for this release, with the parsers and extension points it covers | | |
| RC-02 | No open fuzz crash: the command-sequence fuzzer (`fuzz_long`, doc 18 §3.6) run by hand with its seeds and steps finds nothing, and the hostile-corpus test passes; at most 10 quarantined tests (doc 18 §3.14) | The `fuzz_long` run's seeds, steps and result; the count of quarantined tests | | |
| RC-03 | Every advisory waiver in `deny.toml` and `.cargo/audit.toml` has a reason, an owner and an expiry within 90 days of the release; SQLite's bundled version (libsqlite3-sys's bundled `sqlite3.h`) has no open vulnerability on SQLite's own list (NFR-SEC-11; WP-S6.07 D11) | The two files' `ignore` entries, each with its expiry; the SQLite version and the date the list was read | | |
| RC-04 | `SECURITY.md`'s supported-versions table names 0.1.0 and its support end (NFR-COMP-03) | The table's row | | |
| RC-05 | The manual tests: RDP without GPU, NVDA and Orca, two printers, Windows network observation, WP-S6.06's four desktop installs (its IN-15), and WP-S6.05's PV-13 on Windows: a window with a dirty project ended in Task Manager offers the project at the next start, and `icacls` shows the state folder's per-user ACL (doc 18 §12.2; WP-S6.05 D10) | The test reports, one per test, with the build they ran on | | |
| RC-06 | The translation status meets NFR-I18N-01; the guide is built and in every installer | `cargo xtask book-po` run on the candidate's tree (the catalogue is not regenerated with every change of a page), then `cargo xtask rules` (its rule `translations`); the guide's folder in the installed tree (WP-S6.06's listing) | | |
| RC-07 | The content audit of the bundled assets: licences, provenance, no standards text, no Tahoma (NFR-LIC-06, NFR-COMP-05) | `NOTICE` and the audit's notes | | |
| RC-08 | Derivation profiles, format changes and CLI or API changes are listed in the release notes | `docs/release-notes/<X.Y.Z>.md`; `api-guard`'s report against the previous release | | |
| RC-09 | The engineering-verification disclaimer is in About, the guide and the release report (NFR-COMP-04); the owner removed it from the rest of the window (the check panel, the Approve and Release dialogs) on 2026-11-12 | A screenshot of About; the guide's page; the report | | |
| RC-10 | LG-1, the employer copyright statement, is on file (doc 19 §3.3); LG-4 and the steward checklist are 1.0's | The statement, or the owner's statement that no employer's staff contributed (WP-S6.07 §13 O3) | | |
