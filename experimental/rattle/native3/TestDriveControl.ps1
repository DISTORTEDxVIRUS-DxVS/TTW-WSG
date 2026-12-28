$ErrorActionPreference='Stop'
. "$PSScriptRoot/DriveControl.ps1"
function Assert-Limit([int]$Initial,[double]$Busy,[double]$Queue,[int]$Expected) {
    $actual=Get-WsgWriteLimit $Initial $Busy $Queue
    if ($actual -ne $Expected) {throw "Limit $actual instead of $Expected"}
}
Assert-Limit 192 95 0 138
Assert-Limit 192 50 5 138
Assert-Limit 192 85 0 176
Assert-Limit 192 20 2 176
Assert-Limit 192 65 0 192
Assert-Limit 192 20 1 192
Assert-Limit 192 64 0 208
Assert-Limit 48 100 8 48
Assert-Limit 312 0 0 320
$bad=[pscustomobject]@{State=@{Error='';Last=[DateTime]::UtcNow.AddSeconds(-20)};Job=@{State='Running'}}
$caught=$false
try { Assert-WsgMonitor $bad } catch { $caught=$_.Exception.Message.StartsWith('Drive telemetry unavailable') }
if (!$caught) {throw 'Stalled monitor accepted'}
'PASS adaptive thresholds, queue pressure, bounds, stale monitor'
