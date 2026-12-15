# Drive the common item dialog owned by this candidate only.
param([Parameter(Mandatory)][int]$AppPid, [string]$FilePath)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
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
# Explorer can virtualize the footer. Use the file name accelerator to focus
# the edit control, then write its value without typing through the IME.
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class DialogWindow {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
}
'@
$handle = [IntPtr]$dialog.Current.NativeWindowHandle
$title = $dialog.Current.Name
[uint32]$owner = 0
$thread = [DialogWindow]::GetWindowThreadProcessId($handle, [ref]$owner)
if (!$handle -or $owner -ne $AppPid) { throw 'File picker has no native window owned by the candidate' }

function Send-DialogKeys([string]$Keys) {
    if ([DialogWindow]::GetForegroundWindow() -ne $handle) { throw 'File picker lost foreground before input' }
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
}
if ([DialogWindow]::GetForegroundWindow() -ne $handle) { [void][DialogWindow]::SetForegroundWindow($handle) }
$result = @{pid=$AppPid; dialog=$title}
if ($FilePath) {
    Send-DialogKeys '%n'
    $field = $element::FocusedElement
    if (!$field -or $field.Current.ProcessId -ne $AppPid -or
        $field.Current.ControlType -ne [System.Windows.Automation.ControlType]::Edit -or
        ![DialogWindow]::IsChild($handle, [IntPtr]$field.Current.NativeWindowHandle) -or
        [DialogWindow]::GetForegroundWindow() -ne $handle) {
        throw 'Expected the focused file name edit in the candidate dialog'
    }
    $result.inputLanguage = ([DialogWindow]::GetKeyboardLayout($thread).ToInt64() -band 0xffff).ToString('X4')
    $value = $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $value.SetValue($FilePath)
    $result.path = $value.Current.Value
    if (![string]::Equals($result.path, $FilePath, [StringComparison]::Ordinal)) {
        throw 'File name read-back differs from the requested path; refusing to submit'
    }
    if (!$field.Current.HasKeyboardFocus) { throw 'File name edit lost focus before submission' }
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
$result.action = $action
$result.closed = $true
$result | ConvertTo-Json -Compress
