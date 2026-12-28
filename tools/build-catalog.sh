#!/usr/bin/env bash
# Rebuilds docs/catalog/cursors.json from the public osuskinner cursor previews
# and docs/catalog/fonts.json from every open-license Google Fonts family
# (the font list links straight to the Google Fonts repository: no font files
# are stored here).
# Usage: tools/build-catalog.sh   (needs curl and bun)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CAT="$ROOT/docs/catalog"
TMP="${TMPDIR:-/tmp}/miden-catalog"
mkdir -p "$CAT" "$TMP/osu"

echo "== osuskinner cursor pages"
for page in $(seq 1 12); do
    url="https://osuskinner.com/interface/cursor${page_opt:-}"
    if [ "$page" -eq 1 ]; then url="https://osuskinner.com/interface/cursor"; else url="https://osuskinner.com/interface/cursor?page=$page"; fi
    curl -fsS --max-time 40 -A "Mozilla/5.0" -o "$TMP/osu/page$page.html" "$url"
done

# Extract contentUrl values in page order into one text file.
: > "$TMP/osu/urls.txt"
for page in $(seq 1 12); do
    grep -o 'https://cdn\.osuskinner\.com/previews/full/interface/cursor/[a-z0-9]*\.png' "$TMP/osu/page$page.html" >> "$TMP/osu/urls.txt" || true
done
awk '!seen[$0]++' "$TMP/osu/urls.txt" > "$TMP/osu/unique.txt"
count=$(wc -l < "$TMP/osu/unique.txt" | tr -d ' ')
echo "unique cursor previews: $count"

# Each element page carries the uploader (schema.org creator) in its JSON-LD:
# the site has no per-cursor item title, so cursors are named after their author.
mkdir -p "$TMP/osu/elements"
awk -F/ '{print $(NF)}' "$TMP/osu/unique.txt" | sed 's/\.png$//' | sort -u > "$TMP/osu/ids.txt"
fetch_element() {
    id="$1"
    html=$(curl -fsS --max-time 30 -A "Mozilla/5.0" "https://osuskinner.com/element/$id" 2>/dev/null || true)
    name=$(printf '%s' "$html" | awk '/"creator": \[/{f=1} f && /"name":/{sub(/.*"name": "/,""); sub(/".*/,""); print; exit}')
    if [ -z "$name" ]; then
        name=$(printf '%s' "$html" | grep -o '<title>[^<]*</title>' | head -1 | sed 's/.*made by //; s/ id:.*//')
    fi
    [ -z "$name" ] && name="anonymous"
    printf '%s' "$name" | tr '\t\r\n"\\' '    ' | sed 's/^ *//; s/ *$//' > "$TMP/osu/elements/$id.txt"
}
export -f fetch_element
export TMP
xargs -P 12 -d '\n' -I{} bash -c 'fetch_element "$@"' _ {} < "$TMP/osu/ids.txt"
echo "cursor authors fetched: $(wc -l < "$TMP/osu/ids.txt" | tr -d ' ')"
{
    printf '{\n  "cursors": [\n'
    n=0
    # Plain list + grep -c works on macOS bash 3.2 (no associative arrays).
    : > "$TMP/osu/names_seen.txt"
    while IFS= read -r u; do
        n=$((n + 1))
        id=$(printf '%s' "$u" | sed 's#.*/##; s/\.png$//')
        author=$(cat "$TMP/osu/elements/$id.txt" 2>/dev/null || true)
        [ -z "$author" ] && author="anonymous"
        base="$author"
        seen=$(grep -cxF "$base" "$TMP/osu/names_seen.txt" || true)
        printf '%s\n' "$base" >> "$TMP/osu/names_seen.txt"
        seen=$((seen + 1))
        if [ "$seen" -eq 1 ]; then name="$base"; else name="$base $seen"; fi
        if [ "$n" -eq "$count" ]; then comma=""; else comma=","; fi
        printf '    {"name": "%s", "url": "%s"}%s\n' "$name" "$u" "$comma"
    done < "$TMP/osu/unique.txt"
    printf '  ]\n}\n'
} > "$CAT/cursors.json"

echo "== Google Fonts (all open-license families, linked from the Google Fonts repo)"
if command -v bun >/dev/null 2>&1; then
    BUN="bun"
elif [ -n "${FREEBUFF_BUN:-}" ]; then
    BUN="$FREEBUFF_BUN"
else
    echo "bun is required to build fonts.json" >&2
    exit 1
fi
"$BUN" "$ROOT/tools/build-font-catalog.ts" "$CAT/fonts.json"
