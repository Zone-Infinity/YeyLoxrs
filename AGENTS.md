# AGENTS.md

Instructions for AI coding agents (Claude Code, Codex, Copilot, Cursor, etc.) working in this repository.
Human contributors should read [CONTRIBUTING.md](CONTRIBUTING.md). Everything there applies to agents too.

## What this is

A Rust tree-walk interpreter for Lox, following *Crafting Interpreters* Part II (jlox, chapters 4–13).
**The book's observable behaviour is the spec.** When in doubt, check the chapter on craftinginterpreters.com or the
reference implementation in `munificent/craftinginterpreters` (`java/com/craftinginterpreters/lox/`).

## Commands

```sh
cargo build
cargo run -- <tokenize|parse|evaluate|run> <file.lox>
cargo fmt --all                   # `cargo fmt --all -- --check` must pass
cargo clippy --all-targets        # must be clean: CI runs it with -D warnings
cargo test
./scripts/test-samples.sh        # end-to-end; must stay green
```

Run `cargo fmt`, `cargo test`, and `./scripts/test-samples.sh` before you report a task as done. Report failures as they are; don't hide or skip them.

## Pipeline

`main.rs` → `tokenizer::tokenize` → `Parser::parse` → `Resolver::resolve_statements` → `Interpreter::execute`

- `Expr::Variable` / `Expr::Assign` carry a unique `id` (from `Parser::next_expr_id`). The resolver stores
  `id → scope distance` in `Resolver::locals`, which is moved into `Interpreter::locals`. An id that isn't in
  `locals` means the variable is global.
- Errors: `ParseError` (compile-time, exit 65) and `RuntimeError` (exit 70). `RuntimeError::Return` is control
  flow for `return`, not an error.
- `ExitCode` lives in `main.rs`.
- `debug!` (from `debug_guard.rs`) is gated by `DEBUG_MODE`. Keep it `false` in commits.

## Rules

1. **Match the book.** Error message text, the phase that reports an error (parser vs resolver vs runtime), and exit
   codes should match jlox. Idiomatic Rust structure (enums and `Result` instead of visitors and exceptions) is fine.
2. **Declare deviations.** If a change deliberately differs from the book, say so in the PR's *Book conformance*
   section with the chapter link. Don't add language extensions unless an issue asks for them.
3. **Test every behaviour change.** Add a `samples/*.lox` file with its expected output in `// expect:`
   comments (stdout), `// expect runtime error:` / `// Error at ...:` (stderr + exit code), or
   `// expect stderr:` + `// expect exit:` when the exact text or code needs pinning — see `tests/cli.rs`
   for the format. The sample is picked up automatically by `cargo test` and `scripts/test-samples.sh`;
   no registration is needed. Add `#[test]`s in the module under test for tokenizer/parser behaviour.
   A sample that fails for a known, separately tracked bug goes in `tests/expected-failures.txt` with
   the issue that will fix it — never silently skip a failing sample.
4. **Keep diffs small and focused.** One issue per PR. Don't reformat or refactor unrelated code. Don't leave
   commented-out code behind.
5. **Don't touch** `Cargo.lock` dependency versions, the CI workflow, or `LICENSE` unless the task is about them.
6. **No new dependencies** without a linked issue that justifies them.

## Known rough spots (check the open issues before redesigning)

- `resolver.rs`: `this`/`super` aren't resolved (no expression id), and some static checks live in the parser or
  interpreter instead of the resolver. Globals get a resolver scope, which the book doesn't do.
- `main.rs`: argument handling and the per-command pipelines are duplicated. Usage exit codes differ from the book.
- Tokens carry no line numbers, so errors lack `[line N]`.
