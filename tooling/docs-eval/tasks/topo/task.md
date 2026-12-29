Read lines `TASK: DEP DEP …` from standard input: a task and the tasks that must be done before it (possibly none). Print all tasks
in an order in which every task comes after its dependencies, one per line. Whenever several tasks are ready, take the
alphabetically smallest first. Tasks that appear only as dependencies count too. If there is a cycle, print only
`cycle: ` and the tasks that can never be done, in alphabetical order, separated by spaces.
