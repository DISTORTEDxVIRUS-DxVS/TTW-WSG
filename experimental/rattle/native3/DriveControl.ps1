# PowerShell 7 on Windows, standard English physical disk counter names.
function Get-WsgWriteLimit([int]$Limit,[double]$Busy,[double]$Queue) {
    if ($Busy -ge 95 -or $Queue -ge 5) {return [Math]::Max(48,[int][Math]::Floor($Limit*0.72))}
    if ($Busy -ge 85 -or $Queue -ge 2) {return [Math]::Max(48,$Limit-16)}
    if ($Busy -lt 65 -and $Queue -lt 1) {return [Math]::Min(320,$Limit+16)}
    return $Limit
}

function Start-WsgDriveMonitor {
    param([string]$Source,[string]$Destination,[string]$Folder,[string]$LiveFile)
    $ErrorActionPreference='Stop'
    $instances=(Get-Counter -ListSet PhysicalDisk).PathsWithInstances |
        Where-Object { $_ -like '*% Idle Time' }
    $disks=foreach($path in @($Destination,$Source)) {
        $drive=[IO.Path]::GetPathRoot([IO.Path]::GetFullPath($path)).Substring(0,2)
        $matching=@($instances | Where-Object { $_ -match ('[ (]'+[regex]::Escape($drive)+'[ )]') })
        if ($matching.Count -ne 1) { throw "Cannot identify physical disk for $drive" }
        $matching[0].Substring(0,$matching[0].LastIndexOf('\'))
    }
    $state=[hashtable]::Synchronized(@{Mode='recovery';Quiet=0;Tick=0;Error='';Last=[DateTime]::UtcNow;Gaps=0})
    $job=Start-ThreadJob -ArgumentList $state,$disks,$Folder,$LiveFile,$PSCommandPath -ScriptBlock {
        param($state,$disks,$folder,$live,$library)
        $ErrorActionPreference='Stop'
        try {
            . $library
            $culture=[Globalization.CultureInfo]::InvariantCulture
            $csv=Join-Path $folder 'disk.csv'
            $control=Join-Path $folder 'rate.txt'
            [IO.File]::WriteAllText($csv,"utc,mode,busy,queue,write_mib_s,read_mib_s,source_busy,limit_mib_s,quiet_s`n")
            $counters=@(($disks[0]+'\% Idle Time'), ($disks[0]+'\Current Disk Queue Length'),
                ($disks[0]+'\Disk Write Bytes/sec'), ($disks[0]+'\Disk Read Bytes/sec'))
            if ($disks[0] -ne $disks[1]) { $counters+=($disks[1]+'\% Idle Time') }
            $limit=192
            $prev=''
            $tick=0
            Get-Counter -Counter $counters -SampleInterval 1 -Continuous | ForEach-Object {
                $s=$_.CounterSamples
                if ($s.Count -ne $counters.Count -or ($s|Where-Object {$_.Status -gt 1 -or ![double]::IsFinite($_.CookedValue)})) {
                    throw 'Missing or invalid disk counters'
                }
                $busy=[Math]::Clamp(100.0-$s[0].CookedValue,0.0,100.0)
                $sourceBusy=if ($s.Count -eq 4) {$busy} else {[Math]::Clamp(100.0-$s[4].CookedValue,0.0,100.0)}
                $q=$s[1].CookedValue
                $write=$s[2].CookedValue/1MB
                $read=$s[3].CookedValue/1MB
                $now=[DateTime]::UtcNow
                $mode=$state.Mode
                if (($now-$state.Last).TotalSeconds -gt 12) {$state.Gaps++}
                if ($prev -ne $mode -or ($now-$state.Last).TotalSeconds -gt 3) {
                    $n=0;$sum=0.0;$queues=0.0;$state.Quiet=0;$limit=192
                    $prev=$mode
                }
                if ($mode -eq 'recovery' -and $busy -le 10 -and $sourceBusy -le 10 -and $q -eq 0) {
                    $state.Quiet++
                } else { $state.Quiet=0 }
                $tick++
                if ($mode -eq 'adaptive') {
                    $n++;$sum+=$busy;$queues+=$q
                    if ($n -eq 5) {
                        $limit=Get-WsgWriteLimit $limit ($sum/5) ($queues/5)
                        $n=0;$sum=0.0;$queues=0.0
                    }
                }
                $shown=if ($mode -eq 'adaptive') {$limit} else {0}
                if ($mode -in 'adaptive','recovery') {
                    for ($attempt=1; $attempt -le 5; $attempt++) {
                        try { [IO.File]::WriteAllText($control,"$tick $limit`n"); break }
                        catch [IO.IOException] {
                            if ($attempt -eq 5) {throw}
                            Start-Sleep -Milliseconds 20
                        }
                    }
                }
                $line=[string]::Format($culture,'{0:O},{1},{2:F2},{3:F0},{4:F2},{5:F2},{6:F2},{7},{8}',
                    [object[]]@($now,$mode,$busy,$q,$write,$read,$sourceBusy,$shown,$state.Quiet))
                [IO.File]::AppendAllText($csv,$line+"`n")
                if ($live) {
                    $detail=if ($shown) {"limit $shown MiB/s"} elseif ($mode -eq 'recovery') {"quiet $($state.Quiet)s"} else {'baseline'}
                    $message='{0:T} {1} | destination {2:F0}% busy, queue {3}, writes {4:F1} MiB/s | source {5:F0}% busy | {6}' -f (Get-Date),$mode,$busy,$q,$write,$sourceBusy,$detail
                    try { [IO.File]::WriteAllText($live,$message) } catch [IO.IOException] {}
                }
                $state.Last=$now
                $state.Tick=$tick
            }
        } catch { $state.Error="$($_.Exception.Message) $($_.ScriptStackTrace)"; throw }
    }
    [pscustomobject]@{Job=$job;State=$state}
}

function Assert-WsgMonitor($Monitor) {
    if ($Monitor.State.Error -or $Monitor.Job.State -in 'Failed','Stopped','Completed' -or
        ([DateTime]::UtcNow-$Monitor.State.Last).TotalSeconds -gt 12) {
        throw "Drive telemetry unavailable: $($Monitor.State.Error)"
    }
}

function Wait-WsgRecovery($Monitor,[int]$MinSeconds=300,[int]$QuietSeconds=30,[int]$Timeout=1200) {
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $since=0.0
    $gaps=0
    while ($true) {
        Start-Sleep -Seconds 1
        if ($watch.Elapsed.TotalSeconds -ge $Timeout) {throw 'Timed out waiting for idle drives'}
        $age=([DateTime]::UtcNow-$Monitor.State.Last).TotalSeconds
        if ($Monitor.Job.State -eq 'Running' -and !$Monitor.State.Error -and $age -gt 3 -and $age -lt 120) {
            continue
        }
        Assert-WsgMonitor $Monitor
        if ($gaps -ne $Monitor.State.Gaps) {
            $since=$watch.Elapsed.TotalSeconds
            $gaps=$Monitor.State.Gaps
            "Recovery restarted after telemetry gap"
        }
        if ($watch.Elapsed.TotalSeconds-$since -ge $MinSeconds -and $Monitor.State.Quiet -ge $QuietSeconds) {return}
    }
}
