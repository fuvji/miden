# Miden Setup for Windows.
#   irm https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.ps1 | iex
# Downloads the latest release and runs Miden Setup. Setup installs for this
# user only, in %LOCALAPPDATA%\Programs\Miden, with Start Menu and Desktop
# shortcuts (Miden, Uninstall Miden), an Apps & Features entry, and Miden as
# the default roblox-player link handler. Roblox Player is installed when it
# is missing; an existing Roblox install is reused as it is. Then it optimizes
# and locks Roblox, or waits until Roblox closes when a game is running.
# -ZipPath installs a local miden-windows-x64.zip instead of downloading it.

param(
    [string]$ZipPath = ''
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$url = 'https://github.com/fuvji/Miden/releases/latest/download/miden-windows-x64.zip'
$tmp = Join-Path $env:TEMP ('miden-setup-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null

try {
    $zip = Join-Path $tmp 'miden-windows-x64.zip'
    if ($ZipPath -ne '') {
        Write-Host 'Installing Miden from a local package...'
        Copy-Item -LiteralPath $ZipPath -Destination $zip -Force
    } else {
        Write-Host 'Downloading Miden...'
        try {
            Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
        } catch {
            # Windows PowerShell 5.1 needs TLS 1.2 on older builds.
            [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072
            Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
        }
    }

    Expand-Archive -Path $zip -DestinationPath $tmp -Force
    Get-ChildItem -Path $tmp -Filter '*.exe' | Unblock-File

    $setup = Join-Path $tmp 'Miden.exe'
    if (-not (Test-Path $setup)) {
        throw 'Miden.exe is missing from the downloaded archive.'
    }

    Write-Host 'Installing Miden (approve the administrator prompt if Windows asks)...'
    $proc = Start-Process -FilePath $setup -ArgumentList '--install', '--no-launch' -Wait -PassThru
    if ($proc.ExitCode -ne 0) {
        throw "Miden setup failed with exit code $($proc.ExitCode)."
    }

    $app = Join-Path $env:LOCALAPPDATA 'Programs\Miden\Miden.exe'
    if (-not (Test-Path $app)) {
        throw 'Miden was not installed to your user folder.'
    }

    Write-Host 'Miden is installed. Opening it now...'
    Start-Process -FilePath $app
} finally {
    Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
