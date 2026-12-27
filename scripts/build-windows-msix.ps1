# Builds the Microsoft Store package (MSIX) of SiloWhisper from the current commit.
# The Store version has no own updater (SILOWHISPER_STORE / VITE_STORE): the Store updates it.
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows-msix.ps1            # build + pack
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows-msix.ps1 -PackOnly  # pack the last build again
#   ... -TestSign   also signs a copy with a local test certificate, to install it on this computer
# The package for Partner Center stays unsigned: the Store signs it.
param(
  [switch]$PackOnly,
  [switch]$TestSign,
  # Product identity from Partner Center (SiloWhisper -> Product management -> Product identity).
  [string]$IdentityName = "mizycki.Silowhisperr",
  [string]$Publisher = "CN=F1E84D26-76C2-4143-8246-969E8DC563A7",
  [string]$PublisherDisplayName = "mizycki",
  # Must match a name reserved for the app in Partner Center.
  [string]$DisplayName = "Silowhisper"
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "C:\t" }  # MSVC fails on long paths
$release = Join-Path $env:CARGO_TARGET_DIR "release"

# Store version: four numbers, the last one 0 (Store rule). 0.5.2 -> 0.5.2.0
$semver = (Get-Content package.json -Raw | ConvertFrom-Json).version
if ($semver -notmatch '^\d+\.\d+\.\d+$') { throw "package.json version '$semver' is not x.y.z; prereleases do not go to the Store" }
$version = "$semver.0"

if (-not $PackOnly) {
  $env:GGML_NATIVE = "OFF"
  # Same as build-windows-beta.ps1: without /O2 whisper.cpp runs about 10 times slower.
  $env:CMAKE_C_FLAGS_RELEASE = "-MD -O2 -Ob2 -DNDEBUG"
  $env:CMAKE_CXX_FLAGS_RELEASE = $env:CMAKE_C_FLAGS_RELEASE
  $env:SILOWHISPER_STORE = "1"
  $env:VITE_STORE = "1"
  $config = Join-Path $env:TEMP "silowhisper-store.json"
  # No BOM: Tauri cannot parse JSON that starts with one.
  [IO.File]::WriteAllText($config, '{"bundle":{"createUpdaterArtifacts":false}}')
  npm.cmd run tauri -- build --no-bundle --config $config
  if ($LASTEXITCODE -ne 0) { exit 1 }
  Remove-Item Env:SILOWHISPER_STORE, Env:VITE_STORE
  $cache = Get-ChildItem "$release\build\whisper-rs-sys*" -Recurse -Filter CMakeCache.txt |
    Where-Object FullName -like '*\out\build\CMakeCache.txt' | Sort-Object LastWriteTime | Select-Object -Last 1
  if (-not $cache -or -not (Select-String -Path $cache.FullName -Pattern '^CMAKE_CXX_FLAGS_RELEASE:.*O2' -Quiet) -or
      -not (Select-String -Path $cache.FullName -Pattern '^GGML_NATIVE:BOOL=OFF' -Quiet)) {
    throw "whisper.cpp is not built with O2 and GGML_NATIVE=OFF ($($cache.FullName)). Do not use this package."
  }
}

