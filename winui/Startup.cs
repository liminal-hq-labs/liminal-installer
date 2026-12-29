// Start-up before the Windows App SDK loads: leaving a package identity the shell was started with, then loading the runtime.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;

namespace LiminalSetup;

/// Settings' Installed apps list starts an entry's `UninstallString` with Settings' own package identity
/// (`windows.immersivecontrolpanel`) and no application id. The Windows App SDK cannot load into such a process:
/// a static constructor in `Microsoft.WindowsAppRuntime.dll` (the notifications' telemetry helper) sees a package,
/// asks for the application id, gets `APPMODEL_ERROR_NO_APPLICATION` and throws inside `DllMain`, which ends the
/// process with `0xC0000409`. Only the first process carries that identity, so the shell starts itself again,
/// before the runtime loads, and the copy runs without it. The runtime's own auto-initializer is switched off in
/// the project (`WindowsAppSdkUndockedRegFreeWinRTInitialize`) because it loads the runtime before `Main`.
internal static partial class Startup
{
  /// Set in the copy's environment: a copy never starts another.
  const string Relaunched = "LIMINAL_SETUP_RELAUNCHED";

  /// `1` makes the shell act as if it had a package identity, so the smoke test can run the relaunch.
  const string AssumePackaged = "LIMINAL_SETUP_ASSUME_PACKAGED";

  const int ErrorInsufficientBuffer = 122;

  [LibraryImport("kernel32.dll")]
  private static partial int GetCurrentPackageFullName(ref uint length, nint name);

  [LibraryImport("Microsoft.WindowsAppRuntime.dll")]
  private static partial int WindowsAppRuntime_EnsureIsLoaded();

  /// Whether the process has a package identity: an unpackaged program has one only when its starter lent it.
  static bool HasPackageIdentity()
  {
	uint length = 0;
	return GetCurrentPackageFullName(ref length, 0) == ErrorInsufficientBuffer
		|| Environment.GetEnvironmentVariable(AssumePackaged) == "1";
  }

  /// With a package identity, runs the same command line in a copy of this program, which has none, and returns
  /// the copy's exit code; otherwise null, and this process carries on.
  public static int? LeavePackageIdentity(string[] args)
  {
	if (!HasPackageIdentity())
	{
	  return null;
	}
	if (Environment.GetEnvironmentVariable(Relaunched) == "1")
	{
	  Program.Log("started again, and still with a package identity");
	  return null;
	}
	Program.Log("started with another program's package identity; starting again without it");
	var info = new ProcessStartInfo(Environment.ProcessPath ?? Path.Combine(AppContext.BaseDirectory, "LiminalSetup.exe"))
	{
	  UseShellExecute = false,
	};
	foreach (var arg in args)
	{
	  info.ArgumentList.Add(arg);
	}
	info.Environment[Relaunched] = "1";
	info.Environment.Remove(AssumePackaged);
	using var copy = Process.Start(info);
	if (copy is null)
	{
	  Program.Log("could not start again");
	  return 4;
	}
	copy.WaitForExit();
	return copy.ExitCode;
  }

  /// What the Windows App SDK's self-contained auto-initializer does as a module initializer
  /// (`UndockedRegFreeWinRT-AutoInitializer.cs`, 2.7.2): the base folder and its owner, then the runtime itself.
  public static void LoadWindowsAppRuntime()
  {
	Environment.SetEnvironmentVariable("MICROSOFT_WINDOWSAPPRUNTIME_BASE_DIRECTORY", AppContext.BaseDirectory);
	Environment.SetEnvironmentVariable("MICROSOFT_WINDOWSAPPRUNTIME_BASE_DIRECTORY_PID", Environment.ProcessId.ToString(CultureInfo.InvariantCulture));
	WindowsAppRuntime_EnsureIsLoaded();
  }
}
