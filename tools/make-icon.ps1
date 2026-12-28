# Draws the Miden mark: a feather-light aura crescent holding a crystal spark.
# Miden comes from the Greek μηδέν ("nothing, zero"): the empty arc holds the
# spark. Monochrome vector on a 64 grid, so it stays crisp from 16 px to the
# social card. A bolder cut (Bold) keeps the crescent full at 24 px and below.
# Geometry is shared with draw_mark in crates/miden-app/src/ui.rs,
# docs/logo.svg and docs/favicon.svg: keep the four in sync.
# Writes:
#   assets/logo.png            transparent 256 px light mark for dark surfaces
#   assets/logo-dark.png       transparent 256 px ink mark for light surfaces (README)
#   assets/miden.ico           multi-size app icon embedded into every exe
#   docs/favicon.png           browser favicon (dark rounded tile, light mark)
#   docs/favicon.ico           16/32/48 favicon for bookmarks and tabs
#   docs/apple-touch-icon.png  opaque 180 px touch icon (full-bleed dark square)
#   docs/icon-192.png, docs/icon-512.png  opaque manifest icons
#   docs/safari-pinned-tab.svg monochrome pinned-tab mask
#   docs/site.webmanifest     web app manifest
#   docs/og.png                1200x630 social preview card
# The app icon and logo.png stay the bare mark on a transparent background.
# The browser favicons sit on a dark rounded tile, so the white mark shows on
# light and dark toolbars alike.
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File tools/make-icon.ps1

Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = "Stop"
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
public static class MidenMark {
  public const string Normal = "M 39.5 4.5 C 23.5 7.5 7.5 21.5 7.5 37.5 C 7.5 50.5 18.5 59.5 32.5 59.5 C 46.5 59.5 56.5 50.5 56.5 37.5 C 56.5 33.5 55.5 29.5 53.5 26.5 C 53.5 37.5 45.5 46.5 33.5 46.5 C 21.5 46.5 13.5 38.5 13.5 29.5 C 13.5 20.5 25.5 10.5 39.5 4.5 Z M 33.5 19.5 C 34.9 26.3 36.6 28 43 29.5 C 36.6 31 34.9 32.7 33.5 39.5 C 32.1 32.7 30.4 31 24 29.5 C 30.4 28 32.1 26.3 33.5 19.5 Z";
  public const string Bold = "M 36.5 5 C 20.5 9 8.5 22 8.5 37 C 8.5 50 19.5 59 32.5 59 C 46.5 59 55.5 50 55.5 37 C 55.5 33 53.5 28 50.5 24 C 49.5 35 42.5 43 31.5 43 C 21.5 43 15.5 36 15.5 29 C 15.5 20 25.5 11 36.5 5 Z M 32.5 19 C 33.9 25.6 35.5 27.2 41.5 28.5 C 35.5 29.8 33.9 31.4 32.5 38 C 31.1 31.4 29.5 29.8 23.5 28.5 C 29.5 27.2 31.1 25.6 32.5 19 Z";
  static float F(string s) { return float.Parse(s, CultureInfo.InvariantCulture); }
  public static GraphicsPath Parse(string d) {
    var path = new GraphicsPath(FillMode.Alternate);
    var tok = d.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
    int i = 0; float x = 0, y = 0;
    while (i < tok.Length) {
      string c = tok[i++];
      if (c == "M") { x = F(tok[i++]); y = F(tok[i++]); }
      else if (c == "L") { float nx = F(tok[i++]), ny = F(tok[i++]); path.AddLine(x, y, nx, ny); x = nx; y = ny; }
      else if (c == "C") {
        float x1 = F(tok[i++]), y1 = F(tok[i++]), x2 = F(tok[i++]), y2 = F(tok[i++]), nx = F(tok[i++]), ny = F(tok[i++]);
        path.AddBezier(x, y, x1, y1, x2, y2, nx, ny); x = nx; y = ny;
      }
      else if (c == "Z") { path.CloseFigure(); }
      else { throw new Exception("bad path token " + c); }
    }
    return path;
  }
  public static void Draw(Graphics g, string d, float u, float ox, float oy, Color col) {
    using (var p = Parse(d)) {
      using (var m = new Matrix()) {
        m.Translate(ox, oy); m.Scale(u, u);
        p.Transform(m);
        using (var b = new SolidBrush(col)) g.FillPath(b, p);
      }
    }
  }
}
"@

$root = Split-Path -Parent $PSScriptRoot

