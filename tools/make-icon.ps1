# Draws the Miden app icon and packs it into assets/miden.ico.
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File tools/make-icon.ps1

Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root "assets\miden.ico"
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $out) | Out-Null

function New-RoundedPath([single]$size, [single]$radius) {
  $path = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = [single]($radius * 2)
  $path.AddArc(0, 0, $d, $d, 180, 90)
  $path.AddArc($size - $d, 0, $d, $d, 270, 90)
  $path.AddArc($size - $d, $size - $d, $d, $d, 0, 90)
  $path.AddArc(0, $size - $d, $d, $d, 90, 90)
  $path.CloseFigure()
  return $path
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$payloads = @()

foreach ($s in $sizes) {
  $bmp = New-Object System.Drawing.Bitmap($s, $s, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAlias
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)

  $radius = [single]($s * 0.225)
  $path = New-RoundedPath $s $radius
  $p1 = New-Object System.Drawing.Point(0, 0)
  $p2 = New-Object System.Drawing.Point($s, $s)
  $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush($p1, $p2, [System.Drawing.Color]::FromArgb(255, 18, 18, 18), [System.Drawing.Color]::FromArgb(255, 0, 0, 0))
  $g.FillPath($grad, $path)

  if ($s -ge 32) {
    $w = [single][Math]::Max(1.0, $s / 72.0)
    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(52, 255, 255, 255), $w)
    $g.DrawPath($pen, $path)
    $pen.Dispose()
  }

  $family = if ($s -ge 32) { "Segoe UI Light" } else { "Segoe UI" }
  try {
    $font = New-Object System.Drawing.Font($family, [single]($s * 0.60), [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
  } catch {
    $font = New-Object System.Drawing.Font("Arial", [single]($s * 0.60), [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
  }
  $fmt = New-Object System.Drawing.StringFormat
  $fmt.Alignment = [System.Drawing.StringAlignment]::Center
  $fmt.LineAlignment = [System.Drawing.StringAlignment]::Center
  $fmt.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap
  $rect = New-Object System.Drawing.RectangleF(0, [single]($s * -0.02), [single]$s, [single]($s * 1.0))
  $ink = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 245, 245, 245))
  $g.DrawString("m", $font, $ink, $rect, $fmt)

  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $payloads += ,($ms.ToArray())
  $ms.Dispose(); $ink.Dispose(); $font.Dispose(); $fmt.Dispose(); $grad.Dispose(); $path.Dispose(); $g.Dispose(); $bmp.Dispose()
}

$fs = [System.IO.File]::Create($out)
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
Write-Host "wrote $out ($((Get-Item $out).Length) bytes)"
