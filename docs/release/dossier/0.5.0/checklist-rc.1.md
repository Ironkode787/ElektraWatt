<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.0-rc.1

[The release checklist](../../checklist.md), copied and filled for the first candidate of 0.5.0. There is no CI until
1.0 and the release workflow has an early alpha's size, so each item says what was run by hand and what was not. An
item that is not met is on record here for the owner's go; it is not hidden by a passing suite.

**Candidate:** `v0.5.0-rc.1` · **Commit:** the commit of `release/0.5` that the tag names · **Draft:** the draft
prerelease `v0.5.0-rc.1` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-25

"The candidate's code" below is the commit under the release notes: the commits after it change documents only.

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Not done as a review of its own.** The threat model's review log has no entry for 0.5.0. What was looked at for this checklist: since 0.4.5 the project stores more (release notes, section 4), all of it through the project loader that was there. No reader of a new kind of outside file and no new extension point was found, but the parts import reads two more members of an EDZ archive than before: the schematic macro a part names and the records of the manufacturers. The macro goes through the XML reader and the limits of the symbol import, which read such macros in 0.4.5 already; both kinds keep the archive's member limit. The hostile corpus goes through the parts import too, but it gained no file for this path: a macro that cannot be read is covered by a test of the importer alone. No `unsafe`, no network code and no start of another program was added: no line that `git diff v0.4.5..HEAD` adds holds the word `unsafe`, a socket, an HTTP client or `Command::new`; the web addresses it adds are links in documents and the namespace of four SVG files. A search of the added lines of the program for analytics, an install identifier and calls to an AI or translation service found nothing. No outside dependency was added, so none with a build script or `unsafe` of its own |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met by the fuzz the deep run carries; one red deep run is not explained.** On the candidate's code the whole workspace with the deep run passed on the PC, with the private corpus given: 10,676 tests passed, 32 of them slow, and 13 of 13 deep tests, with format, lint, the doctests, the briefs, the generated reference and the repository rules among its stages. The deep tests are the long command fuzz (`fuzz_long`); the supply walk over every supply system, in five ways of placing; two walks of a part of every start card (under every file, and under a table and a save); each headless script run twice with the same transcript; the sample project drawn a second time with its texts held; the dense A3 page on the graphics card against the processor's picture; the import of the private corpus; and the import of the QET examples, which passes without reading anything where their folder is not given: whether it was given is not on record, nor are the fuzz's seeds and steps. **The first deep run of the exit was red in its deep stage.** Only the end of its output had been kept, so the failing test is not known. The stage alone passed when it was run again, and the whole run above passed after it. The likeliest cause is the time limit of a test while several builds shared the PC; this is not proven. Before the cut the whole check also passed on the build machine on the merged tip (10,673 tests). No fuzz campaign runs before 1.0. No test is quarantined: the attribute `ignore` stands on the deep run's tests alone |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | The release manager | **Met for the advisories; SQLite's own list was not read.** `deny.toml` and `.cargo/audit.toml` are unchanged since 0.4.5 and hold no waiver (`ignore = []`). `cargo deny check` on the candidate's tree, on the PC on 2026-12-25 with the advisory database fetched in that run: "advisories ok, bans ok, licenses ok, sources ok"; its 36 warnings are crates present in more than one version. Since 0.4.5 `Cargo.lock` changes the workspace's own versions and four dependencies between the workspace's own crates; no outside crate was added, removed or raised. `libsqlite3-sys` stays 0.39.1 |
| RC-04 | `SECURITY.md` names the release and its support end | The release manager | **Met.** The supported-versions rows: "0.5.x — Yes, until the next minor release (0.6.0)", "0.4.x — No" |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Not run for this candidate.** They are the owner's to try on a real desktop |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | The release manager | **Met for the window and the papers; the guide is English in large part.** `cargo xtask book-po --check` failed at the exit: the guide's template and its Dutch file had fallen behind the pages. Both were written again and the check passes, as does `cargo xtask rules` with its rule `translations`. `cargo xtask book-po` on the candidate's tree: 536 of the guide's 1,814 messages are translated, none is marked to be looked at again, 1,278 are not translated. The guide's folder in the installers was not looked at by hand |
| RC-07 | The content audit of the bundled assets | The release manager | **Met; the shipped content changed.** Since 0.4.5 (`git diff v0.4.5..HEAD -- content fixtures assets NOTICE`): the starter parts 0.25.1 to 0.34.0 (CC0-1.0), generic parts for fluid power for the most part; two new function definitions and two new symbols, each symbol in both editions (a cylinder with cushioning and a magnetic piston, and a cylinder's sensor), and changes to others that were there; the title blocks `ew.titleblock.qet-a3` 1.2.0 to 1.2.1 and `ew.titleblock.qet-a4` 1.3.0 to 1.3.1; the sample project and the release fixture. `content/README.md` puts the function definitions, the symbols and the forms under CC-BY-SA-4.0; the new ones name the project's own work as their source. No third-party asset was added to `content/`. Beside it, four outline icons of the Tabler Icons release `NOTICE` already names (3.50.0, MIT) were added to `assets/icons/tabler/`; no font was added. `NOTICE` is unchanged since 0.4.5. The test `content_audit` is part of the whole check of RC-02 |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | The release manager | **Met.** `docs/release-notes/0.5.0.md`: section 4 the format, section 5 the command line, the commands and the libraries' interfaces, section 6 what an older project gets. `cargo xtask api-guard`: "0 breaking, 9 declared, 726 additive". It counts against the schemas of 0.1.0, the format's first release, and asks a line in the notes for what is new against 0.4.5. The nine are the removal of a part's stored list of contacts, declared by the three `format-removed` lines of section 4. The summary has 27 bullets, none over 160 characters. `docs/release-notes/unreleased.md` holds no line |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | The release manager | **Present in the source of About and of the report, in the guide's introduction and in the release notes' section 1.** Not screenshotted for this candidate |
| RC-10 | LG-1 on file | The owner | **Met.** The owner's statement on file for 0.1.0 stands: no employer is involved |

## The release compile

[The release procedure](../../README.md) §3 asks for it before the tag. `cargo build --release --locked -p elektrawatt
-p ew` with warnings refused passed on the candidate's code, on the build machine and, with the static C runtime, on
the PC.

## The milestone's own acceptance test

| Check | Result |
|---|---|
| The intake of a maker's catalogue files | **Open.** Five of its six criteria were met on an earlier build. The sixth, that each part form asks only its kind's fields, in the data sheet's words, is to be run again on this candidate |
| The air per double stroke against the calculator of a cylinder's maker | **Not made.** The program's value equals a calculation by hand |
| The pass by simulated users after the milestone's review | Not a gate of this candidate, on the owner's word. What it found is being mended for the second candidate |
