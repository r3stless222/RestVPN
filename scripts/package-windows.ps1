# Package only named inputs. Never capture the local profile or entire target directory.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Split-Path -Parent $PSScriptRoot
$files = [ordered]@{
    'RestVPN.exe' = 'target/release/RestVPN.exe'
    'README.md' = 'README.md'
    'RestVPN-preview.png' = 'RestVPN-preview.png'
    'binaries/sing-box.exe' = 'target/release/binaries/sing-box.exe'
    'binaries/sing-box.LICENSE' = 'target/release/binaries/sing-box.LICENSE'
    'binaries/geoip-ru.srs' = 'target/release/binaries/geoip-ru.srs'
    'binaries/geosite-category-ru.srs' = 'target/release/binaries/geosite-category-ru.srs'
    'binaries/download-sing-box.ps1' = 'src-tauri/binaries/download-sing-box.ps1'
    'licenses/GPL-3.0.txt' = 'third-party/GPL-3.0.txt'
    'licenses/Manrope.txt' = 'node_modules/@fontsource-variable/manrope/LICENSE'
    'licenses/Tauri-API.txt' = 'node_modules/@tauri-apps/api/LICENSE-MIT'
}
foreach ($lib in 'flag-icons','lucide-react','react','react-dom','scheduler','tailwindcss') {
    $files["licenses/$lib.txt"] = "node_modules/$lib/LICENSE"
}
$path = Join-Path $root 'RestVPN-Windows-x64.zip'
$temp = Join-Path $root ("target/" + [guid]::NewGuid().ToString('N') + '.zip')
$zip = [IO.Compression.ZipFile]::Open($temp, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($item in $files.GetEnumerator()) {
        $source = Join-Path $root $item.Value
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $source, "RestVPN/" + $item.Key)
    }
    $version = @(& (Join-Path $root $files['binaries/sing-box.exe']) version)[0]
    if ($LASTEXITCODE -ne 0) { throw 'Could not read the sing-box version' }
    if ($version -notmatch '^sing-box version (\d+\.\d+\.\d+)$') { throw 'Unknown sing-box version' }
    $sourceLink = "https://github.com/SagerNet/sing-box/tree/v" + $Matches[1]
    $writer = [IO.StreamWriter]::new($zip.CreateEntry('RestVPN/licenses/sing-box-source.txt').Open())
    try { $writer.WriteLine("$version (unmodified Windows amd64 release) - $sourceLink") }
    finally { $writer.Dispose() }
} finally {
    $zip.Dispose()
}
Move-Item -LiteralPath $temp -Destination $path -Force
$hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  RestVPN-Windows-x64.zip" | Set-Content -LiteralPath "$path.sha256" -Encoding ascii
Write-Output "Built $path"
