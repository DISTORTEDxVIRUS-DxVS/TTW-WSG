function Set-TtwProgress {
    param([Parameter(Mandatory)]$Run,[Parameter(Mandatory)][string]$Message,
          [long]$Completed=0,[long]$Total=0,[string]$Unit='steps',[string]$Tail='',
          [ValidateSet('RUNNING','DONE','FAILED','PAUSED')][string]$Status='RUNNING')
    if($Status -ne 'RUNNING' -and !$Total){
        $Total=$Run.Total
        $Completed=if($Status -eq 'DONE'){$Total}else{$Run.Completed}
        $Unit=$Run.Unit
    }
    $Run.Completed=$Completed
    $Run.Total=$Total
    $Run.Unit=$Unit
    $record=@($Status,$Completed,$Total,$Unit,$Message,$Tail) | ForEach-Object {([string]$_ -replace '[\x00-\x1f|]',' ').Trim()}
    try {
        Add-Content -LiteralPath $Run.State -Value ($record -join '|') -Encoding utf8 -ErrorAction Stop
    } catch {Write-Warning "Progress update skipped. $($_.Exception.Message)"}
}
function Start-TtwProgress {
    param([Parameter(Mandatory)][string]$Title,[Parameter(Mandatory)][string]$Report)
    $viewer="$PSScriptRoot\Show-Progress.ps1"
    if(!(Test-Path -LiteralPath "$PSScriptRoot\wsg-progress.exe" -PathType Leaf)){
        throw 'Build the dashboard first using Build.cmd.'
    }
    $path=Join-Path $Report ("TTW-WSG-{0}.status" -f [guid]::NewGuid().ToString('N'))
    $run=[pscustomobject]@{Report=$Report;State=$path;WindowId=0;Completed=0L;Total=0L;Unit='steps'}
    Set-TtwProgress $run 'Starting'
    $name=$Title -replace '[^a-zA-Z0-9 _().+-]',' '
    $opts=@('-NoProfile','-STA','-File',('"'+$viewer+'"'),'-State',('"'+$path+'"'),'-Title',('"'+$name+'"'),'-OwnerId',$PID)
    $style=if($env:TTW_WSG_MONITOR -eq 'console'){'Normal'}else{'Hidden'}
    $window=Start-Process -FilePath "$PSHOME\pwsh.exe" -ArgumentList $opts -WindowStyle $style -WorkingDirectory $PSScriptRoot -PassThru
    $run.WindowId=$window.Id
    return $run
}
