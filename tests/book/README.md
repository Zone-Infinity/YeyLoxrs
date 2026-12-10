# Vendored book tests

Drop `.lox` files from the book's official test suite here
(<https://github.com/munificent/craftinginterpreters/tree/master/test>)
and `cargo test` runs them through the same harness as `samples/`
(see `tests/cli.rs` for the expectation format).

The book's suite is 259 `.lox` files (jlox runs them all, modulo the
per-chapter skips in `tool/bin/test.dart`), so it is **not** vendored
in full. Vendor a chapter at a time, and list any file that fails for
a known, separately tracked bug in `tests/expected-failures.txt`
instead of skipping it silently.

Two things to know before vendoring:

- Parser, resolver and runtime error expectations work as-is: the
  book's `// expect runtime error:` and `// Error at ...:` comments
  carry the bare message, which is what this implementation prints.
- Scanner errors do not: the book's files expect jlox's
  `[line N] Error at ...:` form, while this implementation prints
  `[line N] Error: ...` (see #4). Rewrite such a file's error
  expectation as `// expect stderr: <exact line>` plus
  `// expect exit: 65`, or list the file in `tests/expected-failures.txt`
  until #4 lands.
