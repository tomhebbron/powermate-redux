#Requires -Version 5.1
[CmdletBinding()]
param([ValidateSet('Status','Backup','CheckRestore')][string]$Action='Status')
$ErrorActionPreference='Stop'
$devices=@(Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -like 'USB\VID_077D&PID_0410\*' })
if ($devices.Count -ne 1) { throw 'Connect exactly one wired 077D:0410 PowerMate.' }
$id=$devices[0].InstanceId
function Read-DeviceField($key) {
    (Get-PnpDeviceProperty -InstanceId $id -KeyName "DEVPKEY_Device_$key").Data
}
$service=Read-DeviceField Service
$inf=Read-DeviceField DriverInfPath
$backup=Join-Path $env:LOCALAPPDATA 'PowerMateRedux\libusbK-backup'
[pscustomobject]@{Device=$devices[0].FriendlyName;Status=$devices[0].Status;Service=$service;Inf=$inf;Backup=$backup}
if($Action -eq 'Status'){return}
if ($Action -eq 'Backup') {
    if($service -ne 'libusbK' -or $inf -notmatch '^oem[0-9]+\.inf$' -or $devices[0].Status -ne 'OK'){
        throw 'Backup requires a working libusbK binding.'
    }
    if(Test-Path $backup){throw 'Existing backup preserved. Use CheckRestore.'}
    $stage="$backup-$([guid]::NewGuid())"
    New-Item -ItemType Directory -Path $stage -Force|Out-Null
    & "$env:SystemRoot\System32\pnputil.exe" /export-driver $inf $stage
    if($LASTEXITCODE){throw "Export failed. Retry from an elevated PowerShell. Incomplete export at $stage"}
    $files=@(Get-ChildItem $stage -Recurse -File)
    $map=@{}
    foreach($f in $files){$map[$f.FullName.Substring($stage.Length+1)]=(Get-FileHash -LiteralPath $f.FullName).Hash}
    if(!($files|Where-Object Extension -eq '.inf') -or !($files|Where-Object Name -eq 'libusbK.sys') -or !($files|Where-Object Extension -eq '.cat')){throw 'Incomplete package'}
    @{Instance=$id;Published=$inf;Hashes=$map}|ConvertTo-Json |Set-Content -Encoding UTF8 "$stage\binding.json"
    Move-Item -LiteralPath $stage -Destination $backup
}
$record=Get-Content -Raw "$backup\binding.json" |ConvertFrom-Json
if($record.Instance -ne $id){throw 'Device instance differs. Reconnect to the original port.'}
$names=@($record.Hashes.psobject.Properties)
if(!$names.Count){throw 'Empty backup manifest'}
foreach($entry in $names){
    if($entry.Name -match '\.\.|:|^[/\\]'){throw 'Unexpected backup path'}
    $file=Join-Path $backup $entry.Name
    if((Get-FileHash -LiteralPath $file).Hash -ne $entry.Value){throw "Backup changed: $file"}
}
$infs=@(Get-ChildItem $backup -Recurse -Filter *.inf)
if($infs.Count -ne 1 -or !(Select-String -LiteralPath $infs[0].FullName -SimpleMatch 'VID_077D&PID_0410' -Quiet)){throw 'Expected one PowerMate INF'}
"Verified $($names.Count) files. Original driver: $($record.Published)"
"Restore in Device Manager using Have Disk: $($infs[0].FullName)"
"File checks do not establish driver trust or guarantee Windows will accept the package."
