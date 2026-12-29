# valo documentation for language models and contributors

Open the one file you need, not all of them. Pages are short, facts stand on one line, so `grep -rn 'WORD' docs/lang` works. Every ` ```valo ` example is run by the tests. A book for people: `web/src/content/docs/`.

| You want to | Read |
|---|---|
| **write or fix a valo program** | [lang/README.md](lang/README.md) first (rules, mistakes, core functions); it says which chapter to open next |
| know what a function is called | `grep` in [lang/09-standard-library.md](lang/09-standard-library.md) |
| understand an error code | `grep` in [lang/appendix-a-error-codes.md](lang/appendix-a-error-codes.md) |
| see a larger program | [lang/12-recipes.md](lang/12-recipes.md), [../examples](../examples), [../libs](../libs/README.md) |
| **change the compiler, VM or tools** | [impl/README.md](impl/README.md): the pipeline, where to change what, invariants |
| build or install editor tools | [../tooling/README.md](../tooling/README.md) |
| know why something is as it is | [../notes/README.md](../notes/README.md), decisions `S<n>` in [../notes/decisions.md](../notes/decisions.md) |
