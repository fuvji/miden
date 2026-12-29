#!/usr/bin/env bash
# Local tests for tools/publish-macos-release.sh. Runs the script against a
# sandbox release, a mock gh on PATH and real sha256sum, so no network or
# GitHub access is needed.
# Usage: tools/test-publish-macos-release.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="$ROOT/tools/publish-macos-release.sh"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/miden-publish-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# ---- mock gh ---------------------------------------------------------------
# State lives in MOCK_STATE:
#   release/   release assets (files)
#   jobs.tsv   output of the run jobs API after --jq: name<TAB>conclusion<TAB>runner_id
#   gh.log     every command line
#   dispatches.log  every workflow run dispatch
# The mock prints the text the real gh --jq filters return (plain names for
# `release view`, TSV for `api .../jobs`). The filters themselves were checked
# against the live GitHub API (gh v2.108.0) with the same commands.
MOCK="$WORK/bin/gh"
mkdir -p "$WORK/bin"
cat > "$MOCK" <<'MOCK_EOF'
#!/usr/bin/env bash
set -euo pipefail
state="${MOCK_STATE:?}"
cmd="${1:-}"
shift || true
printf '%s\n' "$cmd $*" >> "$state/gh.log"
case "$cmd" in
  release)
    sub="${1:-}"
    shift || true
    case "$sub" in
      view)
        shift # tag
        jqexpr=""
        while [ $# -gt 0 ]; do
          case "$1" in
            --jq) jqexpr="${2:-}"; shift 2 ;;
            *) shift ;;
          esac
        done
        [ -d "$state/release" ] || exit 1
        if [ "$jqexpr" = ".publishedAt" ]; then
          printf '%s\n' "${MOCK_PUBLISHED_AT:-$(date -u '+%Y-%m-%dT%H:%M:%SZ')}"
        else
          ls "$state/release" | LC_ALL=C sort
        fi
        ;;
      upload)
        shift # tag
        while [ $# -gt 0 ]; do
          case "$1" in
            --repo) shift 2 ;;
            --clobber) shift ;;
            *) cp "$1" "$state/release/$(basename "$1")"; shift ;;
          esac
        done
        ;;
      download)
        shift # tag
        dir="."
        while [ $# -gt 0 ]; do
          case "$1" in
            --dir) dir="$2"; shift 2 ;;
            --repo) shift 2 ;;
            --clobber) shift ;;
            *) shift ;;
          esac
        done
        [ -d "$state/release" ] || exit 1
        mkdir -p "$dir"
        cp "$state"/release/* "$dir"/
        if [ "${MOCK_TAMPER_VERIFY:-0}" = 1 ] && [ "$(basename "$dir")" = "verify" ]; then
          printf 'x' >> "$dir/Miden-Setup.exe"
        fi
        if [ "${MOCK_DROP_SUM_LINE:-0}" = 1 ] && [ "$(basename "$dir")" = "verify" ]; then
          grep -v 'miden-macos-x64.tar.gz$' "$dir/SHA256SUMS.txt" > "$dir/SHA256SUMS.txt.tmp" || true
          mv "$dir/SHA256SUMS.txt.tmp" "$dir/SHA256SUMS.txt"
        fi
        ;;
      *) echo "mock gh: unknown release subcommand: $sub" >&2; exit 1 ;;
    esac
    ;;
  api)
    url="${1:-}"
    case "$url" in
      */actions/runs/*/jobs*) cat "$state/jobs.tsv" ;;
      *) echo "mock gh: unexpected api url: $url" >&2; exit 1 ;;
    esac
    ;;
  workflow)
    if [ "${MOCK_DISPATCH_FAIL:-0}" = 1 ]; then
      echo "mock gh: workflow dispatch rejected" >&2
      exit 1
    fi
    printf '%s\n' "$*" >> "$state/dispatches.log"
    ;;
  *) echo "mock gh: unknown command: $cmd" >&2; exit 1 ;;
esac
MOCK_EOF
chmod +x "$MOCK"

PASS=0
FAIL=0
ok() { PASS=$((PASS + 1)); echo "ok   - $1"; }
bad() { FAIL=$((FAIL + 1)); echo "FAIL - $1"; sed 's/^/       /' "$OUT"; }
check() { # check "description" command...
  local desc="$1"
  shift
  if "$@"; then ok "$desc"; else bad "$desc"; fi
}
lines() { wc -l < "$1" | tr -d ' '; }
has() { grep -qF -- "$1" "$2"; }
hasnt() { ! grep -qF -- "$1" "$2"; }

new_scenario() { # new_scenario <name>
  SCEN="$1"
  S="$WORK/$1"
  rm -rf "$S"
  mkdir -p "$S/state/release" "$S/dist"
  STATE="$S/state"
  DIST="$S/dist"
  OUT="$S/out.log"
  printf 'setup %s\n' "$SCEN" > "$STATE/release/Miden-Setup.exe"
  printf 'zip %s\n' "$SCEN" > "$STATE/release/miden-windows-x64.zip"
  printf 'linux %s\n' "$SCEN" > "$STATE/release/miden-linux-x64.tar.gz"
  ( cd "$STATE/release" && sha256sum Miden-Setup.exe miden-windows-x64.zip miden-linux-x64.tar.gz | LC_ALL=C sort -k 2 > SHA256SUMS.txt )
  : > "$STATE/gh.log"
  : > "$STATE/dispatches.log"
  : > "$STATE/jobs.tsv"
}

tarball() { # tarball <artifact>
  printf 'tarball %s %s\n' "$1" "$SCEN" > "$DIST/$1.tar.gz"
}

jobs_row() { # jobs_row <name> <conclusion> <runner_id>
  printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$STATE/jobs.tsv"
}

publish() { # publish [VAR=VALUE ...]
  set +e
  env GITHUB_REPOSITORY="fuvji/Miden-test" GITHUB_REF_NAME="v9.9.9" GITHUB_RUN_ID="555" \
    DIST_DIR="$DIST" MOCK_STATE="$STATE" PATH="$WORK/bin:$PATH" \
    WAIT_ATTEMPTS="${WAIT_ATTEMPTS:-3}" WAIT_SECONDS="${WAIT_SECONDS:-0}" "$@" \
    bash "$SCRIPT" > "$OUT" 2>&1
  RC=$?
  set -e
}

sums_ok() { ( cd "$STATE/release" && sha256sum -c SHA256SUMS.txt > /dev/null 2>&1 ); }
# SHA256SUMS.txt lists <hash><two spaces|space+*><name> (GNU coreutils vs MSYS).
sums_has() { awk -v f="$2" '{ n=$2; sub(/^\*/, "", n) } n == f { found=1 } END { exit !found }' "$1"; }
count() { ls "$STATE/release" | wc -l | tr -d ' '; }
dispatches() { lines "$STATE/dispatches.log"; }

