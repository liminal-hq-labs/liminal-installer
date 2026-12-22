# Installs, repairs and uninstalls with `liminal-canvas.exe` headless, then drives its window through UI Automation: the heading, a disabled Next until the licence is accepted, and Esc to exit code 3.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
param(
	[Parameter(Mandatory)][string]$Exe,
	[Parameter(Mandatory)][string]$Lip,
	[string]$Scratch = (Join-Path ([IO.Path]::GetTempPath()) 'liminal-canvas-smoke'),
	[string]$Dump = (Join-Path ([IO.Path]::GetTempPath()) 'liminal-canvas-uia.txt')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type -Namespace LiminalSmoke -Name User32 -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr window);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
'@

$setup = Join-Path $Scratch 'setup'
$app = Join-Path $Scratch 'app'
New-Item -ItemType Directory -Force $setup | Out-Null
$program = Join-Path $setup 'liminal-canvas.exe'
Copy-Item $Exe $program -Force
Copy-Item $Lip (Join-Path $setup 'payload.lip') -Force
Set-Content -Path $Dump -Value '' -Encoding utf8

# The release build is a windowed program, so the shell has to be told to wait for it.
function Invoke-Setup([string]$Path, [string[]]$Arguments) {
	$out = Join-Path $Scratch 'out.txt'
	$err = Join-Path $Scratch 'err.txt'
	$run = Start-Process $Path -ArgumentList $Arguments -PassThru -Wait -RedirectStandardOutput $out -RedirectStandardError $err
	Get-Content $out, $err | Write-Host
	if ($run.ExitCode -ne 0) { throw "$($Arguments -join ' ') exited with $($run.ExitCode)" }
}

Invoke-Setup $program @('--headless', '--answer', 'licence.accepted=yes', 'install', '--install-dir', "`"$app`"")
$kept = Join-Path $app '.liminal\runner\liminal-canvas.exe'
if (-not (Test-Path $kept)) { throw 'the install kept no runner' }
Invoke-Setup $kept @('--headless', 'repair', '--install-dir', "`"$app`"")
Invoke-Setup $kept @('--headless', 'uninstall', '--install-dir', "`"$app`"")
for ($i = 0; $i -lt 100 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 100 }
if (Test-Path $app) { throw 'the uninstall left the install folder' }
Write-Host 'headless ok: install, repair and uninstall'

$window = Start-Process $program -ArgumentList @('install', '--install-dir', "`"$app`"") -PassThru
try {
	$deadline = (Get-Date).AddSeconds(30)
	while ($window.MainWindowHandle -eq 0 -and -not $window.HasExited -and (Get-Date) -lt $deadline) {
		Start-Sleep -Milliseconds 100
		$window.Refresh()
	}
	if ($window.HasExited -and $window.ExitCode -eq 4) {
		Write-Host '::warning::this session cannot show a window (exit code 4), so only the headless half ran'
		exit 0
	}
	if ($window.HasExited) { throw "the program exited with $($window.ExitCode) before a window showed" }
	if ($window.MainWindowHandle -eq 0) { throw 'no window within 30 seconds' }
	$handle = $window.MainWindowHandle
	$root = [System.Windows.Automation.AutomationElement]::FromHandle($handle)

	# Polls the tree: it is built when a client first asks, and a page change replaces it.
	function Wait-Element([string]$What, [scriptblock]$Match) {
		$until = (Get-Date).AddSeconds(20)
		do {
			$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
			$found = $all | Where-Object $Match | Select-Object -First 1
			if ($found) { return $found }
			Start-Sleep -Milliseconds 250
		} while ((Get-Date) -lt $until)
		& "$PSScriptRoot\uia.ps1" -Handle $handle -Out $Dump -Title "failed: no $What"
		throw "no $What in the window"
	}
	function Find-Button([string]$Name) {
		Wait-Element "button '$Name'" { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and $_.Current.Name -eq $Name }
	}

	# accesskit names a heading through the localized control type and sets no HeadingLevel (D262).
	$heading = Wait-Element 'heading' { $_.Current.LocalizedControlType -eq 'heading' }
	Write-Host "welcome heading: $($heading.Current.Name)"
	& "$PSScriptRoot\uia.ps1" -Handle $handle -Out $Dump -Title 'welcome'
	(Find-Button 'Next').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()

	$accept = Wait-Element 'licence choice' { $_.Current.Name -eq 'I accept the agreement' -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::RadioButton }
	& "$PSScriptRoot\uia.ps1" -Handle $handle -Out $Dump -Title 'licence'
	if ((Find-Button 'Next').Current.IsEnabled) { throw 'Next is enabled before the licence choice' }
	$pattern = $null
	if ($accept.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) {
		$pattern.Select()
	} elseif ($accept.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
		$pattern.Toggle()
	} else {
		$accept.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
	}
	$null = Wait-Element 'enabled Next' { $_.Current.Name -eq 'Next' -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and $_.Current.IsEnabled }
	Write-Host 'licence ok: Next is disabled until the agreement is accepted'

	$null = [LiminalSmoke.User32]::SetForegroundWindow($handle)
	Start-Sleep -Milliseconds 500
	if ([LiminalSmoke.User32]::GetForegroundWindow() -eq $handle) {
		[System.Windows.Forms.SendKeys]::SendWait('{ESC}')
		Write-Host 'sent Esc'
	} else {
		Write-Host '::warning::the window could not take the keyboard, so Cancel was pressed through UI Automation in place of Esc'
		(Find-Button 'Cancel').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
	}

	# "Exit setup?" is a window of its own, so it is looked for across the process's windows.
	$mine = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $window.Id)
	$named = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Exit setup')
	$exit = $null
	$until = (Get-Date).AddSeconds(20)
	while (-not $exit -and (Get-Date) -lt $until) {
		foreach ($top in [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $mine)) {
			$exit = $top.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $named)
			if ($exit) { break }
		}
		if (-not $exit) { Start-Sleep -Milliseconds 250 }
	}
	if (-not $exit) { throw 'the "Exit setup?" window did not show' }
	$exit.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
	if (-not $window.WaitForExit(20000)) { throw 'the program did not exit' }
	if ($window.ExitCode -ne 3) { throw "expected exit code 3, got $($window.ExitCode)" }
	if (Test-Path $app) { throw 'a cancelled install left the install folder' }
	Write-Host 'window ok: exit code 3 and nothing installed'
} finally {
	if (-not $window.HasExited) { $window.Kill() }
}
