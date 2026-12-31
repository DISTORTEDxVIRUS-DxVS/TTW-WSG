[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$State,
 [string]$Title='Project activity',
 [ValidateSet('task','cleanup','log','audit')][string]$Mode='task',
 [int]$OwnerId=0,
 [switch]$ConsoleView
)
$ErrorActionPreference='Stop'
if($ConsoleView -or $env:TTW_WSG_MONITOR -eq 'console'){
    & "$PSScriptRoot\Console.ps1" -State $State -Title $Title -Mode $Mode -OwnerId $OwnerId
    return
}
$State=[IO.Path]::GetFullPath($State)
$folder=if($Mode -eq 'audit'){$State}else{Split-Path -Parent $State}
$proc=$null
try{
Add-Type -AssemblyName PresentationFramework
$window=[Windows.Markup.XamlReader]::Parse([IO.File]::ReadAllText("$PSScriptRoot\Dashboard.xaml"))
$ui=@{}
foreach($k in 'Banner','CloseWindow','Minimize','TaskName','Detail','Metric','FillBar','Ticks','Motion','Percent','Light','Status','Elapsed','Updated','Footer','Events','Pin','Logs'){
    $ui[$k]=$window.FindName($k)
}
$window.Title="TTW WSG  /  $Title  /  PowerShell"
$window.Height=[math]::Min(598.0,[Windows.SystemParameters]::WorkArea.Height-24.0)
$window.Width=[math]::Min(840.0,$window.Height*840.0/598.0)
$ui.TaskName.Text=$Title
$ui.TaskName.ToolTip=$Title
$ui.Detail.Text='Connecting to the Rust progress engine'
$ui.Metric.Text='Starting'
$ui.Logs.ToolTip=$folder
$view=@{Keep=$false;Lines=[Collections.Generic.List[object]]::new();Previous='';End=$null;Read=$null;Last=''}
foreach($i in 1..46){
    $tick=[Windows.Controls.Border]::new()
    if($i -ne 46){$tick.BorderThickness='0,0,2,0';$tick.BorderBrush='#1D2723'}
    $null=$ui.Ticks.Children.Add($tick)
}
$ui.Banner.Add_MouseLeftButtonDown({
    if($_.ChangedButton -eq 'Left' -and $_.ButtonState -eq 'Pressed'){$window.DragMove()}
})
$ui.Minimize.Add_Click({$window.WindowState='Minimized'})
$ui.CloseWindow.Add_Click({$window.Close()})
$ui.Pin.Add_Click({
    $view.Keep=!$view.Keep
    $ui.Pin.Content=if($view.Keep){'Kept open  ✓'}else{'Keep open'}
    if(!$view.Keep -and $view.End){$view.End=[datetime]::Now.AddSeconds(15)}
})
$ui.Logs.Add_Click({
    try{
        if([IO.Directory]::Exists($folder)){
            Start-Process -FilePath "$env:SystemRoot\explorer.exe" -ArgumentList ('"'+$folder+'"') -WindowStyle Normal
        }else{$ui.Footer.Text='Log folder unavailable'}
    }catch{$ui.Footer.Text='Could not open the log folder'}
})
function Add-Activity([string]$Text){
    if(!$Text -or $view.Previous -eq $Text){return}
    $view.Previous=$Text
    $view.Lines.Insert(0,@{Time=(Get-Date -Format 'HH:mm:ss');Text=$Text})
    if($view.Lines.Count -gt 4){$view.Lines.RemoveAt(4)}
    $ui.Events.Children.Clear()
    $rank=0
    foreach($entry in $view.Lines){
        $row=[Windows.Controls.Grid]::new()
        $row.Height=28
        $time=[Windows.Controls.TextBlock]::new()
        $time.FontFamily='Consolas';$time.FontSize=13;$time.Foreground='#97A999';$time.Text=$entry.Time
        $time.VerticalAlignment='Center'
        $line=[Windows.Controls.TextBlock]::new()
        $line.Margin='90,0,0,0';$line.FontFamily='Consolas';$line.FontSize=14
        $line.Foreground=if(!$rank){'#FFDB93'}else{'#B8C4B6'}
        $line.Text=$entry.Text;$line.ToolTip=$entry.Text
        $line.TextTrimming='CharacterEllipsis';$line.VerticalAlignment='Center'
        $null=$row.Children.Add($time);$null=$row.Children.Add($line)
        $null=$ui.Events.Children.Add($row);$rank++
    }
}
function Show-Frame([string]$line){
    $f=$line.Split([char]9)
    if($f.Count -ne 7){throw 'Unexpected progress record'}
    $status=$f[1]
    $done=$status -eq 'DONE'
    $errorState=$status -in 'PAUSED','STOPPED','FAILED'
    $terminal=$done -or $errorState
    $ui.Status.Text=if(!$terminal){'RUNNING'}elseif($done){'COMPLETE'}else{$status}
    $tone=if($errorState){'#FF9078'}elseif($done){'#ABDB93'}else{'#FFBF5C'}
    $ui.Light.Fill=$tone;$ui.Status.Foreground=$tone
    $ui.FillBar.Fill=$tone;$ui.Percent.Foreground=$tone
    $detail=if($Mode -eq 'cleanup' -and !$terminal){"$status   /   $($f[4])"}else{$f[4]}
    $ui.Detail.Text=$detail;$ui.Detail.ToolTip=$detail
    $ui.Elapsed.Text="Elapsed   $($f[2])"
    $ui.Updated.Text="Updated   $(Get-Date -Format 'HH:mm:ss')"
    $percent=-1.0
    if($f[3] -match '\]\s+([\d.]+)%\s+(.+)$'){
        $percent=[double]::Parse($Matches[1],[cultureinfo]::InvariantCulture)
        $ui.Metric.Text=$Matches[2]
    }else{
        $ui.Metric.Text=if($done){'Finished'}elseif($errorState){'Check the run log'}elseif($f[3]){$f[3]}else{'In progress'}
        if($done){$percent=100.0}
    }
    $ui.Percent.Text=if($percent -ge 0){'{0:0.#}%' -f $percent}else{''}
    $ui.Motion.Visibility=if($percent -lt 0 -and !$terminal){'Visible'}else{'Collapsed'}
    $ui.FillBar.Width=734*[math]::Clamp([double]($percent/100.0),0.0,1.0)
    if($detail -ne $view.LastDetail){Add-Activity $detail;$view.LastDetail=$detail}
    if($f[5] -and $f[5] -ne $view.LastLine){Add-Activity $f[5];$view.LastLine=$f[5]}
    $view.Last=$status
    if($terminal){
        $view.End=[datetime]::Now.AddSeconds(15)
        if($errorState){$view.Keep=$true;$ui.Pin.Content='Kept open  ✓'}
    }
}

$info=[Diagnostics.ProcessStartInfo]::new("$PSScriptRoot\wsg-progress.exe")
$info.UseShellExecute=$false;$info.RedirectStandardOutput=$true;$info.CreateNoWindow=$true
$info.StandardOutputEncoding=[Text.Encoding]::UTF8
foreach($arg in $Mode,$State,$Title,"$OwnerId"){$info.ArgumentList.Add($arg)}
$proc=[Diagnostics.Process]::Start($info)
$view.Read=$proc.StandardOutput.ReadLineAsync()
$timer=[Windows.Threading.DispatcherTimer]::new()
$timer.Interval=[timespan]::FromMilliseconds(200)
$timer.Add_Tick({
    try{
        if($view.End){
            if($view.Keep){$ui.Footer.Text='This window will stay open.';return}
            $left=[math]::Ceiling(($view.End-[datetime]::Now).TotalSeconds)
            if($left -le 0){$timer.Stop();$window.Close();return}
            $ui.Footer.Text="Closing in $left seconds"
            return
        }
        if(!$view.Read.IsCompleted){return}
        $record=$view.Read.GetAwaiter().GetResult()
        if(!$record){throw 'Rust monitor stopped before sending a result'}
        Show-Frame $record
        if(!$view.End){$view.Read=$proc.StandardOutput.ReadLineAsync()}
    }catch{
        $timer.Stop()
        $ui.Status.Text='MONITOR ERROR';$ui.Status.Foreground='#FF9078'
        $ui.Detail.Text=$_.Exception.Message
        $ui.Motion.Visibility='Collapsed'
        $ui.Footer.Text='Check the task log for the actual result.'
    }
})
$window.Add_Closed({$timer.Stop()})
$timer.Start()
$null=$window.ShowDialog()
} catch {
    $argsList=@('-NoProfile','-File',('"'+$PSScriptRoot+'\Console.ps1"'),'-State',('"'+$State+'"'),'-Title',('"'+($Title -replace '"','')+'"'),'-Mode',$Mode,'-OwnerId',$OwnerId)
    Start-Process -FilePath pwsh.exe -WindowStyle Normal -ArgumentList $argsList
} finally {
    if($proc){$proc.StandardOutput.Dispose();$proc.Dispose()}
}
