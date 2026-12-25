<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Contributing to ElektraWatt

Thank you for your interest in ElektraWatt. The project is an early alpha, and the work now is
to make it lean and to make it work well. The roles and decision rules are in the
[open-source governance document](docs/design/19-open-source-governance.md).

## Where to ask

- Open an issue with one of the templates: bug, feature, part data or symbol. Blank issues are disabled.
- Security reports never go into public issues, discussions or pull requests. See [SECURITY.md](SECURITY.md).

## The development loop

Three commands, run from the repository root:

```sh
cargo xtask check -p <crate> [-p <crate>]...   # format, lint and test what you changed, then the repository rules
cargo xtask check --deep                        # the same with the tests of the deep run, the whole workspace
cargo xtask gen                                 # regenerate the generated files
cargo xtask rules                               # the repository rules alone, in seconds
```

- **`check`** formats every Rust file, runs clippy with warnings as errors and the tests of the crates you name,
  with all features, and then the repository rules. Name the crates you changed and the crates that show the
  change (a command usually shows in `ew-api` and `ew-viewmodel`). Without `-p` it takes the whole workspace,
  about 17 minutes on the PC, and the deep run adds about 5; on the build machine (48 threads, Linux) about 6
  with the test programs built. Where what runs: a lane's check and a package's gate run on the build machine.
  The whole check runs on the PC at the start and the end of a milestone and before a release candidate: the
  program people run is the Windows one, code under `cfg(windows)` (the Windows printing module, the file locks
  and the tests behind it) is compiled only there, and only there do the GPU tests meet WARP and a hardware adapter
  (on Linux they run on the software adapter, Mesa's lavapipe). While you work on a few tests,
  `cargo xtask check -p <crate> -- <filter>` narrows the tests to nextest's filter (a name substring, or
  an expression such as `'test(wizard) and not test(/snapshots::/)'`) and leaves the doctests out; format, lint and rules still run in full, and the summary says
  the tests were narrowed. The last check of a change runs without a filter.

  What a change needs beyond its crates' tests follows from the paths it touches (those of the commits no remote
  holds yet and those not committed; `--since <commit>` or `EW_CHECK_SINCE` names the commit to count from instead):
  a change of the persona harness (`tools/blind/`), the content (`content/`) or `xtask` builds `elektrawatt` and
  `ew`, writes the action list and replays every brief of `tools/blind/tasks/` (the step `briefs`), and fails
  where something is missing; the whole workspace replays them whatever the change touches, and compares the user
  guide's contents and rule notes with the reference (`docs-gen --check`). A check that passes writes down the tree
  it passed on, in the git folder that every worktree shares; `check` on the same tree with a scope it covers says
  so and runs nothing, so a gate does not run again what a lane ran. A deep run without the private corpus counts
  as a run without `--deep`.
- **`gen`** rewrites every file that is generated from code or data. Run it after you change a command, a check
  rule, a text key, a keymap, an icon or a library symbol, and commit what it changed with your change.
  The steps that cost a build (the workspace-hack crate, the tests that write the reference, and those that write
  the schemas, the identifier tables and the sample) are skipped when the files they are built from and the files
  they wrote are as their last run left them (compared by content, kept in `target/gen-record.json`); each says in
  one line that it ran, and why, or that it was skipped, and `gen --all` runs every one. Nothing that compares
  uses the record: `rules` compares the files xtask writes itself, each crate's tests compare the schemas, the
  identifier tables and the sample, and only `check` of the whole workspace writes the reference afresh and compares
  `SUMMARY.md` and the rule notes with it. A file that already holds what would be written keeps its time, so cargo
  builds nothing again for it; a writer goes through `write_changed` (`ew-testdir`), and `gen` fails on one that does
  not. The maps of the crates and of the actions are not committed:
  `cargo xtask gen-maps` writes them into `target/map/` in seconds, for a reader who wants the overview.
- **`rules`** runs the repository rules, which `cargo xtask help` lists with what each catches, and checks that the
  generated files xtask writes are current. It builds nothing.
- **`outline <path>...`** prints a Rust file's items (or each file's under a directory) with their line spans and
  first doc sentence; **`where <name>...`** a name's definitions with their spans, then its uses as line numbers by
  file. Before you open a file you do not know, outline it and read the span you need; before you grep for a name,
  ask `where`. Both read the worktree's files on every run and keep no index.

There is no continuous integration until 1.0. `check` is the check.

### Tests

