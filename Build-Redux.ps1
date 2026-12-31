[CmdletBinding()]
param([switch]$Test,[switch]$Package)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $csc = "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
    if (!(Test-Path $csc)) { throw 'The x64 .NET Framework compiler is required.' }
    if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust stable x64 and reopen PowerShell.' }
    $hostInfo = rustc -vV
    if (!($hostInfo -match '^host: x86_64-pc-windows-(gnu|msvc)$')) { throw 'Use a Windows x64 Rust host.' }
    if ($Test) {
        cargo test --locked --offline
        if ($LASTEXITCODE) { throw 'Rust tests failed' }
    }
    cargo build --lib --release --locked --offline --target-dir target
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    $out = New-Item -ItemType Directory -Force -Path dist
    Copy-Item target\release\powermate_core.dll $out.FullName -Force
    $sources = (Get-ChildItem src\windows\*.cs).FullName
    & $csc /nologo /platform:x64 /target:winexe /optimize+ /win32icon:src\windows\PowerMate.ico /out:dist\PowerMate.exe $sources
    if ($LASTEXITCODE) { throw 'Windows build failed' }
    if ($Test) {
        & $csc /nologo /platform:x64 /main:Tests /out:dist\DesktopTests.exe $sources tests\DesktopTests.cs
        if ($LASTEXITCODE) { throw 'Could not compile integration tests' }
        & .\dist\DesktopTests.exe
        if ($LASTEXITCODE) { throw 'Desktop tests failed' }
    }
    if ($Package) {
        Compress-Archive -Path dist\PowerMate.exe,dist\powermate_core.dll,README.md,docs\drivers.md -DestinationPath dist\powermate-redux-windows-x64.zip -Force
    }
    Write-Host 'Ready: dist\PowerMate.exe'
} finally { Pop-Location }