# Package layout: the same files as the NSIS installation.
$layout = Join-Path $env:CARGO_TARGET_DIR "msix\layout"
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Force "$layout\Assets" | Out-Null
foreach ($f in "silowhisper.exe", "ai-transkrypt-llama-server.exe", "ai-transkrypt-diarize.exe",
               "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll") {
  $src = Join-Path $release $f
  if (-not (Test-Path $src)) { throw "missing $src (build first, without -PackOnly)" }
  Copy-Item $src $layout
}
Copy-Item (Join-Path $release "resources") $layout -Recurse
# Packaged apps ignore PATH when looking for DLLs: llama.cpp libraries must sit next to ai-transkrypt-llama-server.exe.
Move-Item "$layout\resources\llama-libs\*" $layout
Remove-Item "$layout\resources\llama-libs"
# silowhisper.exe imports vulkan-1.dll directly, so without it the app does not start. It comes with
# the graphics driver, but a PC without one (a VM, Microsoft Basic Display Adapter) has none. With
# the loader in the package such a PC starts the app: ggml finds no Vulkan device and runs on the CPU.
# The loader next to the exe still finds the installed drivers. Source: the LunarG-signed runtime
# that the Vulkan SDK installs into System32.
$loader = Get-Item "$env:SystemRoot\System32\vulkan-1.dll" -ErrorAction SilentlyContinue
if (-not $loader) { throw "vulkan-1.dll not found in System32: install the Vulkan SDK or Vulkan Runtime" }
$sig = Get-AuthenticodeSignature $loader.FullName
if ($sig.Status -ne "Valid" -or $sig.SignerCertificate.Subject -notmatch 'O="?LunarG, Inc\."?') {
  throw "System32\vulkan-1.dll is not signed by LunarG ($($sig.Status), $($sig.SignerCertificate.Subject))"
}
if ($loader.VersionInfo.FileDescription -ne "Vulkan Loader" -or [version]$loader.VersionInfo.FileVersion -lt [version]"1.2") {
  throw "System32\vulkan-1.dll is not a Vulkan 1.2+ loader ($($loader.VersionInfo.FileDescription) $($loader.VersionInfo.FileVersion))"
}
Copy-Item $loader.FullName $layout
Copy-Item "scripts\msix\THIRD-PARTY-vulkan-loader.txt" $layout
"Vulkan loader: $($loader.VersionInfo.FileVersion)"
foreach ($f in "Square44x44Logo.png", "Square150x150Logo.png", "Square71x71Logo.png", "StoreLogo.png") {
  Copy-Item (Join-Path "src-tauri\icons" $f) "$layout\Assets\"
}

$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$manifest = @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="$(& $esc $IdentityName)" Publisher="$(& $esc $Publisher)" Version="$version" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>$(& $esc $DisplayName)</DisplayName>
    <PublisherDisplayName>$(& $esc $PublisherDisplayName)</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="pl-PL" />
    <Resource Language="en-US" />
    <Resource Language="de-DE" />
  </Resources>
  <Applications>
    <Application Id="SiloWhisper" Executable="silowhisper.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="$(& $esc $DisplayName)"
                          Description="Local AI transcription and meeting notes, offline"
                          BackgroundColor="transparent"
                          Square150x150Logo="Assets\Square150x150Logo.png"
                          Square44x44Logo="Assets\Square44x44Logo.png">
        <uap:DefaultTile Square71x71Logo="Assets\Square71x71Logo.png" />
      </uap:VisualElements>
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
    <DeviceCapability Name="microphone" />
  </Capabilities>
</Package>
"@
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $manifest, (New-Object Text.UTF8Encoding $false))

$kit = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" | Sort-Object FullName | Select-Object -Last 1
if (-not $kit) { throw "makeappx.exe not found: install the Windows 10/11 SDK" }
$out = Join-Path $env:CARGO_TARGET_DIR "msix"
$msix = Join-Path $out "SiloWhisper_${version}_x64.msix"
& $kit.FullName pack /d $layout /p $msix /o
if ($LASTEXITCODE -ne 0) { exit 1 }
"OK (Partner Center, unsigned): $msix"

if ($TestSign) {
  # Local test only: a self-signed certificate with the same Publisher, trusted on this computer.
  $signtool = Join-Path $kit.DirectoryName "signtool.exe"
  $cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $Publisher -and $_.HasPrivateKey } | Select-Object -First 1
  if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type Custom -Subject $Publisher -KeyUsage DigitalSignature -FriendlyName "SiloWhisper MSIX test" `
      -CertStoreLocation Cert:\CurrentUser\My -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
  }
  $cer = Join-Path $out "silowhisper-test.cer"
  Export-Certificate -Cert $cert -FilePath $cer | Out-Null
  $test = Join-Path $out "SiloWhisper_${version}_x64-test.msix"
  Copy-Item $msix $test -Force
  & $signtool sign /fd SHA256 /sha1 $cert.Thumbprint $test
  if ($LASTEXITCODE -ne 0) { exit 1 }
  "OK (test, signed): $test"
  "Trust the test certificate once (administrator PowerShell): Import-Certificate -FilePath '$cer' -CertStoreLocation Cert:\LocalMachine\TrustedPeople"
}
