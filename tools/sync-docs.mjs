#!/usr/bin/env node
// Keeps README.md, docs/index.html, CHANGELOG.md and installer/miden.iss at the
// latest release version, app size and catalog counts. It reads the numbers
// from Cargo.toml, the built exes and docs/catalog/*.json, so no figure is
// typed by hand.
//
// Usage: node tools/sync-docs.mjs [--exe path/to/Miden.exe]
// (bun tools/sync-docs.mjs works too). Without --exe it reads the installed
// Miden.exe (the published release build) when present, else target/release.

import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => readFileSync(join(root, rel), "utf8");
const write = (rel, text) => writeFileSync(join(root, rel), text);
const fmt = (n) => Number(n).toLocaleString("en-US");
const mb = (bytes) => (bytes / 1_000_000).toFixed(2);
const jsonCount = (rel, key) => {
  try {
    const list = JSON.parse(read(rel))[key];
    return Array.isArray(list) ? list.length : 0;
  } catch {
    return 0;
  }
};

const version = read("Cargo.toml").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
if (!version) throw new Error("Cargo.toml has no workspace package version");
const cloudFonts = jsonCount("docs/catalog/fonts.json", "fonts");
const cloudCursors = jsonCount("docs/catalog/cursors.json", "cursors");

const payload = read("crates/miden-core/src/payload.rs");
const assets = read("crates/miden-core/src/assets.rs");
const fontsBlock = payload.match(/pub const FONTS:[\s\S]*?\n\];/)?.[0] ?? "";
const builtinFonts = (fontsBlock.match(/FontChoice \{/g) ?? []).length;
const cursorBlock = assets.match(/pub const CURSOR_VARIANTS:[\s\S]*?\n\];/)?.[0] ?? "";
const builtinCursors = (cursorBlock.match(/^\s{4}\("/gm) ?? []).length;
const totalFonts = builtinFonts + cloudFonts;
const totalCursors = builtinCursors + cloudCursors;

const exeArg = process.argv.indexOf("--exe");
const installedExe = process.env.LOCALAPPDATA ? join(process.env.LOCALAPPDATA, "Programs", "Miden", "Miden.exe") : null;
const defaultExe = installedExe && existsSync(installedExe) ? installedExe : join(root, "target", "release", "Miden.exe");
const exePath = exeArg > 0 ? resolve(process.argv[exeArg + 1]) : defaultExe;
const htmlBefore = read("docs/index.html");
const readmeBefore = read("README.md");
const exeBytes = existsSync(exePath) ? statSync(exePath).size : Number(htmlBefore.match(/"fileSize":\s*"(\d+)"/)?.[1] ?? 0);
if (!exeBytes) throw new Error(`Miden.exe not found: ${exePath}`);
const appMb = mb(exeBytes);

// ---------- docs/index.html ----------
let html = htmlBefore;
html = html.replace(/"softwareVersion":\s*"[^"]+"/g, `"softwareVersion": "${version}"`);
html = html.replace(/"fileSize":\s*"\d+"/g, `"fileSize": "${exeBytes}"`);
html = html.replace(/Miden panel v\d+\.\d+\.\d+/g, `Miden panel v${version}`);
html = html.replace(/>\d+\.\d{2}<small>MB<\/small>/g, `>${appMb}<small>MB</small>`);
html = html.replace(/\b\d+\.\d{2} MB\b/g, `${appMb} MB`);
html = html.replace(/Miden\.exe [\d,]+ bytes/g, `Miden.exe ${fmt(exeBytes)} bytes`);
html = html.replace(/\b\d+ built-in and [\d,]+ cloud cursors\b/g, `${builtinCursors} built-in and ${fmt(cloudCursors)} cloud cursors`);
html = html.replace(/\b\d+ built-in and [\d,]+ cloud fonts\b/g, `${builtinFonts} built-in and ${fmt(cloudFonts)} cloud fonts`);
html = html.replace(/\b\d+ built-in, [\d,]+ cloud cursors\b/g, `${builtinCursors} built-in, ${fmt(cloudCursors)} cloud cursors`);
html = html.replace(/\b\d+ built-in, [\d,]+ cloud fonts\b/g, `${builtinFonts} built-in, ${fmt(cloudFonts)} cloud fonts`);
html = html.replace(/<strong class="c-violet">[\d,]+<\/strong> cursors/g, `<strong class="c-violet">${fmt(totalCursors)}</strong> cursors`);
html = html.replace(/<strong class="c-teal">[\d,]+<\/strong> fonts/g, `<strong class="c-teal">${fmt(totalFonts)}</strong> fonts`);
html = html.replace(
  /<span class="stat-num c-blue">[\d,]+<\/span><span class="stat-label">Cursors in the app and cloud/g,
  `<span class="stat-num c-blue">${fmt(totalCursors)}</span><span class="stat-label">Cursors in the app and cloud`,
);
html = html.replace(/\b[\d,]*\d[\d,]* cloud cursors\b/g, `${fmt(cloudCursors)} cloud cursors`);
html = html.replace(/\b[\d,]*\d[\d,]* cloud fonts\b/g, `${fmt(cloudFonts)} cloud fonts`);
html = html.replace(
  /((?:favicon\.(?:ico|svg|png)|icon-\d+\.png|apple-touch-icon\.png|safari-pinned-tab\.svg|site\.webmanifest)\?v=)\d+\.\d+\.\d+/g,
  `$1${version}`,
);
write("docs/index.html", html);

// Keep the manifest icon cache-busters on the same version as the app.
const manifestPath = "docs/site.webmanifest";
if (existsSync(join(root, manifestPath))) {
  const manifest = read(manifestPath).replace(/(icon-\d+\.png\?v=)\d+\.\d+\.\d+/g, `$1${version}`);
  write(manifestPath, manifest);
}

// ---------- README.md ----------
let readme = readmeBefore;
readme = readme.replace(/size-\d+\.\d{2}%20MB/g, `size-${appMb}%20MB`);
readme = readme.replace(/\b\d+\.\d{2} MB\b/g, `${appMb} MB`);
readme = readme.replace(/(`Miden\.exe` size \| )([^|]+)( \|)/g, `$1${fmt(exeBytes)} bytes (${appMb} MB)$3`);
readme = readme.replace(/\b\d+ built-in and [\d,]+ cloud cursors\b/g, `${builtinCursors} built-in and ${fmt(cloudCursors)} cloud cursors`);
readme = readme.replace(/\b\d+ built-in and [\d,]+ cloud fonts\b/g, `${builtinFonts} built-in and ${fmt(cloudFonts)} cloud fonts`);
readme = readme.replace(/\b\d+ built-in, [\d,]+ cloud fonts\b/g, `${builtinFonts} built-in, ${fmt(cloudFonts)} cloud fonts`);
readme = readme.replace(/\b\d+ built-in fonts with live previews/g, `${builtinFonts} built-in fonts with live previews`);
readme = readme.replace(/\b\d+ built-in cursors \((?:Roblox Default, )?Miden Aura/g, `${builtinCursors} built-in cursors (Roblox Default, Miden Aura`);
readme = readme.replace(/(`docs\/catalog\/fonts\.json` \()[\d,]+( open-license Google Fonts families)/g, `$1${fmt(cloudFonts)}$2`);
readme = readme.replace(/(`docs\/catalog\/cursors\.json` \()[\d,]+( osuskinner\.com cursors)/g, `$1${fmt(cloudCursors)}$2`);
readme = readme.replace(/and [\d,]+ cloud fonts:/g, `and ${fmt(cloudFonts)} cloud fonts:`);
readme = readme.replace(/[\d,]+ cloud cursors, [\d,]+ cloud fonts/g, `${fmt(cloudCursors)} cloud cursors, ${fmt(cloudFonts)} cloud fonts`);
write("README.md", readme);

// ---------- installer/miden.iss ----------
const issPath = "installer/miden.iss";
if (existsSync(join(root, issPath))) {
  const issBefore = read(issPath);
  if (!/#define MyAppVersion "[^"]+"/.test(issBefore)) throw new Error(`${issPath} has no MyAppVersion define`);
  const iss = issBefore.replace(/#define MyAppVersion "[^"]+"/, `#define MyAppVersion "${version}"`);
  write(issPath, iss);
}

// ---------- CHANGELOG.md ----------
try {
  let changelog = read("CHANGELOG.md");
  changelog = changelog.replace(
    /Built size: `Miden\.exe` [\d,]+ bytes \([\d.]+ MB\)/,
    `Built size: \`Miden.exe\` ${fmt(exeBytes)} bytes (${appMb} MB)`,
  );
  write("CHANGELOG.md", changelog);
} catch {
  // CHANGELOG.md is optional.
}

console.log(`version ${version}; Miden.exe ${fmt(exeBytes)} bytes (${appMb} MB)`);
console.log(`fonts: ${builtinFonts} built-in + ${fmt(cloudFonts)} cloud = ${fmt(totalFonts)}; cursors: ${builtinCursors} built-in + ${fmt(cloudCursors)} cloud = ${fmt(totalCursors)}`);
