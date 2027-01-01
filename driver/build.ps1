# Windows x64 Native Tools prompt with Rust MSVC and Windows SDK.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$wdk = Join-Path $PSScriptRoot 'target\Microsoft.Windows.WDK.x64'
New-Item -Type Directory -Force target\package | Out-Null
if (!(Test-Path "$wdk\c")) {
    nuget install Microsoft.Windows.WDK.x64 -Version 10.0.26100.6584 -Source https://api.nuget.org/v3/index.json -OutputDirectory target -ExcludeVersion -DependencyVersion Ignore
    if ($LASTEXITCODE) { throw 'WDK download failed' }
    $wdk = "$PSScriptRoot\target\Microsoft.Windows.WDK.x64"
}
function Find-KitFile($name,$pattern){
    $item=Get-ChildItem $wdk -Recurse -Filter $name | Where-Object FullName -Match $pattern | Select-Object -First 1
    if(!$item){throw "Missing $name"}
    $item.DirectoryName
}
$km=Find-KitFile 'ntddk.h' 'km'
$wdf=Find-KitFile 'wdf.h' '1\.33'
$lib=Find-KitFile 'ntoskrnl.lib' 'x64'
$kmdf=Find-KitFile 'WdfDriverEntry.lib' '1\.33'
rustc --edition=2021 --test protocol.rs -o target\protocol-tests.exe
if ($LASTEXITCODE) {throw 'test compile'}
.\target\protocol-tests.exe
if ($LASTEXITCODE) {throw 'protocol tests'}
rustc --edition=2021 --crate-type=lib --emit=obj -C panic=abort -C no-redzone=yes -C opt-level=2 driver.rs -o target\driver.obj
if ($LASTEXITCODE) {throw 'Rust compile'}
cl /nologo /c /O2 /kernel /GS /D_AMD64_ /DAMD64 /D_WIN64 /D_WIN32_WINNT=0x0A00 /DNTDDI_VERSION=0x0A00000B /DKMDF_VERSION_MAJOR=1 /DKMDF_VERSION_MINOR=33 /I"$km" /I"$wdf" /I"$km\..\shared" /Fotarget\framework.obj framework.c
if ($LASTEXITCODE) {throw 'WDF compile'}
link /nologo /driver /subsystem:native /machine:x64 /entry:FxDriverEntry /nodefaultlib /dynamicbase /nxcompat /integritycheck /opt:ref /libpath:"$lib" /libpath:"$kmdf" target\driver.obj target\framework.obj WdfDriverEntry.lib WdfLdr.lib ntoskrnl.lib hal.lib BufferOverflowFastFailK.lib /out:target\package\PowerMateRedux.sys
if ($LASTEXITCODE) {throw 'driver link'}
Copy-Item PowerMateRedux.inf target\package -Force
dumpbin /imports target\package\PowerMateRedux.sys
$verifier=Find-KitFile 'InfVerif.exe' 'x64'
& "$verifier\InfVerif.exe" /w target\package\PowerMateRedux.inf
if ($LASTEXITCODE) {throw 'INF validation failed'}
$cat=Find-KitFile 'Inf2Cat.exe' 'x86|x64'
& "$cat\Inf2Cat.exe" "/driver:$PSScriptRoot\target\package" /os:10_NI_X64
if ($LASTEXITCODE) {throw 'Catalog generation failed'}
