#!/usr/bin/env bash
# Attaches the macOS tarballs to the release for the tag that triggered
# release-macos.yml, rebuilds SHA256SUMS.txt from every asset on the release
# (so it covers the macOS tarballs too), uploads it and verifies the release.
#
# A queue timeout cancels macOS jobs before any runner takes them. When that
# is why a tarball is missing, this script starts release-macos.yml again for
# the same tag with workflow_dispatch and the next attempt number, so a queue
# timeout recovers without a manual rerun. Retries stop after MAX_ATTEMPTS runs
# or MAX_AGE_HOURS after the release was published.
#
# Run by .github/workflows/release-macos.yml's publish job. To test it
# locally, run tools/test-publish-macos-release.sh.
#
# Environment (GITHUB_*, GH_TOKEN and MACOS_ATTEMPT are set by GitHub Actions):
#   GITHUB_REPOSITORY  owner/repo
#   GITHUB_REF_NAME    release tag
#   GITHUB_RUN_ID      current workflow run id
#   MACOS_ATTEMPT      run number for this tag (workflow_dispatch input; empty = 1)
#   DIST_DIR           folder with the downloaded miden-macos-*.tar.gz (default: dist)
#   GH                 gh command to run (default: gh)
#   WORKFLOW_FILE      workflow file to start again after a queue timeout (default: release-macos.yml)
#   MAX_ATTEMPTS       runs allowed for one tag, counting the first (default: 10)
#   MAX_AGE_HOURS      no automatic retry after this many hours (default: 24)
#   WAIT_ATTEMPTS, WAIT_SECONDS  how long to wait for release.yml's assets (default: 90 x 10 s)

set -euo pipefail

REPO="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
TAG="${GITHUB_REF_NAME:?GITHUB_REF_NAME is not set}"
RUN_ID="${GITHUB_RUN_ID:-}"
ATTEMPT="${MACOS_ATTEMPT:-1}"
GH="${GH:-gh}"
DIST_DIR="${DIST_DIR:-dist}"
WORKFLOW_FILE="${WORKFLOW_FILE:-release-macos.yml}"
MAX_ATTEMPTS="${MAX_ATTEMPTS:-10}"
MAX_AGE_HOURS="${MAX_AGE_HOURS:-24}"
WAIT_ATTEMPTS="${WAIT_ATTEMPTS:-90}"
WAIT_SECONDS="${WAIT_SECONDS:-10}"

# Build job names and artifact names must match (release-macos.yml sets
# `name: ${{ matrix.artifact }}`): one tarball per macOS architecture.
ARTIFACTS="miden-macos-x64 miden-macos-arm64"
CORE_ASSETS="Miden-Setup.exe miden-windows-x64.zip miden-linux-x64.tar.gz SHA256SUMS.txt"

say() { echo "$*"; }
die() { echo "error: $*" >&2; exit 1; }
check_uint() { case "$2" in ''|*[!0-9]*) die "invalid $1: $2" ;; esac; }

check_uint MACOS_ATTEMPT "$ATTEMPT"
check_uint MAX_ATTEMPTS "$MAX_ATTEMPTS"
check_uint MAX_AGE_HOURS "$MAX_AGE_HOURS"
check_uint WAIT_ATTEMPTS "$WAIT_ATTEMPTS"
check_uint WAIT_SECONDS "$WAIT_SECONDS"
ATTEMPT=$((10#$ATTEMPT)) # 10# so a leading zero ("08") is not read as octal

release_assets() {
  "$GH" release view "$TAG" --repo "$REPO" --json assets --jq '.assets[].name' 2>/dev/null || true
}

# Prints "name<TAB>conclusion<TAB>runner_id" for each job of the run.
run_jobs() {
  "$GH" api "repos/$REPO/actions/runs/$1/jobs?per_page=100" --paginate \
    --jq '.jobs[] | [.name, .conclusion, (.runner_id | tostring)] | @tsv'
}

# ---- Attach the macOS tarballs, rebuild SHA256SUMS.txt and verify ----

tarballs=()
missing=()
for artifact in $ARTIFACTS; do
  if [ -f "$DIST_DIR/$artifact.tar.gz" ]; then
    tarballs+=("$DIST_DIR/$artifact.tar.gz")
  else
    missing+=("$artifact")
  fi
done

if [ "${#tarballs[@]}" -gt 0 ]; then
  # Wait until release.yml has published the release and its own assets.
  ready=0
  waited=1
  while [ "$waited" -le "$WAIT_ATTEMPTS" ]; do
    listed="$(release_assets)"
    ready=1
    for name in $CORE_ASSETS; do
      printf '%s\n' "$listed" | grep -qxF "$name" || ready=0
    done
    if [ "$ready" = 1 ]; then break; fi
    sleep "$WAIT_SECONDS"
    waited=$((waited + 1))
  done
  if [ "$ready" != 1 ]; then
    die "release $TAG with its Windows, Linux and checksum assets was not published within $((WAIT_ATTEMPTS * WAIT_SECONDS / 60)) minutes"
  fi

  # Attach each macOS tarball and its own checksum file.
  for file in "${tarballs[@]}"; do
    "$GH" release upload "$TAG" "$file" --repo "$REPO" --clobber
    sha256sum "$file" | awk '{print $1}' > "$file.sha256"
    "$GH" release upload "$TAG" "$file.sha256" --repo "$REPO" --clobber
  done

  # Rebuild SHA256SUMS.txt from every asset on the release, so it covers the
  # macOS tarballs as well as the Windows and Linux files.
  rm -rf "$DIST_DIR/sums" "$DIST_DIR/verify"
  "$GH" release download "$TAG" --repo "$REPO" --dir "$DIST_DIR/sums" --clobber
  rm -f "$DIST_DIR/sums/SHA256SUMS.txt" "$DIST_DIR"/sums/*.sha256
  ( cd "$DIST_DIR/sums" && sha256sum Miden-Setup.exe miden-* | LC_ALL=C sort -k 2 > SHA256SUMS.txt )
  cat "$DIST_DIR/sums/SHA256SUMS.txt"
  "$GH" release upload "$TAG" "$DIST_DIR/sums/SHA256SUMS.txt" --repo "$REPO" --clobber

  # Verify the published release: every checksum must pass and every binary
  # asset must be listed in SHA256SUMS.txt.
  "$GH" release download "$TAG" --repo "$REPO" --dir "$DIST_DIR/verify" --clobber
  ( cd "$DIST_DIR/verify" && sha256sum -c SHA256SUMS.txt )
  for file in "$DIST_DIR"/verify/Miden-Setup.exe "$DIST_DIR"/verify/miden-*; do
    case "$file" in *.sha256) continue ;; esac
    name="$(basename "$file")"
    awk -v f="$name" '{ name=$2; sub(/^\*/, "", name) } name == f { found=1 } END { exit !found }' \
      "$DIST_DIR/verify/SHA256SUMS.txt" || die "SHA256SUMS.txt is missing $name"
  done
  say "release $TAG assets verified"