# --- 1. both tarballs: attach, rebuild sums, verify -------------------------
new_scenario both
tarball miden-macos-x64
tarball miden-macos-arm64
jobs_row miden-macos-x64 success 1000002175
jobs_row miden-macos-arm64 success 1000002176
publish
check "both tarballs: exit 0" test "$RC" -eq 0
check "both tarballs: output says verified" has "release v9.9.9 assets verified" "$OUT"
check "both tarballs: 8 release assets" test "$(count)" -eq 8
check "both tarballs: SHA256SUMS.txt has 5 lines" test "$(lines "$STATE/release/SHA256SUMS.txt")" -eq 5
check "both tarballs: sums list miden-macos-x64" sums_has "$STATE/release/SHA256SUMS.txt" miden-macos-x64.tar.gz
check "both tarballs: sums list miden-macos-arm64" sums_has "$STATE/release/SHA256SUMS.txt" miden-macos-arm64.tar.gz
check "both tarballs: sha256sum -c passes" sums_ok
check "both tarballs: .sha256 holds a bare hash" grep -Eq '^[0-9a-f]{64}$' "$STATE/release/miden-macos-x64.tar.gz.sha256"
check "both tarballs: no retry started" test "$(dispatches)" -eq 0
check "both tarballs: upload used --clobber" has "release upload v9.9.9" "$STATE/gh.log"

# --- 2. rerun on a release that already has the macOS assets ----------------
publish
check "rerun: exit 0" test "$RC" -eq 0
check "rerun: still 8 release assets" test "$(count)" -eq 8
check "rerun: SHA256SUMS.txt still 5 lines" test "$(lines "$STATE/release/SHA256SUMS.txt")" -eq 5
check "rerun: sha256sum -c passes" sums_ok
check "rerun: no retry started" test "$(dispatches)" -eq 0

