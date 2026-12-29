#!/usr/bin/env bun
// Rebuilds docs/catalog/fonts.json with every open-license Google Fonts
// family (ofl/, apache/, ufl/). Each entry links straight to its font file on
// raw.githubusercontent.com, so no font bytes live in this repository or in
// Miden.exe; Miden downloads a font only when the user scrolls to it or picks
// it. Fonts larger than Miden's 8 MB import limit are left out, and fonts
// already built into Roblox's Fonts panel are skipped.
//
// Usage: bun tools/build-font-catalog.ts [output.json]
// Optional local caches for development: MIDEN_GF_TREE (GitHub tree JSON) and
// MIDEN_GF_META (fonts.google.com metadata JSON).

import { writeFileSync } from "node:fs";
import { join } from "node:path";

const REPO = "google/fonts";
const RAW = `https://raw.githubusercontent.com/${REPO}/main`;
const MAX_FONT_BYTES = 8 * 1024 * 1024;
const HEADERS = { "User-Agent": "miden-font-catalog" };

// Fonts already built into the Fonts panel (payload::FONTS).
const BUILTIN = new Set(
  ["outfit", "minimal", "builder sans", "montserrat", "roboto", "oswald", "source sans pro", "nunito", "josefin sans", "jura", "ubuntu", "michroma", "press start 2p"],
);

// Old families that have no METADATA.pb and are not in the web metadata.
const FALLBACK_NAMES: Record<string, string> = {
  "apache/opensanshebrew": "Open Sans Hebrew",
  "apache/opensanshebrewcondensed": "Open Sans Hebrew Condensed",
  "apache/creepstercaps": "Creepster Caps",
  "apache/jsmathcmbx10": "JSMath Cm Bx 10",
  "apache/jsmathcmex10": "JSMath Cm Ex 10",
  "apache/jsmathcmmi10": "JSMath Cm Mi 10",
  "apache/jsmathcmr10": "JSMath Cm R 10",
  "apache/jsmathcmsy10": "JSMath Cm Sy 10",
  "apache/jsmathcmti10": "JSMath Cm Ti 10",
  "ofl/aksarabaligalang": "Aksara Bali Galang",
  "ofl/amstelvaralpha": "Amstelvar Alpha",
  "ofl/decovaralpha": "Decovar Alpha",
  "ofl/hanna": "BM Hanna",
  "ofl/hannari": "Hannari",
  "ofl/jejugothic": "Jeju Gothic",
  "ofl/jejuhallasan": "Jeju Hallasan",
  "ofl/khyay": "Khyay",
  "ofl/kokoro": "Kokoro",
  "ofl/kopubbatang": "KoPub Batang",
  "ofl/lemonadavfbeta": "Lemonada VF Beta",
  "ofl/lohitdevanagari": "Lohit Devanagari",
  "ofl/markazitextvfbeta": "Markazi Text VF Beta",
  "ofl/mavenprovfbeta": "Maven Pro VF Beta",
  "ofl/myanmarsanspro": "Myanmar Sans Pro",
  "ofl/nicomoji": "Nico Moji",
  "ofl/nikukyu": "Nikukyu",
  "ofl/podkovavfbeta": "Podkova VF Beta",
  "ofl/rokkittvfbeta": "Rokkitt VF Beta",
  "ofl/roundedmplus1c": "Rounded Mplus 1c",
  "ofl/souliyo": "Souliyo",
  "ofl/tharlon": "Tharlon",
};

type FontFile = { path: string; size: number };
type Family = { prefix: string; slug: string; key: string; files: FontFile[] };
type Entry = { name: string; file: string; slug: string; pop: number };

async function getJson(url: string, cacheEnv: string): Promise<any> {
  const cached = process.env[cacheEnv];
  if (cached) return JSON.parse(await Bun.file(cached).text());
  const res = await fetch(url, { headers: HEADERS });
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  let text = await res.text();
  if (text.startsWith(")]}'")) text = text.slice(text.indexOf("\n") + 1);
  return JSON.parse(text);
}

