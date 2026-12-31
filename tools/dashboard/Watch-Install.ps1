# Monitor a verified CLI installation. Read the log without controlling Setup.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$LogPath,
    [Parameter(Mandatory)][ValidateSet('SALVO','WSG')][string]$Profile,
    [ValidateRange(1,2147483647)][int]$InstallerId
)
$ErrorActionPreference='Stop'
. "$PSScriptRoot\Progress.ps1"
. "$PSScriptRoot\Install-State.ps1"

$log=Get-Item -LiteralPath $LogPath
if($log.PSIsContainer){throw 'Supply the redirected installer stdout file.'}
$process=if($InstallerId){Get-Process -Id $InstallerId -ErrorAction SilentlyContinue}
$run=Start-TtwProgress -Title "$Profile deployment" -Report $log.DirectoryName
$install=New-TtwInstallState $Profile
$result='PAUSED'
$message='Monitor interrupted'
try {
    while($process -and !$process.HasExited){
        Update-TtwInstallProgress $install $run $log.FullName
        Start-Sleep -Seconds 1
    }
    Update-TtwInstallProgress $install $run $log.FullName -Final
    if($install.Phase -notlike 'Installed TTW WSG*' -or $install.Verified.Count -ne $install.Total){
        throw 'Incomplete install log. Check the selected profile, --verify option and Setup output.'
    }
    $message=$install.Phase
    $result='DONE'
} catch {
    $result='FAILED'
    $message=$_.Exception.Message
    throw
} finally {
    Set-TtwProgress $run $message -Status $result
    Write-Host "Dashboard log $($run.State)"
}
