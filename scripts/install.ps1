# skillterm installer for Windows (x86_64).
#
#   irm https://skillterm.agentskillspro.com/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://skillterm.agentskillspro.com/install.ps1))) -Version v0.1.0
#   .\install.ps1 [-Version v0.1.0] [-InstallDir <path>] [-NoModifyPath]
#
# Downloads skillterm-<version>-x86_64-pc-windows-msvc.zip from GitHub
# releases, verifies it against the published .sha256 file (and refuses to
# install on mismatch), and installs skillterm.exe to
# %USERPROFILE%\.local\bin (or $env:SKILLTERM_INSTALL_DIR).

[CmdletBinding()]
param(
    [string]$Version = $env:SKILLTERM_VERSION,
    [string]$InstallDir = $env:SKILLTERM_INSTALL_DIR,
    [switch]$NoModifyPath
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Repo = 'agentskillspro/skillterm'
$Headers = @{ 'User-Agent' = 'skillterm-installer' }

function Write-Step([string]$Message) { Write-Host "==> $Message" -ForegroundColor Green }

function Stop-Install([string]$Message) {
    Write-Host "error: $Message" -ForegroundColor Red
    Write-Host ''
    Write-Host 'You can also build from source with Rust (https://rustup.rs):'
    Write-Host '  cargo install skillterm'
    throw "skillterm install failed: $Message"
}

function Get-Target {
    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
    switch ($arch) {
        'AMD64' { return 'x86_64-pc-windows-msvc' }
        # Windows on Arm runs x64 binaries through emulation.
        'ARM64' { return 'x86_64-pc-windows-msvc' }
        default { Stop-Install "no prebuilt skillterm for Windows $arch" }
    }
}

function Install-Skillterm {
    if (-not $InstallDir) { $InstallDir = Join-Path $HOME '.local\bin' }
    $target = Get-Target

    if (-not $Version) {
        Write-Step 'Looking up the latest release'
        try {
            $Version = (Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $Headers).tag_name
        } catch {
            Stop-Install "could not look up the latest release: $($_.Exception.Message). Pass -Version vX.Y.Z."
        }
    }
    $ver = $Version.TrimStart('v')
    if ($ver -notmatch '^\d+\.\d+\.\d+') { Stop-Install "invalid version '$Version' (expected vX.Y.Z)" }

    $asset = "skillterm-$ver-$target.zip"
    $base = "https://github.com/$Repo/releases/download/v$ver"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("skillterm-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null

    try {
        Write-Step "Downloading skillterm v$ver for $target"
        $zip = Join-Path $tmp $asset
        $sumFile = "$zip.sha256"
        try {
            Invoke-WebRequest -Uri "$base/$asset" -OutFile $zip -Headers $Headers -UseBasicParsing
            Invoke-WebRequest -Uri "$base/$asset.sha256" -OutFile $sumFile -Headers $Headers -UseBasicParsing
        } catch {
            Stop-Install "download failed: $base/$asset ($($_.Exception.Message))"
        }

        $expected = ((Get-Content -Raw $sumFile).Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLowerInvariant()
        if ($expected -notmatch '^[0-9a-f]{64}$' -or $expected -ne $actual) {
            Stop-Install "checksum mismatch for $asset (expected $expected, got $actual). Not installing."
        }
        Write-Step "Checksum verified (sha256 $actual)"

        $extract = Join-Path $tmp 'extract'
        Expand-Archive -Path $zip -DestinationPath $extract -Force
        $exe = Join-Path $extract 'skillterm.exe'
        if (-not (Test-Path $exe)) { Stop-Install "skillterm.exe not found in $asset" }

        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
        $dest = Join-Path $InstallDir 'skillterm.exe'
        Copy-Item -Path $exe -Destination $dest -Force
        Write-Step "Installed $(& $dest --version) to $dest"
    } finally {
        Remove-Item -Recurse -Force -Path $tmp -ErrorAction SilentlyContinue
    }

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $onPath = ($userPath -split ';') -contains $InstallDir -or ($env:Path -split ';') -contains $InstallDir
    if (-not $onPath) {
        if ($NoModifyPath) {
            Write-Host ''
            Write-Host "warning: $InstallDir is not on your PATH. Add it with:" -ForegroundColor Yellow
            Write-Host "  [Environment]::SetEnvironmentVariable('Path', `"$InstallDir;`" + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')"
        } else {
            [Environment]::SetEnvironmentVariable('Path', "$InstallDir;$userPath", 'User')
            $env:Path = "$InstallDir;$env:Path"
            Write-Step "Added $InstallDir to your user PATH (open a new terminal to pick it up)"
        }
    }

    Write-Host ''
    Write-Host 'Next steps:'
    Write-Host '  skillterm doctor                                       # check your LLM and skills folders'
    Write-Host '  Add to $PROFILE: Invoke-Expression (& skillterm init powershell | Out-String)'
}

Install-Skillterm