function treeFiles(tree: any): FontFile[] | null {
  if (tree && !tree.truncated && Array.isArray(tree.tree)) {
    return tree.tree.filter((e: any) => e.type === "blob").map((e: any) => ({ path: String(e.path), size: Number(e.size) || 0 }));
  }
  return null;
}

async function listFiles(): Promise<FontFile[]> {
  try {
    const cached = treeFiles(await getJson(`https://api.github.com/repos/${REPO}/git/trees/main?recursive=1`, "MIDEN_GF_TREE"));
    if (cached && cached.length) return cached;
  } catch (error) {
    console.warn(`GitHub tree API unavailable (${error}); trying jsDelivr`);
  }
  const flat = await getJson(`https://data.jsdelivr.com/v1/packages/gh/${REPO}@main?structure=flat`, "MIDEN_GF_TREE");
  if (!Array.isArray(flat.files)) throw new Error("could not list the Google Fonts repository");
  return flat.files.map((f: any) => ({ path: String(f.name).replace(/^\//, ""), size: Number(f.size) || 0 }));
}

const baseName = (path: string) => path.split("/").pop()!.toLowerCase();

// Pick the closest face to Regular: a static Regular first, then a variable
// [wght]-style file, then any non-bold, non-italic face. A face that fits
// Miden's 8 MB limit wins over a larger one.
function pickRegular(files: FontFile[]): FontFile | null {
  const candidates = files.filter((f) => !/italic|oblique/i.test(f.path));
  if (!candidates.length) return null;
  const rank = (f: FontFile): number[] => {
    const b = baseName(f.path);
    const regular = /regular/i.test(b);
    const variable = /\[[a-z,]+\]\.ttf$/.test(b);
    const oddWeight = /(thin|hairline|ultralight|extralight|light|medium|semibold|demibold|bold|extrabold|ultrabold|black|heavy|super)/i.test(b) && !regular;
    return [f.size > MAX_FONT_BYTES ? 1 : 0, regular ? 0 : variable ? 1 : 2, oddWeight ? 1 : 0, f.size];
  };
  candidates.sort((a, b) => {
    const ra = rank(a);
    const rb = rank(b);
    for (let i = 0; i < ra.length; i++) {
      if (ra[i] !== rb[i]) return ra[i] - rb[i];
    }
    return a.path.localeCompare(b.path);
  });
  return candidates[0];
}

const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

async function metadataName(family: Family): Promise<string | null> {
  try {
    const url = `${RAW}/${family.prefix}/${family.slug}/METADATA.pb`;
    const res = await fetch(url, { headers: HEADERS });
    if (!res.ok) return null;
    const text = await res.text();
    const match = text.match(/^name:\s*"([^"]+)"/m);
    return match ? match[1].trim() : null;
  } catch {
    return null;
  }
}

async function mapPool<T, R>(items: T[], limit: number, work: (item: T) => Promise<R>): Promise<R[]> {
  const out: R[] = new Array(items.length);
  let next = 0;
  const workers = Array.from({ length: Math.min(limit, items.length) }, async () => {
    while (next < items.length) {
      const index = next++;
      out[index] = await work(items[index]);
    }
  });
  await Promise.all(workers);
  return out;
}

function cleanName(raw: string): string | null {
  const name = raw.replace(/\s+/g, " ").trim();
  if (!name || name.length > 96 || !/^[\x20-\x7e]+$/.test(name)) return null;
  return name;
}

const files = await listFiles();
const meta = await getJson("https://fonts.google.com/metadata/fonts", "MIDEN_GF_META");
const metaList: { family: string; popularity?: number }[] = Array.isArray(meta.familyMetadataList) ? meta.familyMetadataList : [];
metaList.sort((a, b) => (a.popularity ?? 1e9) - (b.popularity ?? 1e9));
const metaBySlug = new Map<string, { family: string; rank: number }>();
metaList.forEach((f, rank) => {
  const key = norm(f.family);
  if (key && !metaBySlug.has(key)) metaBySlug.set(key, { family: f.family, rank });
});

const families = new Map<string, Family>();
for (const f of files) {
  const m = f.path.match(/^(ofl|apache|ufl)\/([^/]+)\/(.+\.ttf)$/i);
  if (!m) continue;
  const key = `${m[1]}/${m[2]}`;
  const existing = families.get(key);
  if (existing) existing.files.push(f);
  else families.set(key, { prefix: m[1], slug: m[2], key, files: [f] });
}

const skippedLarge: string[] = [];
const skippedNoFace: string[] = [];
const unmatched: Family[] = [];
const entries: Entry[] = [];
for (const family of families.values()) {
  const face = pickRegular(family.files);
  if (!face) {
    skippedNoFace.push(family.key);
    continue;
  }
  if (face.size > MAX_FONT_BYTES) {
    skippedLarge.push(`${family.key} (${(face.size / 1048576).toFixed(1)} MB)`);
    continue;
  }
  const hit = metaBySlug.get(norm(family.slug));
  if (hit) {
    entries.push({ name: hit.family, file: face.path, slug: family.slug, pop: hit.rank });
  } else {
    unmatched.push(family);
    entries.push({ name: "", file: face.path, slug: family.slug, pop: 1e6 });
  }
}

// Resolve the rest from each family's METADATA.pb, then the fallback table.
let metadataFetched = 0;
const resolved = await mapPool(unmatched, 10, async (family) => ({ family, name: await metadataName(family) }));
const nameByKey = new Map<string, string>();
for (const { family, name } of resolved) {
  if (name) {
    nameByKey.set(family.key, name);
    metadataFetched++;
  } else if (FALLBACK_NAMES[family.key]) {
    nameByKey.set(family.key, FALLBACK_NAMES[family.key]);
  }
}
const fallbackSlugNames: string[] = [];
for (const entry of entries) {
  if (entry.name) continue;
  const family = families.get(entry.file.split("/").slice(0, 2).join("/"))!;
  const name = nameByKey.get(family.key);
  if (name) {
    entry.name = name;
  } else {
    fallbackSlugNames.push(family.key);
    entry.name = family.slug.charAt(0).toUpperCase() + family.slug.slice(1);
  }
}

// Built-in names and duplicates are removed; the most popular family wins.
const seen = new Set<string>();
const final: Entry[] = [];
let builtinSkipped = 0;
let duplicateSkipped = 0;
entries.sort((a, b) => a.pop - b.pop || a.name.localeCompare(b.name));
for (const entry of entries) {
  const name = cleanName(entry.name);
  if (!name) continue;
  const lower = name.toLowerCase();
  if (BUILTIN.has(lower)) {
    builtinSkipped++;
    continue;
  }
  if (seen.has(lower)) {
    duplicateSkipped++;
    continue;
  }
  seen.add(lower);
  final.push({ ...entry, name });
}

const urlFor = (path: string) => `${RAW}/${path.split("/").map(encodeURIComponent).join("/")}`;
const lines = final.map((e) => `    {"name": ${JSON.stringify(e.name)}, "file": ${JSON.stringify(urlFor(e.file))}}`);
const text = `{\n  "fonts": [\n${lines.join(",\n")}\n  ]\n}\n`;
const out = process.argv[2] || join(import.meta.dir, "..", "docs", "catalog", "fonts.json");
writeFileSync(out, text);

console.log(`font folders: ${families.size}`);
console.log(`left out (over 8 MB): ${skippedLarge.length}${skippedLarge.length ? " — " + skippedLarge.join(", ") : ""}`);
if (skippedNoFace.length) console.log(`left out (no regular face ${skippedNoFace.length}): ${skippedNoFace.join(", ")}`);
console.log(`names from METADATA.pb: ${metadataFetched}; slug fallbacks: ${fallbackSlugNames.length}${fallbackSlugNames.length ? " — " + fallbackSlugNames.join(", ") : ""}`);
console.log(`built-in duplicates skipped: ${builtinSkipped}; other duplicates skipped: ${duplicateSkipped}`);
console.log(`wrote ${final.length} fonts, ${Buffer.byteLength(text)} bytes -> ${out}`);
