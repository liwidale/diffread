$ErrorActionPreference = "Stop"

$InstallDir = if ($env:DIFFREAD_INSTALL_DIR) {
    $env:DIFFREAD_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA "Programs\diffread"
}
$DataDir = Join-Path $env:USERPROFILE ".diffread"

function Find-DiffReadBinary {
    $cmd = Get-Command diffread -ErrorAction SilentlyContinue
    if ($cmd -and (Test-Path $cmd.Source)) {
        return $cmd.Source
    }
    $candidates = @(
        (Join-Path $InstallDir "diffread.exe"),
        (Join-Path $env:USERPROFILE ".local\bin\diffread.exe"),
        (Join-Path $env:USERPROFILE ".cargo\bin\diffread.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) {
            return $c
        }
    }
    return $null
}

function Remove-FromUserPath([string]$Dir) {
    $current = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $current) { return }
    $parts = $current -split ";" | Where-Object { $_ -ne "" -and $_.TrimEnd("\") -ne $Dir.TrimEnd("\") }
    $next = $parts -join ";"
    if ($next -ne $current) {
        [Environment]::SetEnvironmentVariable("Path", $next, "User")
        Write-Host "Removed $Dir from user PATH"
    }
}

$bin = Find-DiffReadBinary
if ($bin) {
    Write-Host "Reverting agent integrations..."
    try { & $bin setup --all --uninstall --desktop-env --non-interactive | Out-Null } catch {}
    Write-Host "Stopping and removing background service..."
    try { & $bin service uninstall | Out-Null } catch {}
}

Get-Process -Name "diffread" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 150

try {
    & reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "DiffReadProxy" /f 2>$null | Out-Null
} catch {}

$managedEnvKeys = @(
    "ANTHROPIC_BASE_URL",
    "OPENAI_BASE_URL",
    "GOOGLE_GEMINI_BASE_URL",
    "XAI_BASE_URL",
    "DEEPSEEK_BASE_URL",
    "MOONSHOT_BASE_URL",
    "KIMI_BASE_URL",
    "ZAI_BASE_URL",
    "OPENROUTER_BASE_URL"
)
foreach ($key in $managedEnvKeys) {
    $val = [Environment]::GetEnvironmentVariable($key, "User")
    if ($val -and ($val -match "127\.0\.0\.1|localhost")) {
        [Environment]::SetEnvironmentVariable($key, $null, "User")
    }
}

$binTargets = @(
    (Join-Path $InstallDir "diffread.exe"),
    (Join-Path $env:USERPROFILE ".local\bin\diffread.exe"),
    (Join-Path $env:USERPROFILE ".cargo\bin\diffread.exe")
) | Select-Object -Unique

$removed = 0
foreach ($target in $binTargets) {
    if (Test-Path $target) {
        Remove-Item -Path $target -Force -ErrorAction SilentlyContinue
        Write-Host "Removed $target"
        $removed++
    }
}

if (Test-Path $InstallDir) {
    $remaining = Get-ChildItem -Path $InstallDir -ErrorAction SilentlyContinue
    if (-not $remaining) {
        Remove-Item -Path $InstallDir -Force -ErrorAction SilentlyContinue
    }
}
Remove-FromUserPath $InstallDir

if (Test-Path $DataDir) {
    Remove-Item -Path $DataDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "Removed $DataDir"
}

if ($removed -eq 0 -and -not $bin) {
    Write-Host "DiffRead was not installed. Cleaned any remaining local state."
} else {
    Write-Host "DiffRead has been completely removed."
}
