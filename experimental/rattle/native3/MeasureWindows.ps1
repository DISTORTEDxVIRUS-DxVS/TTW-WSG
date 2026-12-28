# One controlled trial. The caller supplies fresh paths and manages output retention.
param(
    [Parameter(Mandatory)][ValidateSet('rust','adaptive')][string]$Engine,
    [string]$Plans,
    [Parameter(Mandatory)][string]$Base,
    [Parameter(Mandatory)][string]$Salvo,
    [Parameter(Mandatory)][string]$Destination,
    [Parameter(Mandatory)][string]$Results,
    [string]$LinuxBinary,
    [string]$LinuxHashes,
    [string]$RustTest,
    [string]$LiveFile,
    [int]$RecoverySeconds=300,
    [int]$QuietSeconds=30,
    [ValidateRange(1,2147483647)][int]$ExpectedFiles=206628
)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/DriveControl.ps1"
if ($Engine -eq 'rust' -and (!$RustTest -or !(Test-Path -LiteralPath $RustTest -PathType Leaf))) {
    throw 'Supply the compiled Rust baseline test as -RustTest'
}
if ($Engine -eq 'adaptive' -and (!$LinuxBinary -or !$LinuxHashes -or !$Plans)) {
    throw 'Adaptive mode requires -LinuxBinary, -LinuxHashes and -Plans'
}
if ($RecoverySeconds -lt 0 -or $QuietSeconds -lt 1) {throw 'Invalid recovery settings'}
if ([IO.Path]::GetPathRoot($Salvo) -ne [IO.Path]::GetPathRoot($Base)) {throw 'Use one archive drive'}
if (Test-Path -LiteralPath $Destination) {throw 'Destination exists'}
if (Test-Path -LiteralPath $Results) {throw 'Results directory exists'}
if (!$LiveFile) {$LiveFile=Join-Path $Results 'activity.txt'}
[void](New-Item -Path $Results -ItemType Directory)
$monitor=Start-WsgDriveMonitor $Base $Destination $Results $LiveFile
try {
    $rest=[Diagnostics.Stopwatch]::StartNew()
    "Recovery before $Engine | minimum ${RecoverySeconds}s and ${QuietSeconds}s quiet"
    Wait-WsgRecovery $monitor $RecoverySeconds $QuietSeconds ([Math]::Max(1200,$RecoverySeconds+300))
    $rest.Stop()
    "Recovery complete after $([int]$rest.Elapsed.TotalSeconds)s | $($monitor.State.Quiet) quiet samples"
    $monitor.State.Mode=$Engine
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $success=$false
    if ($Engine -eq 'rust') {
        $stdout=Join-Path $Results 'rust.out'
        $stderr=Join-Path $Results 'rust.err'
        $envVars=@{WSG_BASE=$Base;WSG_SALVO=$Salvo;WSG_NEW=$Destination;RAYON_NUM_THREADS='4'}
        $proc=Start-Process -FilePath $RustTest -ArgumentList 'phase3_baseline --exact --ignored --nocapture' -Environment $envVars -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        $seen=0
        do {
            $done=$proc.WaitForExit(1000)
            if ($done) {$proc.WaitForExit()}
            $lines=@(Get-Content -LiteralPath $stdout)
            while ($seen -lt $lines.Count) {
                $line=$lines[$seen++]
                if ($line -match "^Rust 2\.7\.0 total $ExpectedFiles files [0-9.]+s$") {$success=$true}
                $line
            }
        } while (!$done)
        Get-Content -LiteralPath $stderr
        if ($proc.ExitCode -ne 0) {throw "Rust failed $($proc.ExitCode)"}
    } else {
        & "$PSScriptRoot/RunWindows.ps1" -Plans $Plans -Base $Base -Salvo $Salvo -Destination $Destination -LinuxBinary $LinuxBinary -LinuxHashes $LinuxHashes -RateFile (Join-Path $Results 'rate.txt') |
            ForEach-Object {
                if ($_ -match "^Native Rattle total $ExpectedFiles files [0-9.]+s$") {$success=$true}
                $_
            }
    }
    $clock.Stop()
    Assert-WsgMonitor $monitor
    if (!$success) {throw 'Missing verified file count'}
    $seconds=$clock.Elapsed.TotalSeconds.ToString('F3',[Globalization.CultureInfo]::InvariantCulture)
    "Wall $Engine ${seconds}s"
} finally {
    Stop-Job $monitor.Job
    Remove-Job $monitor.Job
}
