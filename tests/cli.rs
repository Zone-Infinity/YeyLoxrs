//! End-to-end tests for the `yeyloxrs` binary.
//!
//! `sample_programs` runs the binary on every `.lox` file in `samples/`
//! (plus any vendored book tests under `tests/book/`) and compares
//! stdout, stderr and the exit code against the expectations written in
//! the file itself. `cli_usage_errors` covers the argument and
//! file-handling cases that have no `.lox` file to drive them.
//!
//! # Expectation format (comments in the `.lox` file)
//!
//! - `// expect: <text>` — one expected stdout line, in order.
//! - `// expect runtime error: <text>` — expected stderr line, exit 70.
//! - `// Error at <where>: <text>` — expected stderr line, exit 65.
//!   This is the book's format; the text is the message as this
//!   implementation prints it (no `[line N]` prefix — see #4).
//! - `// expect stderr: <text>` — expected stderr line, exact text.
//!   Needed for scanner errors, which print a `[line N] Error: `
//!   prefix. The `N` is the line where the scanner hits EOF, so it
//!   depends on the file's layout: keep such a sample's directives at
//!   the top and do not add lines above the offending code.
//! - `// expect exit: <code>` — explicit exit code, overriding the
//!   70/65/0 inferred from the error directives above.
//!
//! # Known failures
//!
//! A sample (or CLI case) that fails for a tracked, separately filed
//! bug is listed in `tests/expected-failures.txt` (samples) or in
//! `CLI_EXPECTED_FAILURES` below (CLI cases), with the issue that will
//! fix it. A listed case MUST fail: if it starts passing, the test
//! fails so the entry is removed. Known failures are tracked, never
//! silently skipped.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Sample stems that are known to fail, with the issue tracking the fix.
/// Format per line: `<stem> <reason>`. Lines starting with `#` are comments.
const EXPECTED_FAILURES: &str = include_str!("expected-failures.txt");

/// CLI cases that are known to fail, with the issue tracking the fix.
/// Format: `(case name, reason)`. Empty since #5 fixed the exit codes.
/// stderr is only checked for being non-empty: the usage line contains
/// the binary path, which varies.
const CLI_EXPECTED_FAILURES: &[(&str, &str)] = &[];

/// A parsed set of expectations for one `.lox` file.
#[derive(Debug, Default)]
struct Expectations {
    stdout: Vec<String>,
    stderr: Vec<String>,
    exit_code: i32,
}

