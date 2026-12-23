# ElektraWatt — notes for Claude

ElektraWatt is a desktop ECAD application in Rust for electrical control-cabinet design. It is open source and an
early alpha, with one developer and one pilot.

## Find your way

- `docs/plan/README.md`: the milestone that is running and the open work.
- `CONTRIBUTING.md`, "The development loop": how a change is checked, in full.
- `docs/README.md`: the map of the documents. Read a design document only for the area you change.
- Code: `cargo xtask where <name>` gives the place of an action, a command, a type or a function; `cargo xtask
  outline <file>` gives a file's items. `cargo xtask gen-maps` writes overviews into `target/map/`; do not read
  one whole.
- `.claude/orchestration.md`: only when you hand work to subagents.

## Check a change

```sh
cargo xtask check -p <crate> [-p <crate>]...   # format, lint, tests of those crates, repository rules
cargo xtask check -p <crate> -- <filter>        # the same, the tests narrowed to a nextest filter (no doctests)
cargo xtask check                               # the whole workspace
cargo xtask check --deep                        # the whole workspace with the slow tests
cargo xtask gen                                 # after changing a command, rule, text, icon or guide page
cargo xtask rules                               # the repository rules alone
```

- Per change: `check -p` on the crates you changed and the crates that show the change.
- Before a merge: the whole workspace once, on the build machine.
- At the start and the end of a milestone and before a release: the whole workspace and the deep run on the PC.
  Code for Windows alone is compiled only there.
- A check that passes records its tree. On the same tree it says so and runs nothing.
- There is no CI until 1.0. `check` is the check.
- No performance tests and no timing assertions. A performance claim is marked "not measured".
- A test never pins the total of a growing set, a generated name or a path.

## Proportion

Before you add a check, a test, a rule, a document or an abstraction, say what it catches or who reads it. Delete
before you fix, fix before you add. The owner's hands-on test is the gate that counts; a passing suite is not
proof that the program works.

## Rules

- **Branches.** Commit on the working branch, `claude/m0-foundations`. At a delivery, fast-forward `main` and push
  both; at a checkpoint, push the working branch only. A release is cut from its own branch `release/<X.Y>`; only
  fixes for its candidates land there, each also on the working branch.
- **Public repository.** Never commit customer or end-user names, addresses, project or drawing numbers, personal
  names or e-mail addresses, the reference drawing PDF, local filesystem paths or agent IDs. The private corpus
  never enters the repository.
- **Licences.** The app is GPL-3.0-or-later; the format crates are MIT OR Apache-2.0. A permissive crate never
  depends on a GPL crate, and it builds on the Rust version its manifest names. `cargo xtask rules` and
  `cargo deny` guard both.
- **Downloads.** Fetch crates, tools and images without asking. Keep versions pinned.
- **One place.** No list kept in step by hand, and no committed copy of something the code can produce.
- **Decisions.** A decision that changes how something works goes into the document that describes it. Open work
  is a row of `docs/plan/backlog.md`; a finished row is deleted.
- **Commits.** Conventional subjects; the message says what changed and why. No AI `Signed-off-by`. Messages end
  with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Build and disk

- `.claude/settings.json` sets the build environment. Do not override it in a worktree.
- On the PC at most three builds at once, counting every subagent's cargo run.
- A subagent deletes nothing outside its own worktree. If the disk runs short, stop and report.
