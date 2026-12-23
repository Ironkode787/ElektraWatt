# Working with subagents

Read this only when you hand work to subagents. The main session plans, decides and integrates; it may also do the
work itself, which is the default for anything small or anything that needs judgment across the code.

## Roles

- The main session is the product owner by delegation: it decides open product questions, changes of expected outputs, design
  taste and Dutch wording, and writes each decision into the document it changes.
- Real-world actions stay the owner's: legal matters, GitHub settings, funding, the pilot, the go for a release.
- The owner's hands-on test decides whether the program works. Automated checks and persona runs inform it; they do
  not replace it.

## One work item

1. **Brief.** The goal, the files or area, what done looks like, and what not to touch. A few lines; point at the
   documents instead of repeating them. A brief that cannot be written clearly is not ready. A part of a brief
   or of an accepted design that a lane does not build is reported and asked about, never filed as a backlog row.
2. **Build.** One `lane` agent in a slot, on the tip the brief names: a slot is one of the fixed worktrees
   `slot-1` to `slot-3` in the folder `../ElektraWatt-lanes` beside the checkout, which the brief names and in which
   the lane makes its branch. The slots are fixed because the language server learns its worktrees when it starts,
   and they lie outside the repository's folder because the `LSP` tool drops every answer that lies in a path git
   ignores (as `.claude/worktrees/` is). A work item is not split across agents. Before its final check the lane brings its branch onto the working branch's tip and resolves what meets
   there itself: it knows its change, the main session does not, and the check then runs on the tree as it will be
   merged.
3. **Check.** While it works the agent runs `cargo xtask check -p <its crates>`. Its last run is the whole
   workspace, unfiltered (`cargo xtask check`), on the build machine and on its exact tip after the rebase, and
   that run is the gate (owner, 2026-12-23): `check` writes down the tree it passed on. After the merge the main
   session runs the same command there: on the same tree it says that the tree passed already and runs nothing; on
   another tree it runs. What the agent says of its change is still a claim: read the diff.
4. **Review.** A change to the file format, to saving and loading, to a core crate or to what a release ships gets
   one independent `reviewer`. The reviewer fixes its own minor findings; a major goes back to the author. The
   mend of a major goes back to the same reviewer, pass after pass, until no major is left (owner, 2026-12-07 and
   2026-12-23); the fix of a minor is not reviewed again. A package that fails its review with a major for the
   third time goes to a fresh lane on the next model up for its next mend (owner, 2026-12-08).
5. **Merge** onto the working branch. A mend is taken with a test for each other kind of the same thing (every
   kind of part, every form or path that makes it), not for the reported case alone; a built design is compared
   with the pictures that were chosen. The slot goes back to the working branch's tip, detached
   (`git -C <slot> switch --detach <tip>`), and the lane's branch is deleted. A slot is not removed.
6. **Measure.** After a lane round the main session measures the lanes' time (the model's own and cargo's) and
   reports it, with what it will change about it.

## Choosing the agent

| Type | For |
|---|---|
| `scout` | Finding things and gathering facts. Read-only |
| `lane` | Building one brief in a worktree |
| `reviewer` | One independent review, then the fixes of its own minor findings |
| `checker` | Judging what users see, on offscreen renders at 1920 × 1080 and 2560 × 1440 |

Pass the model on every call. Haiku and Sonnet for lookups, surveys and mechanical edits; Opus where a mistake is
costly or the work is open design. A survey's report is a lead, not a finding: check its numbers before you build on
them. A Sonnet builder runs at xhigh: a failed review pass costs more than the effort does (owner, 2026-12-08). An
Opus or Haiku builder keeps the effort its package asks for.

## What users see

- Never drive the owner's desktop. Render offscreen (`elektrawatt --headless --script <s> --visual --frames <dir>`).
- 1920 × 1080 is the main resolution: design and judge there. 2560 × 1440 is its extension and must use its space.
  A smaller window only has to stay usable; no layout is shaped by it (owner, 2026-11-13).
- A persona round is three or four runs, and it runs before any expensive step, never beside it.
- What a persona round finds is sorted before anything is mended (owner, 2026-12-13), each finding into one of
  four: (1) easy to fix, a small error of ours that takes little change: a fix lane; (2) the cause is not clear:
  a read-only analysis of the cause, which ends by sorting it into 1 or 3; (3) a section or a workflow has to be
  designed anew: a separate design agent first, a builder only after the design stands; (4) a limit of a simulated
  user or of the harness: listed and not addressed. The owner sees the sorted list before a lane starts.
- Compare an old and a new image side by side before you accept a changed snapshot.

## Machine

- At most five agents at once (owner, 2026-12-23). They build and test on the build machine. Where the first line of
  a test run there names the test pool, all runs share its 48 slots test by test, a lone run gets them all, and no run
  sets a thread count of its own. Where it names none, a run sets `NEXTEST_TEST_THREADS=12`.
- On the PC at most three builds at once (8 jobs each); a lone build may use 16.
- A lane whose tool call hangs sends no notice. When a lane returns, the main session looks at the usage and at when
  the lanes still out last wrote. No watch runs in the background and no timer is set (owner, 2026-12-22).
- Keep 150 GB free. Delete a worktree's `target` when its work is merged.
- **The language server.** A session started in the main checkout runs one rust-analyzer for the checkout and the
  three slots (a plugin outside the repository sets it: the four projects linked, no cargo check, no build scripts,
  no procedural macros, nothing pushed into the conversation). It takes about 6.5 GB and answers some twenty
  seconds to a minute after a session's first call. Every further session runs its own, so close a session that
  is done. `lane`, `reviewer` and `scout` have the `LSP` tool; a Rust name is looked up with it, not with grep. A
  call that fails or gives no answer is not repeated: `cargo xtask where` and `cargo xtask outline` answer from the
  source.
- The private notes folder beside the repository holds briefs, reports and archives. Nothing from it enters the
  repository.
