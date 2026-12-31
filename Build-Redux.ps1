[CmdletBinding()]
param([switch]$Test,[switch]$Package)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    if (!$env:GPUI_FXC_PATH) {
        $fxc=Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
        if ($fxc) { $env:GPUI_FXC_PATH=$fxc.FullName }
    }
    cargo build --release --locked --bin PowerMate --target-dir target
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    if ($Test) {
        cargo test --release --locked --target-dir target
        if ($LASTEXITCODE) { throw 'Tests failed' }
    }
    $null=New-Item -ItemType Directory -Force dist\gpui
    Copy-Item target\release\PowerMate.exe dist\gpui\PowerMate.exe -Force
    if ($Package) {
        Compress-Archive -Path dist\gpui\PowerMate.exe,README.md,docs -DestinationPath dist\powermate-redux-windows-x64.zip -Force
    }
    Write-Host 'Ready: dist\gpui\PowerMate.exe'
} finally { Pop-Location }
