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
function Find-DialogControl([scriptblock]$Predicate, [string]$Label) {
    $until = [DateTime]::UtcNow.AddSeconds(15)
    do {
        $nodes = $dialog.FindAll($scope::Descendants, $all)
        $found = $nodes | Where-Object $Predicate | Select-Object -First 1
        if ($found) { return $found }
        Start-Sleep -Milliseconds 150
    } until ([DateTime]::UtcNow -gt $until)
    $actual = $nodes | Where-Object { $_.Current.ControlType.ProgrammaticName -in 'ControlType.Button','ControlType.Edit' } |
        ForEach-Object { "$($_.Current.Name) [$($_.Current.AutomationId)]" }
    throw "$Label missing in '$($dialog.Current.Name)'. Available: $($actual -join ', ')"
}

if ($FilePath) {
    $field = Find-DialogControl {
        if ($_.Current.ControlType -ne [System.Windows.Automation.ControlType]::Edit) { return $false }
        if ($_.Current.AutomationId -eq '1148') { return $true }
        $parent = [System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($_)
        return $parent -and $parent.Current.AutomationId -in 'FileNameControlHost','1148'
    } 'File name'
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($FilePath)
    $buttonId = '1'
    $labels = 'Open','打开'
} else {
    $buttonId = '2'
    $labels = 'Cancel','取消'
}
$button = Find-DialogControl {
    $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and $_.Current.IsEnabled -and
        ($_.Current.AutomationId -eq $buttonId -or $_.Current.Name.Replace('&','') -in $labels)
} "File dialog button $buttonId"
$receipt = @{pid=$AppPid; dialog=$dialog.Current.Name; button=$button.Current.Name; automationId=$button.Current.AutomationId}
$button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$receipt | ConvertTo-Json -Compress
