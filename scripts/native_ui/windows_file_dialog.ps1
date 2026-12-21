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
using System.Text;
public static class DialogWindow {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);

    const uint WM_SETTEXT = 0x000C, WM_GETTEXT = 0x000D, SMTO_ABORTIFHUNG = 2;
    [DllImport("user32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    static extern IntPtr SendMessageTimeoutW(IntPtr window, uint message, IntPtr count, string text,
        uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    static extern IntPtr SendMessageTimeoutW(IntPtr window, uint message, IntPtr count, StringBuilder text,
        uint flags, uint timeout, out IntPtr result);

    public static string WriteAndRead(IntPtr edit, string path) {
        IntPtr result;
        if (SendMessageTimeoutW(edit, WM_SETTEXT, IntPtr.Zero, path, SMTO_ABORTIFHUNG, 2000, out result)
                == IntPtr.Zero || result == IntPtr.Zero)
            throw new InvalidOperationException("Could not set the file name");
        // Include the terminator and one extra character so a longer value cannot pass as an exact match.
        var text = new StringBuilder(path.Length + 2);
        if (SendMessageTimeoutW(edit, WM_GETTEXT, (IntPtr)text.Capacity, text, SMTO_ABORTIFHUNG, 2000, out result)
                == IntPtr.Zero || result.ToInt64() != text.Length)
            throw new InvalidOperationException("Could not read the file name");
        return text.ToString();
    }
}
'@
$handle = [IntPtr]$dialog.Current.NativeWindowHandle
$title = $dialog.Current.Name
[uint32]$owner = 0
$thread = [DialogWindow]::GetWindowThreadProcessId($handle, [ref]$owner)
if (!$handle -or $owner -ne $AppPid) { throw 'File picker has no native window owned by the candidate' }

. (Join-Path $PSScriptRoot 'windows_file_focus.ps1')

function Get-RssrDialogOwner {
    [uint32]$process = 0
    [void][DialogWindow]::GetWindowThreadProcessId($handle, [ref]$process)
    return $process
}

function Get-RssrFileFocus {
    $sample = @{edit=0; processId=0; className=''; controlId=0; child=$false; focused=$false}
    try {
        $field = $element::FocusedElement
        if ($field) {
            # The native Edit can be exposed as a UIA Pane without ValuePattern.
            $edit = [IntPtr]$field.Current.NativeWindowHandle
            $sample.edit = $edit.ToInt64()
            $sample.processId = $field.Current.ProcessId
            $sample.className = $field.Current.ClassName
            $sample.controlId = [DialogWindow]::GetDlgCtrlID($edit)
            $sample.child = [DialogWindow]::IsChild($handle, $edit)
            $sample.focused = $field.Current.HasKeyboardFocus
        }
    } catch [System.Windows.Automation.ElementNotAvailableException] {
        # A replaced control is never eligible for input.
        $sample.focused = $false
    }
    $sample.owner = Get-RssrDialogOwner
    $sample.foreground = [DialogWindow]::GetForegroundWindow().ToInt64()
    return $sample
}

function Send-DialogKeys([string]$Keys) {
    if ((Get-RssrDialogOwner) -ne $AppPid -or [DialogWindow]::GetForegroundWindow() -ne $handle) {
        throw 'File picker lost ownership or foreground before input'
    }
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
}
if ([DialogWindow]::GetForegroundWindow() -ne $handle) {
    [void][DialogWindow]::SetForegroundWindow($handle)
    $activation = [Diagnostics.Stopwatch]::StartNew()
    while ([DialogWindow]::GetForegroundWindow() -ne $handle -and $activation.ElapsedMilliseconds -lt 1500) {
        Start-Sleep -Milliseconds 40
    }
}
$result = @{pid=$AppPid; dialog=$title}
if ($FilePath) {
    $result.inputLanguage = ([DialogWindow]::GetKeyboardLayout($thread).ToInt64() -band 0xffff).ToString('X4')
    Send-DialogKeys '%n'
    $result += Invoke-RssrFileSelection -AppPid $AppPid -DialogHandle $handle.ToInt64() -FilePath $FilePath `
        -Observe { Get-RssrFileFocus } `
        -WriteAndRead { param($hwnd, $value) [DialogWindow]::WriteAndRead([IntPtr]$hwnd, $value) } `
        -Submit { Send-DialogKeys '{ENTER}' }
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
