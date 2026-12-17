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

function Send-DialogKeys([string]$Keys) {
    if ([DialogWindow]::GetForegroundWindow() -ne $handle) { throw 'File picker lost foreground before input' }
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
}
if ([DialogWindow]::GetForegroundWindow() -ne $handle) { [void][DialogWindow]::SetForegroundWindow($handle) }
$result = @{pid=$AppPid; dialog=$title}
if ($FilePath) {
    Send-DialogKeys '%n'
    $field = $element::FocusedElement
    if (!$field) { throw 'File picker has no focused control' }
    # Windows 11 can expose the native file name Edit as a UIA Pane without ValuePattern.
    $edit = [IntPtr]$field.Current.NativeWindowHandle
    $result.fieldClass = $field.Current.ClassName
    $result.controlId = [DialogWindow]::GetDlgCtrlID($edit)
    if ($field.Current.ProcessId -ne $AppPid -or !$field.Current.HasKeyboardFocus -or
        $result.fieldClass -cne 'Edit' -or $result.controlId -ne 1148 -or
        ![DialogWindow]::IsChild($handle, $edit) -or
        [DialogWindow]::GetForegroundWindow() -ne $handle) {
        throw 'Expected the focused file name edit in the candidate dialog'
    }
    $result.inputLanguage = ([DialogWindow]::GetKeyboardLayout($thread).ToInt64() -band 0xffff).ToString('X4')
    $result.path = [DialogWindow]::WriteAndRead($edit, $FilePath)
    if (![string]::Equals($result.path, $FilePath, [StringComparison]::Ordinal)) {
        throw "File name read-back differs from the requested path, refusing to submit: $($result.path)"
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
