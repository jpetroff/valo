# Moved

The syntax guide has been split into the chapters of the
[language manual](README.md). Where the sections of the old guide went (source code
comments still cite them as `syntax.md §N`):

| Old section | New place |
|-------------|-----------|
| §1 A first program | [§1.1](01-core-syntax.md#11-a-first-program) |
| §2 Source text, lines and indentation | [§1.2–1.5](01-core-syntax.md#12-source-text-and-comments) |
| §3 Literals | [§1.6](01-core-syntax.md#16-number-bool-none-and-unit-literals) |
| §4 Strings | [§1.7](01-core-syntax.md#17-string-literals), [§4.5](04-values-and-types.md#45-str) |
| §5 Bindings: `let` | [§5.1](05-bindings-and-functions.md#51-bindings-let) |
| §6 Operators | [§1.9–1.10](01-core-syntax.md#19-operators), [§4.2](04-values-and-types.md#42-int), [§4.10](04-values-and-types.md#410-equality-and-order) |
| §7 Conditionals: `if` | [§6.1](06-control-flow-and-errors.md#61-if) |
| §8 Blocks are expressions | [§6.2](06-control-flow-and-errors.md#62-blocks-are-expressions) |
| §9 Functions: `fn` | [§5.2–5.12](05-bindings-and-functions.md#52-functions-fn) |
| §10 Calls and keyword arguments | [§5.4](05-bindings-and-functions.md#54-calls-and-keyword-arguments) |
| §11 Lambdas and closures | [§5.6–5.7](05-bindings-and-functions.md#56-lambdas) |
| §12 Partial application with `_` | [§5.8](05-bindings-and-functions.md#58-partial-application-with-_) |
| §13 The pipe `\|>` | [§5.9](05-bindings-and-functions.md#59-the-pipe-) |
| §14 none, results, `?` and `match` | [§6.3–6.6](06-control-flow-and-errors.md#63-match) |
| §15 `assert` | [§6.7](06-control-flow-and-errors.md#67-assert) |
| §16 Type annotations | [§4.9](04-values-and-types.md#49-type-annotations), [§4.11](04-values-and-types.md#411-function-types) |
| §17 Built-in functions | [chapter 9](09-standard-library.md) |
| §18 Lists, tuples, dicts and comprehensions | [§4.6–4.7](04-values-and-types.md#46-list-tuple-and-dict) |
| §19 Types: `def` | [chapter 7](07-records-and-classes.md) |
| §20 Modules: `import` | [chapter 8](08-modules-and-libraries.md), [§9.5–9.13](09-standard-library.md#95-json) |
| §21 Reserved syntax | [§1.12](01-core-syntax.md#112-reserved-syntax) |