function New-MarkBitmap([int]$size, [bool]$darkMode = $false) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $ink = if ($darkMode) { 17 } else { 243 }
  $color = [System.Drawing.Color]::FromArgb(255, $ink, $ink, $ink)
  # Optical sizing: tiny icons use the bolder crescent so the tail stays full.
  $d = if ($size -le 24) { [MidenMark]::Bold } else { [MidenMark]::Normal }
  [MidenMark]::Draw($g, $d, [single]($size / 64.0), [single]0, [single]0, $color)
  $g.Dispose()
  return $bmp
}

function Save-Png($bmp, [string]$path) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

# Browser favicon: dark rounded tile with the light mark centered. Without the
# tile the white mark is invisible on a light browser toolbar.
function New-TileBitmap([int]$size) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $r = [single]($size * 0.22)
  $w = [single]$size
  $tile = New-Object System.Drawing.Drawing2D.GraphicsPath
  $tile.AddArc(0, 0, 2 * $r, 2 * $r, 180, 90)
  $tile.AddArc(($w - 2 * $r), 0, 2 * $r, 2 * $r, 270, 90)
  $tile.AddArc(($w - 2 * $r), ($w - 2 * $r), 2 * $r, 2 * $r, 0, 90)
  $tile.AddArc(0, ($w - 2 * $r), 2 * $r, 2 * $r, 90, 90)
  $tile.CloseFigure()
  $bg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 11, 11, 11))
  $g.FillPath($bg, $tile)
  $bg.Dispose(); $tile.Dispose()
  $d = if ($size -le 24) { [MidenMark]::Bold } else { [MidenMark]::Normal }
  $u = [single](($size * 0.76) / 64.0)
  $off = [single](($size - $size * 0.76) / 2.0)
  [MidenMark]::Draw($g, $d, $u, $off, $off, [System.Drawing.Color]::FromArgb(255, 243, 243, 243))
  $g.Dispose()
  return $bmp
}

# Opaque full-bleed dark square with the light mark centered. iOS adds its own
# rounded mask to the home-screen / bookmark icon and fills transparent corners
# white, so these icons must be fully opaque from edge to edge.
function New-OpaqueTileBitmap([int]$size) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::FromArgb(255, 11, 11, 11))
  $d = if ($size -le 24) { [MidenMark]::Bold } else { [MidenMark]::Normal }
  $u = [single](($size * 0.76) / 64.0)
  $off = [single](($size - $size * 0.76) / 2.0)
  [MidenMark]::Draw($g, $d, $u, $off, $off, [System.Drawing.Color]::FromArgb(255, 243, 243, 243))
  $g.Dispose()
  return $bmp
}

function Write-Ico([string]$path, [int[]]$icoSizes) {
  $payloads = @()
  foreach ($s in $icoSizes) {
    $bmp = New-TileBitmap $s
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $payloads += ,($ms.ToArray())
    $ms.Dispose(); $bmp.Dispose()
  }
  $fs = [System.IO.File]::Create($path)
  $bw = New-Object System.IO.BinaryWriter($fs)
  $bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$icoSizes.Count)
  $offset = 6 + 16 * $icoSizes.Count
  for ($i = 0; $i -lt $icoSizes.Count; $i++) {
    $s = $icoSizes[$i]
    $b = [byte]$(if ($s -ge 256) { 0 } else { $s })
    $bw.Write($b); $bw.Write($b); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32)
    $bw.Write([uint32]$payloads[$i].Length); $bw.Write([uint32]$offset)
    $offset += $payloads[$i].Length
  }
  foreach ($p in $payloads) { $bw.Write($p) }
  $bw.Close(); $fs.Close()
}

# Transparent logo for the GUI and dark pages, plus an ink one for light pages.
$logo = New-MarkBitmap 256
Save-Png $logo (Join-Path $root "assets\logo.png")
$logo.Dispose()
$dark = New-MarkBitmap 256 $true
Save-Png $dark (Join-Path $root "assets\logo-dark.png")
$dark.Dispose()