fi

# ---- Start the workflow again when macOS builds timed out in the queue ----

if [ "${#missing[@]}" -eq 0 ]; then
  exit 0
fi

# A queue timeout cancels the job before any runner takes it: conclusion
# "cancelled" and runner_id 0. Only that case retries.
if [ -z "$RUN_ID" ]; then
  say "missing ${missing[*]}; GITHUB_RUN_ID is not set, so no automatic retry."
  exit 0
fi
jobs="$(run_jobs "$RUN_ID")"
timed_out=1
for artifact in "${missing[@]}"; do
  line="$(printf '%s\n' "$jobs" | awk -F '\t' -v name="$artifact" '$1 == name { print; exit }')"
  if [ -z "$line" ]; then
    say "no build job named $artifact in run $RUN_ID; job names and artifact names must match. No automatic retry."
    timed_out=0
    break
  fi
  conclusion="$(printf '%s' "$line" | cut -f 2)"
  runner="$(printf '%s' "$line" | cut -f 3)"
  if [ "$conclusion" != "cancelled" ] || [ "$runner" != "0" ]; then
    say "$artifact has no tarball and its job did not time out in the queue (conclusion: ${conclusion:-unknown}, runner: ${runner:-none}). No automatic retry."
    timed_out=0
    break
  fi
done
if [ "$timed_out" != 1 ]; then
  exit 0
fi

if [ "$ATTEMPT" -ge "$MAX_ATTEMPTS" ]; then
  say "macOS builds timed out in the queue and run $ATTEMPT of $MAX_ATTEMPTS was reached for $TAG. Stopping automatic retries; run $WORKFLOW_FILE for $TAG by hand to try again."
  exit 0
fi

published=""
waited=1
while [ "$waited" -le "$WAIT_ATTEMPTS" ]; do
  published="$("$GH" release view "$TAG" --repo "$REPO" --json publishedAt --jq '.publishedAt' 2>/dev/null || true)"
  if [ -n "$published" ]; then break; fi
  sleep "$WAIT_SECONDS"
  waited=$((waited + 1))
done
if [ -z "$published" ]; then
  say "release $TAG was not found after waiting $((WAIT_ATTEMPTS * WAIT_SECONDS / 60)) minutes. No automatic retry."
  exit 0
fi
published_epoch="$(date -u -d "$published" +%s 2>/dev/null || true)"
if [ -z "$published_epoch" ]; then
  say "release $TAG has no readable publish date. No automatic retry."
  exit 0
fi
age=$(( $(date -u +%s) - published_epoch ))
if [ "$age" -gt $(( MAX_AGE_HOURS * 3600 )) ]; then
  say "release $TAG is older than $MAX_AGE_HOURS hours. No automatic retry."
  exit 0
fi

next=$((ATTEMPT + 1))
say "macOS builds timed out in the queue. Starting run $next of $MAX_ATTEMPTS for $TAG."
"$GH" workflow run "$WORKFLOW_FILE" --repo "$REPO" --ref "$TAG" -f "attempt=$next" \
  || die "could not start $WORKFLOW_FILE for $TAG; start it again by hand."
