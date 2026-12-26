param(
    [string] $Destination = $PSScriptRoot
)

# Works in Windows PowerShell 5.1 and PowerShell 7. Run with the VPN stopped.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.IO.Compression.FileSystem

$headers = @{ 'User-Agent' = 'Tauri-VPN-Installer'; Accept = 'application/vnd.github+json' }
$release = Invoke-RestMethod -Headers $headers -Uri 'https://api.github.com/repos/SagerNet/sing-box/releases/latest'
$version = $release.tag_name
if ($version -notmatch '^v\d+\.\d+\.\d+$' -or $release.prerelease -or $release.draft) {
    throw 'Expected a stable sing-box release.'
}
$package = "sing-box-$($version.Substring(1))-windows-amd64"
$assets = @($release.assets | Where-Object name -EQ "$package.zip")
if ($assets.Count -ne 1 -or $assets[0].digest -notmatch '^sha256:[0-9a-f]{64}$') {
    throw 'The Windows x64 archive or its GitHub SHA-256 digest is missing.'
}

$directory = [IO.Directory]::CreateDirectory($Destination).FullName
$prefix = Join-Path $directory ([guid]::NewGuid().ToString('N'))
$zip = "$prefix.zip"
$rules = [ordered]@{
    'geoip-ru.srs' = 'sing-geoip'
    'geosite-category-ru.srs' = 'sing-geosite'
}
$files = @('sing-box.exe', 'sing-box.LICENSE') + @($rules.Keys)
try {
    Write-Output "Downloading sing-box $version for Windows x64 ..."
    $uri = "https://github.com/SagerNet/sing-box/releases/download/$version/$package.zip"
    Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile $zip
    if ("sha256:$((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash)" -ne $assets[0].digest) {
        throw 'SHA-256 mismatch. No files have been installed.'
    }

    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        # Extract only the required entries. No paths from the ZIP are used for writes.
        [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry("$package/sing-box.exe"), "$prefix.sing-box.exe")
        [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry("$package/LICENSE"), "$prefix.sing-box.LICENSE")
    } finally {
        $archive.Dispose()
    }

    foreach ($entry in $rules.GetEnumerator()) {
        $name = $entry.Key
        $uri = "https://raw.githubusercontent.com/SagerNet/$($entry.Value)/rule-set/$name"
        Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile "$prefix.$name"
        & "$prefix.sing-box.exe" rule-set decompile "$prefix.$name" -o NUL
        if ($LASTEXITCODE -ne 0) { throw "Invalid rule set: $name" }
    }
    foreach ($name in $files) {
        Move-Item -LiteralPath "$prefix.$name" -Destination (Join-Path $directory $name) -Force
    }
    Write-Output "Installed sing-box $version and RU GeoIP / GeoSite in $directory."
} finally {
    foreach ($name in ($files + 'zip')) {
        if (Test-Path -LiteralPath "$prefix.$name") { Remove-Item -LiteralPath "$prefix.$name" }
    }
}
