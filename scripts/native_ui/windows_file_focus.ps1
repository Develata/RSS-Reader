# SendWait can finish before Explorer moves focus from the previous control.
# Observe only. Never replay the accelerator, the write or the confirmation.
function Test-RssrFileNameFocus($Sample, [int]$AppPid, [long]$DialogHandle) {
    return $Sample.owner -eq $AppPid -and $Sample.foreground -eq $DialogHandle -and
        $Sample.processId -eq $AppPid -and $Sample.edit -ne 0 -and $Sample.child -and
        $Sample.focused -and $Sample.className -ceq 'Edit' -and $Sample.controlId -eq 1148
}

function Invoke-RssrFileSelection {
    param(
        [int]$AppPid, [long]$DialogHandle, [string]$FilePath,
        [scriptblock]$Observe, [scriptblock]$WriteAndRead, [scriptblock]$Submit,
        [int]$TimeoutMs = 2500
    )
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = 0
    $previous = 0
    $first = $null
    while ($true) {
        $sample = & $Observe
        $samples++
        if (!$first) { $first = $sample }
        $elapsed = $clock.ElapsedMilliseconds
        if ($sample.owner -ne $AppPid -or $sample.foreground -ne $DialogHandle) {
            throw "File dialog changed before input: $(ConvertTo-Json $sample -Compress)"
        }
        if ($elapsed -ge $TimeoutMs) {
            throw "File name focus timed out after $elapsed ms ($samples samples): $(ConvertTo-Json @($first,$sample) -Compress)"
        }
        if (Test-RssrFileNameFocus $sample $AppPid $DialogHandle) {
            if ($previous -eq $sample.edit) { break }
            $previous = $sample.edit
        } else {
            $previous = 0
        }
        Start-Sleep -Milliseconds 40
    }
    $value = & $WriteAndRead $sample.edit $FilePath
    if (![string]::Equals($value, $FilePath, [StringComparison]::Ordinal)) {
        throw 'File name read-back differs from the requested path, refusing to submit'
    }
    $last = & $Observe
    if ($last.edit -ne $sample.edit -or !(Test-RssrFileNameFocus $last $AppPid $DialogHandle)) {
        throw "File name focus changed before confirmation: $(ConvertTo-Json $last -Compress)"
    }
    & $Submit
    return @{
        path=$value; fieldClass=$last.className; controlId=$last.controlId
        dialogHandle=$DialogHandle; focusSamples=$samples; focusWaitMs=$elapsed
        firstFocus=$first; readyFocus=$sample; finalFocus=$last
    }
}
