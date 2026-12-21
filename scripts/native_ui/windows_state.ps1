# Capture only the candidate and its WebView descendants on a failed run.
param([int]$AppPid, [string]$ProfilePath)
$all = @(Get-CimInstance Win32_Process)
$owned = [Collections.Generic.HashSet[int]]::new()
[void]$owned.Add($AppPid)
do {
    $changed = $false
    foreach ($process in $all) {
        if ($owned.Contains([int]$process.ParentProcessId) -and $owned.Add([int]$process.ProcessId)) { $changed = $true }
    }
} while ($changed)
$records = @($all | Where-Object { $owned.Contains([int]$_.ProcessId) } | Select-Object Name,ProcessId,ParentProcessId,SessionId,CommandLine)
$ports = @(Get-NetTCPConnection -State Listen | Where-Object { $owned.Contains([int]$_.OwningProcess) } | Select-Object LocalAddress,LocalPort,OwningProcess)
$files = @(Get-ChildItem -Recurse -Filter DevToolsActivePort -Path $ProfilePath -ErrorAction SilentlyContinue | ForEach-Object { @{path=$_.FullName; lines=@(Get-Content -LiteralPath $_.FullName)} })
@{ processes=$records; listeners=$ports; endpoints=$files } | ConvertTo-Json -Depth 5
