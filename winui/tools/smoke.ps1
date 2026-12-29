# Starts the shell on a staged bundle, checks the page through UI Automation, cancels it and expects exit code 3.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
param(
	[Parameter(Mandatory)][string]$Shell,
	[Parameter(Mandatory)][string]$Bundle,
	[string]$Scratch = (Join-Path ([IO.Path]::GetTempPath()) 'liminal-winui-smoke')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Copy-Item (Join-Path $Bundle 'payload.lip') (Join-Path $Shell 'payload.lip') -Force
$install = Join-Path $Scratch 'app'
$proc = Start-Process (Join-Path $Shell 'LiminalSetup.exe') -ArgumentList @('install', '--install-dir', "`"$install`"") -PassThru
$deadline = (Get-Date).AddSeconds(30)
while ($proc.MainWindowHandle -eq 0 -and -not $proc.HasExited -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 50; $proc.Refresh() }
if ($proc.HasExited) { throw "the shell exited with $($proc.ExitCode) before a window showed" }
Start-Sleep -Seconds 2
$root = [System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$headingId = [System.Windows.Automation.AutomationProperty]::LookupById(30173)
$headings = @($all | Where-Object { $_.GetCurrentPropertyValue($headingId) -eq 1 })
"window '$($root.Current.Name)': $($all.Count) elements, $($headings.Count) heading(s) at level 1"
if ($headings.Count -lt 1) { throw 'no HeadingLevel1 element on the first page' }
$cancel = $all | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and $_.Current.Name -eq 'Cancel' } | Select-Object -First 1
if (-not $cancel) { throw 'no Cancel button' }
$cancel.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$yes = $null
for ($i = 0; $i -lt 20 -and -not $yes; $i++) {
	Start-Sleep -Milliseconds 250
	$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
	$yes = $all | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and $_.Current.Name -eq 'Yes' } | Select-Object -First 1
}
if (-not $yes) { throw 'the exit dialog did not show' }
$yes.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
if (-not $proc.WaitForExit(20000)) { $proc.Kill(); throw 'the shell did not exit after Cancel' }
if ($proc.ExitCode -ne 3) { throw "expected exit code 3 after Cancel, got $($proc.ExitCode)" }
"smoke ok: heading found, Cancel confirmed, exit code 3"

# Started with a package identity (as Settings' Installed apps list starts an uninstall), the shell starts itself again
# without it and returns the copy's exit code: 2 for an unknown switch.
$log = Join-Path ([IO.Path]::GetTempPath()) 'liminal-setup-winui.log'
$before = if (Test-Path $log) { (Get-Content $log).Count } else { 0 }
$env:LIMINAL_SETUP_ASSUME_PACKAGED = '1'
try {
	$relaunch = Start-Process (Join-Path $Shell 'LiminalSetup.exe') -ArgumentList @('--headless', '--no-such-switch') -PassThru -Wait
} finally {
	Remove-Item Env:\LIMINAL_SETUP_ASSUME_PACKAGED
}
$lines = if (Test-Path $log) { @(Get-Content $log | Select-Object -Skip $before) } else { @() }
if (-not ($lines -match 'starting again without it')) { throw "the shell did not start itself again: $($lines -join ' | ')" }
if ($lines -match 'still with a package identity') { throw 'the copy started again too' }
if ($relaunch.ExitCode -ne 2) { throw "expected the copy's exit code 2, got $($relaunch.ExitCode)" }
"smoke ok: started again without the package identity, exit code 2 passed back"
