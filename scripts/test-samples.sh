#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

CYN="\033[1;96m"   # neon cyan
MAG="\033[1;95m"   # neon magenta
# PNK="\033[1;95m"   # alt neon pink
BLU="\033[1;94m"   # neon blue
YEL="\033[1;93m"   # neon yellow
WHT="\033[1;97m"   # bright white
GRY="\033[0;90m"   # grey
RED="\033[1;91m"
GRN="\033[1;92m"
RST="\033[0m"

# Disable colors if NO_COLOR or non-TTY
if [ -n "${NO_COLOR-}" ] || [ ! -t 1 ]; then
  CYN=""; MAG=""; BLU=""; YEL=""; WHT=""; GRY=""; RED=""; GRN=""; RST=""
fi

cat <<'BANNER'
    )              (
  ( /(              )\ )
  )\())   (   (    (()/(          )  (
 ((_)\   ))\  )\ )  /(_))  (   ( /(  )(   (
__ ((_) /((_)(()/( (_))    )\  )\())(()\  )\
\ \ / /(_))   )(_))| |    ((_)((_)\  ((_)((_)
 \ V / / -_) | || || |__ / _ \\ \ / | '_|(_-<
  |_|  \___|  \_, ||____|\___//_\_\ |_|  /__/
              |__/
BANNER

printf "%b%s%b\n\n" "$CYN" "                 YeyLoxrs" "$RST"

RUN_CMD="cargo run --quiet --"
EXPECTED_FAILURES="tests/expected-failures.txt"

# A sample is an expected failure when its name (without .lox) is listed
# in tests/expected-failures.txt. Such a sample MUST fail; if it starts
# passing, the harness fails so the entry is removed. tests/cli.rs
# enforces the same list for the Rust harness.
is_expected_failure() {
  local name=$1
  [ -f "$EXPECTED_FAILURES" ] && grep -Eq "^${name}[[:space:]]" "$EXPECTED_FAILURES"
}

# Run one sample and compare stdout, stderr and the exit code against
# the expectations written in the sample file itself (see tests/cli.rs):
#   // expect: <line>                  expected stdout line
#   // expect runtime error: <line>    expected stderr line, exit 70
#   // Error at <where>: <line>         expected stderr line, exit 65
#   // expect stderr: <line>            expected stderr line, exact text
#   // expect exit: <code>              explicit exit code
# Returns 0 on pass, 2 on expected failure, 1 on failure.
run_case() {
  local file=$1
  local name
  name=$(basename "$file" .lox)

  local expected_out expected_err exp_code
  expected_out=$(sed -n 's/^\/\/ expect: //p' "$file")
  expected_err=$({
    sed -n 's/^\/\/ expect runtime error: //p' "$file"
    sed -n 's/^\/\/ Error at [^:]*: //p' "$file"
    sed -n 's/^\/\/ expect stderr: //p' "$file"
  })
  exp_code=$(sed -n 's/^\/\/ expect exit: \([0-9]*\).*/\1/p' "$file" | head -n 1)
  if [ -z "$exp_code" ]; then
    if grep -q '^// expect runtime error: ' "$file"; then
      exp_code=70
    elif grep -q '^// Error at ' "$file"; then
      exp_code=65
    else
      exp_code=0
    fi
  fi

  local out_file err_file exp_out_file exp_err_file rc ok xfail
  out_file=$(mktemp)
  err_file=$(mktemp)
  exp_out_file=$(mktemp)
  exp_err_file=$(mktemp)

  set +e
  # shellcheck disable=SC2086
  $RUN_CMD run "$file" >"$out_file" 2>"$err_file"
  rc=$?
  set -e

  if [ -n "$expected_out" ]; then printf "%s\n" "$expected_out" >"$exp_out_file"; else : >"$exp_out_file"; fi
  if [ -n "$expected_err" ]; then printf "%s\n" "$expected_err" >"$exp_err_file"; else : >"$exp_err_file"; fi

  ok=1
  if [ "$rc" -ne "$exp_code" ]; then ok=0; fi
  if ! diff -q "$exp_out_file" "$out_file" >/dev/null; then ok=0; fi
  if ! diff -q "$exp_err_file" "$err_file" >/dev/null; then ok=0; fi

  xfail=0
  if is_expected_failure "$name"; then xfail=1; fi

  # PASS
  if [ "$ok" -eq 1 ] && [ "$xfail" -eq 0 ]; then
    printf "%b%-32s%b %b✔ PASS%b\n" "$MAG" "$name" "$RST" "$GRN" "$RST"
    rm -f "$out_file" "$err_file" "$exp_out_file" "$exp_err_file"
    return 0
  fi

  # XFAIL: a known failure failing as expected.
  if [ "$ok" -eq 0 ] && [ "$xfail" -eq 1 ]; then
    printf "%b%-32s%b %b✔ XFAIL%b (known failure, see tests/expected-failures.txt)\n" "$MAG" "$name" "$RST" "$YEL" "$RST"
    rm -f "$out_file" "$err_file" "$exp_out_file" "$exp_err_file"
    return 2
  fi

  # FAIL: either a genuine failure, or an expected failure that now passes.
  if [ "$ok" -eq 1 ]; then
    printf "%b%-32s%b %b✖ FAIL%b (unexpectedly passes — remove it from tests/expected-failures.txt)\n" "$MAG" "$name" "$RST" "$RED" "$RST"
    rm -f "$out_file" "$err_file" "$exp_out_file" "$exp_err_file"
    return 1
  fi

  printf "%b%-32s%b %b✖ FAIL%b (exit %d, expected %d)\n" "$MAG" "$name" "$RST" "$RED" "$RST" "$rc" "$exp_code"
  echo -e "${BLU}stdout diff (expected vs got):${RST}"
  diff -u --label expected-stdout --label got-stdout "$exp_out_file" "$out_file" || true
  echo -e "${BLU}stderr diff (expected vs got):${RST}"
  diff -u --label expected-stderr --label got-stderr "$exp_err_file" "$err_file" || true
  rm -f "$out_file" "$err_file" "$exp_out_file" "$exp_err_file"
  return 1
}

# Every sample is picked up automatically; adding a test means dropping
# a .lox file into samples/ with its expectations, not editing this script.
total=0
passed=0
failed=0
xfailed=0

for file in samples/*.lox; do
  [ -e "$file" ] || continue
  total=$((total+1))
  rc=0
  run_case "$file" || rc=$?
  if [ "$rc" -eq 0 ]; then
    passed=$((passed+1))
  elif [ "$rc" -eq 2 ]; then
    xfailed=$((xfailed+1))
    passed=$((passed+1))
  else
    failed=$((failed+1))
  fi
done

# CLI exit codes (issue #5): $1 = name, $2 = expected exit code,
# $3 = expected stdout (empty = skip the output check), $4.. = CLI args.
cli_case() {
  local name=$1 exp_code=$2 expected_text=$3
  shift 3

  set +e
  output="$($RUN_CMD "$@" 2>&1)"
  rc=$?
  set -e

  local ok=1
  if [ "$rc" -ne "$exp_code" ]; then ok=0; fi
  if [ -n "$expected_text" ] && [ "$output" != "$expected_text" ]; then ok=0; fi

  total=$((total+1))
  if [ "$ok" -eq 1 ]; then
    printf "%b%-32s%b %b✔ PASS%b\n" "$MAG" "$name" "$RST" "$GRN" "$RST"
    passed=$((passed+1))
  else
    printf "%b%-32s%b %b✖ FAIL%b (exit %d, expected %d)\n" "$MAG" "$name" "$RST" "$RED" "$RST" "$rc" "$exp_code"
    failed=$((failed+1))
  fi
}

# Only `tokenize` prints `EOF  null` for an empty file; `parse`/`evaluate`
# have no expression to work on, and `run` executes an empty program.
cli_case "tokenize-empty" 0 "EOF  null" tokenize samples/empty.lox
cli_case "parse-empty" 65 "" parse samples/empty.lox
cli_case "evaluate-empty" 65 "" evaluate samples/empty.lox
cli_case "run-whitespace-only" 0 "" run samples/whitespace-only.lox
cli_case "no-args" 0 "> " </dev/null
cli_case "repl" 0 "> 42
> " repl <<<"print 42;"
cli_case "repl-with-filename" 64 "" repl samples/empty.lox
cli_case "unknown-command" 64 "" bogus samples/empty.lox
cli_case "missing-file" 66 "" run samples/no-such-file.lox

echo
printf "%bSUMMARY%b\n" "$WHT" "$RST"
printf "%b%-22s%b %3d\n" "$GRY" "Total tests:" "$RST" "$total"
printf "%b%-22s%b %3d\n" "$GRN" "Passed:" "$RST" "$passed"
printf "%b%-22s%b %3d\n" "$YEL" "Expected failures:" "$RST" "$xfailed"
printf "%b%-22s%b %3d\n" "$RED" "Failed:" "$RST" "$failed"

if [ "$failed" -eq 0 ]; then
  printf "\n%bALL TESTS PASSED — SYSTEM STABLE%b\n" "$GRN" "$RST"
  exit 0
else
  printf "\n%bSYSTEM FAILURE INTEGRITY COMPROMISED%b\n" "$RED" "$RST"
  exit 1
fi
