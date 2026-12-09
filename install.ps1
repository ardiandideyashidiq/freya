$ErrorActionPreference = "Stop"

$Repo = if ($env:FREYA_REPO) { $env:FREYA_REPO } else { "ardiandideyashidiq/freya" }
$InstallDir = if ($env:FREYA_INSTALL_DIR) { $env:FREYA_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "freya\bin" }
$Archive = "freya-windows-x86_64.zip"

if ($env:FREYA_VERSION) {
    $BaseUrl = "https://github.com/$Repo/releases/download/$($env:FREYA_VERSION)"
} else {
    $LatestUrl = "https://github.com/$Repo/releases/latest/download/$Archive"
    try {
        Invoke-WebRequest -Uri $LatestUrl -Method Head -UseBasicParsing | Out-Null
        $BaseUrl = "https://github.com/$Repo/releases/latest/download"
    } catch {
        $BaseUrl = "https://github.com/$Repo/releases/download/nightly"
    }
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("freya-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ZipPath = Join-Path $TmpDir $Archive
    Write-Host "Downloading $Archive from $BaseUrl..."
    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ZipPath -UseBasicParsing

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Expand-Archive -Path $ZipPath -DestinationPath $TmpDir -Force
    Copy-Item (Join-Path $TmpDir "freya.exe") (Join-Path $InstallDir "freya.exe") -Force
    Write-Host "Installed freya to $(Join-Path $InstallDir 'freya.exe')"

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($UserPath -notlike "*$InstallDir*") {
        $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
        [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        Write-Host "Added $InstallDir to user PATH (restart your terminal to pick it up)."
    }

    if ($env:FREYA_NO_SETUP -ne "1") {
        & (Join-Path $InstallDir "freya.exe") setup
    }
} finally {
    Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
