# Draws the Miden mark: the Greek letter Mu inside a perfect zero.
# Miden comes from the Greek μηδέν ("nothing, zero"), the word in the Delphic
# maxim ΜΗΔΕΝ ΑΓΑΝ carved on the Temple of Apollo. One geometric monogram,
# monochrome so it stays crisp from 16 px to the social card.
# Geometry is shared with draw_mark in crates/miden-app/src/ui.rs,
# docs/logo.svg and docs/favicon.svg: keep the four in sync.
# Writes:
#   assets/logo.png            transparent 256 px light mark for dark surfaces
#   assets/logo-dark.png       transparent 256 px ink mark for light surfaces (README)
#   assets/miden.ico           multi-size app tile embedded into every exe
#   docs/favicon.png           browser favicon (app tile)
#   docs/apple-touch-icon.png  touch icon (app tile)
#   docs/og.png                1200x630 social preview card
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File tools/make-icon.ps1

Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot

function New-MarkBitmap([int]$size, [bool]$darkMode = $false) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $u = [single]($size / 64.0)

  $ink = if ($darkMode) { 17 } else { 243 }
  $color = [System.Drawing.Color]::FromArgb(255, $ink, $ink, $ink)

  # Optical sizing: tiny icons get a touch more weight so ring and Mu stay crisp.
  if ($size -le 24) {
    $ringR = 24.9; $ringW = 5.9
    $xa = 19.9; $xb = 44.1; $top = 18.1; $bottom = 45.9; $thick = 6.3
  } else {
    $ringR = 25.2; $ringW = 5.0
    $xa = 19.7; $xb = 44.3; $top = 17.9; $bottom = 46.1; $thick = 5.6
  }
  $cx = 32.0

  # Perfect zero: a ring with the same weight as the letter.
  $pen = New-Object System.Drawing.Pen($color, ([single]($ringW * $u)))
  $g.DrawEllipse($pen, [single](($cx - $ringR) * $u), [single](($cx - $ringR) * $u), [single](2 * $ringR * $u), [single](2 * $ringR * $u))
  $pen.Dispose()

  # Greek Mu: two stems and two diagonals. Flat tops, vertex on the baseline.
  $brush = New-Object System.Drawing.SolidBrush($color)
  function Fill-Band([single]$x1, [single]$y1, [single]$x2, [single]$y2) {
    $half = [single]($thick / 2.0)
    $pts = [System.Drawing.PointF[]]@(
      (New-Object System.Drawing.PointF([single](($x1 - $half) * $u), [single]($y1 * $u))),
      (New-Object System.Drawing.PointF([single](($x1 + $half) * $u), [single]($y1 * $u))),
      (New-Object System.Drawing.PointF([single](($x2 + $half) * $u), [single]($y2 * $u))),
      (New-Object System.Drawing.PointF([single](($x2 - $half) * $u), [single]($y2 * $u)))
    )
    $g.FillPolygon($brush, $pts)
  }
  Fill-Band $xa $top $xa $bottom
  Fill-Band $xb $top $xb $bottom
  Fill-Band $xa $top $cx $bottom
  Fill-Band $xb $top $cx $bottom
  $brush.Dispose()
  $g.Dispose()
  return $bmp
}

# App tile: the light mark on a pure black rounded square, so the icon reads on
# light and dark taskbars, tabs and home screens.
function New-TileBitmap([int]$size) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.Clear([System.Drawing.Color]::Transparent)
  $r = [single]($size * 0.22)
  $d = [single]($r * 2.0)
  $path = New-Object System.Drawing.Drawing2D.GraphicsPath
  $path.AddArc(0, 0, $d, $d, 180, 90)
  $path.AddArc([single]($size - $d), 0, $d, $d, 270, 90)
  $path.AddArc([single]($size - $d), [single]($size - $d), $d, $d, 0, 90)
  $path.AddArc(0, [single]($size - $d), $d, $d, 90, 90)
  $path.CloseFigure()
  $bg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 6, 6, 6))
  $g.FillPath($bg, $path)
  $bg.Dispose(); $path.Dispose()

  $markSize = [int][Math]::Round($size * 0.68)
  $mark = New-MarkBitmap $markSize
  $off = [single](($size - $markSize) / 2.0)
  $g.DrawImage($mark, $off, $off, [single]$markSize, [single]$markSize)
  $mark.Dispose()
  $g.Dispose()
  return $bmp
}

function Save-Png($bmp, [string]$path) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

# Transparent logo for the GUI and dark pages, plus an ink one for light pages.
$logo = New-MarkBitmap 256
Save-Png $logo (Join-Path $root "assets\logo.png")
$logo.Dispose()
$dark = New-MarkBitmap 256 $true
Save-Png $dark (Join-Path $root "assets\logo-dark.png")
$dark.Dispose()

# Icons: black rounded tile with the mark.
Save-Png (New-TileBitmap 64) (Join-Path $root "docs\favicon.png")
Save-Png (New-TileBitmap 180) (Join-Path $root "docs\apple-touch-icon.png")

# The app draws its mark as vectors from the same geometry in ui.rs. Keep the
# icon set lean: every extra entry is embedded into every Miden exe.
$sizes = @(16, 20, 24, 32, 48, 64, 256)
$payloads = @()
foreach ($s in $sizes) {
  $bmp = New-TileBitmap $s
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
$cg.DrawString("fuvji.github.io/miden  /  by @epufk", $smallFont, $faintBrush, (New-Object System.Drawing.RectangleF(322, 378, 760, 34)), $fmt)
$cg.Dispose()
Save-Png $card (Join-Path $root "docs\og.png")
$card.Dispose()
foreach ($o in @($lightFont, $midFont, $smallFont, $ink, $mutedBrush, $faintBrush, $fmt)) { $o.Dispose() }
Write-Host "wrote assets/logo.png, assets/logo-dark.png, assets/miden.ico ($((Get-Item $ico).Length) bytes), docs favicons and docs/og.png"
