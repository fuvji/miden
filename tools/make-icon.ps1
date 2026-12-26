# Draws the Miden logo: two folded darts chase each other into a perfect zero
# around a four-point pole star, with two aura arcs outside. No background.
# Writes:
#   assets/logo.png            transparent 256 px white logo for the GUI and dark pages
#   assets/logo-dark.png       transparent 256 px dark logo for light pages (README)
#   assets/miden.ico           multi-size icon embedded into every exe
#   docs/favicon.png           browser favicon
#   docs/apple-touch-icon.png  touch icon
#   docs/og.png                1200x630 social preview card
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File tools/make-icon.ps1

Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$pi = [Math]::PI

function New-MarkBitmap([int]$size, [string]$light = "255,255,255", [string]$dark = "125,125,125", [string]$star1 = "255,255,255", [string]$star2 = "168,168,168", [int]$auraR = 255, [int]$auraG = 255, [int]$auraB = 255, [int]$auraA = 140) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $u = [single]($size / 64.0)
  $col = { param([string]$s) $p = $s.Split(","); [System.Drawing.Color]::FromArgb(255, [int]$p[0], [int]$p[1], [int]$p[2]) }
  $pt = { param([double]$r, [double]$deg) New-Object System.Drawing.PointF([single]((32 + $r * [Math]::Cos($deg * $pi / 180)) * $u), [single]((32 + $r * [Math]::Sin($deg * $pi / 180)) * $u)) }

  # Aura: two thin arcs outside the ring.
  $auraW = [single][Math]::Max(1.5 * $u, 0.55)
  $auraPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb($auraA, $auraR, $auraG, $auraB), $auraW)
  $auraPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
  $auraPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
  $rr = 29.2
  foreach ($arc in @(@(-55.0, 75.0), @(125.0, 75.0))) {
    $ap = New-Object System.Drawing.Drawing2D.GraphicsPath
    $ap.AddArc([single]((32 - $rr) * $u), [single]((32 - $rr) * $u), [single](2 * $rr * $u), [single](2 * $rr * $u), [single]$arc[0], [single]$arc[1])
    $g.DrawPath($auraPen, $ap)
    $ap.Dispose()
  }
  $auraPen.Dispose()

  # Chasing darts: two folded blades around the same center.
  $body = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.PointF([single](6 * $u), [single](6 * $u))), (New-Object System.Drawing.PointF([single](58 * $u), [single](58 * $u))), (& $col $light), (& $col $dark))
  $rIn = 15.0; $rOut = 24.0; $rMid = 19.5
  foreach ($pair in @(@(-78.0, 52.0), @(102.0, 232.0))) {
    $a0 = $pair[0]; $b = $pair[1]
    $pts = New-Object System.Collections.Generic.List[System.Drawing.PointF]
    $add = { param([double]$r, [double]$deg) $pts.Add((& $pt $r $deg)) }
    & $add $rIn $a0
    for ($a = $a0; $a -lt $b; $a += 2.0) { & $add $rOut $a }
    & $add $rOut $b
    & $add ($rOut + 1.5) $b
    & $add $rMid ($b + 24.0)
    & $add ($rIn - 1.5) $b
    for ($a = $b; $a -gt $a0; $a -= 2.0) { & $add $rIn $a }
    & $add $rIn $a0
    $g.FillPolygon($body, $pts.ToArray())
  }
  $body.Dispose()

  # Core: a four-point pole star.
  $starBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.PointF([single](24 * $u), [single](24 * $u))), (New-Object System.Drawing.PointF([single](40 * $u), [single](40 * $u))), (& $col $star1), (& $col $star2))
  $sp = New-Object System.Collections.Generic.List[System.Drawing.PointF]
  for ($i = 0; $i -lt 8; $i++) {
    $rad = if ($i % 2 -eq 0) { 8.2 } else { 2.1 }
    $sp.Add((& $pt $rad ($i * 45.0)))
  }
  $g.FillPolygon($starBrush, $sp.ToArray())
  $starBrush.Dispose()
  $g.Dispose()
  return $bmp
}

function Save-Png($bmp, [string]$path) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

# Transparent logo for the GUI and dark pages, plus a dark one for light pages.
$logo = New-MarkBitmap 256
Save-Png $logo (Join-Path $root "assets\logo.png")
$logo.Dispose()
$dark = New-MarkBitmap 256 "17,17,17" "95,95,95" "17,17,17" "70,70,70" 70 70 70 115
Save-Png $dark (Join-Path $root "assets\logo-dark.png")
$dark.Dispose()

# Icons.
Save-Png (New-MarkBitmap 64) (Join-Path $root "docs\favicon.png")
Save-Png (New-MarkBitmap 180) (Join-Path $root "docs\apple-touch-icon.png")

$sizes = @(16, 20, 24, 32, 40, 48, 64, 128, 256)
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
$mark = New-MarkBitmap 512
$cg.DrawImage($mark, 96, 223, 184, 184)
$mark.Dispose()
$fmt = New-Object System.Drawing.StringFormat
$fmt.Alignment = [System.Drawing.StringAlignment]::Near
$fmt.LineAlignment = [System.Drawing.StringAlignment]::Center
$lightFont = New-Object System.Drawing.Font("Segoe UI Light", [single]88, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$midFont = New-Object System.Drawing.Font("Segoe UI Light", [single]30, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$smallFont = New-Object System.Drawing.Font("Consolas", [single]20, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$ink = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 245, 245, 245))
$mutedBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 163, 163, 163))
$faintBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 110, 110, 110))
$cg.DrawString("Miden", $lightFont, $ink, (New-Object System.Drawing.RectangleF(316, 218, 800, 100)), $fmt)
$cg.DrawString("Roblox, stripped to the metal.", $midFont, $mutedBrush, (New-Object System.Drawing.RectangleF(320, 318, 820, 46)), $fmt)
$cg.DrawString("fuvji.github.io/miden", $smallFont, $faintBrush, (New-Object System.Drawing.RectangleF(322, 378, 700, 34)), $fmt)
$cg.Dispose()
Save-Png $card (Join-Path $root "docs\og.png")
$card.Dispose()
foreach ($o in @($lightFont, $midFont, $smallFont, $ink, $mutedBrush, $faintBrush, $fmt)) { $o.Dispose() }
Write-Host "wrote assets/logo.png, assets/logo-dark.png, assets/miden.ico ($((Get-Item $ico).Length) bytes), docs favicons and docs/og.png"
