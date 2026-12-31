[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$State,
 [string]$Title='Project activity',
 [ValidateSet('task','cleanup','log','audit')][string]$Mode='task',
 [int]$OwnerId=0
)
$ErrorActionPreference='Stop'
$exe=Join-Path $PSScriptRoot 'wsg-progress.exe'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$host.UI.RawUI.WindowTitle="TTW WSG | $Title | PowerShell"
$lastStatus=''
& $exe $Mode $State $Title $OwnerId | ForEach-Object {
    $frame=$_.Split([char]9)
    if($frame.Count -ne 7){return}
    $lastStatus=$frame[1]
    $color=switch($lastStatus){'DONE'{'Green'} 'FAILED'{'Red'} 'STOPPED'{'Yellow'} default{'Cyan'}}
    if(![Console]::IsOutputRedirected){Clear-Host}
    Write-Host ("  TTW WSG    /    {0}" -f $frame[0]) -ForegroundColor Yellow
    Write-Host ("  PowerShell + Rust   |   {0} refresh   |   elapsed {1}   |   {2:T}" -f $frame[6],$frame[2],(Get-Date)) -ForegroundColor DarkCyan
    Write-Host
    Write-Host ("  "+$lastStatus) -ForegroundColor $color
    if($frame[3]){Write-Host ("  "+$frame[3]) -ForegroundColor Green}
    Write-Host ("  "+$frame[4])
    if($frame[5]){Write-Host ("  "+$frame[5]) -ForegroundColor Gray}
    Write-Host
    Write-Host ("  "+$State) -ForegroundColor DarkGray
}
if($LASTEXITCODE){throw "Rust monitor exited with code $LASTEXITCODE"}
if(![Console]::IsOutputRedirected){Start-Sleep -Seconds 10}
