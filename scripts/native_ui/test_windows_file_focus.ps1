# The real common dialog is covered by W03. Supply controlled focus histories here.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'windows_file_focus.ps1')

$good = @{owner=12; foreground=2; edit=7; processId=12; className='Edit'; controlId=1148; child=$true; focused=$true}
function New-Sample([string]$Key, $Value) {
    $sample = $good.Clone()
    $sample[$Key] = $Value
    return $sample
}

function Test-Selection([string]$Case, [array]$History, [string]$ErrorText, [int]$Writes, [int]$Timeout = 2500) {
    # Keep this .ps1 ASCII for Windows PowerShell 5.1, including when the caller uses a Chinese IME.
    $path = 'C:\RSS Reader\' + [char]0x4e2d + [char]0x6587 + ' + (sample).css'
    $observations = [Collections.Queue]::new()
    foreach ($snapshot in $History) { $observations.Enqueue($snapshot) }
    $record = @{writes=0; confirms=0}
    $result = $null
    $failure = ''
    try {
        $result = Invoke-RssrFileSelection -AppPid 12 -DialogHandle 2 -FilePath $path -TimeoutMs $Timeout `
            -Observe { $observations.Dequeue() } `
            -WriteAndRead {
                param($hwnd, $text)
                if ($hwnd -ne 7 -or $text -cne $path) { throw 'Unexpected input target' }
                $record.writes++
                if ($Case -eq 'punctuation') { return $text.Replace([char]92, [char]0x3001) }
                if ($Case -eq 'extra') { return $text + 'x' }
                return $text
            } `
            -Submit { $record.confirms++ }
    } catch {
        $failure = $_.Exception.Message
    }
    if ($record.writes -ne $Writes -or $record.confirms -ne [int](!$ErrorText)) {
        throw "$Case unexpected write/confirm counts: $(ConvertTo-Json $record -Compress) $failure"
    }
    if ($ErrorText) {
        if (!$failure.Contains($ErrorText)) { throw "$Case expected $ErrorText, got $failure" }
    } elseif ($failure -or $result.path -cne $path -or $result.focusSamples -ne ($History.Count - 1)) {
        throw "$Case focus receipt mismatch: $failure"
    }
    Write-Output "PASS $Case"
}

$other = New-Sample 'edit' 9
$button = New-Sample 'className' 'Button'
$foreign = New-Sample 'foreground' 88
Test-Selection 'already focused' @($good,$good,$good) '' 1
Test-Selection 'delayed focus' @($button,(New-Sample 'edit' 0),$good,$good,$good) '' 1
Test-Selection 'replaced before focus' @($other,$good,$good,$good) '' 1
Test-Selection 'nonconsecutive samples' @($good,$button,$good,$good,$good) '' 1
Test-Selection 'deadline' @($button) 'timed out' 0 0
Test-Selection 'lost foreground' @($good,$foreign) 'changed before input' 0
Test-Selection 'new owner' @((New-Sample 'owner' 99)) 'changed before input' 0
Test-Selection 'punctuation' @($good,$good) 'read-back differs' 1
Test-Selection 'extra' @($good,$good) 'read-back differs' 1
foreach ($key in 'edit','processId','className','controlId','child','focused','foreground','owner') {
    $bad = New-Sample $key 0
    Test-Selection "reject $key before write" @($bad,$bad,$foreign) 'changed before input' 0
    Test-Selection "reject $key before Enter" @($good,$good,$bad) 'changed before confirmation' 1
}
Test-Selection 'field changed after write' @($good,$good,$other) 'changed before confirmation' 1
