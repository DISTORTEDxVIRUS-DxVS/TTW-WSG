# PowerShell 7. Read-only comparison of two independent benchmark trees.
param(
    [Parameter(Mandatory)][string]$RustRoot,
    [Parameter(Mandatory)][string]$NativeRoot
)
$ErrorActionPreference = 'Stop'
function Get-TreeFiles([string]$Root) {
    $folder = Get-Item -LiteralPath $Root
    if (!$folder.PSIsContainer -or $folder.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "Expected a real directory at $Root"
    }
    $paths = [Collections.Generic.Dictionary[string,long]]::new([StringComparer]::Ordinal)
    foreach ($item in $folder.EnumerateFileSystemInfos('*',[IO.SearchOption]::AllDirectories)) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw $item.FullName}
        if ($item -is [IO.FileInfo]) {
            $paths.Add([IO.Path]::GetRelativePath($folder.FullName,$item.FullName),$item.Length)
        }
    }
    return $paths
}
function Get-FileDigest([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    try {return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))}
    finally {$stream.Dispose()}
}
$rust = (Get-Item -LiteralPath $RustRoot).FullName
$native = (Get-Item -LiteralPath $NativeRoot).FullName
if ($rust -eq $native) {throw 'Two different output trees are required'}
$a = Get-TreeFiles $rust
$b = Get-TreeFiles $native
if (!$a.Count -or $a.Count -ne $b.Count) {throw "File counts $($a.Count) and $($b.Count)"}
$bytes = 0L
foreach ($key in $a.Keys) {
    if (!$b.ContainsKey($key) -or $a[$key] -ne $b[$key]) {throw "Path or length mismatch $key"}
    if ((Get-FileDigest (Join-Path $rust $key)) -cne (Get-FileDigest (Join-Path $native $key))) {
        throw "SHA-256 mismatch $key"
    }
    $bytes += $a[$key]
}
"Matched $($a.Count) files and $bytes bytes per tree"
