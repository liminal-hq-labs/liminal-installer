# Publishes the shell, adds li_setup.dll, prunes what a setup program never shows, and gates the size.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
param(
	[Parameter(Mandatory)][string]$Dll,
	[string]$Out = "$PSScriptRoot\..\out\shell",
	[string[]]$Languages = @('en-US'),
	[long]$MaxBytes = 70MB,
	[int]$MaxFiles = 240,
	[long]$MaxZipBytes = 27MB,
	[long]$MaxDllBytes = 6MB,
	[string]$Zip = ''
)
$ErrorActionPreference = 'Stop'
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$project = Join-Path $PSScriptRoot '..\LiminalSetup.csproj'
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
& dotnet publish $project -c Release -r win-x64 -o $Out -nologo -v:m -p:RestoreLockedMode=true
if ($LASTEXITCODE -ne 0) { throw "dotnet publish failed ($LASTEXITCODE)" }
$dllSize = (Get-Item $Dll).Length
if ($dllSize -gt $MaxDllBytes) { throw "li_setup.dll is $dllSize bytes, over $MaxDllBytes" }
Copy-Item $Dll (Join-Path $Out 'li_setup.dll')

# Pruning: the .mui string folders of languages the project does not ship.
$before = (Get-ChildItem -Recurse -File $Out | Measure-Object Length -Sum).Sum
foreach ($dir in Get-ChildItem -Directory $Out) {
	$mui = Get-ChildItem -Recurse -File -Filter *.mui $dir.FullName -ErrorAction SilentlyContinue
	if ($mui -and ($Languages -notcontains $dir.Name)) { Remove-Item -Recurse -Force $dir.FullName }
}
$files = Get-ChildItem -Recurse -File $Out
$bytes = ($files | Measure-Object Length -Sum).Sum
"pruned: {0:N1} MB -> {1:N1} MB, {2} files" -f ($before / 1MB), ($bytes / 1MB), $files.Count

if ($Zip -ne '') {
	if (Test-Path $Zip) { Remove-Item $Zip }
	Compress-Archive -Path "$Out\*" -DestinationPath $Zip -CompressionLevel Optimal
	$zipBytes = (Get-Item $Zip).Length
	"zip: {0:N1} MB" -f ($zipBytes / 1MB)
	if ($zipBytes -gt $MaxZipBytes) { throw "the zip is $zipBytes bytes, over $MaxZipBytes" }
}
if ($bytes -gt $MaxBytes) { throw "the shell folder is $bytes bytes, over $MaxBytes" }
if ($files.Count -gt $MaxFiles) { throw "the shell folder has $($files.Count) files, over $MaxFiles" }
"size gate ok: {0:N1} MB, {1} files, li_setup.dll {2:N1} MB" -f ($bytes / 1MB), $files.Count, ($dllSize / 1MB)
