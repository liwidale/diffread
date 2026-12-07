$ErrorActionPreference = "Stop"
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

$Repo = "liwidale/diffread"
$InstallDir = if ($env:DIFFREAD_INSTALL_DIR) {
    $env:DIFFREAD_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA "Programs\diffread"
}

function Broadcast-EnvChange {
    try {
        Add-Type -Namespace DiffReadWin32 -Name Native -MemberDefinition '[DllImport("user32.dll",SetLastError=true,CharSet=CharSet.Auto)]public static extern IntPtr SendMessageTimeout(IntPtr hWnd,uint Msg,UIntPtr wParam,string lParam,uint fuFlags,uint uTimeout,out UIntPtr lpdwResult);' -ErrorAction SilentlyContinue
        $res = [UIntPtr]::Zero
        [DiffReadWin32.Native]::SendMessageTimeout([IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, "Environment", 2, 1000, [ref]$res) | Out-Null
    } catch {}
}

function Add-ToUserPath([string]$Dir) {
    $current = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $current) { $current = "" }
    # Repair any previously glued entry lacking a semicolon before a drive letter.
    $repaired = [regex]::Replace($current, '(?<!^|;|\\\\\?\\)([A-Za-z]:\\)', ';$1')
    $parts = @($repaired -split ";" | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" })
    $normalizedTarget = $Dir.TrimEnd("\")
    $alreadyPresent = $false
    foreach ($p in $parts) {
        if ($p.TrimEnd("\").Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
            $alreadyPresent = $true
            break
        }
    }
    if (-not $alreadyPresent) {
        $parts = @($parts + $Dir)
    }
    $next = ($parts -join ";")
    if ($next -ne $current) {
        [Environment]::SetEnvironmentVariable("Path", $next, "User")
        Broadcast-EnvChange
        Write-Host "Added $Dir to user PATH"
    }
    $sessionParts = @($env:PATH -split ";" | ForEach-Object { $_.Trim().TrimEnd("\") })
    if ($sessionParts -notcontains $normalizedTarget) {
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
            throw "cargo install failed - verify your Rust toolchain and retry"
        }
        Write-Host "Installed diffread via cargo. Run diffread to open the interactive menu."
        return
    }
    throw "No published release found and cargo is not installed - install Rust from https://rustup.rs and retry"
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
                throw "SHA-256 verification failed for $archive - aborting install"
            }
        }
    } catch [System.Net.WebException] {
    }

    $wasProxyRunning = $false
    try {
        $health = Invoke-WebRequest -Uri "http://127.0.0.1:4789/_diffread/health" -UseBasicParsing -TimeoutSec 1
        if ($health.StatusCode -eq 200) { $wasProxyRunning = $true }
    } catch {}

    Expand-Archive -Path $zipPath -DestinationPath $tmpDir -Force
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $destExe = Join-Path $InstallDir "diffread.exe"
    Get-ChildItem -Path $InstallDir -Filter "diffread.exe.old*" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    $oldExe = "$destExe.old." + [System.Guid]::NewGuid().ToString("N").Substring(0, 8)
    if (Test-Path $destExe) {
        try {
            Move-Item -Path $destExe -Destination $oldExe -Force
        } catch {
            Get-Process -Name "diffread" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep -Milliseconds 200
            Remove-Item -Path $destExe -Force -ErrorAction SilentlyContinue
        }
    }
    Copy-Item -Path (Join-Path $tmpDir "diffread.exe") -Destination $destExe -Force
    Get-ChildItem -Path $InstallDir -Filter "diffread.exe.old*" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue

    Add-ToUserPath $InstallDir
    Write-Host "Installed diffread $version to $destExe"

    $resolved = Get-Command diffread -ErrorAction SilentlyContinue
    if ($resolved -and $resolved.Source -and -not $resolved.Source.Equals($destExe, [System.StringComparison]::OrdinalIgnoreCase)) {
        Write-Warning "Another diffread binary exists earlier in PATH: $($resolved.Source). Remove it so $destExe is used."
    }

    try {
        $verOut = & $destExe --version 2>&1
        if ($LASTEXITCODE -ne 0 -or -not $verOut) {
            Write-Warning "diffread.exe was installed, but failed to execute (exit code $LASTEXITCODE)."
        } else {
            Write-Host "Verified: $verOut"
        }
    } catch {
        Write-Warning "diffread.exe was installed, but verification failed: $_"
    }

    if ($wasProxyRunning) {
        try {
            & $destExe service stop 2>$null | Out-Null
            Start-Sleep -Milliseconds 200
            & $destExe service start 2>$null | Out-Null
            Write-Host "Restarted background DiffRead proxy with $version"
        } catch {}
    }
    Write-Host "Run diffread in this window (or open a new terminal) to open the control center."
} finally {
    Remove-Item -Path $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
