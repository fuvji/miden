#!/usr/bin/env bash
# Rebuilds docs/catalog/{cursors,fonts}.json and docs/catalog/fonts/* from the
# public osuskinner cursor previews and the Google Fonts repository (OFL/Apache).
# Usage: tools/build-catalog.sh   (needs curl and bun)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CAT="$ROOT/docs/catalog"
TMP="${TMPDIR:-/tmp}/miden-catalog"
rm -rf "$CAT/fonts"
mkdir -p "$CAT/fonts" "$TMP/osu"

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
        base="Cursor by $author"
        seen=$(grep -cxF "$base" "$TMP/osu/names_seen.txt" || true)
        printf '%s\n' "$base" >> "$TMP/osu/names_seen.txt"
        seen=$((seen + 1))
        if [ "$seen" -eq 1 ]; then name="$base"; else name="$base $seen"; fi
        if [ "$n" -eq "$count" ]; then comma=""; else comma=","; fi
        printf '    {"name": "%s", "url": "%s"}%s\n' "$name" "$u" "$comma"
    done < "$TMP/osu/unique.txt"
    printf '  ]\n}\n'
} > "$CAT/cursors.json"

echo "== Google Fonts"
FONTS="$TMP/fonts.tsv"
cat > "$FONTS" <<'EOF'
Bebas Neue	ofl/bebasneue/BebasNeue-Regular.ttf	BebasNeue-Regular.ttf	OFL.txt
Anton	ofl/anton/Anton-Regular.ttf	Anton-Regular.ttf	OFL.txt
# Oswald, Nunito and Press Start 2P are already built into Roblox's own fonts
# (see payload::FONTS), so the cloud list leaves them out.
Poppins	ofl/poppins/Poppins-Regular.ttf	Poppins-Regular.ttf	OFL.txt
Orbitron	ofl/orbitron/Orbitron%5Bwght%5D.ttf	Orbitron-Variable.ttf	OFL.txt
Creepster	ofl/creepster/Creepster-Regular.ttf	Creepster-Regular.ttf	OFL.txt
Bangers	ofl/bangers/Bangers-Regular.ttf	Bangers-Regular.ttf	OFL.txt
Righteous	ofl/righteous/Righteous-Regular.ttf	Righteous-Regular.ttf	OFL.txt
Audiowide	ofl/audiowide/Audiowide-Regular.ttf	Audiowide-Regular.ttf	OFL.txt
Russo One	ofl/russoone/RussoOne-Regular.ttf	RussoOne-Regular.ttf	OFL.txt
Fredoka	ofl/fredoka/Fredoka%5Bwdth,wght%5D.ttf	Fredoka-Variable.ttf	OFL.txt
Rubik	ofl/rubik/Rubik%5Bwght%5D.ttf	Rubik-Variable.ttf	OFL.txt
Titan One	ofl/titanone/TitanOne-Regular.ttf	TitanOne-Regular.ttf	OFL.txt
Black Ops One	ofl/blackopsone/BlackOpsOne-Regular.ttf	BlackOpsOne-Regular.ttf	OFL.txt
Silkscreen	ofl/silkscreen/Silkscreen-Regular.ttf	Silkscreen-Regular.ttf	OFL.txt
VT323	ofl/vt323/VT323-Regular.ttf	VT323-Regular.ttf	OFL.txt
Share Tech Mono	ofl/sharetechmono/ShareTechMono-Regular.ttf	ShareTechMono-Regular.ttf	OFL.txt
Cinzel	ofl/cinzel/Cinzel%5Bwght%5D.ttf	Cinzel-Variable.ttf	OFL.txt
Comfortaa	ofl/comfortaa/Comfortaa%5Bwght%5D.ttf	Comfortaa-Variable.ttf	OFL.txt
Dancing Script	ofl/dancingscript/DancingScript%5Bwght%5D.ttf	DancingScript-Variable.ttf	OFL.txt
Bungee	ofl/bungee/Bungee-Regular.ttf	Bungee-Regular.ttf	OFL.txt
Staatliches	ofl/staatliches/Staatliches-Regular.ttf	Staatliches-Regular.ttf	OFL.txt
Abril Fatface	ofl/abrilfatface/AbrilFatface-Regular.ttf	AbrilFatface-Regular.ttf	OFL.txt
Pixelify Sans	ofl/pixelifysans/PixelifySans%5Bwght%5D.ttf	PixelifySans-Variable.ttf	OFL.txt
Sora	ofl/sora/Sora%5Bwght%5D.ttf	Sora-Variable.ttf	OFL.txt
Outfit	ofl/outfit/Outfit%5Bwght%5D.ttf	Outfit-Variable.ttf	OFL.txt
Luckiest Guy	apache/luckiestguy/LuckiestGuy-Regular.ttf	LuckiestGuy-Regular.ttf	LICENSE.txt
Permanent Marker	apache/permanentmarker/PermanentMarker-Regular.ttf	PermanentMarker-Regular.ttf	LICENSE.txt
Special Elite	apache/specialelite/SpecialElite-Regular.ttf	SpecialElite-Regular.ttf	LICENSE.txt
Chewy	apache/chewy/Chewy-Regular.ttf	Chewy-Regular.ttf	LICENSE.txt
EOF
rm -rf "$TMP/slug"; mkdir -p "$TMP/slug"
total=0
: > "$TMP/fonts_rows.txt"
while IFS=$'\t' read -r name path file license; do
    [ -z "$name" ] && continue
    slug=$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]' | sed 's/[^a-z0-9]\+/-/g; s/^-//; s/-$//')
    dir="$CAT/fonts/$slug"
    mkdir -p "$dir"
    if [ ! -s "$dir/$file" ]; then
        if ! curl -fsS --max-time 60 -o "$dir/$file" "https://raw.githubusercontent.com/google/fonts/main/$path"; then
            code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 "https://raw.githubusercontent.com/google/fonts/main/$path")
            echo "SKIP $name ($code $path)"
            rmdir "$dir" 2>/dev/null || true
            continue
        fi
    fi
    # License: try the family folder, keep the first that exists.
    if [ ! -s "$dir/$license" ]; then
        for cand in "$license" OFL.txt LICENSE.txt; do
            if curl -fsS --max-time 30 -o "$dir/$license" "https://raw.githubusercontent.com/google/fonts/main/${path%/*}/$cand" 2>/dev/null && [ -s "$dir/$license" ]; then break; fi
        done
    fi
    size=$(wc -c < "$dir/$file" | tr -d ' ')
    total=$((total + size))
    printf '    {"name": "%s", "file": "fonts/%s/%s"}\n' "$name" "$slug" "$file" >> "$TMP/fonts_rows.txt"
    echo "ok $name $size"
done < "$FONTS"
rows=$(wc -l < "$TMP/fonts_rows.txt" | tr -d ' ')
{
    printf '{\n  "fonts": [\n'
    awk -v n="$rows" '{ if (NR < n) print $0 ","; else print $0 }' "$TMP/fonts_rows.txt"
    printf '  ]\n}\n'
} > "$CAT/fonts.json"
echo "fonts total bytes: $total in $rows families"