# --- 3. one tarball: attach it, sums cover 4 files, retry the other ---------
new_scenario partial
tarball miden-macos-x64
jobs_row miden-macos-x64 success 1000002175
jobs_row miden-macos-arm64 cancelled 0
publish
check "one tarball: exit 0" test "$RC" -eq 0
check "one tarball: SHA256SUMS.txt has 4 lines" test "$(lines "$STATE/release/SHA256SUMS.txt")" -eq 4
check "one tarball: sums cover miden-macos-x64" sums_has "$STATE/release/SHA256SUMS.txt" miden-macos-x64.tar.gz
check "one tarball: sums do not cover missing arm64" hasnt "miden-macos-arm64.tar.gz" "$STATE/release/SHA256SUMS.txt"
check "one tarball: sha256sum -c passes" sums_ok
check "one tarball: one retry started" test "$(dispatches)" -eq 1
check "one tarball: retry names workflow, tag and attempt" has "run release-macos.yml --repo fuvji/Miden-test --ref v9.9.9 -f attempt=2" "$STATE/dispatches.log"
check "one tarball: output says run 2 of 10" has "Starting run 2 of 10 for v9.9.9" "$OUT"

# --- 4. no tarballs, both jobs cancelled in the queue: retry ----------------
new_scenario timeout
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
jobs_row "attach macOS builds" success 1000002164
publish
check "queue timeout: exit 0" test "$RC" -eq 0
check "queue timeout: release unchanged (4 assets)" test "$(count)" -eq 4
check "queue timeout: sums unchanged (3 lines)" test "$(lines "$STATE/release/SHA256SUMS.txt")" -eq 3
check "queue timeout: one retry started" test "$(dispatches)" -eq 1
check "queue timeout: retry passes attempt=2" has "-f attempt=2" "$STATE/dispatches.log"
check "queue timeout: output says run 2 of 10" has "macOS builds timed out in the queue. Starting run 2 of 10 for v9.9.9." "$OUT"

# --- 5. attempt number from the workflow_dispatch input ---------------------
new_scenario attemptinput
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
publish MACOS_ATTEMPT=3
check "attempt input 3: exit 0" test "$RC" -eq 0
check "attempt input 3: one retry started" test "$(dispatches)" -eq 1
check "attempt input 3: retry passes attempt=4" has "-f attempt=4" "$STATE/dispatches.log"
check "attempt input 3: output says run 4 of 10" has "Starting run 4 of 10 for v9.9.9" "$OUT"
publish MACOS_ATTEMPT=08
check "leading zero attempt 08: exit 0" test "$RC" -eq 0
check "leading zero attempt 08: retry passes attempt=9" has "-f attempt=9" "$STATE/dispatches.log"
check "leading zero attempt 08: output says run 9 of 10" has "Starting run 9 of 10 for v9.9.9" "$OUT"

# --- 6. attempt cap reached ------------------------------------------------
new_scenario cap
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
publish MACOS_ATTEMPT=10
check "attempt cap 10: exit 0" test "$RC" -eq 0
check "attempt cap 10: no retry started" test "$(dispatches)" -eq 0
check "attempt cap 10: output says retries stopped" has "Stopping automatic retries" "$OUT"
publish MACOS_ATTEMPT=10 MAX_ATTEMPTS=10
check "attempt cap 10 again: no retry started" test "$(dispatches)" -eq 0
publish MACOS_ATTEMPT=9 MAX_ATTEMPTS=4
check "attempt 9 over cap 4: no retry started" test "$(dispatches)" -eq 0

# --- 7. not a queue timeout: real build failure -----------------------------
new_scenario failed
jobs_row miden-macos-x64 failure 1000002175
jobs_row miden-macos-arm64 cancelled 0
publish
check "build failure: exit 0" test "$RC" -eq 0
check "build failure: no retry started" test "$(dispatches)" -eq 0
check "build failure: output says no automatic retry" has "No automatic retry." "$OUT"

# --- 8. not a queue timeout: cancelled after a runner started ----------------
new_scenario afterstart
jobs_row miden-macos-x64 cancelled 1000002175
jobs_row miden-macos-arm64 cancelled 1000002176
publish
check "cancel after start: exit 0" test "$RC" -eq 0
check "cancel after start: no retry started" test "$(dispatches)" -eq 0
check "cancel after start: output says no automatic retry" has "No automatic retry." "$OUT"

