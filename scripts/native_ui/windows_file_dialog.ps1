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
$nodes = $dialog.FindAll($scope::Descendants, $all)
if ($FilePath) {
    $field = $nodes | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and $_.Current.AutomationId -eq '1148' } | Select-Object -First 1
    if (!$field) {
        $combo = $nodes | Where-Object { $_.Current.AutomationId -eq 'FileNameControlHost' } | Select-Object -First 1
        if ($combo) { $field = $combo.FindAll($scope::Descendants, $all) | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit } | Select-Object -First 1 }
    }
    if (!$field) { throw 'File name field missing from the candidate dialog' }
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($FilePath)
    $buttonId = '1'
} else {
    $buttonId = '2'
}
$button = $nodes | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and $_.Current.AutomationId -eq $buttonId } | Select-Object -First 1
if (!$button) { throw "Missing file dialog button $buttonId" }
$receipt = @{pid=$AppPid; dialog=$dialog.Current.Name; button=$button.Current.Name; automationId=$buttonId}
$button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$receipt | ConvertTo-Json -Compress
