Represent arithmetic expressions with types of your own: a number (int), a variable (name), a sum and a product of two
expressions. Write `simplify`, which applies these rules everywhere, from the inside out, until nothing changes: sums and products of two numbers are computed;
`0 + e` and `e + 0` become `e`; `1 * e` and `e * 1` become `e`; `0 * e` and `e * 0` become `0`. Write `show`, which prints sums
as `(a + b)` and products as `(a * b)`.

Print the simplified form of each: `(x * 1) + (0 * y)`, `(2 + 3) * (x + 0)`, `((x + y) * (3 + -3)) + 7`, `(x + 1) * (1 + 1)`,
each on its own line.
