Read log lines from standard input. A valid line looks like `2026-01-05 ERROR disk: no space left` (date, level, module,
colon, message). Ignore lines that do not have this form.

Print one line for each module that has at least one `ERROR` line: the module, a space, and its number of `ERROR` lines.
Most errors first; modules with equal numbers in alphabetical order. Then print `days: N`, where N is the number of
different dates among all valid lines.
