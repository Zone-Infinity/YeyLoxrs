//! CLI entrypoint for the Lox interpreter.
//!
//! Commands:
//! - `repl` (or no arguments): run one line at a time in a shared session
//! - `tokenize <filename>` : print tokens (keeps token Display formatting)
//! - `parse <filename>`    : parse a single expression and print it
//! - `evaluate <filename>` : parse a single expression, evaluate it, print value with `{:#}`
//! - `run <filename>`      : run the whole source (tokenize -> parse -> resolve -> execute)
//!
//! `tokenize`, `parse` and `evaluate` are debug extras: they are not part of
//! the book's interpreter, but are handy for inspecting one stage at a time.
//!
//! This file maps internal `ParseError` and `RuntimeError` to `ExitCode` values so the process exit codes are consistent.

mod ast;
mod debug_guard;
mod error;
mod interpreter;
mod natives;
mod parser;
mod resolver;
mod tokenizer;
mod value;

use crate::ast::{Expr, Stmt};
use crate::error::ExitCode;
use crate::interpreter::Interpreter;
use crate::parser::Parser;
use crate::resolver::Resolver;
use crate::tokenizer::{tokenize, LocatedToken, ScanMode};
use crate::value::LiteralValue;
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::str::FromStr;
use std::{env, fs, process::exit};

/// A CLI command, parsed from `args[1]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Tokenize,
    Parse,
    Evaluate,
    Run,
}

impl FromStr for Command {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "tokenize" => Ok(Self::Tokenize),
            "parse" => Ok(Self::Parse),
            "evaluate" => Ok(Self::Evaluate),
            "run" => Ok(Self::Run),
            other => Err(format!("Unknown command: {}", other)),
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    exit(run_cli(&args) as i32);
}

/// Parse arguments, read the file and dispatch to the command.
/// Returns the process exit code; `main` is the only place that exits.
fn run_cli(args: &[String]) -> ExitCode {
    if matches!(args, [_]) || matches!(args, [_, cmd] if cmd == "repl") {
        return match run_prompt() {
            Ok(()) => ExitCode::Success,
            Err(err) => {
                eprintln!("Prompt I/O error: {err}");
                ExitCode::from_io_error(&err)
            }
        };
    }
    let (command, filename) = match parse_args(args) {
        Ok(pair) => pair,
        Err(code) => return code,
    };

    let source = match fs::read_to_string(filename) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("Failed to read file '{}': {}", filename, err);
            return ExitCode::from_io_error(&err);
        }
    };

    match command {
        Command::Tokenize => run_tokenize(&source),
        Command::Parse => run_parse(&source),
        Command::Evaluate => run_evaluate(&source),
        Command::Run => run(
            &source,
            &mut Interpreter::new(),
            &mut Parser::new(Vec::new()),
        ),
    }
}

/// Parse `args` into a command and a filename.
/// Bad usage (wrong argument count or unknown command) exits 64 (`EX_USAGE`).
fn parse_args(args: &[String]) -> Result<(Command, &str), ExitCode> {
    let program = args.first().map(String::as_str).unwrap_or("yeyloxrs");
    if args.len() != 3 {
        eprintln!("Usage: {} [repl | <command> <filename>]", program);
        return Err(ExitCode::Usage);
    }
    match args[1].parse() {
        Ok(command) => Ok((command, &args[2])),
        Err(message) => {
            eprintln!("{}", message);
            Err(ExitCode::Usage)
        }
    }
}

/// Scan source into tokens. On a scan error the scanner has already reported
/// each problem, so this only carries the exit code.
fn scan(source: &str, mode: ScanMode) -> Result<Vec<LocatedToken>, ExitCode> {
    let (tokens, code) = tokenize(source, mode);
    if code == ExitCode::Success {
        Ok(tokens)
    } else {
        Err(code)
    }
}

/// Parse a single expression from already-scanned tokens.
fn parse_expression(tokens: Vec<LocatedToken>) -> Result<Expr, ExitCode> {
    let mut parser = Parser::new(tokens);
    parser.parse_expr().map_err(|err| {
        eprintln!("{}", err);
        ExitCode::SyntaxError
    })
}

/// Parse a whole program from already-scanned tokens.
fn parse_program(parser: &mut Parser, tokens: Vec<LocatedToken>) -> Result<Vec<Stmt>, ExitCode> {
    parser.reset_source(tokens);
    parser.parse().map_err(|err| {
        eprintln!("{}", err);
        ExitCode::SyntaxError
    })
}

