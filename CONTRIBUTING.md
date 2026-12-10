# Contributing to YeyLoxrs

Thanks for helping. This is a learning-oriented project, so questions, small fixes, and "I'm reading chapter N and
noticed..." issues are all welcome.

## Guiding principle: follow the book

YeyLoxrs implements Lox as described in
[Crafting Interpreters](https://craftinginterpreters.com/), Part II (jlox, chapters 4–13).

- **Book behaviour is the spec.** Output, error messages, which phase reports an error (scanner, parser, resolver, or
  runtime), and exit codes should match jlox unless there is a documented reason not to.
- **Structure can be Rust-idiomatic.** Use `enum`s, `Result` and `match` instead of the visitor pattern and exceptions.
  That is not a deviation. What matters is observable behaviour and where each responsibility lives (for example,
  `this`/`super` validity checks belong in the resolver, not the parser).
- **Deviations must be declared.** If a PR intentionally behaves differently from the book (an extension, a different
  message, a different phase), say so in the PR template's *Book conformance* section with the chapter/section link.
  Undeclared deviations will be sent back.
- **Extensions** (new syntax, new natives) need an `enhancement` issue first, so we can agree they're worth it.

Useful references:
- Book chapters: <https://craftinginterpreters.com/contents.html>
- Reference implementation & official test suite: <https://github.com/munificent/craftinginterpreters> (`java/` and `test/`)

## Getting set up

```sh
git clone https://github.com/Zone-Infinity/YeyLoxrs.git
cd YeyLoxrs
cargo build
cargo run -- run samples/print-modify.lox
```

Rust 1.91+ is required (`rust-version` in `Cargo.toml`).

## Before you open a PR

Run all of these locally (CI runs all five: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo build`, `cargo test` and the sample harness):

```sh
cargo fmt --all                   # then `cargo fmt --all -- --check` must pass
cargo clippy --all-targets        # must be clean: CI fails on any warning
cargo test
./scripts/test-samples.sh
```

## Workflow

1. **Find or open an issue.** Comment that you're taking it, so two people don't do the same work.
   Issues labelled [`good first issue`](https://github.com/Zone-Infinity/YeyLoxrs/labels/good%20first%20issue) are small and self-contained.
2. **Branch from `main`.** Use names like `fix/resolver-init-return`, `feat/repl`, `docs/readme`, or `refactor/cli`.
3. **Keep PRs focused.** One issue per PR. Don't mix refactors with behaviour changes. If a refactor is needed first,
   open it as its own PR.
4. **Add a test.** Every behaviour change or bug fix should come with a sample in `samples/` with its expected
   output written in the file (`// expect:` comments — see `tests/cli.rs`), and/or a `#[test]`.
5. **Fill in the PR template**, including the book-conformance section, and link the issue (`Closes #N`).

### Commit messages

Short imperative subject (`Resolve this/super in resolver`, `Fix empty-file handling in run`), and a body explaining
*why* if it isn't obvious.

## Code layout

| File | Book chapters | Responsibility |
|------|---------------|----------------|
| `src/tokenizer.rs` | 4 | Source → tokens |
| `src/ast.rs` | 5, 10, 12 | `Expr`/`Stmt`, runtime function/class/instance types |
| `src/parser.rs` | 6, 8–10, 12–13 | Tokens → AST (syntax errors only) |
| `src/resolver.rs` | 11–13 | Scope distances + static semantic errors |
| `src/interpreter.rs` | 7–13 | Execution, environments, runtime errors |
| `src/error.rs` | — | Error types, exit-code mapping |
| `src/main.rs` | 4 (`Lox.java`) | CLI |

## Adding a sample test

1. Create `samples/<kebab-case-name>.lox`.
2. Write the expected output in the file itself: `// expect: ...` per stdout line; `// expect runtime error: ...`
   (exit 70) or `// Error at ...: ...` (exit 65) for errors; `// expect stderr:` / `// expect exit:` when the
   exact text or code needs pinning.
3. Run `cargo test` and `./scripts/test-samples.sh` — the sample is picked up automatically. If it fails for a
   known, separately tracked bug, list it in `tests/expected-failures.txt` with the issue number instead of
   weakening the expectation.

## Reporting bugs

Use the **Bug report** issue form. Include the smallest `.lox` program that reproduces the bug, the command you ran,
what you got, and what jlox (the book's implementation) prints. If the bug is that we differ from the book, use the
**Book conformance** form instead.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
