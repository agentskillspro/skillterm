# Skillterm installer for Windows
# Usage: irm https://raw.githubusercontent.com/claudeskillspro/skillterm/main/scripts/install.ps1 | iex
# Or: .\install.ps1 [-Version <version>] [-InstallDir <path>] [-Force]

[CmdletBinding()]
param(
    [Parameter(Mandatory = $false)]
    [string]$Version,

    [Parameter(Mandatory = $false)]
    [string]$InstallDir,

    [Parameter(Mandatory = $false)]
    [switch]$Force,

    [Parameter(Mandatory = $false)]
    [switch]$UseCargo,

    [Parameter(Mandatory = $false)]
    [switch]$SkipPathCheck
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'  # Faster downloads

# Configuration
$GithubRepo = "claudeskillspro/skillterm"
$BinaryName = "skillterm.exe"

# Set install directory
if ($InstallDir) {
    $InstallPath = $InstallDir
} elseif ($env:SKILLTERM_INSTALL_DIR) {
    $InstallPath = $env:SKILLTERM_INSTALL_DIR
} else {
    $InstallPath = "$env:LOCALAPPDATA\skillterm\bin"
}

function Write-Info { param($Message) Write-Host "[INFO] $Message" -ForegroundColor Green }
function Write-Warn { param($Message) Write-Host "[WARN] $Message" -ForegroundColor Yellow }
function Write-Err { param($Message) Write-Host "[ERROR] $Message" -ForegroundColor Red }
function Write-Step { param($Message) Write-Host "==> $Message" -ForegroundColor Cyan }

function Get-Architecture {
    $arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    switch ($arch) {
        'X64' { return 'x86_64' }
        'Arm64' { return 'arm64' }
        default {
            Write-Err "Unsupported architecture: $arch"
            exit 1
        }
    }
}

function Get-LatestVersion {
    $url = "https://api.github.com/repos/$GithubRepo/releases/latest"
    try {
        $headers = @{ 'User-Agent' = 'skillterm-installer' }
        $release = Invoke-RestMethod -Uri $url -Headers $headers
        return $release.tag_name
    }
    catch {
        Write-Err "Failed to fetch latest version: $_"
        return $null
    }
}

function Install-ViaCargo {
    Write-Step "Installing via cargo..."

    if (!(Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Err "Cargo not found."
        Write-Host ""
        Write-Host "Install Rust from https://rustup.rs:"
        Write-Host "  winget install Rustlang.Rustup"
        Write-Host "  # Or visit https://rustup.rs"
        Write-Host ""
        Write-Host "Then run this installer again, or install directly:"
        Write-Host "  cargo install skillterm"
        exit 1
    }

    & cargo install skillterm
    if ($LASTEXITCODE -ne 0) {
        Write-Err "cargo install failed"
        exit 1
    }

    Write-Info "Installed via cargo"
}

function Install-Binary {
    param(
        [string]$Version,
        [string]$Arch
    )

    $assetName = "skillterm-windows-$Arch.zip"
    $downloadUrl = "https://github.com/$GithubRepo/releases/download/$Version/$assetName"

    $tempDir = Join-Path $env:TEMP ([System.Guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $tempDir -Force | Out-Null

    $zipPath = Join-Path $tempDir $assetName

    try {
        Write-Step "Downloading $assetName $Version..."
        Write-Host "  From: $downloadUrl"

        $headers = @{ 'User-Agent' = 'skillterm-installer' }
        Invoke-WebRequest -Uri $downloadUrl -OutFile $zipPath -Headers $headers -UseBasicParsing

        Write-Step "Extracting..."
        Expand-Archive -Path $zipPath -DestinationPath $tempDir -Force

        # Create install directory
        if (!(Test-Path $InstallPath)) {
            New-Item -ItemType Directory -Path $InstallPath -Force | Out-Null
        }

        # Find and copy binary
        $binaryPath = Join-Path $tempDir $BinaryName
        if (!(Test-Path $binaryPath)) {
            # Try to find it recursively
            $binaryPath = Get-ChildItem -Path $tempDir -Filter $BinaryName -Recurse |
                          Select-Object -First 1 -ExpandProperty FullName
        }

        if (!$binaryPath -or !(Test-Path $binaryPath)) {
            Write-Err "Binary not found in archive"
            return $false
        }

        Copy-Item -Path $binaryPath -Destination $InstallPath -Force
        Write-Info "Installed to $InstallPath\$BinaryName"
        return $true
    }
    catch {
        Write-Warn "Binary download failed: $_"
        return $false
    }
    finally {
        Remove-Item -Path $tempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Add-ToPath {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')

    if ($userPath -like "*$InstallPath*") {
        return $true
    }

    Write-Host ""
    Write-Warn "$InstallPath is not in your PATH"
    Write-Host ""

    $response = Read-Host "Add to PATH? (Y/n)"
    if ($response -eq '' -or $response -eq 'Y' -or $response -eq 'y') {
        try {
            [Environment]::SetEnvironmentVariable(
                'Path',
                "$userPath;$InstallPath",
                'User'
            )
            $env:Path = "$env:Path;$InstallPath"
            Write-Info "Added to PATH"
            Write-Host "  Note: Restart your terminal for changes to take full effect"
            return $true
        }
        catch {
            Write-Warn "Failed to update PATH: $_"
            Write-Host ""
            Write-Host "Add this directory to your PATH manually:"
            Write-Host "  $InstallPath"
            return $false
        }
    }
    else {
        Write-Host ""
        Write-Host "Add this directory to your PATH manually:"
        Write-Host "  $InstallPath"
        return $false
    }
}

function Show-ShellSetup {
    Write-Host ""
    Write-Host "To enable shell integration, add to your PowerShell profile:"
    Write-Host ""
    Write-Host "  # In `$PROFILE (run: notepad `$PROFILE)"
    Write-Host "  Invoke-Expression (skillterm init powershell | Out-String)"
    Write-Host ""
    Write-Host "For other shells (Git Bash, WSL), see: skillterm init --help"
    Write-Host ""
}

function Show-Banner {
    Write-Host ""
    Write-Host "  +-------------------------------------+" -ForegroundColor Blue
    Write-Host "  |     Skillterm Installer             |" -ForegroundColor Blue
    Write-Host "  |     AI-powered CLI skills           |" -ForegroundColor Blue
    Write-Host "  +-------------------------------------+" -ForegroundColor Blue
    Write-Host ""
}

# Main installation logic
function Install-Skillterm {
    Show-Banner

    # Check if already installed
    if (!$Force -and (Get-Command skillterm -ErrorAction SilentlyContinue)) {
        $currentVersion = & skillterm --version 2>$null | Select-Object -First 1
        Write-Info "skillterm is already installed: $currentVersion"
        Write-Host "Use -Force to reinstall"
        return
    }

    # Force cargo if requested
    if ($UseCargo) {
        Install-ViaCargo
        return
    }

    $arch = Get-Architecture
    Write-Info "Platform: Windows, Architecture: $arch"
    Write-Info "Install directory: $InstallPath"

    # Get version
    $targetVersion = $Version
    if (!$targetVersion) {
        $targetVersion = $env:SKILLTERM_VERSION
    }
    if (!$targetVersion) {
        Write-Step "Fetching latest version..."
        $targetVersion = Get-LatestVersion
        if (!$targetVersion) {
            Write-Warn "Could not determine latest version, falling back to cargo"
            Install-ViaCargo
            return
        }
    }

    Write-Info "Version: $targetVersion"

    # Try binary download first
    $success = Install-Binary -Version $targetVersion -Arch $arch

    if (!$success) {
        Write-Warn "Binary download failed, falling back to cargo"
        Install-ViaCargo
        return
    }

    # Add to PATH
    if (!$SkipPathCheck) {
        Add-ToPath | Out-Null
    }

    # Verify installation
    Write-Host ""
    $binaryFullPath = Join-Path $InstallPath $BinaryName
    if (Test-Path $binaryFullPath) {
        Write-Info "Installation complete!"
        & $binaryFullPath --version
    }
    elseif (Get-Command skillterm -ErrorAction SilentlyContinue) {
        Write-Info "Installation complete!"
        & skillterm --version
    }
    else {
        Write-Warn "Installation may have issues - binary not found"
    }

    Show-ShellSetup
}

# Run installation
Install-Skillterm
