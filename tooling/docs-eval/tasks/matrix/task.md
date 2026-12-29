Define a type `matrix` around a list of rows, each a list of ints, so that these work: `a * b` multiplies two matrices, `a + b`
adds them, `m[i]` is row i, `len(m)` the number of rows, `a == b` compares, `print(m)` shows each row on its own line with the
numbers right-aligned in 4 columns each and no other characters. Add a method `power(n)` that needs O(log n) multiplications.

Let `f` be the matrix `[[1, 1], [1, 0]]`. Print `f->power(10)`, then `f * f == f + matrix([[1, 0], [0, 1]])`, then
`f->power(60)[0][1]`, then `len(f)`.
