<#
.SYNOPSIS
    Zero-Clone Bootstrap Installer for skill-ln (Windows x64).
.DESCRIPTION
    Downloads the release archive and SHA256SUMS.txt from GitHub Releases,
    verifies the SHA256 checksum before extraction, installs skill-ln.exe
    into %LOCALAPPDATA%\skill-ln\bin, adds it to User PATH, syncs ln-kb.db,
    optionally installs embedded agent skills, and runs `skill-ln doctor`.
.EXAMPLE
    irm https://raw.githubusercontent.com/VerginEvil/Skill_LN/main/install.ps1 | iex
.EXAMPLE
    .\install.ps1 -Version v3.0.0 -Agent antigravity
#>
[CmdletBinding()]
param(
    [string]$Version = "latest",
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "skill-ln\bin"),
    [ValidateSet("", "antigravity", "claude", "cursor", "gemini", "standard")]
    [string]$Agent = "",
    [switch]$SkipKbSync
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "VerginEvil/Skill_LN"
$TargetTriple = "x86_64-pc-windows-msvc"

function Resolve-ReleaseTag {
    param([string]$RequestedVersion)
    if ($RequestedVersion -ne "latest") {
        if ($RequestedVersion.StartsWith("v")) { return $RequestedVersion }
        return "v$RequestedVersion"
    }
    $apiUrl = "https://api.github.com/repos/$Repo/releases/latest"
    $headers = @{ "User-Agent" = "skill-ln-installer" }
    $rel = Invoke-RestMethod -Uri $apiUrl -Headers $headers -UseBasicParsing
    if (-not $rel.tag_name) {
        throw "Failed to resolve latest release tag from $apiUrl"
    }
    return [string]$rel.tag_name
}

function Get-ChecksumFromFile {
    param([string]$SumsPath, [string]$AssetName)
    foreach ($line in Get-Content -Path $SumsPath -Encoding UTF8) {
        $trimmed = $line.Trim()
        if (-not $trimmed -or $trimmed.StartsWith("#")) { continue }
        $parts = $trimmed -split "\s+", 2
        if ($parts.Count -lt 2) { continue }
        $hash = $parts[0].Trim().ToLowerInvariant()
        $file = [System.IO.Path]::GetFileName($parts[1].Trim().TrimStart("*"))
        if ($file -ieq $AssetName -and $hash -match "^[0-9a-f]{64}$") {
            return $hash
        }
    }
    return $null
}

$Tag = Resolve-ReleaseTag -RequestedVersion $Version
$ArchiveName = "skill-ln-$Tag-$TargetTriple.zip"
$BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
$ArchiveUrl = "$BaseUrl/$ArchiveName"
$SumsUrl = "$BaseUrl/SHA256SUMS.txt"

$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("skill-ln-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TempDir | Out-Null

try {
    $ArchivePath = Join-Path $TempDir $ArchiveName
    $SumsPath = Join-Path $TempDir "SHA256SUMS.txt"

    Write-Host "==> Downloading $ArchiveName ($Tag)..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri $SumsUrl -OutFile $SumsPath -UseBasicParsing
    Invoke-WebRequest -Uri $ArchiveUrl -OutFile $ArchivePath -UseBasicParsing

    $ExpectedHash = Get-ChecksumFromFile -SumsPath $SumsPath -AssetName $ArchiveName
    if (-not $ExpectedHash) {
        throw "Checksum entry for '$ArchiveName' not found in SHA256SUMS.txt"
    }
    $ActualHash = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualHash -ne $ExpectedHash) {
        throw "SHA256 verification FAILED for $ArchiveName! Expected=$ExpectedHash Actual=$ActualHash"
    }
    Write-Host "[OK] SHA256 verified ($ActualHash)" -ForegroundColor Green

    $ExtractDir = Join-Path $TempDir "unpacked"
    Expand-Archive -Path $ArchivePath -DestinationPath $ExtractDir -Force
    $SourceExe = Join-Path $ExtractDir "skill-ln.exe"
    if (-not (Test-Path $SourceExe)) {
        throw "Archive '$ArchiveName' did not contain skill-ln.exe"
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $DestExe = Join-Path $InstallDir "skill-ln.exe"
    Copy-Item -Path $SourceExe -Destination $DestExe -Force
    Write-Host "[OK] Installed $DestExe" -ForegroundColor Green

    # Idempotently append $InstallDir to User PATH
    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $PathEntries = @()
    if ($UserPath) {
        $PathEntries = $UserPath.Split(";") | Where-Object { $_ -and $_.Trim() -ne "" }
    }
    $NormInstall = $InstallDir.TrimEnd("\")
    $AlreadyInUserPath = $PathEntries | Where-Object { $_.TrimEnd("\") -ieq $NormInstall }
    if (-not $AlreadyInUserPath) {
        $NewUserPath = (($PathEntries + $InstallDir) -join ";")
        [Environment]::SetEnvironmentVariable("Path", $NewUserPath, "User")
        Write-Host "[OK] Added '$InstallDir' to User PATH" -ForegroundColor Green
    }
    if (-not (($env:Path.Split(";") | ForEach-Object { $_.TrimEnd("\") }) -contains $NormInstall)) {
        $env:Path = "$InstallDir;$env:Path"
    }

    if (-not $SkipKbSync) {
        Write-Host "==> Syncing single-file knowledge base (ln-kb.db)..." -ForegroundColor Cyan
        try {
            & $DestExe kb-sync --version $Tag
            if ($LASTEXITCODE -ne 0) { throw "kb-sync exited with $LASTEXITCODE" }
        } catch {
            Write-Warning "Online kb-sync failed ($($_.Exception.Message)). For offline/air-gapped hosts, download ln-kb.db manually and run: skill-ln kb-sync --from-file <path>"
        }
    }

    if ($Agent -ne "") {
        Write-Host "==> Installing embedded skills for agent '$Agent'..." -ForegroundColor Cyan
        & $DestExe skill-install --agent $Agent --global
    } else {
        Write-Host "[INFO] To install lightweight skills for your AI agent, run:" -ForegroundColor Yellow
        Write-Host "       skill-ln skill-install --agent <antigravity|claude|cursor|gemini|standard> --global"
    }

    Write-Host "`n==> Running skill-ln doctor..." -ForegroundColor Cyan
    & $DestExe doctor
}
finally {
    if (Test-Path $TempDir) {
        Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
