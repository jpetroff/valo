Read expressions in reverse Polish notation from standard input, one per line, with tokens separated by spaces: integers and
the operators `+`, `-`, `*`, `/` (integer division, rounding down). For each line print `= RESULT`, or `error: ` followed by
one of `division by zero`, `not enough operands`, `unknown token X` (X is the token), `N values left` (when more than one value
remains, N is their number), or `empty`. Report the first error only.

Write a function that evaluates one line and returns a result (`ok` or `err`), and print outside of it.
