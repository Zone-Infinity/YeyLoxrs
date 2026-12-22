# YeyLoxrs

```
     )              (
  ( /(              )\ )
  )\())   (   (    (()/(          )  (
 ((_)\   ))\  )\ )  /(_))  (   ( /(  )(   (
__ ((_) /((_)(()/( (_))    )\  )\())(()\  )\
\ \ / /(_))   )(_))| |    ((_)((_)\  ((_)((_)
 \ V / / -_) | || || |__ / _ \\ \ / | '_|(_-<
  |_|  \___|  \_, ||____|\___//_\_\ |_|  /__/
              |__/
```

[![Rust CI](https://github.com/Zone-Infinity/YeyLoxrs/actions/workflows/rust.yml/badge.svg)](https://github.com/Zone-Infinity/YeyLoxrs/actions/workflows/rust.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A tree-walking interpreter for **Lox**, written in Rust, following Part II (*A Tree-Walk Interpreter*, chapters 4–13) of
Robert Nystrom's [**Crafting Interpreters**](https://craftinginterpreters.com/).

The goal is to be **faithful to the book's semantics** (the jlox reference implementation) while writing idiomatic Rust.
Where the implementation currently differs from the book, it is tracked as an issue with the
[`book-conformance`](https://github.com/Zone-Infinity/YeyLoxrs/issues?q=label%3Abook-conformance) label.

> **Status:** the full language runs (classes, inheritance, closures), but several parts still need work, notably the
> resolver, error reporting (no line numbers yet), and the CLI. See the [open issues](https://github.com/Zone-Infinity/YeyLoxrs/issues),
> and contributions are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md).

---

## Quick start

Requires Rust **1.91+** (see `rust-version` in `Cargo.toml`).

```sh
git clone https://github.com/Zone-Infinity/YeyLoxrs.git
cd YeyLoxrs
cargo build

cargo run -- run samples/print-modify.lox
```

## Usage

```
yeyloxrs <command> <file>
```

| Command    | What it does                                     | Book chapter |
|------------|--------------------------------------------------|--------------|
| `tokenize` | Print the token stream                           | 4            |
| `parse`    | Parse a **single expression** and print its AST  | 5–6          |
| `evaluate` | Parse and evaluate a **single expression**       | 7            |
| `run`      | Run a full program (scan → parse → resolve → interpret) | 8–13  |

`tokenize`, `parse` and `evaluate` are debug extras: they are not part of the book's
interpreter, but expose one pipeline stage at a time.

Run `cargo run -q` or `cargo run -q -- repl` to start the interactive prompt.
Enter a complete statement or declaration on each line, including required semicolons.
Variables and functions persist between lines. Errors stop the current line only.
Send EOF to exit (Ctrl+D on Unix, Ctrl+Z then Enter on Windows).

### Exit codes

| Code | Meaning                                   |
|------|-------------------------------------------|
| 0    | Success                                   |
| 64   | Bad usage (wrong arguments, unknown command) |
| 65   | Compile error (scan / parse / resolve)    |
| 66   | Input file does not exist                 |
| 70   | Runtime error                             |
| 74   | Input file cannot be read                 |

64, 65 and 70 match the book. 66 and 74 follow the `sysexits.h` convention for input and I/O errors, which the book does not specify.

## Example

```lox
var a = 46;
fun printAndModify() {
  print a;
  var a = 33;
  print a;
}

print a;
a = 65;
printAndModify();
```

```
$ cargo run -q -- run samples/print-modify.lox
46
65
33
```

---

## Language support

| Feature                                   | Chapter | Status |
|-------------------------------------------|---------|--------|
| Scanning (incl. block comments, an extension) | 4   | ✅ |
| Expressions & evaluation                  | 5–7     | ✅ |
| Statements, variables, blocks             | 8       | ✅ |
| `if`, `while`, `for` (desugared), `and`/`or` | 9    | ✅ |
| Functions, closures, native `clock()`     | 10      | ✅ |
| Resolving & binding                       | 11      | ⚠️ works, but deviates from the book (see [#2](https://github.com/Zone-Infinity/YeyLoxrs/issues/2) and [#3](https://github.com/Zone-Infinity/YeyLoxrs/issues/3)) |
| Classes, `this`, initializers             | 12      | ✅ (some static errors missing) |
| Inheritance, `super`                      | 13      | ✅ |
| Error messages with `[line N]`            | 4–13    | ❌ not yet |

---

## Project structure

```
src/
  main.rs          CLI entrypoint: tokenize / parse / evaluate / run, exit codes
  tokenizer.rs     Scanner (ch. 4)
  ast.rs           Expr / Stmt AST + runtime callables (functions, classes, instances)
  parser.rs        Recursive-descent parser (ch. 6, 8–10, 12–13)
  resolver.rs      Static variable resolution: expr_id → scope distance (ch. 11)
  interpreter.rs   Tree-walk interpreter + environments (ch. 7–13)
  natives.rs       Native functions (clock)
  value.rs         LiteralValue, LoxCallable trait, truthiness helpers
  error.rs         ParseError / RuntimeError, ExitCode and exit-code mapping
  debug_guard.rs   debug! macro (toggle with DEBUG_MODE)

samples/           Lox programs used by the test harness
tests/
  cli.rs               Integration tests: runs the binary on every sample
  expected-failures.txt  Known failures, with the issue that will fix them
  book/                Vendored book tests (see tests/book/README.md)
scripts/
  test-samples.sh  Runs every sample and checks exit code + expected output
.github/
  workflows/rust.yml   CI: build, cargo test, sample harness
```

## Testing

```sh
cargo test                     # Rust unit tests
./scripts/test-samples.sh      # end-to-end sample programs
```

CI runs both on every push and pull request to `main`. To add a regression test, drop a `.lox` file into `samples/`
with its expected output in `// expect:` comments (stdout), `// expect runtime error:` / `// Error at ...:`
(stderr + exit code); both harnesses pick it up automatically, no registration needed. A sample that fails for a
known, separately tracked bug goes in `tests/expected-failures.txt` with the issue number. See `tests/cli.rs` for
the full format, and `tests/book/README.md` for vendoring the book's own test suite.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). AI coding agents should also read [AGENTS.md](AGENTS.md).
The short version: **match the book's behaviour**, and if your change deliberately doesn't, say so in the PR.

## Beyond the book

Ideas for after the book's behaviour is matched. Language extensions go behind a clear opt-in and are tracked as `enhancement` issues:

- Line/column error reporting with source snippets
- Lists / maps, more natives (string and math)
- Anonymous functions (one of the book's chapter 10 challenges)
- Part III: a bytecode compiler and VM (clox in Rust)
- LSP, WebAssembly build

## Origins

This project started as a solution to the CodeCrafters "Build Your Own Interpreter" challenge and is now developed
independently.

## License

[MIT](LICENSE) © iSoham