- A test must not break because an unrelated feature added a command, a word, an action, a rule, a part, a row or a
  file. Do not write the total of a set that grows, a generated name or a path as a literal: read it from its
  source, or assert a relation (equal sets, a subset, "one per command", "not empty"). Counts of the test's own
  fixture are fine. The sample project (`fixtures/sample/`) is shared by many tests and grows with the program, so it
  is not a test's own fixture: do not write its page, device or row totals.
- A new integration test goes into its crate's test program, `tests/it/<name>.rs`, except a test of the shell:
  `ew-viewmodel` has a test program per area of the shell, `tests/<area>/`, named as the area's folder under
  `src/shell/`, and a new test of the shell goes into the program of the area it tests, `tests/<area>/<name>.rs`, or
  into `tests/it/` when no area claims it. Touch that program's `main.rs` once after you add the file, since cargo
  does not see a new file in that folder until `main.rs` changes. One program runs alone with
  `cargo nextest run -p ew-viewmodel --test <area>`, and in a check with
  `cargo xtask check -p ew-viewmodel -- 'binary(<area>)'`. Measured once on the build machine on 2026-12-08, with
  one program and then with the programs by area: the cold build of all test programs of `ew-viewmodel` 67 s and
  46 s, its whole suite 68 s and 77 s, one library edit and then the plc tests 22 s and 15 s, one test edit and then
  the plc tests 24 s and 15 s.
