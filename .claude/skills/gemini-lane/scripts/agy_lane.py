"""Run one brief as a builder lane, a reviewer or a persona with the Antigravity command-line agent (`agy`).

    python -I agy_lane.py <worktree> <brief file> --difficulty <1..5> [--role reviewer|persona]
        [--model <name>] [--effort <level>] [--conversation <id>]

The difficulty picks the model and the effort from `LADDER`; `--model` and `--effort` each replace one of the
two. The agent works in the worktree with a lane's rights: no command is held back for approval. What `agy`
printed lands in `<worktree>/target/agy/<run>/`.
"""

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

# Model and effort per difficulty. The levels D1 to D5 are those of `.claude/workflows/routed-tasks.js`;
# `agy models` lists the names, each as `<model>-<effort>`. Helium stands where Haiku and Sonnet stand, Neon
# where Opus stands. Carbon stands where Fable stands, so it is not on the ladder: `--model gemini-4-carbon`.
LADDER = {
    1: ("gemini-helium", "low"),  # trivial, mechanical
    2: ("gemini-helium", "medium"),  # routine, closed spec
    3: ("gemini-helium", "high"),  # several files, judgment within a decided design
    4: ("gemini-4-neon", "high"),  # open choice, core code, cross-cutting
    5: ("gemini-4-neon", "xhigh"),  # format, data loss, safety, irreversible
}

PROMPT = """Your role in this repository is `{role}`. Before anything else read `CLAUDE.md` and
`.claude/agents/{role}.md` in this folder whole: they bind you as they bind every agent of that role. Where
they name a tool you do not have, use your own. Your brief is the file `{brief}`: read it whole, then do it.
Work only in this folder. Start no subagents, and run one cargo command at a time.
End with the report the brief asks for, as your last message."""

# A persona works as a person at the program, so it reads no rule file and no source: only its brief.
PERSONA = """Your brief is the file `{brief}`: read it whole, then do what it says, as the person it describes.
Read and open only what the brief names: nothing else in this folder, no source code, no notes.
Start no subagents. Change no file of the repository and commit nothing.
End with the hand-back the brief asks for, as your last message."""


def find_agy() -> str:
    found = shutil.which("agy")
    if found:
        return found
    local = pathlib.Path(os.environ.get("LOCALAPPDATA", "")) / "agy" / "bin" / "agy.exe"
    if local.is_file():
        return str(local)
    sys.exit("agy is not installed on this machine: installing it is the owner's step")


def main() -> int:
    args = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    args.add_argument("worktree", type=pathlib.Path)
    args.add_argument("brief", type=pathlib.Path)
    args.add_argument("--role", choices=["lane", "reviewer", "persona"], default="lane", help="whose rule file it reads")
    args.add_argument("--difficulty", type=int, choices=sorted(LADDER), required=True)
    args.add_argument("--model", help="replaces the ladder's model")
    args.add_argument("--effort", help="replaces the ladder's effort")
    args.add_argument("--conversation", help="continue this conversation instead of starting one")
    opt = args.parse_args()
    # A pipe on Windows takes the console's code page, and an answer holds characters outside it.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

    agy = find_agy()
    if subprocess.run([agy, "login", "--status"], capture_output=True).returncode != 0:
        sys.exit("agy is not signed in: signing in is the owner's step")

    worktree = opt.worktree.resolve()
    run = worktree / "target" / "agy" / time.strftime("%Y%m%d-%H%M%S")
    run.mkdir(parents=True)

    model, effort = LADDER[opt.difficulty]
    model = f"{opt.model or model}-{opt.effort or effort}"
    words = PERSONA if opt.role == "persona" else PROMPT
    prompt = words.format(role=opt.role, brief=opt.brief.resolve().as_posix())
    command = [agy, "--print", prompt, "--output-format", "json", "--dangerously-skip-permissions"]
    command += ["--model", model]
    if opt.conversation:
        command += ["--conversation", opt.conversation]
    with open(run / "out.json", "wb") as out, open(run / "err.txt", "wb") as err:
        code = subprocess.run(command, cwd=worktree, stdout=out, stderr=err).returncode

    def git(*words: str) -> str:
        return subprocess.run(["git", *words], cwd=worktree, capture_output=True, text=True).stdout.strip()

    print(f"run folder: {run}")
    print(f"role {opt.role}, difficulty D{opt.difficulty}: model {model}")
    print(f"agy exit code: {code}")
    print(f"branch: {git('rev-parse', '--abbrev-ref', 'HEAD')}  tip: {git('rev-parse', '--short', 'HEAD')}")
    print(f"files not committed: {len(git('status', '--short').splitlines())}")
    print("--- what agy said beside its answer")
    print((run / "err.txt").read_text(encoding="utf-8", errors="replace")[-2000:])
    answer = (run / "out.json").read_text(encoding="utf-8", errors="replace")
    try:
        told = json.loads(answer)
        print(f"conversation: {told['conversation_id']}  status: {told['status']}")
        answer = told["response"]
    except (ValueError, KeyError, TypeError):
        pass
    print("--- its report")
    print(answer[-6000:])
    return code


if __name__ == "__main__":
    sys.exit(main())
