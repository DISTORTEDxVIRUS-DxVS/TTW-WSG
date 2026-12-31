# Installation status is a set of in-flight jobs. Concurrent completions are
# history, not a replacement for an extraction that is still in flight.
function New-TtwInstallState {
    param([ValidateSet('WSG','SALVO')][string]$Profile)
    [pscustomobject]@{
        Active = [ordered]@{}
        Verified = @{}
        Total = if($Profile -eq 'SALVO'){21}else{19}
        Phase = 'Preparing installation'
        Offset = 0
        LastKey = ''
    }
}

function Add-TtwInstallEvent {
    param($Install,[string]$Line)
    $text=($Line -replace '^\s*\d+(?:\.\d+)?s\s+','').Trim()
    if(!$text){return}
    $active=$Install.Active
    switch -Regex ($text) {
        '^Verifying and extracting ([\w.-]+\.wsg)$' {
            $active[$Matches[1]]='Extracting'
            break
        }
        '^Checking resume files for ([\w.-]+\.wsg)$' {
            $active[$Matches[1]]='Checking resume files for'
            break
        }
        '^Checking SHA-256 for ([\w.-]+\.wsg)$' {
            $active[$Matches[1]]='Verifying'
            break
        }
        '^Restoring \d+ files from .*[\\/]([^\\/]+\.wsg)\s' {
            $active[$Matches[1]]='Restoring from'
            break
        }
        '^SHA-256 ([\w.-]+\.wsg) . \d+ files . \d+ restored\b' {
            $name=$Matches[1]
            $active.Remove($name)
            $Install.Verified[$name]=$true
            $Install.Phase=if($Install.Verified.Count -eq $Install.Total){'Finalizing deployment'}else{'Verifying installed files'}
            break
        }
        '^(?:Resumed )?([\w.-]+\.wsg) . \d+ (?:files|recovered)\b' {
            $active.Remove($Matches[1])
            $Install.Phase='Checking extracted files'
            break
        }
        '^Reading back TTW on independent game drive' {
            $active['TTW.wsg']='Verifying'
            break
        }
        '^(Checking deployment|Publishing folders|Installed TTW WSG)' {
            $active.Clear()
            $Install.Phase=$text
            break
        }
        '^(Reading back remaining files|Recovering interrupted installation|Caching TTW|Reused verified TTW)' {
            $Install.Phase=$text
            break
        }
    }
}

function Get-TtwInstallOperation {
    param($Install)
    $groups=foreach($verb in 'Restoring from','Extracting','Checking resume files for','Verifying'){
        $names=@($Install.Active.Keys | Where-Object {$Install.Active[$_] -eq $verb})
        if($names.Count){"$verb " + ($names -join ', ')}
    }
    if($groups){return ($groups -join '  /  ')}
    return $Install.Phase
}

function Update-TtwInstallProgress {
    param($Install,$Monitor,[string]$Path,[switch]$Final)
    # Only process complete lines. Workers can emit several events per poll.
    $raw=Get-Content -LiteralPath $Path -Raw -ErrorAction SilentlyContinue
    if(!$raw){return}
    $end=if($Final){$raw.Length}else{$raw.LastIndexOf([char]10)+1}
    if($end -le $Install.Offset){return}
    $new=$raw.Substring($Install.Offset,$end-$Install.Offset)
    foreach($line in $new.Split([char]10)){Add-TtwInstallEvent $Install $line}
    $Install.Offset=$end
    $operation=Get-TtwInstallOperation $Install
    $key="$($Install.Verified.Count):$operation"
    if($key -ne $Install.LastKey){
        Set-TtwProgress $Monitor $operation $Install.Verified.Count $Install.Total 'archives checked' -Tail $Path
        $Install.LastKey=$key
    }
}
