#!/usr/bin/env python3
"""Can a model write Valo from docs/lang alone? See README.md."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
TASKS = HERE / "tasks"
VALO = ROOT / "target/release/valo"
HIDDEN = {"task.md", "solution.vl"}

WITH_DOCS = """Valo is a small scripting language that you do not know. Its manual is in the folder `docs/lang`; start with
`docs/lang/README.md`, and search the folder when you need a detail. You cannot run Valo here, so make sure from the manual
that every construct and function you use exists."""
WITHOUT_DOCS = """Valo is a small scripting language: immutable, indentation-based, with `fn`, `let`, `match` and `|>`. There is no
manual here. Write what you think is right."""
PROMPT = """{about}

Write a program in Valo for the task below into the file `main.vl` in the current folder. The program is run once and only its
output counts. Reply with one line when you are done.

# Task

{task}"""


def cases(task):
    """(number, expected output) of each case."""
    return sorted((p.stem, p.read_text()) for p in (TASKS / task).glob("*.out"))


def judge(task, program):
    """Why the program fails, or '' if it passes every case."""
    for case, want in cases(task):
        with tempfile.TemporaryDirectory(prefix="valo-eval-") as tmp:
            for f in (TASKS / task).iterdir():
                if f.name not in HIDDEN and f.suffix not in (".in", ".out", ".events"):
                    shutil.copy(f, tmp)
            (Path(tmp) / "main.vl").write_text(program)
            cmd = [str(VALO), "--no-cache"]
            events = TASKS / task / f"{case}.events"
            if events.exists():
                cmd += ["--events", str(events)]
            stdin = TASKS / task / f"{case}.in"
            try:
                r = subprocess.run(
                    [*cmd, "main.vl"], cwd=tmp, timeout=20, capture_output=True, text=True,
                    input=stdin.read_text() if stdin.exists() else "", env={**os.environ, "NO_COLOR": "1"},
                )
            except subprocess.TimeoutExpired:
                return f"case {case}: no end after 20 s"
            if r.returncode != 0:
                return f"case {case}: exit {r.returncode}\n{r.stderr}"
            if r.stdout != want:
                return f"case {case}: expected\n{want}\ngot\n{r.stdout}"
    return ""


def docs_folder(which, into):
    """Puts the docs `which` (none, worktree or a commit) into the folder `into`."""
    if which == "worktree":
        shutil.copytree(ROOT / "docs/lang", into / "docs/lang")
    elif which != "none":
        tar = subprocess.run(["git", "-C", ROOT, "archive", which, "docs/lang"], check=True, capture_output=True)
        subprocess.run(["tar", "-x", "-C", into], input=tar.stdout, check=True)


def attempt(job):
    """One session for one task: a dict with the outcome."""
    task, docs, args, out = job
    with tempfile.TemporaryDirectory(prefix="valo-eval-") as tmp:
        tmp = Path(tmp)
        docs_folder(docs, tmp)
        text = PROMPT.format(
            about=WITHOUT_DOCS if docs == "none" else WITH_DOCS, task=(TASKS / task / "task.md").read_text()
        )
        # No shell, no web, no settings or servers of the user: only the files here.
        tools = "Read,Grep,Glob,Write,Edit"
        r = subprocess.run(
            ["claude", "-p", "--safe-mode", "--strict-mcp-config", "--no-session-persistence", "--output-format", "json",
             "--model", args.model, "--max-budget-usd", str(args.budget), "--tools", tools, "--allowedTools", tools],
            input=text, cwd=tmp, capture_output=True, text=True,
        )
        try:
            info = json.loads(r.stdout)
        except ValueError:
            info = {}
        main = tmp / "main.vl"
        program = main.read_text() if main.exists() else ""
    if program:
        wrong = judge(task, program)
    else:
        wrong = f"no program was written\n{r.stderr or info.get('result') or r.stdout}"
    usage = info.get("usage", {})
    read = sum(usage.get(k, 0) for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
    out.mkdir(parents=True, exist_ok=True)
    (out / "main.vl").write_text(program)
    (out / "problem.txt").write_text(wrong)
    return {"task": task, "docs": docs, "ok": not wrong, "in": read, "out": usage.get("output_tokens", 0),
            "turns": info.get("num_turns", 0), "cost": info.get("total_cost_usd", 0.0), "why": wrong}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tasks", nargs="*", help="names of tasks (default: all)")
    ap.add_argument("--check", action="store_true", help="only run the reference solutions")
    ap.add_argument("--docs", action="append", help="worktree (default), none, or a commit; repeat to compare")
    ap.add_argument("--model", default="claude-sonnet-5-6")
    ap.add_argument("--runs", type=int, default=1, help="sessions per task")
    ap.add_argument("--budget", type=float, default=0.5, help="most US dollars per session")
    ap.add_argument("--jobs", type=int, default=4, help="sessions at the same time")
    args = ap.parse_args()

    known = sorted(p.name for p in TASKS.iterdir())
    tasks = args.tasks or known
    if unknown := set(tasks) - set(known):
        sys.exit(f"no such task: {', '.join(sorted(unknown))}")
    if not VALO.exists():
        sys.exit("build valo first: cargo build --release")

    if args.check:
        bad = 0
        for t in tasks:
            wrong = judge(t, (TASKS / t / "solution.vl").read_text())
            bad += bool(wrong)
            print(f"{'✗' if wrong else '✓'} {t}{': ' + wrong if wrong else ''}")
        sys.exit(1 if bad else 0)

    docs = args.docs or ["worktree"]
    results = ROOT / "target/docs-eval"
    jobs = [(t, d, args, results / args.model / d / f"{t}-{n}") for d in docs for t in tasks for n in range(args.runs)]
    with ThreadPoolExecutor(args.jobs) as pool:
        done = []
        for r in pool.map(attempt, jobs):
            done.append(r)
            why = "" if r["ok"] else "  " + next((x for x in r["why"].splitlines() if x.startswith("error[")), r["why"].splitlines()[0])
            print(f"{'✓' if r['ok'] else '✗'} {r['docs']:<9} {r['task']:<10}{why[:110]}", flush=True)

    print(f"\n{'docs':<10}{'passed':>8}{'tokens in':>12}{'tokens out':>12}{'turns':>7}{'cost':>9}   (means per session)")
    for d in docs:
        rs = [r for r in done if r["docs"] == d]
        mean = lambda k: sum(r[k] for r in rs) / len(rs)  # noqa: E731
        passed = f"{sum(r['ok'] for r in rs)}/{len(rs)}"
        print(f"{d:<10}{passed:>8}{mean('in'):>12,.0f}{mean('out'):>12,.0f}{mean('turns'):>7.1f}{mean('cost'):>9.3f}")
    print(f"\nprograms and errors: {results / args.model}")


if __name__ == "__main__":
    main()
