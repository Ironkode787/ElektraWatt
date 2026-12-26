# Working with subagents

Read this only when you hand work to subagents. The main session plans, decides and integrates. Small work, and
work that needs judgment across the code, it does itself.

## Who decides

- The main session decides product questions, changes of expected outputs, design taste and Dutch wording, and
  writes each decision into the document it changes.
- The main session guards proportion: it answers a finding with the cheapest change at the source (a clamp, or a
  refusal where the value enters) before a guard per command, a check rule or a test over all commands.
- The owner decides legal matters, GitHub settings, funding, the pilot and the go for a release.
- The owner's hands-on test decides whether the program works. Checks and persona runs inform it.

## One work item

1. **Brief.** The goal, the files or area, what done looks like, what not to touch. Point at documents instead of
   repeating them. What a lane does not build of its brief it reports and asks about; it does not file it as a
   backlog row.
2. **Design**, where the item needs one (a new section or workflow, or one made anew): a separate agent writes it
   into the design document first. A visual choice goes to the owner as two pictures, never as an adjective.
3. **Build.** One `lane` agent per item, in one of the fixed worktrees in `../ElektraWatt-lanes`, on a branch it
   makes there. An item is not split across agents. Before its last check the lane rebases onto the working
   branch's tip and resolves what meets there. An item waits for another's merge only when it changes the same
   file or needs that build's answer; otherwise it starts and rebases. No ready item is held while a place
   is free.
4. **Check.** While it works and before the review: `cargo xtask check -p <its crates>`, once. The main session
   rebases the accepted branches as one stack and runs the whole workspace on the build machine once; a branch
   that fails that run leaves the stack. No lane and no reviewer runs the whole workspace. The lane's report is
   a claim: read the diff.
5. **Review.** Every branch gets one independent `reviewer`, and no further review on top of it. For a change a
   person sees, the reviewer also runs the built program and looks at the screens in English at 1920×1080; the
   second size and Dutch are looked at once per stack. For any other change it reads.
   - A major goes back to the author, and its mend to the same reviewer. A major still refused at the second
     pass becomes a backlog row and a known limit, and the branch merges without the refused part.
   - The reviewer fixes its own minor findings. The fix of a minor is not reviewed again.
   - Where the code answers a major's question in more than one place, a designer first writes one page: the
     question, the one function that answers it, and a table of cases with the neighbouring shapes. The author
     builds that, and the same reviewer judges it.
   - A candidate's list is closed once its review round is sorted: what is found later becomes a row of the
     next release and a known limit in the notes.
6. **Merge** onto the working branch by fast-forward, only when no major is left in what merges. A mend comes with
   a test for each other kind of the same thing (every kind of part, every form or path that makes it), not for
   the reported case alone. A built design is compared with the pictures that were chosen. Then the worktree
   goes back to the tip, detached, and the branch and the worktree's `target` are deleted.
7. **Measure.** After a round, measure the lanes' time and report it with what will change.

## Choosing the agent

| Type | For |
|---|---|
| `scout` | Finding things and gathering facts. Read-only |
| `lane` | Building one brief in a worktree |
| `reviewer` | One independent review, then the fixes of its own minor findings |
| `checker` | Judging what users see, on offscreen renders |

Pass the model and the effort on every call. Haiku and Sonnet for lookups, surveys and mechanical edits; Opus for
design, persona runs and builds where a mistake is costly. A Sonnet builder runs at xhigh. A first review goes to a
Gemini agent (skill `gemini-lane`) and Claude builds. A survey's report is a lead, not a finding: check its numbers
before you build on them.

## What users see

- Never drive the owner's desktop. Render offscreen (`elektrawatt --headless --script <s> --visual --frames <dir>`).
- 1920 × 1080 is the main resolution: design and judge there. 2560 × 1440 must use its space. A smaller window
  only has to stay usable.
- Compare an old and a new image side by side before you accept a changed snapshot.
- A persona round is three or four runs. It runs before an expensive step, never beside it.
- What a persona round finds is sorted before anything is mended, each finding into one of four:
  1. easy to fix, a small error of ours: a fix lane;
  2. the cause is not clear: a read-only analysis, which ends by sorting it into 1 or 3;
  3. a section or a workflow has to be designed anew: a design first (step 2 above);
  4. a limit of a simulated user or of the harness: listed and not addressed.

  The owner gets the sorted list. Lanes wait for his word unless he has said to work on without him.

## Machine

- At most six agents at once. They build and test on the build machine, where all test runs share one pool of
  48 slots; no run sets a thread count of its own.
- On the PC at most three builds at once (8 jobs each); a lone build may use 16.
- When a lane returns, look at the usage and at when the other lanes last wrote: a lane whose tool call hangs
  sends no notice. No watch runs in the background and no timer is set.
- Keep 150 GB free on the PC.
- A Rust name is looked up with `cargo xtask where` and `cargo xtask outline`, not with grep. No agent has the
  language server.
- The worktrees are fixed, and they lie outside the repository's folder.
- The private notes folder beside the repository holds briefs, reports and archives. Nothing from it enters the
  repository.
