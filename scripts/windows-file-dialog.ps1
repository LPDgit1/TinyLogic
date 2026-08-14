[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [Parameter(Mandatory = $true)][ValidateSet("save", "open", "cancel", "inspect")][string]$Action,
    [string]$Path = "",
    [string]$PathFile = "",
    [switch]$FileNameOnly,
    [int]$TimeoutSeconds = 15
)

$ErrorActionPreference = "Stop"
if (-not [string]::IsNullOrWhiteSpace($PathFile)) {
    $Path = [IO.File]::ReadAllText($PathFile, [Text.UTF8Encoding]::new($false, $true))
}
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TinyLogicDialogNative {
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool SetWindowText(IntPtr hWnd, string text);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool PostMessage(IntPtr hWnd, uint message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SendMessage(IntPtr hWnd, uint message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
}
"@
$UseAsynchronousClick = $true

$deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
$dialog = $null
while ([DateTime]::UtcNow -lt $deadline -and $null -eq $dialog) {
    $windows = [Windows.Automation.AutomationElement]::RootElement.FindAll(
        [Windows.Automation.TreeScope]::Children,
        [Windows.Automation.Condition]::TrueCondition
    )
    foreach ($window in $windows) {
        if ($window.Current.ProcessId -eq $ProcessId -and
            $window.Current.ControlType -eq [Windows.Automation.ControlType]::Window -and
            $window.Current.Name -match 'Open|Save|Apri|Salva') {
            $dialog = $window
            break
        }
    }
    if ($null -eq $dialog) { Start-Sleep -Milliseconds 50 }
}
if ($null -eq $dialog) { throw "Native file dialog for PID $ProcessId was not found" }

if ($Action -eq "inspect") {
    $controls = $dialog.FindAll(
        [Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.Condition]::TrueCondition
    )
    $result = foreach ($control in $controls) {
        if ($control.Current.ControlType -in @(
            [Windows.Automation.ControlType]::Button,
            [Windows.Automation.ControlType]::Edit,
            [Windows.Automation.ControlType]::SplitButton,
            [Windows.Automation.ControlType]::ComboBox
        ) -or $control.Current.AutomationId -in @("FileNameControlHost", "1001", "1", "2") -or
            $control.Current.Name -match 'Salva|Save|Annulla|Cancel|Nome file|File name') {
            $invoke = $null
            [PSCustomObject]@{
                name = $control.Current.Name
                automationId = $control.Current.AutomationId
                controlType = $control.Current.ControlType.ProgrammaticName
                className = $control.Current.ClassName
                nativeWindowHandle = $control.Current.NativeWindowHandle
                isDefault = $control.Current.IsDefault
                supportsInvoke = $control.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$invoke)
            }
        }
    }
    [PSCustomObject]@{ dialog = $dialog.Current.Name; controls = @($result) } | ConvertTo-Json -Depth 5 -Compress
    exit 0
}

function Find-Button([string[]]$Names) {
    $controls = $dialog.FindAll(
        [Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.Condition]::TrueCondition
    )
    $cancel = $Names -contains "Cancel" -or $Names -contains "Annulla"
    $standardId = if ($cancel) { "2" } else { "1" }
    foreach ($control in $controls) {
        $nameMatches = $false
        foreach ($name in $Names) {
            if ($control.Current.Name -eq $name -or $control.Current.Name.StartsWith("$name ")) {
                $nameMatches = $true
                break
            }
        }
        $clickable = $control.Current.ControlType -in @(
            [Windows.Automation.ControlType]::Button,
            [Windows.Automation.ControlType]::SplitButton
        ) -or $control.Current.ClassName -eq "Button"
        if (($nameMatches -and $clickable) -or ($control.Current.AutomationId -eq $standardId -and
            $control.Current.ControlType -eq [Windows.Automation.ControlType]::Pane -and $clickable)) {
            return $control
        }
    }
    return $null
}

function Invoke-Control([Windows.Automation.AutomationElement]$Control) {
    $invoke = $null
    if ($Control.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$invoke)) {
        ([Windows.Automation.InvokePattern]$invoke).Invoke()
        return
    }
    if ($Control.Current.NativeWindowHandle -ne 0) {
        if ($UseAsynchronousClick) {
            if (-not [TinyLogicDialogNative]::PostMessage(
                [IntPtr]$Control.Current.NativeWindowHandle,
                0x00F5,
                [IntPtr]::Zero,
                [IntPtr]::Zero
            )) { throw "PostMessage failed for '$($Control.Current.Name)'" }
        } else {
            [void][TinyLogicDialogNative]::SendMessage(
                [IntPtr]$Control.Current.NativeWindowHandle,
                0x00F5,
                [IntPtr]::Zero,
                [IntPtr]::Zero
            )
        }
        return
    }
    throw "Control '$($Control.Current.Name)' has no invokable UI Automation pattern"
}

if ($Action -eq "cancel") {
    $button = Find-Button @("Cancel", "Annulla")
    if ($null -eq $button) { throw "Cancel button was not found" }
    if (-not [TinyLogicDialogNative]::PostMessage(
        [IntPtr]$dialog.Current.NativeWindowHandle,
        0x0111,
        [IntPtr]2,
        [IntPtr]$button.Current.NativeWindowHandle
    )) { throw "WM_COMMAND/IDCANCEL failed" }
    [PSCustomObject]@{ action = $Action; dialog = $dialog.Current.Name; invoked = $true } | ConvertTo-Json -Compress
    exit 0
}

