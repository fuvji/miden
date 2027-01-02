# Miden Setup for Windows.
#   irm https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.ps1 | iex
# Downloads the latest Miden-Setup.exe and runs Setup silently. Setup installs
# for this user only, in %LOCALAPPDATA%\Programs\Miden, with Desktop and Start
# Menu shortcuts (Miden, Uninstall Miden), an Apps & Features entry, and Miden
# as the default roblox-player link handler. Roblox Player is installed when it
# is missing; an existing Roblox install is reused as it is. Then it prepares
# Roblox at once: when a game is running, the Windows tweaks go in live and the
# file cleanup and locks finish when Roblox closes. Then it opens Miden.
# -SetupPath runs a local Miden-Setup.exe instead of downloading it.

param(
    [string]$SetupPath = ''
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$url = 'https://github.com/fuvji/Miden/releases/latest/download/Miden-Setup.exe'
$tmp = Join-Path $env:TEMP ('miden-setup-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null

try {
    $setup = Join-Path $tmp 'Miden-Setup.exe'
    if ($SetupPath -ne '') {
        Write-Host 'Installing Miden from a local setup...'
        Copy-Item -LiteralPath $SetupPath -Destination $setup -Force
    } else {
        Write-Host 'Downloading Miden Setup...'
        try {
            Invoke-WebRequest -Uri $url -OutFile $setup -UseBasicParsing
        } catch {
            # Windows PowerShell 5.1 needs TLS 1.2 on older builds.
            [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072
            Invoke-WebRequest -Uri $url -OutFile $setup -UseBasicParsing
        }
    }

    if (-not (Test-Path -LiteralPath $setup)) {
        throw 'Miden-Setup.exe is missing.'
    }
    Get-Item -LiteralPath $setup | Unblock-File

    Write-Host 'Installing Miden (approve the administrator prompt if Windows asks)...'
    $proc = Start-Process -FilePath $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Verb RunAs -Wait -PassThru
    if ($proc.ExitCode -ne 0) {
        throw "Miden Setup failed with exit code $($proc.ExitCode)."
    }

    $app = Join-Path $env:LOCALAPPDATA 'Programs\Miden\Miden.exe'
    if (-not (Test-Path -LiteralPath $app)) {
        throw 'Miden was not installed to your user folder.'
    }

    Write-Host 'Miden is installed. Opening it now...'
    Start-Process -FilePath $app
} finally {
    Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