/// Resolve a single expression; returns the resolver's `expr_id -> distance` map.
fn resolve_expression(expr: &Expr) -> Result<HashMap<usize, usize>, ExitCode> {
    let mut resolver = Resolver::new();
    resolver.resolve_expression(expr).map_err(|err| {
        eprintln!("{}", err);
        ExitCode::SyntaxError
    })?;
    if !resolver.errors.is_empty() {
        for err in resolver.errors {
            eprintln!("{}", err);
        }
        return Err(ExitCode::SyntaxError);
    }
    Ok(resolver.locals)
}

/// Resolve a whole program; returns the resolver's `expr_id -> distance` map.
fn resolve_program(statements: &[Stmt]) -> Result<HashMap<usize, usize>, ExitCode> {
    let mut resolver = Resolver::new();
    resolver.resolve_statements(statements).map_err(|err| {
        eprintln!("{}", err);
        ExitCode::SyntaxError
    })?;
    if !resolver.errors.is_empty() {
        for err in resolver.errors {
            eprintln!("{}", err);
        }
        return Err(ExitCode::SyntaxError);
    }
    Ok(resolver.locals)
}

fn run_prompt() -> io::Result<()> {
    let mut interpreter = Interpreter::new();
    let mut parser = Parser::new(Vec::new());
    let mut stdin = io::stdin().lock();
    let mut line = Vec::new();
    loop {
        print!("> ");
        io::stdout().flush()?;
        line.clear();
        if stdin.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        // Diagnostics belong to this line. Only EOF or I/O errors end the session.
        let Ok(source) = std::str::from_utf8(&line) else {
            eprintln!("Invalid UTF-8 in input line.");
            continue;
        };
        run(source, &mut interpreter, &mut parser);
    }
}

/// Full pipeline: tokenize -> parse -> resolve -> execute.
/// Returns an ExitCode reflecting the result.
fn run(source: &str, interpreter: &mut Interpreter, parser: &mut Parser) -> ExitCode {
    let tokens = match scan(source, ScanMode::Value) {
        Ok(tokens) => tokens,
        Err(code) => return code,
    };
    let statements = match parse_program(parser, tokens) {
        Ok(statements) => statements,
        Err(code) => return code,
    };
    let locals = match resolve_program(&statements) {
        Ok(locals) => locals,
        Err(code) => return code,
    };

    interpreter.locals.extend(locals);
    for stmt in statements {
        match interpreter.execute(&stmt) {
            Ok(()) => continue,
            Err(e) => {
                eprintln!("{}", e);
                return e.to_exit_code();
            }
        }
    }

    ExitCode::Success
}

fn run_tokenize(source: &str) -> ExitCode {
    // Lexeme mode keeps the original number spelling in the token dump.
    let (tokens, code) = tokenize(source, ScanMode::Lexeme);

    for token in tokens {
        println!("{}", token);
    }

    code
}

fn run_parse(source: &str) -> ExitCode {
    let tokens = match scan(source, ScanMode::Value) {
        Ok(tokens) => tokens,
        Err(code) => return code,
    };

    match parse_expression(tokens) {
        Ok(expr) => {
            println!("{}", expr);
            ExitCode::Success
        }
        Err(code) => code,
    }
}

/// Parse and evaluate a single expression, printing the result with `{:#}`.
fn run_evaluate(source: &str) -> ExitCode {
    match evaluate_expression(source) {
        Ok(value) => {
            println!("{:#}", value);
            ExitCode::Success
        }
        Err(code) => code,
    }
}

