<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Release dossier: ElektraWatt 0.4.0

The record of the fifth release: its candidates, each candidate's filled checklist and the go. It is kept at an
early alpha's size. The procedure is [the release procedure](../../README.md); the release notes are
[`docs/release-notes/0.4.0.md`](../../../release-notes/0.4.0.md); what the release holds and how each part was
shown is the log of [`docs/plan/m4.md`](https://github.com/Ironkode787/ElektraWatt/blob/724e53a3181bc7957ad38ec102ab2cae1b32c329/docs/plan/m4.md). People are named by their role only.

0.4.0 is the release of M4: from the schematic to the built cabinet. A panel builder gets the workshop's lists
from the schematic, places devices in the door, lets the program find each wire's way and length, gets the holes
as a table, a template and a drawing, and hands all of it over as one package; Parts became one place for a part
of every kind. Its gate is the owner's test and his go.

## 1. The owner's items

The items on file for 0.1.0 stand ([its dossier](../0.1.0/README.md) §1): the repository's settings, the audits,
the statement that no employer is involved. No new item is asked for 0.4.0.

Decided by the owner during M4 and on record in the plan's section 8 with their dates: every work package is
designed before it is built; one place for parts, with a part of every kind made in the window; the title block
and the frame's rulers; a list's Excel file in the project's language and its CSV in English; a device with
network ports as one symbol on a bus page; a cable's shield is bare; the fitter's papers are one paper each; the
left rail names its panels; the package of a change holds the rework list; the sample's pages print the wire
numbers. 0.3.5 was promoted without his test, and his test of 0.4.0 stands for both.

## 2. The candidates

| Candidate | Cut from | Checklist | State |
|---|---|---|---|
| `v0.4.0-rc.1` | `release/0.4`, the commit the tag names | [`checklist-rc.1.md`](checklist-rc.1.md) | Cut on 2026-11-29; its release build passed (run 25 of `release.yml`: verify, the guide, the Linux and the Windows package, the sums and the draft). Not tested by the owner; the second candidate took its place |
| `v0.4.0-rc.2` | `release/0.4`, the commit the tag names | [`checklist-rc.2.md`](checklist-rc.2.md) | Cut on 2026-12-04. Its release build did not finish (run 26 of `release.yml`): the guide was built in nineteen and a half minutes and its job, which had twenty, was ended before the upload; no package and no draft. Superseded by the third candidate |
| `v0.4.0-rc.3` | `release/0.4`, the commit the tag names | [`checklist-rc.3.md`](checklist-rc.3.md) | Cut on 2026-12-04: the second candidate with forty-five minutes for the guide's job. Its release build passed (run 27 of `release.yml`: verify, the guide in sixteen minutes, the Linux and the Windows package, the sums and the draft). Promoted to `v0.4.0` on the owner's go |

Before the first cut, on the tip that the release branch starts from:

- **Reviews.** Each work package was reviewed by area after its build, with a fix phase; then one review read the
  whole milestone, with one fix lane. Every later pass (below) had its own review, whose major findings went back
  to the author and whose small ones the reviewer mended.
- **Personas** (a model that works the program from pictures of its window, or reads its papers, as a person new
  to it would, on a job sheet). One round of four workshop jobs on the built milestone: a designer from another
  ECAD tool who takes a cabinet to the workshop (7 of 10), a fitter who gets only the Dutch package and builds
  from it (5 of 10, 41 questions), a designer who makes parts of his own (4 of 10), a maintainer who changes a
  released cabinet the day after (6 of 10). What they met was sorted by cause, not by finding, and mended in a
  fix round; then the sample was drawn again as a job a shop could build, and three second passes followed, each
  with its re-test: parts of one's own (7 of 10), the day after a release (7 of 10), the fitter's papers (31
  questions, 6 of 10). A third pass on the fitter's papers and a last reading closed the round: 28 questions, 6
  of 10. No crash and no lost work in any run.
- **What the last reading left.** Six things still stop the fitter: the set is a draft (the sample is not
  released, by design), the bus cable's plugs, the valve island's supply, the earth stud's description, the strip
  tags' marker, the air inlet. Each is a row of [the backlog](../../../plan/backlog.md) and a line of the notes'
  section 7; none was held to be a reason not to cut. The fitter's grade did not rise with the passes, although
  the questions fell from 41 to 28: each reading went deeper once the earlier questions were gone, and what stops
  him now is the sample's data and known rows, not the form of the papers.
- **The exit's run.** On the tree of the code and the notes, with nothing else building: the whole workspace
  with the deep run and the private corpus (`cargo xtask check --deep`: 8,415 of 8,415 tests, the deep run 11 of
  11, the persona briefs, the repository rules), the format guard against 0.3.5 (0 breaking, 609 additive), the
  guide's translation check, the generated files and the advisories pass. The candidate's commit adds documents
  to that tree (this dossier, the plan's log), and the repository rules ran on it.

The release branch `release/0.4` starts at the working branch's tip: everything since 0.3.5 on the working branch
is this release.

Between the first and the second candidate, on the working branch, then on the release branch as one
fast-forward:

- **Two fix rounds from persona runs on the first candidate's tree,** each sorted by cause, built by lanes and
  reviewed by area: the brackets between strips, a fitting screwed into a port, a bridge's hops, edits that
  commit at once, a part placed by one click, what is drawn over the sheet taking the pointer.
- **A third round, from six persona runs and the owner's triage of what they found** (2026-12-04). Four lanes
  mended known and found causes; three designs were made, chosen by the owner from pictures and built: the things
  on a face moved and measured together, placing by keys and the order list; the Parts sheet that holds still,
  Save in one step and one dialog that replaces a part; a wire's number that stays, a bridge that passes a
  terminal, the side a wire lands on and following a signal. Five reviews by area followed, each with its fix
  phase; what they found beyond a small mend was decided and built (a copy of records keeps the order of their
  IDs, so a project made from a company standard names its devices as its original does; Save in Parts saves what
  is in front of the person, all or nothing; where a part is listed is one rule). The plan's decisions 45 to 59
  and its log hold the round.
- **A last persona pass on the gated tip** (a purchaser 6 of 10, where the round before gave 4; a plant
  electrician 6; an enclosure fitter 7; a parts librarian 6). No crash. One run lost data: a part with pins of its
  own, a socket and a PLC role lost a pin and its clamp values on Save, a sibling of a fault the round had mended
  for another kind of part. That and what else the four runs met was mended before the cut (a terminal part of
  several levels through the Terminal form, a replaced part's neighbours and what the dialog says will follow,
  the keyboard after a click on a command, the Parts sheet at 2560 × 1440), each with a test that failed before.
  No persona run was made on those last mends: the owner's test is next.
- **The exit's run.** On the tree of the code and the notes, with nothing else building: the whole workspace with
  the deep run (`cargo xtask check --deep`: 8,689 of 8,689 tests, the deep run 11 of 11, the persona briefs, the
  book's reference, the repository rules), the format guard against 0.3.5 (0 breaking, 610 additive), the guide's
  translation check, the generated files and the advisories pass. The candidate's commit adds documents to that
  tree (the second checklist, this section), and the repository rules ran on it.

## 3. The release manager's decisions

- No fourth pass on the fitter's papers before the cut; the rows the last reading left wait for the fix round
  after the owner's test.
- The air inlet of the sample's cabinet belongs to the fluid milestone: it needs an inlet port on the air unit's
  function.
- A renamed pin keeps what is connected to it on Update library (the plan's decision 34): the review of the third
  pass found the update refused for every project that had the renamed supply wired, and the mend is the rule,
  not a way round it for one part.
- The README's download table, its "Where it stands" and its pictures stay at 0.3.5 until 0.4.0 is published.

For the second candidate:

- No second persona pass on the mends of the last one: each has its test, and the owner's own test decides.
- A wire that is deleted and drawn again takes a new number, as the rule of numbers that stay was designed (a
  number is never given a second time); the plant electrician's run held it for a fault. It is a row of the
  backlog with the other way named, for the owner to rule on.
- A part replaced by one that is drawn otherwise keeps its symbol on the pages; the dialog says so before, and how
  to draw it anew. Drawing it anew in the same step is a row.
- The deep run's full oracle got a time limit of its own (RC-02 says why); making it cheaper is a row.

## 4. The go

Given by the owner on 2026-12-05 for `v0.4.0-rc.3`, after its release build had passed (run 27 of
`release.yml`). The release manager fast-forwarded `main` to the candidate's commit and dispatched the promote
from it the same day: its dry run listed the tag, the commit and the candidate's five files and changed
nothing; the real one created the tag `v0.4.0` on the candidate's commit and published the release `v0.4.0`,
marked latest, with the five files and the summary of the notes, and verified the published files against
`SHA256SUMS`. The release manager then read the published release back: not a draft, not a prerelease, the
setup, the AppImage, the two archives of `ew` and `SHA256SUMS`.

What the owner's own test of the candidate covered is not on record here. What stood before the go is on
record above: the reviews and the persona rounds before each cut, the exit's run, and the items the
checklists leave open (RC-01, RC-05, RC-09). What his test of the release finds becomes rows of the backlog;
none of the rows open at the cut was held to be a reason not to release.
