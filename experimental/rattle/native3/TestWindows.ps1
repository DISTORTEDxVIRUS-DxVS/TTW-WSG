param([Parameter(Mandatory)][string]$Fixture)
$ErrorActionPreference='Stop'
if (-not ('WindowsReadback' -as [type])) {Add-Type -Path "$PSScriptRoot/WindowsReadback.cs"}
foreach ($case in 'changed','incomplete','skipped','duplicated') {
    $dest=Join-Path $Fixture ([guid]::NewGuid().ToString())
    $v=[WindowsReadback]::new($Fixture,$dest)
    $rejected=$false
    try {
        switch ($case) {
            'changed' {
                $folder=Join-Path $dest 'part00.wsg\d'
                [void][IO.Directory]::CreateDirectory($folder)
                [IO.File]::WriteAllBytes((Join-Path $folder 'file'),[Text.Encoding]::ASCII.GetBytes('ABCDEF'))
                $v.Accept('CLOSED part00.wsg 1')
                [void]$v.Finish()
            }
            'incomplete' { $v.Accept('PENDING 577'); [void]$v.Finish() }
            'skipped' { $v.Accept('STAGED part00.wsg 523') }
            'duplicated' { $v.Accept('PENDING 577'); $v.Accept('PENDING 577') }
        }
    } catch {
        $expected=switch ($case) {
            'changed' {'Windows readback mismatch'}
            'incomplete' {'Incomplete archive'}
            'skipped' {'STAGED part00.wsg'}
            'duplicated' {'Unexpected data'}
        }
        if (!$_.Exception.Message.Contains($expected)) {throw}
        $rejected=$true
    } finally { $v.Dispose() }
    if (!$rejected) {throw "Accepted $case"}
    "PASS rejected $case"
}