- No performance tests and no timing assertions during development.
- The window's picture tests (`ew-ui`: `snapshots::*`, `overlays::*`) judge on both platforms: they compare with
  the one set of blessed pictures under `tests/expected/`, on Windows (WARP) and on Linux (Mesa's lavapipe), within
  the tolerance. A dialog's footer takes its button order from the window, the host's unless the window sets
  another; the picture tests set Windows where they make their window, so one picture is right on both. A picture
  the two rasterisers draw apart beyond the tolerance gets an override under `tests/expected/snapshots/linux/`.
  Bless on Windows.
- Mutation testing says which lines no test guards (`cargo install cargo-mutants --locked`; nothing of it is in the
  repository). One file: `cargo mutants -p <crate> -f <path> --test-tool nextest -j 2 -o target/mutants -- --fail-fast`.
  The router's never-worse rule hides a wrong route as an unrouted wire, so a router test asks for the route too.
- A test that is too slow for every change is `#[ignore = "deep run: …"]`: the long fuzz. The deep run
  takes them all, at the end of a milestone and before a release: `cargo xtask check --deep`. The tests of the
  private corpus are among them and skip without `EW_PRIVATE_CORPUS`.
- A test waits on an event, never on the wall clock: a job's end (`finish_jobs`, a job waker of the test), the page's
  tiles (the window tests run on the frame clock, where a frame takes the tiles the frame before asked for), a file
  time it set. In every test build the model's structural check runs after each changing command on a project that
  passed it before.

### One place for every item

A command, an action, a rule, a text, an icon or a page of the guide is declared in one place, and everything else
follows from it at build time or through `cargo xtask gen` (the guide's translation template and the merge of its
Dutch translation among it: `docs/book/README.md`, "Translation"). Do not add a list that has to be kept in step by
hand; if a change seems to need one, generate it or derive it instead. That holds for tests too: a test that must
know every action, form or tool walks the registry or the source, it does not keep a list of its own.

## Decisions and open work

- Open work is a row of [`docs/plan/backlog.md`](docs/plan/backlog.md). A finished row is deleted.
- A decision that changes how something works is written into the document that describes it (a design document
  under `docs/design/` or an ADR under `docs/adr/`), so that the document states what is true now.
- A change that a user, a script or a reader of the format can see gets one line in
  [`docs/release-notes/unreleased.md`](docs/release-notes/unreleased.md), in the commit that makes it, of a kind
  that file's head names; it is written nowhere else. When a release branch is cut, the release's notes are written
  from those lines and the file is emptied; a fix to a candidate then writes its line in the release's notes.
- The commit message says what changed and why. No trailer is required.

## Branches, commits and pull requests

Work on a branch and open a pull request against `main`. Pull requests are squash-merged. The PR title becomes the
squash commit and the changelog line, so it is a conventional-commit title, for example `fix(xref): …` or
`feat(import-qet): …`.

## Developer Certificate of Origin

Every commit of a contributor carries a sign-off trailer. `git commit -s` adds it:

```text
Signed-off-by: Your Name <address>
```

The sign-off certifies the [Developer Certificate of Origin 1.1](https://developercertificate.org). In short:

1. You wrote the contribution, or you otherwise have the right to submit it under the licence of the path it
   changes.
2. Or it is based on earlier work that carries a compatible open-source licence, and you may submit the modified
   work under that licence.
3. Or it was given to you by someone who certified one of the two points above, and you have not changed it.
4. You understand that the contribution and your sign-off are public and are kept in the project history.

The name must be one you are commonly known by. Anonymous contributions are not accepted.
The `Signed-off-by:` is always a human's. A maintainer checks the sign-offs at review; to fix a branch, run
`git commit --amend -s` for the last commit, or `git rebase --signoff main` for the whole branch.

## Licences: the licence of the path you touch

Inbound licence equals outbound licence per path: your contribution is licensed under the licence of the path it
changes. There is no CLA and no copyright assignment. The main rows:

| Paths | Licence |
|---|---|
| Application and GPL-layer crates, `bin/` | `GPL-3.0-or-later` (the plugin exception follows with ADR-0025) |
| `crates/ew-import-qet/` | `GPL-3.0-or-later`, no exception |
| `crates/ew-import-qet/src/qet_port/` (ported QET code only) | `GPL-2.0-or-later` |
| Permissive crates: the file format, identifiers, units and the other crates whose manifest says so | `MIT OR Apache-2.0` |
| Release workflows, `ci/`, `xtask/` | `MIT OR Apache-2.0` |
| Documentation | `CC-BY-4.0` |
| Repository configuration | `CC0-1.0` |

[LICENSE.md](LICENSE.md) is the full index. The path-to-licence map is in
[governance §2.1](docs/design/19-open-source-governance.md#21-licence-layers), and `cargo xtask rules` checks it.

- Every new file carries a header with the collective copyright notice "The ElektraWatt contributors", the year,
  and the SPDX licence identifier of its path. A file that cannot carry a header gets an entry in `REUSE.toml`.
  Headers name no person and no employer.
- Permissive crates may depend only on crates with permissive licences, and they build on the Rust version their
  manifest names.
- Code copied or ported from another project is declared in the PR (provenance) and keeps its original notices.

## Review

- Every PR needs one approving review by someone other than the author.
- A released file format gains members freely; a new value and a removed member each need their line in the release
  notes, `format-variant` or `format-removed` (ADR-0011 amendment 10). `cargo xtask api-guard` refuses any other change
  to `schemas/<format>/` and any change to its frozen copy `fixtures/format/<format>/`.
- Licence, governance, format-major and API-break changes are decided in an ADR in `docs/adr/`.

## Pull request checklist

The [pull request template](.github/PULL_REQUEST_TEMPLATE.md) asks you to confirm:

- a conventional-commit PR title;
- signed-off commits;
- provenance of any copied or ported code;
- AI assistance, disclosed;
- whether the PR changes the file format;
- documentation updated where behaviour changes;
- no customer data, personal data, confidential drawings or local paths.

## AI-use policy

The core team works with AI assistance. This policy regulates the use of AI tools; it does not ban it.

1. **Disclose.** A PR discloses AI assistance in the template. A commit may name the tool in a trailer such as
   `Assisted-by:` or `Co-Authored-By:`. The `Signed-off-by:` is always a human's.
2. **Own it.** The human who signs has read, understood and tested every line, and answers review questions
   personally. Discussion in issues and PRs is not AI-generated.
3. **Third-party and confidential content.** The QET element collection, EDZ and Data Portal content and standard
   texts are never used as training or fine-tuning data. They are never pasted into AI tools to generate library
   content. QET example projects are excluded from any data set used with AI tools. Confidential material, such as
   customer projects, goes into an AI tool only with its owner's permission and in a configuration that excludes
   it from training.
4. **No laundering.** Asking a tool to reproduce another project's code is porting, and the provenance rule
   applies. Output derived from QET code may only go into `qet_port/`.
5. **Agents and the repository.** No AI agent holds merge rights or pushes to protected branches. A PR written by
   an agent follows the same review rules as any other.

## Confidentiality

The repository is public. Never attach customer drawings, project files, screenshots with customer data or
personal data to an issue or PR. Use the placeholders `<customer>`, `<end user>`, `<project ref>`, `<drawing id>`
and `<engineer>`. Do not commit local filesystem paths.

`cargo xtask rules` compares every committed word n-gram (n ≤ 3) with hashes of confidential tokens that the
maintainers hold (`ci/denylist.sha256`). If it fires, replace the token with a placeholder. Do not paste the token
into the PR discussion.

## Dependencies

A new crates.io dependency must pass `cargo deny check` (licences, advisories and sources). Add one only when
writing the few lines yourself is clearly worse.

## Code of Conduct

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
