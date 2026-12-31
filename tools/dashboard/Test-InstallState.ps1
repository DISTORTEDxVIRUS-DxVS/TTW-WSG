[CmdletBinding()]
param([string]$ReplayLog)
$ErrorActionPreference='Stop'
. "$PSScriptRoot\Install-State.ps1"
function Assert-Operation([string]$expected,[int]$count){
    $name=Get-TtwInstallOperation $test
    if($name -cne $expected -or $count -ne $test.Verified.Count){
        throw "Expected $expected ($count), got $name ($($test.Verified.Count))"
    }
}
$test=New-TtwInstallState SALVO
if($test.Total -ne 21 -or (New-TtwInstallState WSG).Total -ne 19){throw 'Profile totals'}
Add-TtwInstallEvent $test '488.86s Verifying and extracting WSG280.wsg'
Add-TtwInstallEvent $test '488.86s Verifying and extracting SALVO2.wsg'
Assert-Operation 'Extracting WSG280.wsg, SALVO2.wsg' 0
Add-TtwInstallEvent $test '489.86s WSG280.wsg • 353 files • 1.00s'
Add-TtwInstallEvent $test 'Checking SHA-256 for part16.wsg'
Assert-Operation 'Extracting SALVO2.wsg  /  Verifying part16.wsg' 0
$done='512.68s SHA-256 part16.wsg • 4536 files • 0 restored • 20.95s • 210.0 MiB/s'
Add-TtwInstallEvent $test $done
Add-TtwInstallEvent $test $done
Assert-Operation 'Extracting SALVO2.wsg' 1
Add-TtwInstallEvent $test '691.40s SALVO2.wsg • 1642 files • 202.54s'
Add-TtwInstallEvent $test 'Checking SHA-256 for SALVO2.wsg'
Assert-Operation 'Verifying SALVO2.wsg' 1
Add-TtwInstallEvent $test 'Restoring 1 files from C:\test\SALVO2.wsg • first mods\foo.bsa'
Assert-Operation 'Restoring from SALVO2.wsg' 1
Add-TtwInstallEvent $test '725.80s SHA-256 SALVO2.wsg • 1642 files • 1 restored • 33.64s • 1493.1 MiB/s'
Assert-Operation 'Verifying installed files' 2
Add-TtwInstallEvent $test 'Checking resume files for TTW.wsg'
Assert-Operation 'Checking resume files for TTW.wsg' 2
Add-TtwInstallEvent $test 'Resumed TTW.wsg • 0 recovered'
Assert-Operation 'Checking extracted files' 2
Add-TtwInstallEvent $test 'Checking deployment and configuring MO2'
Assert-Operation 'Checking deployment and configuring MO2' 2
'PASS concurrent extraction, overlapping checks, deduplication, repair, resume, finalization and profile totals'
if($ReplayLog){
    $test=New-TtwInstallState SALVO
    $lines=Get-Content -LiteralPath $ReplayLog
    $observed=0
    $extractingSalvo=$false
    $finished=@{}
    foreach($line in $lines){
        Add-TtwInstallEvent $test $line
        if($line -match 'Verifying and extracting SALVO2\.wsg$'){$extractingSalvo=$true}
        if($line -match '^\S+s SALVO2\.wsg . \d+ files'){$extractingSalvo=$false}
        if($line -match 'SHA-256 ([\w.-]+\.wsg) . \d+ files . \d+ restored'){
            $finished[$Matches[1]]=$true
            if($extractingSalvo){
                $heading=Get-TtwInstallOperation $test
                if($heading -notmatch 'Extracting [^/]*\bSALVO2\.wsg\b' -or $finished.Count -ne $test.Verified.Count){
                    throw "SALVO extraction lost at $line"
                }
                $observed++
            }
        }
    }
    if($extractingSalvo -or $test.Active.Count -or $test.Verified.Count -ne 21){throw 'Incomplete replay'}
    "PASS $($lines.Count) events, 21 distinct readbacks, $observed checks finished during SALVO extraction."
}
