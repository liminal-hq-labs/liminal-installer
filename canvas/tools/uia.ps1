# Dumps the UI Automation tree under a window, one element to a line.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
param(
	[Parameter(Mandatory)][IntPtr]$Handle,
	[Parameter(Mandatory)][string]$Out,
	[string]$Title = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
# HeadingLevel has no managed property; 30173 is its id. It reads 80050 (none) up to 80059 (level 9).
$headingLevel = [System.Windows.Automation.AutomationProperty]::LookupById(30173)
$root = [System.Windows.Automation.AutomationElement]::FromHandle($Handle)
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker

function Write-Element($element, [int]$depth) {
	$now = $element.Current
	$level = if ($headingLevel) { $element.GetCurrentPropertyValue($headingLevel) } else { '' }
	'{0}{1} ({2}) name="{3}" id="{4}" enabled={5} focusable={6} accesskey="{7}" heading={8}' -f ('  ' * $depth),
		($now.ControlType.ProgrammaticName -replace '^ControlType\.', ''), $now.LocalizedControlType, $now.Name,
		$now.AutomationId, $now.IsEnabled, $now.IsKeyboardFocusable, $now.AccessKey, $level
	$child = $walker.GetFirstChild($element)
	while ($child) {
		Write-Element $child ($depth + 1)
		$child = $walker.GetNextSibling($child)
	}
}

$lines = @("== $Title") + @(Write-Element $root 0)
$lines | Add-Content -Path $Out -Encoding utf8