# Browser icons: dark tile with the light mark, plus a multi-size favicon.ico.
Save-Png (New-TileBitmap 64) (Join-Path $root "docs\favicon.png")
Write-Ico (Join-Path $root "docs\favicon.ico") @(16, 32, 48)
# Touch and manifest icons: opaque full-bleed squares so iPhone Safari shows
# the Miden mark for a bookmark / favorite, never a blank or white tile.
Save-Png (New-OpaqueTileBitmap 180) (Join-Path $root "docs\apple-touch-icon.png")
Save-Png (New-OpaqueTileBitmap 192) (Join-Path $root "docs\icon-192.png")
Save-Png (New-OpaqueTileBitmap 512) (Join-Path $root "docs\icon-512.png")

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$pinnedSvg = @'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <path fill="#000000" d="M 36.5 5 C 20.5 9 8.5 22 8.5 37 C 8.5 50 19.5 59 32.5 59 C 46.5 59 55.5 50 55.5 37 C 55.5 33 53.5 28 50.5 24 C 49.5 35 42.5 43 31.5 43 C 21.5 43 15.5 36 15.5 29 C 15.5 20 25.5 11 36.5 5 Z M 32.5 19 C 33.9 25.6 35.5 27.2 41.5 28.5 C 35.5 29.8 33.9 31.4 32.5 38 C 31.1 31.4 29.5 29.8 23.5 28.5 C 29.5 27.2 31.1 25.6 32.5 19 Z" />
</svg>
'@
[System.IO.File]::WriteAllText((Join-Path $root "docs\safari-pinned-tab.svg"), $pinnedSvg, $utf8NoBom)
$manifest = @'
{
  "name": "Miden",
  "short_name": "Miden",
  "description": "Roblox optimized. Nothing else.",
  "start_url": "./",
  "scope": "./",
  "display": "standalone",
  "background_color": "#000000",
  "theme_color": "#000000",
  "icons": [
    { "src": "./icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any maskable" },
    { "src": "./icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any maskable" }
  ]
}
'@
[System.IO.File]::WriteAllText((Join-Path $root "docs\site.webmanifest"), $manifest, $utf8NoBom)

# The app draws its mark as vectors from the same geometry in ui.rs. Keep the
# icon set lean: every extra entry is embedded into every Miden exe.
$sizes = @(16, 20, 24, 32, 48, 64, 256)
$payloads = @()
foreach ($s in $sizes) {
  $bmp = New-MarkBitmap $s
  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $payloads += ,($ms.ToArray())
  $ms.Dispose(); $bmp.Dispose()
}

$ico = Join-Path $root "assets\miden.ico"
$fs = [System.IO.File]::Create($ico)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $s = $sizes[$i]
  $b = [byte]$(if ($s -ge 256) { 0 } else { $s })
  $bw.Write($b); $bw.Write($b); $bw.Write([byte]0); $bw.Write([byte]0)
  $bw.Write([uint16]1); $bw.Write([uint16]32)
  $bw.Write([uint32]$payloads[$i].Length); $bw.Write([uint32]$offset)
  $offset += $payloads[$i].Length
}
foreach ($p in $payloads) { $bw.Write($p) }
$bw.Close(); $fs.Close()

# Social preview card (1200x630, pure black, thin type).
$card = New-Object System.Drawing.Bitmap(1200, 630, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$cg = [System.Drawing.Graphics]::FromImage($card)
$cg.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$cg.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
$cg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$cg.Clear([System.Drawing.Color]::Black)
$mark = New-MarkBitmap 184
$cg.DrawImage($mark, 96, 223, 184, 184)
$mark.Dispose()
$fmt = New-Object System.Drawing.StringFormat
$fmt.Alignment = [System.Drawing.StringAlignment]::Near
$fmt.LineAlignment = [System.Drawing.StringAlignment]::Center
$lightFont = New-Object System.Drawing.Font("Segoe UI Light", [single]88, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$midFont = New-Object System.Drawing.Font("Segoe UI Light", [single]32, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$smallFont = New-Object System.Drawing.Font("Consolas", [single]20, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$ink = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 245, 245, 245))
$mutedBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 170, 170, 170))
$faintBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 110, 110, 110))
$cg.DrawString("Miden", $lightFont, $ink, (New-Object System.Drawing.RectangleF(316, 214, 800, 100)), $fmt)
$cg.DrawString("Optimized Roblox client. Zero bloat.", $midFont, $mutedBrush, (New-Object System.Drawing.RectangleF(320, 314, 840, 46)), $fmt)
$cg.DrawString("fuvji.github.io/miden  /  by @epufk", $smallFont, $faintBrush, (New-Object System.Drawing.RectangleF(322, 378, 760, 34)), $fmt)
$cg.Dispose()
Save-Png $card (Join-Path $root "docs\og.png")
$card.Dispose()
foreach ($o in @($lightFont, $midFont, $smallFont, $ink, $mutedBrush, $faintBrush, $fmt)) { $o.Dispose() }
Write-Host "wrote assets/logo.png, assets/logo-dark.png, assets/miden.ico ($((Get-Item $ico).Length) bytes), docs icons, manifest, pinned-tab SVG and docs/og.png"