fn parse_expectations(source: &str) -> Expectations {
    let mut expected = Expectations::default();
    let mut explicit_exit = None;
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("// expect runtime error: ") {
            expected.stderr.push(rest.to_string());
            expected.exit_code = 70;
        } else if let Some(rest) = line.strip_prefix("// expect stderr: ") {
            expected.stderr.push(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("// expect exit: ") {
            explicit_exit = rest.trim().parse::<i32>().ok();
        } else if let Some(rest) = line.strip_prefix("// expect: ") {
            expected.stdout.push(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("// Error at ") {
            // `// Error at 'a': <message>` — the message follows the first ": ".
            let message = match rest.find(": ") {
                Some(idx) => &rest[idx + 2..],
                None => rest,
            };
            expected.stderr.push(message.to_string());
            expected.exit_code = 65;
        }
    }
    if let Some(code) = explicit_exit {
        expected.exit_code = code;
    }
    expected
}

/// Outcome of running the binary once.
struct RunOutcome {
    stdout: Vec<String>,
    stderr: Vec<String>,
    exit_code: i32,
}

fn run_binary(args: &[String]) -> RunOutcome {
    let output = Command::new(env!("CARGO_BIN_EXE_yeyloxrs"))
        .args(args)
        .output()
        .expect("failed to run the yeyloxrs binary");
    RunOutcome {
        stdout: lines(&output.stdout),
        stderr: lines(&output.stderr),
        exit_code: output.status.code().unwrap_or(-1),
    }
}

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn expected_failure_stems() -> BTreeSet<String> {
    EXPECTED_FAILURES
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_whitespace().next().unwrap().to_string())
        .collect()
}

/// Every `.lox` file under `samples/`, plus any vendored book tests
/// under `tests/book/` (recursively; the directory may not exist yet).
fn sample_files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    let samples = root.join("samples");
    for entry in fs::read_dir(&samples).expect("samples/ directory missing") {
        let path = entry.expect("unreadable samples/ entry").path();
        if path.extension() == Some(OsStr::new("lox")) {
            files.push(path);
        }
    }
    let book = root.join("tests").join("book");
    if book.is_dir() {
        collect_lox(&book, &mut files);
    }
    files.sort();
    files
}

fn collect_lox(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("unreadable tests/book entry") {
        let path = entry.expect("unreadable tests/book entry").path();
        if path.is_dir() {
            collect_lox(&path, out);
        } else if path.extension() == Some(OsStr::new("lox")) {
            out.push(path);
        }
    }
}

#[test]
fn sample_programs() {
    let files = sample_files();
    assert!(!files.is_empty(), "no .lox sample files found");

    // Stems must be unique across samples/ and tests/book/: the
    // expected-failures file keys on the stem.
    let mut stems = BTreeSet::new();
    for file in &files {
        let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
        assert!(stems.insert(stem.clone()), "duplicate sample stem: {stem}");
    }

    let known_failures = expected_failure_stems();
    let mut failures: Vec<String> = Vec::new();
    let mut expected_failed = 0;
    let mut passed = 0;

    for file in &files {
        let source = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", file.display()));
        let expected = parse_expectations(&source);
        let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
        let actual = run_binary(&["run".to_string(), file.to_string_lossy().into_owned()]);
        let ok = actual.stdout == expected.stdout
            && actual.stderr == expected.stderr
            && actual.exit_code == expected.exit_code;
        let known = known_failures.contains(&stem);
        match (ok, known) {
            (true, false) => passed += 1,
            (false, true) => {
                expected_failed += 1;
                println!("expected failure: {}", file.display());
            }
            (true, true) => failures.push(format!(
                "{} unexpectedly PASSES — remove it from tests/expected-failures.txt",
                file.display()
            )),
            (false, false) => failures.push(
                [
                    file.display().to_string(),
                    format!("  expected stdout: {:?}", expected.stdout),
                    format!("  actual stdout:   {:?}", actual.stdout),
                    format!("  expected stderr: {:?}", expected.stderr),
                    format!("  actual stderr:   {:?}", actual.stderr),
                    format!("  expected exit: {}", expected.exit_code),
                    format!("  actual exit:   {}", actual.exit_code),
                ]
                .join("\n"),
            ),
        }
    }

    if !failures.is_empty() {
        panic!(
            "{} sample(s) failed ({} passed, {} expected failures):\n{}",
            failures.len(),
            passed,
            expected_failed,
            failures.join("\n")
        );
    }
    println!("{passed} passed, {expected_failed} expected failures");
}

/// One CLI case: the arguments, the expected exit code, and whether
/// stdout must be empty / stderr must be non-empty.
struct CliCase {
    name: &'static str,
    args: Vec<String>,
    expected_code: i32,
    stdout_empty: bool,
    stderr_nonempty: bool,
}

#[test]
fn cli_usage_errors() {
    let dir = std::env::temp_dir();
    let tag = std::process::id();
    let empty = dir.join(format!("yeyloxrs-test-{tag}-empty.lox"));
    let blank = dir.join(format!("yeyloxrs-test-{tag}-blank.lox"));
    let missing = dir.join(format!("yeyloxrs-test-{tag}-missing.lox"));
    fs::write(&empty, "").expect("write temp empty file");
    fs::write(&blank, "  \n\t\n").expect("write temp blank file");

    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("samples")
        .join("print-modify.lox");

    let cases = vec![
        CliCase {
            name: "empty-file",
            args: vec!["run".into(), empty.to_string_lossy().into_owned()],
            expected_code: 0,
            stdout_empty: true,
            stderr_nonempty: false,
        },
        CliCase {
            name: "whitespace-only-file",
            args: vec!["run".into(), blank.to_string_lossy().into_owned()],
            expected_code: 0,
            stdout_empty: true,
            stderr_nonempty: false,
        },
        CliCase {
            name: "repl-with-filename",
            args: vec!["repl".into(), sample.to_string_lossy().into_owned()],
            expected_code: 64,
            stdout_empty: true,
            stderr_nonempty: true,
        },
        CliCase {
            name: "unknown-command",
            args: vec!["bogus".into(), sample.to_string_lossy().into_owned()],
            expected_code: 64,
            stdout_empty: true,
            stderr_nonempty: true,
        },
        CliCase {
            name: "missing-file",
            args: vec!["run".into(), missing.to_string_lossy().into_owned()],
            expected_code: 66,
            stdout_empty: true,
            stderr_nonempty: true,
        },
    ];

    let mut failures = Vec::new();
    for case in &cases {
        let actual = run_binary(&case.args);
        let ok = actual.exit_code == case.expected_code
            && (!case.stdout_empty || actual.stdout.is_empty())
            && (!case.stderr_nonempty || !actual.stderr.is_empty());
        let known = CLI_EXPECTED_FAILURES
            .iter()
            .any(|(name, _)| name == &case.name);
        match (ok, known) {
            (true, false) => {}
            (false, true) => println!("expected failure: CLI case {}", case.name),
            (true, true) => failures.push(format!(
                "CLI case {} unexpectedly PASSES — remove it from CLI_EXPECTED_FAILURES",
                case.name
            )),
            (false, false) => failures.push(format!(
                "CLI case {}: expected exit {}, got {} (stdout {:?}, stderr {:?})",
                case.name, case.expected_code, actual.exit_code, actual.stdout, actual.stderr
            )),
        }
    }

    let _ = fs::remove_file(&empty);
    let _ = fs::remove_file(&blank);

    if !failures.is_empty() {
        panic!(
            "{} CLI case(s) failed:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}

fn prompt(args: &[&str], input: &str) -> std::process::Output {
    prompt_bytes(args, input.as_bytes())
}

fn prompt_bytes(args: &[&str], input: &[u8]) -> std::process::Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_yeyloxrs"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn prompt_preserves_closures_and_exits_on_eof() {
    for args in [&[][..], &["repl"][..]] {
        let out = prompt(args, include_str!("../samples/repl-closure.lox"));
        assert!(out.status.success());
        assert!(out.stderr.is_empty());
        assert_eq!(out.stdout, b"> > > 41\n> 1\n> 2\n> > > > ");
    }
}

#[test]
fn prompt_recovers_after_errors() {
    for invalid in ["@", "var ;", "return 1;", "{ print missing; }"] {
        let out = prompt(&["repl"], &format!("var a = 7;\n{invalid}\nprint a;"));
        assert!(out.status.success());
        assert!(!out.stderr.is_empty(), "{invalid}");
        assert_eq!(out.stdout, b"> > > 7\n> ");
    }
}

#[test]
fn prompt_discards_invalid_utf8_and_preserves_state() {
    let out = prompt_bytes(&["repl"], b"var a = 7;\na = 9;\xff\nprint a;\n");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"> > > 7\n> ");
    assert_eq!(out.stderr, b"Invalid UTF-8 in input line.\n");
}
