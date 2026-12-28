# PowerShell 7.4+ on Windows. Use private trusted inputs and a new output path.
param(
    [Parameter(Mandatory)][string]$Plans,
    [Parameter(Mandatory)][string]$Base,
    [Parameter(Mandatory)][string]$Salvo,
    [Parameter(Mandatory)][string]$Destination,
    [Parameter(Mandatory)][string]$LinuxBinary,
    [Parameter(Mandatory)][string]$LinuxHashes,
    [string]$RateFile,
    [string]$Distro='TTW-Rattle',
    [string]$LinuxUser='wsgbuild'
)
$ErrorActionPreference='Stop'
function ConvertTo-WslDrivePath([string]$Location) {
    if ($Location -notmatch '^[A-Za-z]:\\') {throw "Expected absolute local drive path"}
    $full=[IO.Path]::GetFullPath($Location)
    '/mnt/'+$full.Substring(0,1).ToLowerInvariant()+$full.Substring(2).Replace('\','/')
}
$timer=[Diagnostics.Stopwatch]::StartNew()
if (-not ('WindowsReadback' -as [type])) {Add-Type -Path "$PSScriptRoot/WindowsReadback.cs"}
$command=@('-d',$Distro,'-u',$LinuxUser,'--exec',$LinuxBinary,
    (ConvertTo-WslDrivePath $Plans),(ConvertTo-WslDrivePath $Base),
    (ConvertTo-WslDrivePath $Salvo),(ConvertTo-WslDrivePath $Destination),
    $LinuxHashes,'--windows-readback')
if ($RateFile) {
    if (!(Test-Path -LiteralPath $RateFile -PathType Leaf)) {throw 'Missing rate file'}
    $command+=ConvertTo-WslDrivePath $RateFile
}
$verifier=[WindowsReadback]::new($Plans,$Destination)
try {
    $failure=$null
    $lastProgress=0
    $closed=@{}
    $count=0
    & wsl.exe @command | ForEach-Object {
        $line="$_"
        if ($line.StartsWith('Rattle: ')) { $line }
        elseif (!$failure) {
            # Drain the process on error so the caller never races an orphaned writer.
            try {
                $verifier.Accept($line)
                if ($line.StartsWith('CLOSED ')) {
                    $fields=$line.Split(' ')
                    $count+=[int]$fields[2]-[int]$closed[$fields[1]]
                    $closed[$fields[1]]=[int]$fields[2]
                    if ($timer.Elapsed.TotalSeconds-$lastProgress -ge 1) {
                        $lastProgress=$timer.Elapsed.TotalSeconds
                        '{0:F1}s {1} files closed, Windows verification in progress' -f $lastProgress,$count
                    }
                }
                if ($line.StartsWith('STAGED ')) {
                    '{0:F3}s {1}' -f $timer.Elapsed.TotalSeconds,$line
                }
            } catch {
                $failure=$_
                "Verification failed, draining writer: $_"
            }
        }
    }
    if ($LASTEXITCODE -ne 0) {throw "WSL worker failed ($LASTEXITCODE)"}
    if ($failure) {throw $failure}
    $total=$verifier.Finish()
    $seconds=$timer.Elapsed.TotalSeconds.ToString('F3',[Globalization.CultureInfo]::InvariantCulture)
    "Native Rattle total $total files ${seconds}s"
} finally {
    $verifier.Dispose()
}
