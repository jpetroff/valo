Write an interactive to-do list for the terminal. It starts with the entries `milk` and `bread`, not done, and the cursor on the
first. The keys `up` and `down` move the cursor (it stops at the ends), `space` marks the entry under the cursor as done or
not done, `d` deletes it, `q` quits.

Print the list at the start and after each key that changed something (not after a key that changed nothing). A list is printed as one line: each entry as `[ ] milk` or
`[x] milk`, with `>` directly before the entry under the cursor, joined with two spaces. When the last entry has been deleted, the program ends
by itself, after printing `all gone`. When `q` was pressed, it prints `bye`.
