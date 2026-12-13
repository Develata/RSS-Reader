# Drive the common item dialog owned by this candidate only.
param([Parameter(Mandatory)][int]$AppPid, [string]$FilePath)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$element = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]
$all = [System.Windows.Automation.Condition]::TrueCondition
$deadline = [DateTime]::UtcNow.AddSeconds(25)
do {
    $dialog = $element::RootElement.FindAll($scope::Children, $all) |
        Where-Object { $_.Current.ProcessId -eq $AppPid -and $_.Current.ClassName -eq '#32770' } |
        Select-Object -First 1
    if (!$dialog) { Start-Sleep -Milliseconds 150 }
} until ($dialog -or [DateTime]::UtcNow -gt $deadline)
if (!$dialog) { throw "No common file dialog owned by RSS Reader PID $AppPid" }
# Explorer's shell namespace can virtualize the footer outside its UIA subtree.
# Drive the common dialog with its native keyboard commands on the owning window.
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class DialogWindow {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
}
'@
$handle = [IntPtr]$dialog.Current.NativeWindowHandle
$title = $dialog.Current.Name
[uint32]$owner = 0
[void][DialogWindow]::GetWindowThreadProcessId($handle, [ref]$owner)
if (!$handle -or $owner -ne $AppPid) { throw 'File picker has no native window owned by the candidate' }

function Send-DialogKeys([string]$Keys) {
    if ([DialogWindow]::GetForegroundWindow() -ne $handle) { throw 'File picker lost foreground before input' }
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
}
if ([DialogWindow]::GetForegroundWindow() -ne $handle) { [void][DialogWindow]::SetForegroundWindow($handle) }
if ($FilePath) {
    Send-DialogKeys '%n'
    Send-DialogKeys '^a'
    $literal = [regex]::Replace($FilePath, '[+^%~(){}\[\]]', {param($m) '{'+$m.Value+'}'})
    Send-DialogKeys $literal
    Send-DialogKeys '{ENTER}'
    $action = 'select'
} else {
    Send-DialogKeys '{ESC}'
    $action = 'cancel'
}
$deadline = [DateTime]::UtcNow.AddSeconds(12)
while ([DialogWindow]::IsWindowVisible($handle) -and [DateTime]::UtcNow -lt $deadline) {
    Start-Sleep -Milliseconds 100
}
if ([DialogWindow]::IsWindowVisible($handle)) { throw "System dialog remained visible after $action" }
@{pid=$AppPid; dialog=$title; action=$action; closed=$true} | ConvertTo-Json -Compress
