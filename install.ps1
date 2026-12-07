$ErrorActionPreference = "Stop"

$Repo = "liwidale/diffread"
$InstallDir = if ($env:DIFFREAD_INSTALL_DIR) {
    $env:DIFFREAD_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA "Programs\diffread"
}

function Add-ToUserPath([string]$Dir) {
    $current = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $current) { $current = "" }
    $parts = $current -split ";" | Where-Object { $_ -ne "" }
    if ($parts -notcontains $Dir) {
        $next = ($parts + $Dir) -join ";"
        [Environment]::SetEnvironmentVariable("Path", $next, "User")
        Write-Host "Added $Dir to user PATH"
    }
    if (($env:PATH -split ";") -notcontains $Dir) {
        $env:PATH = "$Dir;$env:PATH"
    }
}

$version = $env:DIFFREAD_VERSION
if (-not $version) {
    try {
        $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "diffread-installer" }
        $version = $release.tag_name
    } catch {
        $version = $null
    }
}

if (-not $version) {
    if (Get-Command cargo -ErrorAction SilentlyContinue) {
        Write-Host "No prebuilt release found yet. Installing from source via cargo..."
        & cargo install --git "https://github.com/$Repo" --locked
        if ($LASTEXITCODE -ne 0) {
            throw "cargo install failed — verify your Rust toolchain and retry"
        }
        Write-Host "Installed diffread via cargo. Run ``diffread`` to open the interactive menu."
        return
    }
    throw "No published release found and cargo is not installed — install Rust from https://rustup.rs and retry"
}

$archive = "diffread-$version-windows-x64.zip"
$url = "https://github.com/$Repo/releases/download/$version/$archive"
$checksumUrl = "https://github.com/$Repo/releases/download/$version/checksums.txt"

$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("diffread-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

try {
    $zipPath = Join-Path $tmpDir $archive
    Write-Host "Downloading DiffRead $version (windows-x64)..."
    Invoke-WebRequest -Uri $url -OutFile $zipPath -UseBasicParsing

    try {
        $checksumPath = Join-Path $tmpDir "checksums.txt"
        Invoke-WebRequest -Uri $checksumUrl -OutFile $checksumPath -UseBasicParsing
        $line = Get-Content $checksumPath | Where-Object { $_ -match "\s$([regex]::Escape($archive))$" } | Select-Object -First 1
        if ($line) {
            $expected = ($line -split "\s+")[0].ToLowerInvariant()
            $actual = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($expected -ne $actual) {
                throw "SHA-256 verification failed for $archive — aborting install"
            }
        }
    } catch [System.Net.WebException] {
    }

    Expand-Archive -Path $zipPath -DestinationPath $tmpDir -Force
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Copy-Item -Path (Join-Path $tmpDir "diffread.exe") -Destination (Join-Path $InstallDir "diffread.exe") -Force

    Add-ToUserPath $InstallDir
    Write-Host "Installed diffread $version to $(Join-Path $InstallDir 'diffread.exe')"
    Write-Host "Run ``diffread`` to open the interactive control center."
} finally {
    Remove-Item -Path $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
