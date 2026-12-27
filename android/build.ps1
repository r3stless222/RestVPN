# Requires PowerShell 7.4+, JDK 17, Android SDK 36 and NDK r28c.
param([switch]$Prepare)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Set-Location (Split-Path $PSScriptRoot)
$sdk=if ($env:ANDROID_HOME){$env:ANDROID_HOME}else{"$env:LOCALAPPDATA\Android\Sdk"}
$ndk="$sdk\ndk\28.2.13676358"
$bt="$sdk\build-tools\36.0.0"
$api="$sdk\platforms\android-36\android.jar"
$cache="$PWD\.tools\sbmobile"
$b="$PWD/android/build"
$release="$PWD/release/0.3.0"
$apk="$release/RestVPN-Android-0.3.0.apk"
foreach($p in "$b/assets/licenses","$b/res/drawable","$b/classes","$b/dex",$release,'.tools/sbmobile'){
    [void][IO.Directory]::CreateDirectory($p)
}
if($Prepare){
    if(!(Test-Path .tools/hev)){
        git clone --no-checkout https://github.com/heiher/hev-socks5-tunnel.git .tools/hev
        git -C .tools/hev checkout b6a06542a08ab274074513228b8cb59bb03411eb
        git -C .tools/hev submodule update --init --recursive
    }
    if((git -C .tools/hev rev-parse HEAD) -ne 'b6a06542a08ab274074513228b8cb59bb03411eb'){throw 'Unexpected HEV revision'}
    Push-Location .tools/hev
    try { & "$ndk\ndk-build.cmd" -j6 NDK_PROJECT_PATH=. APP_BUILD_SCRIPT=Android.mk NDK_APPLICATION_MK=Application.mk 'APP_ABI=arm64-v8a x86_64' APP_MODULES=hev-socks5-tunnel }
    finally { Pop-Location }
    # Native executable, referenced from nativeLibraryDir. Build the Android
    # PIE with 16 KiB segment alignment, including support for Reality and QUIC.
    if(!(Test-Path "$cache/source")){
        git clone --branch v1.14.11 --single-branch --depth 1 https://github.com/SagerNet/sing-box.git "$cache/source"
    }
    if((git -C "$cache/source" rev-parse HEAD) -ne 'dd41fd809165ededc39f55d8017713cc7a223b30'){throw 'Unexpected sing-box revision'}
    if(!(Test-Path "$cache/go/bin/go.exe")){
        curl.exe -fsSL --retry 2 -o "$cache/go.zip" https://dl.google.com/go/go1.27.5.windows-amd64.zip
        if((Get-FileHash "$cache/go.zip").Hash -ne 'd32fac0b088b92c35df5c230fd5e8a71f3b68c5196c5c53dd349cbcb989e1847'){throw "Go mismatch"}
        [IO.Compression.ZipFile]::ExtractToDirectory("$cache/go.zip",$cache,$true)
    }
    $env:GOPATH="$cache\gopath"
    $env:GOCACHE="$cache\gocache"
    $env:PATH="$cache\go\bin;$env:PATH"
    $env:CGO_ENABLED='1'
    $env:GOOS='android'
    $env:GOTOOLCHAIN='local'
    rustup target add aarch64-linux-android x86_64-linux-android
}
$llvm="$ndk\toolchains\llvm\prebuilt\windows-x86_64\bin"
foreach($a in 'arm64','amd64'){
    if($a -eq 'arm64'){
        $abi='arm64-v8a';$rust='aarch64'
    }else{
        $abi='x86_64';$rust='x86_64'
    }
    $target="$rust-linux-android"
    $key=$target.ToUpper().Replace("-","_")
    $cc="$llvm\${target}29-clang.cmd"
    Set-Item "env:CARGO_TARGET_${key}_LINKER" $cc
    Set-Item "env:CARGO_TARGET_${key}_RUSTFLAGS" "-C link-arg=-Wl,-z,max-page-size=16384"
    cargo build --locked --release --manifest-path android/parser/Cargo.toml --target $target
    if($Prepare){
        $env:GOARCH=$a
        $env:CC=$cc
        Push-Location "$cache/source"
        try {
            go build -trimpath -buildvcs=false -mod=readonly -tags "with_quic,with_utls,http2legacy,badlinkname,tfogo_checklinkname0" -ldflags "-s -w -checklinkname=0 -X github.com/sagernet/sing-box/constant.Version=1.14.11 -extldflags=-Wl,-z,max-page-size=16384" -o "$cache\box-$env:GOARCH" ./cmd/sing-box
        } finally { Pop-Location }
    }
    $libs="$b/lib/$abi"
    [void][IO.Directory]::CreateDirectory($libs)
    Copy-Item "$cache/box-$a" "$libs/libboxexec.so"
    Copy-Item ".tools/hev/libs/$abi/libhev-socks5-tunnel.so" $libs
    Copy-Item "android/parser/target/$rust-linux-android/release/librestparser.so" $libs
    foreach($part in Get-ChildItem "$libs/*.so"){
        $segments=& "$llvm/llvm-readelf.exe" -l $part.FullName | Select-String '^\s+LOAD\s'
        if(!$segments -or ($segments.Line -notmatch '0x(4000|10000)\s*$')){throw "Not 16 KiB aligned: $part"}
    }
}
Copy-Item android/assets/* "$b/assets" -Recurse -Force
Copy-Item "$cache/source/LICENSE" "$b/assets/licenses/sing-box.txt"
Copy-Item third-party/GPL-3.0.txt "$b/assets/licenses"
foreach($dep in 'src/core','third-part/hev-task-system','third-part/lwip','third-part/yaml','.'){
    $name=if($dep -eq '.'){'hev-socks5-tunnel'}else{Split-Path $dep -Leaf}
    Copy-Item ".tools/hev/$dep/LICENSE" "$b/assets/licenses/$name.txt"
}
foreach($set in 'geoip-ru','geosite-category-ru'){
    $file="src-tauri/binaries/$set.srs"
    if(!(Test-Path $file)){throw 'Run src-tauri/binaries/download-sing-box.ps1 first'}
    Copy-Item $file "$b/assets/"
}
Copy-Item src-tauri/icons/icon.png "$b/res/drawable/icon.png"
Copy-Item android/res/* "$b/res" -Recurse -Force
& "$bt/aapt2.exe" compile --dir "$b/res" -o "$b/res.zip"
& "$bt/aapt2.exe" link -I $api --java "$b/gen" --manifest android/AndroidManifest.xml -o "$b/base.apk" "$b/res.zip"
$source=(Get-ChildItem android/src/*.java).FullName + @("$b/gen/app/restvpn/R.java")
javac -encoding UTF-8 -Xlint:deprecation -Werror --release 11 -classpath $api -d "$b/classes" $source
jar cf "$b/classes.jar" -C "$b/classes" .
& "$bt/d8.bat" --release --min-api 29 --lib $api --output "$b/dex" "$b/classes.jar"
$zip=[IO.Compression.ZipFile]::Open("$b/base.apk",'Update')
try{
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,"$b/dex/classes.dex","classes.dex")
    # Windows aapt2 may emit backslashes in nested asset names. Android's
    # AssetManager only enumerates ZIP entries delimited by forward slashes.
    foreach($asset in Get-ChildItem "$b/assets" -File -Recurse){
        $relative=[IO.Path]::GetRelativePath("$b/assets",$asset.FullName).Replace('\','/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$asset.FullName,"assets/$relative")
    }
    foreach($lib in Get-ChildItem "$b/lib/*/*.so"){
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$lib.FullName,"lib/$($lib.Directory.Name)/$($lib.Name)")
    }
}finally{$zip.Dispose()}
& "$bt/zipalign.exe" -f -P 16 4 "$b/base.apk" "$b/aligned.apk"
$keys="$env:USERPROFILE\.restvpn-signing"
[void][IO.Directory]::CreateDirectory($keys)
$ks="$keys/android.p12"
try{
    if(!(Test-Path $ks)){
        $env:RESTVPN_KS=[Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
        ConvertTo-SecureString $env:RESTVPN_KS -AsPlainText -Force | ConvertFrom-SecureString | Set-Content "$keys/pass.dpapi"
        keytool -genkeypair -keystore $ks -storepass:env RESTVPN_KS -alias restvpn -keyalg RSA -keysize 3072 -validity 12000 -dname 'CN=RestVPN'
    }else{
        $env:RESTVPN_KS=Get-Content "$keys/pass.dpapi" | ConvertTo-SecureString | ConvertFrom-SecureString -AsPlainText
    }
    & "$bt/apksigner.bat" sign --ks $ks --ks-pass env:RESTVPN_KS --v4-signing-enabled false --out $apk "$b/aligned.apk"
}finally{Remove-Item Env:RESTVPN_KS -ErrorAction SilentlyContinue}
& "$bt/apksigner.bat" verify --verbose $apk
"$((Get-FileHash $apk).Hash.ToLower())  $(Split-Path $apk -Leaf)" | Set-Content "$apk.sha256" -Encoding ascii
