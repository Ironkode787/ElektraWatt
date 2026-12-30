<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release checklist: v0.5.6-rc.1

[The release checklist](../../checklist.md), copied and filled for the candidate of 0.5.6. There is no CI until 1.0
and the release workflow has an early alpha's size, so each item says what was run by hand and what was not. An
item that is not met is on record here; it is not hidden by a passing suite.

**Candidate:** `v0.5.6-rc.1` · **Commit:** the commit of `release/0.5` that the tag names · **Draft:** the draft
prerelease `v0.5.6-rc.1` on the repository's releases page · **Filled by:** the release manager ·
**Date:** 2026-12-30

"The candidate's code" below is the commit that sets the version: the commits after it change one test file and
documents.

| Item | Check | Signed by | Result and evidence |
|---|---|---|---|
| RC-01 | The threat model reviewed for this release | — | **Not done as a review of its own.** The threat model's review log has no entry for 0.5.6. What was looked at for this checklist: the lines added since `v0.5.5` hold no network code and no new `unsafe`. Two things read more of an outside file than before. An EPLAN parts file's PDF, PNG and JPEG entries are kept as a part's documents, through the archive reader and its limits; a folder entry's name is checked in the ZIP and the 7-Zip form, and a picture above the pixel limit is refused. A PDF is kept as it is and is not parsed when it is taken. The reader in the window draws a PDF's pages inside the program, with a library the program already carried (the lock file names no new package), and a document it cannot draw is offered to another program. A web address of a document is taken as `http` or `https` without a user or a password; the added lines hold no code that fetches from it. No hostile PDF or picture was given to the reader for this checklist |
| RC-02 | No open fuzz crash; at most 10 quarantined tests | The release manager | **Met by the fuzz the deep run carries, after one test file was mended for Windows.** On the candidate's code the whole workspace with the deep run ran on the PC: format, 10,859 tests (31 of them slow), the doctests, the 16 deep tests (9 of them slow), the generated reference and the repository rules passed. The lint refused two lines of one test of the libraries: a path type and a variable that only the part of that test for Linux uses. Both were moved into that part, the lint then passed over the whole workspace on the PC, and the libraries' tests passed on the PC and on the build machine. On the build machine the whole check with the deep run passed on the commit before the version (10,856 tests and the 16 deep tests) |
| RC-03 | Advisory waivers dated; SQLite's bundled version clean | The release manager | **Met without a waiver; SQLite's own list was not read.** `cargo deny check` on the candidate's tree on the build machine on 2026-12-30: "advisories ok, bans ok, licenses ok, sources ok". The waiver that 0.5.5 carried for `zbus` is gone: `zbus` is 5.19.2, which mends the advisory, and `deny.toml` and `.cargo/audit.toml` ignore nothing. The lock file names the SQLite that 0.5.5 shipped |
| RC-04 | `SECURITY.md` names the release and its support end | The release manager | **Met.** The supported-versions rows: "0.5.x — Yes, until the next minor release (0.6.0)", "0.4.x — No" |
| RC-05 | The manual tests (RDP, screen readers, printers, network observation, the desktop installs, the crash offer) | — | **Not run for this candidate.** They are the owner's to try on a real desktop |
| RC-06 | The translation status meets NFR-I18N-01; the guide is in every installer | The release manager | **Met for the window and the papers; the guide is English in large part.** `cargo xtask book-po` was run on the candidate's tree: eight paragraphs that this release changed were marked to be looked at again and were brought up to date in Dutch, with the program's own labels, and one that still said the old word for Subtitle was mended. After it: no message marked, and `cargo xtask rules` passes with its rule `translations`. The window's new texts were looked at in Dutch in the review round. The guide's folder in the installers was not looked at by hand |
| RC-07 | The content audit of the bundled assets | The release manager | **Met.** Since `v0.5.5` (`git diff v0.5.5..HEAD -- content fixtures assets NOTICE`): 62 files. 54 are icons for the entries of the ElektraWatt menu, outline files of the same pinned set of Tabler Icons that `NOTICE` names (MIT); `NOTICE` is unchanged. Two are the title block forms, whose notice cell takes more lines. The rest is the sample project and the release fixture (CC0-1.0). The test `content_audit` is part of the whole check of RC-02 |
| RC-08 | Profiles and format, CLI and API changes listed in the release notes | The release manager | **Met.** `docs/release-notes/0.5.6.md` holds the format (section 4: a part's documents and a release's numbered wires, both optional members that an older build keeps), the command line, the commands and the libraries' interfaces (section 5) and the upgrade steps (section 6). All 46 lines of `docs/release-notes/unreleased.md` went in, and the file holds no line. `cargo xtask api-guard` passes. `python -I ci/release-verify.py tag v0.5.6-rc.1` passes (`version=0.5.6`, 24 summary bullets, longest 127 characters). Section 7 was written anew from the open rows of the backlog: eleven limitations of 0.5.5 are gone with their rows and ten are new. **No sentence of it was tried in the program for this release.** Opening a project saved with 0.5.6 in 0.5.5 was not tried |
| RC-09 | The engineering-verification disclaimer in About, the guide and the report | The release manager | **Present in the source of About and of the report, in the guide's introduction and in the release notes' summary and section 1,** as in 0.5.5. Not screenshotted for this candidate |
| RC-10 | LG-1 on file | The owner | **Met.** The owner's statement on file for 0.1.0 stands: no employer is involved |

## The release compile

[The release procedure](../../README.md) §3 asks for it before the tag. `cargo build --release --locked -p elektrawatt
-p ew` with warnings refused passed on the candidate's tree, on the build machine and on the PC.

## The milestone's own gate

| Check | Result |
|---|---|
| The four groups and the owner's rows | Built: a device set Not fitted in the papers, what changed between two revisions, which contact of a new part a drawn contact is, a core without a size; the nine rows of the owner's test of 0.5.5; a part's documents. One row that rode along, a faster start of the tests, is struck with its reason in the milestone's plan |
| The review round before the candidate | Three reviews (the papers; parts, contacts and a part's documents; the window) found fourteen faults that their reviewers rated as met in ordinary work. Eleven are mended and were looked at again by the reviewer that found them. One, a broken or absurd file taken as a document, was sorted as a smaller fault and mended by its reviewer for a picture's size. That second look found one more fault, a document opened a second time that stayed blank, which is mended and was looked at by the release manager. One, a contact block the program numbered on that is renamed without a word, needs a design first and is a known limitation. One was judged no fault: a document's file leaves a library when no part of it names the file any more, and the notes and the guide say so. The smaller findings were mended by their reviewers or are rows of the backlog |
| The known limitations tried in the program | **Not done for this release** |
| The owner's own test | **Not made before the cut.** No reviewer read a real maker's parts file or used the file dialog of Windows, so the owner's test of Import… in Parts with his own files is the one that counts for a part's documents |
