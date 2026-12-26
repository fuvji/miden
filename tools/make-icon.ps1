# Draws the Miden logo (a clean rounded M, no background) and writes:
#   assets/logo.png            transparent 512 px white logo for the GUI and dark pages
#   assets/logo-dark.png       transparent 512 px dark logo for light pages (README)
#   assets/miden.ico           multi-size icon embedded into every exe
#   docs/favicon.png           browser favicon
#   docs/apple-touch-icon.png  touch icon
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File tools/make-icon.ps1

Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$white = [System.Drawing.Color]::FromArgb(255, 255, 255, 255)

function New-MarkBitmap([int]$size, $color = $white) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $u = [single]($size / 64.0)
  $stroke = [single][Math]::Max(7.5 * $u, 1.9)
  $pen = New-Object System.Drawing.Pen($color, $stroke)
  $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
  $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
  $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
  $pts = @(
    (New-Object System.Drawing.PointF([single](14.5 * $u), [single](47.0 * $u))),
    (New-Object System.Drawing.PointF([single](14.5 * $u), [single](17.0 * $u))),
    (New-Object System.Drawing.PointF([single](32.0 * $u), [single](36.5 * $u))),
    (New-Object System.Drawing.PointF([single](49.5 * $u), [single](17.0 * $u))),
    (New-Object System.Drawing.PointF([single](49.5 * $u), [single](47.0 * $u)))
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
$dark = New-MarkBitmap 512 ([System.Drawing.Color]::FromArgb(255, 17, 17, 17))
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
Write-Host "wrote assets/logo.png, assets/logo-dark.png, assets/miden.ico ($((Get-Item $ico).Length) bytes), docs favicons"
