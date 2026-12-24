param([switch]$Optimized)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
New-Item -Type Directory Index -Force|Out-Null
$old='E:\downloads\TTW-Installer\TTW WSG v2.3.0'
$rows=@()
foreach($i in 0..17){
$n=if($i -eq 17){'TTW.wsg'}else{'part{0:00}.wsg' -f $i}
$h=if($i -eq 17){(Get-Content assets\ttw.sha -Raw).Trim()}else{(Get-Content assets\hash.txt)[$i].Trim()}
$s=(Get-Item -LiteralPath "$old\$n").Length
Copy-Item "raw\$i.idx" "Index\base$i.idx" -Force
$a=(Get-FileHash "Index\base$i.idx").Hash
$rows+="$n $s $h base$i.idx $a $h"
if($Optimized){
$v=(Get-Item -LiteralPath "alt\$n").Length
$b=(Get-Content "alt\$n.sha" -Raw).Trim()
if($v -ge $s){if($v -ne $s -or $b -ne $h){throw $n};continue}
Copy-Item "alt\$n.idx" "Index\opt$i.idx" -Force
$c=(Get-FileHash "Index\opt$i.idx").Hash
$rows+="$n $v $h opt$i.idx $c $b"
}}
$rows|Set-Content assets\maps.txt -Encoding ascii
