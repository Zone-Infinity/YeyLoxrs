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

run_case() {
  # shellcheck disable=SC2034
  local name=$1 expected=$2 exp_code=${3:-0}
  local file="samples/${name}.lox"

  set +e
  output="$($RUN_CMD run "$file" 2>&1)"
  rc=$?
  set -e

  local ok=1

  # Check expected error/success
  if [ "$expected" = "OK" ] && [ "$rc" -ne 0 ]; then ok=0; fi
  if [ "$expected" = "ERR" ] && [ "$rc" -eq 0 ]; then ok=0; fi

  # Minimal golden outputs
  local expected_text=""
  case "$name" in
    closure-late-var) expected_text=$'global\nglobal' ;;
    print-modify) expected_text=$'46\n65\n33' ;;
    method-rebind) expected_text=$'Woof\nCat' ;;
    baz-inherit) expected_text=$'from bar\nfrom world\nfrom baz' ;;
    var-redeclare-global-allowed) expected_text=$'value' ;;
  esac

  if [ -n "$expected_text" ] && [ "$ok" -eq 1 ]; then
    if ! diff -u <(printf "%s\n" "$expected_text") <(printf "%s\n" "$output") >/dev/null; then
      ok=0
    fi
  fi

  # PASS
  if [ "$ok" -eq 1 ]; then
    printf "%b%-32s%b %b✔ PASS%b\n" "$MAG" "$name" "$RST" "$GRN" "$RST"
    return 0
  fi

  # FAIL
  printf "%b%-32s%b %b✖ FAIL%b (exit %d)\n" "$MAG" "$name" "$RST" "$RED" "$RST" "$rc"

  if [ -n "$expected_text" ]; then
    echo -e "${BLU}Expected:${RST}"
    printf "%s\n" "$expected_text"
    echo -e "${BLU}Got:${RST}"
    printf "%s\n\n" "$output"

    diff_out=$(diff -u <(printf "%s\n" "$expected_text") <(printf "%s\n" "$output") || true)
    echo "$diff_out" | sed \
      -e "s/^+/${GRN}+/" \
      -e "s/^-/${RED}-/" \
      -e "s/^@/${YEL}@/"
  else
    echo -e "${BLU}Output:${RST}"
    printf "%s\n\n" "$output"
  fi

  return 1
}

tests=(
  "closure-late-var OK 0"
  "print-modify OK 0"
  "method-rebind OK 0"
  "baz-inherit OK 0"
  "var-redeclare-global-allowed OK 0"
  "var-redeclare-local-error ERR 65"
  "unterminated-string ERR 65"
  "clock-wrong-arity ERR 70"
  "empty OK 0"
  "whitespace-only OK 0"
)

total=0
passed=0
failed=0

for entry in "${tests[@]}"; do
  total=$((total+1))
  name=$(awk '{print $1}' <<< "$entry")
  expect=$(awk '{print $2}' <<< "$entry")
  code=$(awk '{print $3}' <<< "$entry")

  if run_case "$name" "$expect" "$code"; then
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
cli_case "no-args" 64 ""
cli_case "unknown-command" 64 "" bogus samples/empty.lox
cli_case "missing-file" 66 "" run samples/no-such-file.lox

echo
printf "%bSUMMARY%b\n" "$WHT" "$RST"
printf "%b%-22s%b %3d\n" "$GRY" "Total tests:" "$RST" "$total"
printf "%b%-22s%b %3d\n" "$GRN" "Passed:" "$RST" "$passed"
printf "%b%-22s%b %3d\n" "$RED" "Failed:" "$RST" "$failed"

if [ "$failed" -eq 0 ]; then
  printf "\n%bALL TESTS PASSED — SYSTEM STABLE%b\n" "$GRN" "$RST"
  exit 0
else
  printf "\n%bSYSTEM FAILURE INTEGRITY COMPROMISED%b\n" "$RED" "$RST"
  exit 1
fi