if ([string]::IsNullOrWhiteSpace($Path)) { throw "Path is required for $Action" }
$edits = $dialog.FindAll(
    [Windows.Automation.TreeScope]::Descendants,
    [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::ControlTypeProperty,
        [Windows.Automation.ControlType]::Edit
    )
)
$fileName = $null
foreach ($edit in $edits) {
    if ($edit.Current.AutomationId -eq "1001" -or $edit.Current.Name -match 'File name|Nome file') {
        $fileName = $edit
        break
    }
}
if ($null -eq $fileName) {
    $controls = $dialog.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($control in $controls) {
        if ($control.Current.AutomationId -eq "1001" -and
            $control.Current.ControlType -eq [Windows.Automation.ControlType]::Pane -and
            $control.Current.Name -notmatch '^Indirizzo:|^Address:') {
            $fileName = $control
            break
        }
    }
}
if ($null -eq $fileName) { throw "File-name edit control was not found" }

$fullPath = [IO.Path]::GetFullPath($Path)
$dialogValue = if ($FileNameOnly) { [IO.Path]::GetFileName($fullPath) } else { $fullPath }
$valuePattern = $null
if ($fileName.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$valuePattern)) {
    ([Windows.Automation.ValuePattern]$valuePattern).SetValue($dialogValue)
} else {
    if ($fileName.Current.NativeWindowHandle -eq 0) {
        throw "File-name control has no writable UI Automation pattern"
    }
    if (-not [TinyLogicDialogNative]::SetWindowText([IntPtr]$fileName.Current.NativeWindowHandle, $dialogValue)) {
        throw "SetWindowText failed for the file-name control"
    }
    $changeNotification = [IntPtr]((0x0300 -shl 16) -bor 1001)
    [void][TinyLogicDialogNative]::SendMessage(
        [IntPtr]$dialog.Current.NativeWindowHandle,
        0x0111,
        $changeNotification,
        [IntPtr]$fileName.Current.NativeWindowHandle
    )
}
$names = if ($Action -eq "save") { @("Save", "Salva") } else { @("Open", "Apri") }
$button = Find-Button $names
if ($null -eq $button) { throw "$Action button was not found" }
$buttonName = $button.Current.Name
$buttonAutomationId = $button.Current.AutomationId
$buttonControlType = $button.Current.ControlType.ProgrammaticName
if (-not [TinyLogicDialogNative]::PostMessage(
    [IntPtr]$dialog.Current.NativeWindowHandle,
    0x0111,
    [IntPtr]1,
    [IntPtr]$button.Current.NativeWindowHandle
)) { throw "WM_COMMAND/IDOK failed" }

# With a fully qualified name, the Windows Common Item Dialog may use the
# first default action to navigate to the parent and leave the same dialog
# open with only the file name selected. Invoke the default action once more
# only when that exact native dialog is still present.
Start-Sleep -Milliseconds 300
$sameDialogStillOpen = $false
$windowsAfterFirstAction = [Windows.Automation.AutomationElement]::RootElement.FindAll(
    [Windows.Automation.TreeScope]::Children,
    [Windows.Automation.Condition]::TrueCondition
)
foreach ($window in $windowsAfterFirstAction) {
    if ($window.Current.ProcessId -eq $ProcessId -and
        $window.Current.NativeWindowHandle -eq $dialog.Current.NativeWindowHandle) {
        $sameDialogStillOpen = $true
        break
    }
}
if ($sameDialogStillOpen) {
    [void][TinyLogicDialogNative]::PostMessage(
        [IntPtr]$dialog.Current.NativeWindowHandle,
        0x0111,
        [IntPtr]1,
        [IntPtr]$button.Current.NativeWindowHandle
    )
}

# An overwrite confirmation is a second top-level native dialog owned by the
# same process. Confirm only when the requested action is Save.
if ($Action -eq "save") {
    $confirmationDeadline = [DateTime]::UtcNow.AddSeconds(2)
    while ([DateTime]::UtcNow -lt $confirmationDeadline) {
        Start-Sleep -Milliseconds 50
        $windows = [Windows.Automation.AutomationElement]::RootElement.FindAll(
            [Windows.Automation.TreeScope]::Children,
            [Windows.Automation.Condition]::TrueCondition
        )
        $confirmation = $null
        foreach ($window in $windows) {
            if ($window.Current.ProcessId -eq $ProcessId -and
                $window.Current.ControlType -eq [Windows.Automation.ControlType]::Window -and
                $window.Current.NativeWindowHandle -ne $dialog.Current.NativeWindowHandle -and
                $window.Current.Name -match 'Confirm|Conferma') {
                $confirmation = $window
                break
            }
        }
        if ($null -ne $confirmation) {
            $dialog = $confirmation
            $yes = Find-Button @("Yes", "Sì", "Si")
            $yesId = 6
            if ($null -ne $yes -and $yes.Current.AutomationId -match '^\d+$') { $yesId = [int]$yes.Current.AutomationId }
            [void][TinyLogicDialogNative]::PostMessage(
                [IntPtr]$confirmation.Current.NativeWindowHandle,
                0x0111,
                [IntPtr]$yesId,
                $(if ($null -eq $yes) { [IntPtr]::Zero } else { [IntPtr]$yes.Current.NativeWindowHandle })
            )
            break
        }
    }
}

[PSCustomObject]@{
    action = $Action
    dialog = $dialog.Current.Name
    selectedPath = [IO.Path]::GetFullPath($Path)
    selectedButton = $buttonName
    selectedButtonAutomationId = $buttonAutomationId
    selectedButtonControlType = $buttonControlType
    invoked = $true
} | ConvertTo-Json -Compress