/// Shared evaluate pipeline: tokenize -> parse -> resolve -> interpret.
/// Returns the value instead of printing it, so tests can assert on it.
fn evaluate_expression(source: &str) -> Result<LiteralValue, ExitCode> {
    let tokens = scan(source, ScanMode::Value)?;
    let expr = parse_expression(tokens)?;
    let locals = resolve_expression(&expr)?;
    let mut interpreter = Interpreter::new();
    interpreter.locals = locals;
    interpreter.evaluate(&expr).map_err(|err| {
        eprintln!("{}", err);
        err.to_exit_code()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokenizer::Token;
    use std::io;

    fn write_temp_file(name: &str, contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(name);
        fs::write(&path, contents).expect("write temp file");
        path
    }

    #[test]
    fn command_parses_from_str() {
        assert_eq!("tokenize".parse::<Command>(), Ok(Command::Tokenize));
        assert_eq!("parse".parse::<Command>(), Ok(Command::Parse));
        assert_eq!("evaluate".parse::<Command>(), Ok(Command::Evaluate));
        assert_eq!("run".parse::<Command>(), Ok(Command::Run));
        assert!("bogus".parse::<Command>().is_err());
    }

    #[test]
    fn bad_usage_exits_64() {
        let prog = "yeyloxrs".to_string();
        assert_eq!(run_cli(&[prog.clone(), "run".to_string()]), ExitCode::Usage);
        assert_eq!(
            run_cli(&[
                prog.clone(),
                "run".to_string(),
                "a.lox".to_string(),
                "extra".to_string()
            ]),
            ExitCode::Usage
        );
        assert_eq!(
            run_cli(&[prog, "bogus".to_string(), "a.lox".to_string()]),
            ExitCode::Usage
        );
    }

    #[test]
    fn missing_file_exits_66_and_unreadable_file_exits_74() {
        let prog = "yeyloxrs".to_string();
        assert_eq!(
            run_cli(&[
                prog.clone(),
                "run".to_string(),
                "/definitely/not/a/real/file.lox".to_string(),
            ]),
            ExitCode::NoInput
        );
        // A directory exists but cannot be read as a file.
        assert_eq!(
            run_cli(&[
                prog,
                "run".to_string(),
                std::env::temp_dir().to_string_lossy().into_owned(),
            ]),
            ExitCode::IoError
        );
    }

    #[test]
    fn empty_and_whitespace_only_files() {
        let empty = write_temp_file("yeyloxrs-test-empty.lox", "");
        let blank = write_temp_file("yeyloxrs-test-blank.lox", "  \n\t\n");
        let prog = "yeyloxrs".to_string();

        for path in [&empty, &blank] {
            let path = path.to_string_lossy().into_owned();
            // `run` executes an empty program: success, no output.
            assert_eq!(
                run_cli(&[prog.clone(), "run".to_string(), path.clone()]),
                ExitCode::Success
            );
            // Only `tokenize` prints `EOF  null` for an empty file.
            assert_eq!(
                run_cli(&[prog.clone(), "tokenize".to_string(), path.clone()]),
                ExitCode::Success
            );
            // There is no expression to parse or evaluate.
            assert_eq!(
                run_cli(&[prog.clone(), "parse".to_string(), path.clone()]),
                ExitCode::SyntaxError
            );
            assert_eq!(
                run_cli(&[prog.clone(), "evaluate".to_string(), path]),
                ExitCode::SyntaxError
            );
        }

        fs::remove_file(&empty).ok();
        fs::remove_file(&blank).ok();
    }

    #[test]
    fn scan_modes_for_numbers() {
        let (tokens, code) = tokenize("123.50", ScanMode::Lexeme);
        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens.first().map(|t| &t.token),
            Some(&Token::TestNumber("123.50".to_string(), 123.5))
        );

        let (tokens, code) = tokenize("123.50", ScanMode::Value);
        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens.first().map(|t| &t.token),
            Some(&Token::Number(123.5))
        );
    }

    #[test]
    fn scan_of_empty_source_is_just_eof() {
        for source in ["", "  \n\t"] {
            let (tokens, code) = tokenize(source, ScanMode::Value);
            assert_eq!(code, ExitCode::Success);
            assert_eq!(tokens.len(), 1);
            assert_eq!(tokens[0].token, Token::EOF);
            assert_eq!(tokens[0].line, source.lines().count().max(1));
        }
    }

    #[test]
    fn evaluate_resolves_then_interprets() {
        assert_eq!(
            evaluate_expression("1 + 2 * 3"),
            Ok(LiteralValue::Number(7.0))
        );
        assert_eq!(
            evaluate_expression("\"hello\""),
            Ok(LiteralValue::String("hello".to_string()))
        );
        assert_eq!(evaluate_expression(""), Err(ExitCode::SyntaxError));
        assert_eq!(evaluate_expression("this"), Err(ExitCode::SyntaxError));
        assert_eq!(evaluate_expression("super.foo"), Err(ExitCode::SyntaxError));
    }

    #[test]
    fn io_error_mapping() {
        assert_eq!(
            ExitCode::from_io_error(&io::Error::new(io::ErrorKind::NotFound, "gone")),
            ExitCode::NoInput
        );
        assert_eq!(
            ExitCode::from_io_error(&io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
            ExitCode::IoError
        );
    }
}
