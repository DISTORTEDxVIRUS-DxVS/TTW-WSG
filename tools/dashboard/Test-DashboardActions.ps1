# Component tests for the four XAML button handlers. No desktop input.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework
$folder=$PSScriptRoot
$window=[Windows.Markup.XamlReader]::Parse([IO.File]::ReadAllText("$PSScriptRoot\Dashboard.xaml"))
$ui=@{}
foreach($id in 'Minimize','CloseWindow','Pin','Logs','Footer'){
    $ui[$id]=$window.FindName($id)
    if(!$ui[$id]){throw "Missing XAML control $id"}
}
$view=@{Keep=$false;End=$null;Closed=$false;Launch=$null}
$window.Add_Closed({$view.Closed=$true})
# Replace the external shell boundary in this test scope. Inspect the launch
# request instead of opening a real Explorer window on the developer desktop.
function Start-Process($FilePath,$ArgumentList,$WindowStyle){
    $view.Launch=@($FilePath,$ArgumentList,$WindowStyle)
}
$source=[IO.File]::ReadAllText("$PSScriptRoot\Show-Progress.ps1")
$ast=[Management.Automation.Language.Parser]::ParseInput($source,[ref]$null,[ref]$null)
$callbacks=@{}
foreach($call in $ast.FindAll({param($n)
    $n -is [Management.Automation.Language.InvokeMemberExpressionAst] -and $n.Member.Value -eq 'Add_Click'
},$true)){
    $id=$call.Expression.Member.Value
    if(!$ui[$id] -or $callbacks.ContainsKey($id)){throw "Unexpected binding $id"}
    $callbacks[$id]=$call.Arguments[0].ScriptBlock.GetScriptBlock()
}
if($callbacks.Count -ne 4){throw 'Expected four button handlers'}
& $callbacks.Pin
if(!$view.Keep -or $ui.Pin.Content -notmatch 'Kept open'){throw 'Pin did not turn on'}
$view.End=[datetime]::Now.AddSeconds(-30)
$timer=[Windows.Threading.DispatcherTimer]::new()
$tick=$ast.Find({param($n)
    $n -is [Management.Automation.Language.InvokeMemberExpressionAst] -and $n.Member.Value -eq 'Add_Tick'
},$true).Arguments[0].ScriptBlock.GetScriptBlock()
& $tick
if($view.Closed -or $ui.Footer.Text -notmatch 'stay open'){throw 'Keep open did not hold past timeout'}
& $callbacks.Pin
& $tick
if($view.Keep -or $view.End -lt [datetime]::Now.AddSeconds(13) -or $ui.Footer.Text -notmatch 'Closing in'){throw 'Unpin failed to restart countdown'}
'PASS Keep open, hold beyond expiry and restart countdown'
& $callbacks.Logs
if($view.Launch[0] -ne "$env:SystemRoot\explorer.exe" -or $view.Launch[1] -cne ('"'+$folder+'"') -or $view.Launch[2] -ne 'Normal'){throw 'Incorrect log launch'}
$view.Launch=$null
$folder=Join-Path $PSScriptRoot ([guid]::NewGuid().ToString())
& $callbacks.Logs
if($view.Launch -or $ui.Footer.Text -ne 'Log folder unavailable'){throw 'Missing folder not handled'}
'PASS Open logs, quoted path and missing-folder error (shell launch stubbed)'
& $callbacks.Minimize
if($window.WindowState -ne 'Minimized'){throw 'Minimize failed'}
$window.WindowState='Normal'
if($window.WindowState -ne 'Normal'){throw 'Restore failed'}
'PASS Minimize and restore state'
& $callbacks.CloseWindow
if(!$view.Closed){throw 'Close failed'}
'PASS Close window and return to caller'