# --- 9. job missing from the run (no queue timeout proof) -------------------
new_scenario nojob
jobs_row miden-macos-arm64 cancelled 0
publish
check "missing job row: exit 0" test "$RC" -eq 0
check "missing job row: no retry started" test "$(dispatches)" -eq 0
check "missing job row: output names the job" has "no build job named miden-macos-x64" "$OUT"

# --- 10. queue timeout but the release is old -------------------------------
new_scenario old
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
publish MOCK_PUBLISHED_AT=2020-01-01T00:00:00Z
check "old release: exit 0" test "$RC" -eq 0
check "old release: no retry started" test "$(dispatches)" -eq 0
check "old release: output mentions the age limit" has "older than 24 hours" "$OUT"

# --- 11. queue timeout but no release yet -----------------------------------
new_scenario norelease
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
rm -rf "$STATE/release"
publish
check "no release: exit 0" test "$RC" -eq 0
check "no release: no retry started" test "$(dispatches)" -eq 0
check "no release: output says release not found" has "was not found" "$OUT"
check "no release: output says no automatic retry" has "No automatic retry." "$OUT"

# --- 12. no GITHUB_RUN_ID ------------------------------------------------
new_scenario norunid
jobs_row miden-macos-x64 cancelled 0
publish GITHUB_RUN_ID=
check "no run id: exit 0" test "$RC" -eq 0
check "no run id: no retry started" test "$(dispatches)" -eq 0

# --- 13. invalid attempt input and non-numeric knobs ------------------------
publish MACOS_ATTEMPT=abc
check "invalid attempt: exit 1" test "$RC" -eq 1
check "invalid attempt: error message" has "invalid MACOS_ATTEMPT" "$OUT"
check "invalid attempt: no retry started" test "$(dispatches)" -eq 0
publish MAX_AGE_HOURS=abc
check "invalid MAX_AGE_HOURS: exit 1" test "$RC" -eq 1
check "invalid MAX_AGE_HOURS: error message" has "invalid MAX_AGE_HOURS: abc" "$OUT"
publish MAX_ATTEMPTS=
check "empty MAX_ATTEMPTS: exit 0 with default" test "$RC" -eq 0

# --- 14. release assets never appear ----------------------------------------
new_scenario neverready
tarball miden-macos-x64
rm -f "$STATE/release/Miden-Setup.exe"
WAIT_ATTEMPTS=2 publish
check "release not ready: exit 1" test "$RC" -eq 1
check "release not ready: error names the wait" has "was not published within" "$OUT"
check "release not ready: no tarball uploaded" test "$(count)" -eq 3

# --- 15. verification catches a tampered asset ------------------------------
new_scenario tamper
tarball miden-macos-x64
tarball miden-macos-arm64
publish MOCK_TAMPER_VERIFY=1
check "tampered asset: exit 1" test "$RC" -eq 1
check "tampered asset: sha256sum -c reports failure" has "FAILED" "$OUT"

# --- 16. verification catches a binary missing from SHA256SUMS.txt ----------
new_scenario missingsum
tarball miden-macos-x64
tarball miden-macos-arm64
publish MOCK_DROP_SUM_LINE=1
check "missing sums line: exit 1" test "$RC" -eq 1
check "missing sums line: error names the file" has "SHA256SUMS.txt is missing miden-macos-x64.tar.gz" "$OUT"

# --- 17. a failed dispatch is reported --------------------------------------
new_scenario dispatchfail
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
publish MOCK_DISPATCH_FAIL=1
check "dispatch failure: exit 1" test "$RC" -eq 1
check "dispatch failure: error names the workflow" has "could not start release-macos.yml for v9.9.9" "$OUT"
check "dispatch failure: no dispatch recorded" test "$(dispatches)" -eq 0

# --- 18. custom wait settings and custom workflow file ----------------------
new_scenario custom
jobs_row miden-macos-x64 cancelled 0
jobs_row miden-macos-arm64 cancelled 0
publish WORKFLOW_FILE=other-macos.yml MAX_ATTEMPTS=5
check "custom settings: exit 0" test "$RC" -eq 0
check "custom settings: dispatch uses the workflow file" has "run other-macos.yml --repo fuvji/Miden-test --ref v9.9.9 -f attempt=2" "$STATE/dispatches.log"
check "custom settings: output says run 2 of 5" has "Starting run 2 of 5 for v9.9.9" "$OUT"

echo
echo "passed: $PASS, failed: $FAIL"
if [ "$FAIL" -ne 0 ]; then
  exit 1
fi
