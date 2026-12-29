# docs-eval: can a model write Valo from the docs?

`compiler/tests/docs.rs` proves that `docs/` is *true*. This measures whether it is *enough*: a model that does not know
Valo gets a task and a copy of `docs/lang`, and nothing else. It cannot run or check its program. The program then runs
against hidden cases.

```bash
./run.py --check                             # the reference solutions pass (free, needs target/release/valo)
./run.py                                     # all tasks with docs/lang as it is on disk
./run.py --docs none                         # without docs: what the model guesses
./run.py --docs b82cc69 --docs worktree      # compare: the docs of a commit with those on disk
./run.py --model claude-haiku-5-5 --runs 3 topo rpn
```

Every task starts a `claude -p` session, which costs usage; `--budget` limits each (default $0.50). Results are printed as a
table (passed, input tokens, cost, files read) and kept in `target/docs-eval/`, with the program and its errors.

**Reading the results.** A failure is a question to the docs, not to the model: look at the program and its error, find
where the docs should have said it, and check that a reader would have found it there. Then run the task again. A small model
shows gaps that a large one works around.

**Tasks** are in `tasks/NAME/`: `task.md` (what the model sees), `solution.vl` (never shown), and per case `N.out` with
`N.in` (standard input), `N.events` (for `valo --events`) or other files, which are copied next to the program. Tasks must not
resemble the examples of `docs/lang`. If one ends up in the docs, replace it here.
