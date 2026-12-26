# Draws the Miden logo (a sharp M inside a perfect zero ring, no background) and writes:
#   assets/logo.png            transparent 512 px white logo for the GUI and dark pages
#   assets/logo-dark.png       transparent 512 px dark logo for light pages (README)
#   assets/miden.ico           multi-size icon embedded into every exe
#   docs/favicon.png           browser favicon
#   docs/apple-touch-icon.png  touch icon
#   docs/og.png                1200x630 social preview card
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File tools/make-icon.ps1

Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$white = [System.Drawing.Color]::FromArgb(255, 255, 255, 255)
$ink = [System.Drawing.Color]::FromArgb(255, 17, 17, 17)

function New-MarkBitmap([int]$size, $color = $white) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $u = [single]($size / 64.0)
  # The zero: a full ring. The M: a sharp polyline that reaches toward the ring.
  $ring_w = [single][Math]::Max(4.0 * $u, 1.25)
  $ring = New-Object System.Drawing.Pen($color, $ring_w)
  $g.DrawEllipse($ring, [single](9.5 * $u), [single](9.5 * $u), [single](45.0 * $u), [single](45.0 * $u))
  $ring.Dispose()
  $m_w = [single][Math]::Max(4.9 * $u, 1.45)
  $pen = New-Object System.Drawing.Pen($color, $m_w)
  $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Flat
  $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Flat
  $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Miter
  $pts = @(
    (New-Object System.Drawing.PointF([single](20.5 * $u), [single](42.0 * $u))),
    (New-Object System.Drawing.PointF([single](20.5 * $u), [single](21.5 * $u))),
    (New-Object System.Drawing.PointF([single](32.0 * $u), [single](35.5 * $u))),
    (New-Object System.Drawing.PointF([single](43.5 * $u), [single](21.5 * $u))),
    (New-Object System.Drawing.PointF([single](43.5 * $u), [single](42.0 * $u)))
  )
  $g.DrawLines($pen, [System.Drawing.PointF[]]$pts)
  $pen.Dispose(); $g.Dispose()
  return $bmp
}

function Save-Png($bmp, [string]$path) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

# Transparent logo for the GUI and dark pages, plus a dark one for light pages.
$logo = New-MarkBitmap 512
Save-Png $logo (Join-Path $root "assets\logo.png")
$logo.Dispose()
$dark = New-MarkBitmap 512 $ink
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
$cg.DrawImage($mark, 110, 235, 160, 160)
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
$cg.DrawString("Miden", $lightFont, $ink, (New-Object System.Drawing.RectangleF(300, 218, 800, 100)), $fmt)
$cg.DrawString("Roblox, stripped to the metal.", $midFont, $mutedBrush, (New-Object System.Drawing.RectangleF(304, 318, 820, 46)), $fmt)
$cg.DrawString("fuvji.github.io/miden", $smallFont, $faintBrush, (New-Object System.Drawing.RectangleF(306, 378, 700, 34)), $fmt)
$cg.Dispose()
Save-Png $card (Join-Path $root "docs\og.png")
$card.Dispose()
foreach ($o in @($lightFont, $midFont, $smallFont, $ink, $mutedBrush, $faintBrush, $fmt)) { $o.Dispose() }
Write-Host "wrote assets/logo.png, assets/logo-dark.png, assets/miden.ico ($((Get-Item $ico).Length) bytes), docs favicons and docs/og.png"
