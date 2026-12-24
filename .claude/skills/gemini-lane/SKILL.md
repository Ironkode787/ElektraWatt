---
name: gemini-lane
description: >-
  Run one brief as a builder lane with Google's Antigravity command-line agent (`agy`, Gemini models) instead
  of a Claude `lane` subagent. Use it whenever the main session hands a brief to a Gemini or Antigravity
  agent, continues one for a mend, or is asked to "use Gemini", "use Antigravity" or "an agy lane" for a
  build, a fix or a backlog row in this repository. Not for design work, which stays with Claude, and not
  for reviews or persona runs.
---

# A Gemini lane

A Gemini lane is a builder like any other: one brief, one worktree, one branch, a report at the end, the same
rights and the same trust. It builds and mends; a design, a concept page and a design phase before a build
stay with Claude. Everything in `.claude/orchestration.md` holds for it. This page says only what
differs, because `agy` is a separate program: it knows nothing of this session, reads none of the Claude rule
files by itself, and no Claude hook guards it.

## Start a lane

```sh
python -I .claude/skills/gemini-lane/scripts/agy_lane.py <worktree> <brief file> --difficulty <1..5>
```

Run it in the background: it ends when the agent's turn ends, and its last lines are the report.

- **Model and effort** follow from the brief's difficulty. Score it D1 to D5 by the rubric of
  `.claude/workflows/routed-tasks.js`; the script's `LADDER` gives the pair and prints it. `--model` or
  `--effort` replaces one of the two for a run; `agy models` lists what there is. Carbon, the largest model, is
  used as Fable is: only for the hardest cases, by `--model gemini-4-carbon`. A lane that cannot do its brief
  goes one level up, as a new lane with the same brief; a review's findings go back to the lane that built it,
  as always.
- **The brief** is written as for a Claude lane. The script's opening words send the agent to `CLAUDE.md` and
  `.claude/agents/lane.md` first, so the brief does not repeat them.
- **Rights.** The agent runs without approval prompts, as a Claude lane does. The rules bind it through what it
  reads, not through a hook: a brief names what a hook would have stopped (never `git stash`, never push).
- **It counts** as one of the agents that run at once, and its cargo runs count against the PC's three.
- **Quota** is the Antigravity account's own: `agy usage` shows it.

## Continue a lane

A mend goes to the lane that built it: the same command with `--conversation <id>` and a brief that holds the
reviewer's findings and the decisions. The script prints the id at the end of each run.

## When it returns

The script prints the branch, its tip and whether the worktree is clean; the agent's last message is its
report. From there it is a lane's return like any other: the review, the gate and the privacy check as
`.claude/orchestration.md` says.
