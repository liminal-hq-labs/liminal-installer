// The shell's entry point: its own switches, then the run, and exit code 4 when the window cannot start.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.XamlTypeInfo;

namespace LiminalSetup;

/// The command line: a few switches of the shell's own, and everything else for the runner (`install`,
/// `uninstall`, `--install-dir`, `--lip`, `--headless`, `--answer`, and the rest of `liminal-engine --help`).
public sealed class Options
{
  /// `light` or `dark`: overrides the system's theme (for pictures and tests).
  public string? Theme;
  /// `native` or `custom`; `mica`, `acrylic` or `none`: the `[target.window]` keys, until the run carries them.
  public string? Titlebar;
  public string? Backdrop;
  public string? Accent;
  public bool Headless;
  public List<string> RunnerArgs = new();

  public static Options Parse(string[] args)
  {
	var options = new Options();
	for (var i = 0; i < args.Length; i++)
	{
	  switch (args[i])
	  {
		case "--theme" when i + 1 < args.Length:
		  options.Theme = args[++i];
		  break;
		case "--titlebar" when i + 1 < args.Length:
		  options.Titlebar = args[++i];
		  break;
		case "--backdrop" when i + 1 < args.Length:
		  options.Backdrop = args[++i];
		  break;
		case "--accent" when i + 1 < args.Length:
		  options.Accent = args[++i];
		  break;
		default:
		  if (args[i] == "--headless")
		  {
			options.Headless = true;
		  }
		  options.RunnerArgs.Add(args[i]);
		  break;
	  }
	}
	return options;
  }
}

/// The product's icon, which the pack carries beside the shell.
internal static class Icon
{
  public static string? Find() =>
	  Directory.EnumerateFiles(AppContext.BaseDirectory, "*.ico").OrderBy(f => f, StringComparer.OrdinalIgnoreCase).FirstOrDefault();
}

public static class Program
{
  /// What the process exits with: the run's code, 4 when the window could not start.
  public static int ExitCode = 4;

  /// Whether a window has been shown; a failure before that is the "cannot start" exit.
  public static bool WindowShown;

  [STAThread]
  static int Main(string[] args)
  {
	if (Startup.LeavePackageIdentity(args) is int copyExitCode)
	{
	  return copyExitCode;
	}
	var options = Options.Parse(args);
	try
	{
	  Startup.LoadWindowsAppRuntime();
	  if (Native.li_abi_version() != Native.AbiVersion)
	  {
		Log("li_setup.dll speaks another ABI version than this shell");
		return 4;
	  }
	  if (options.Headless)
	  {
		return Headless(options);
	  }
	  WinRT.ComWrappersSupport.InitializeComWrappers();
	  Application.Start(callbackParams =>
	  {
		SynchronizationContext.SetSynchronizationContext(new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
		_ = new App(options);
	  });
	}
	catch (Exception e)
	{
	  Log(e.ToString());
	  return 4;
	}
	return ExitCode;
  }

  /// `--headless`: the library answers the pages itself from `--answer`; no window, no WinUI.
  static unsafe int Headless(Options options)
  {
	var args = JsonSerializer.Serialize(options.RunnerArgs, WireJson.Default.ListString);
	var bytes = System.Text.Encoding.UTF8.GetBytes(args + "\0");
	var table = new LiCallbacks { Size = (uint)sizeof(LiCallbacks), Message = &HeadlessMessage };
	fixed (byte* json = bytes)
	{
	  return Native.li_run(json, &table);
	}
  }

  [UnmanagedCallersOnly(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvCdecl)])]
  static unsafe void HeadlessMessage(nint user, byte* kind, byte* text)
  {
	var message = Marshal.PtrToStringUTF8((nint)text) ?? "";
	if (message.Length > 0)
	{
	  Console.Error.WriteLine(message);
	  Log(message);
	}
  }

  /// A line in `%TEMP%\liminal-setup-winui.log`, for a run that has no window to say what went wrong.
  public static void Log(string line)
  {
	try
	{
	  File.AppendAllText(Path.Combine(Path.GetTempPath(), "liminal-setup-winui.log"), $"{DateTime.Now:O} {line}\r\n");
	}
	catch (IOException)
	{
	}
	catch (UnauthorizedAccessException)
	{
	}
  }
}

/// The Application with no App.xaml: it loads the Fluent control styles itself and answers XAML type lookups
/// through WinUI's own metadata provider. `partial` so CsWinRT can generate the provider's vtable (Native AOT
/// fails at start without it).
public sealed partial class App : Application, IXamlMetadataProvider
{
  readonly XamlControlsXamlMetaDataProvider provider = new();
  readonly Options options;
  SetupWindow? window;

  public App(Options options)
  {
	this.options = options;
	if (options.Theme == "dark")
	{
	  RequestedTheme = ApplicationTheme.Dark;
	}
	else if (options.Theme == "light")
	{
	  RequestedTheme = ApplicationTheme.Light;
	}
	UnhandledException += (_, e) =>
	{
	  Program.Log(e.Exception.ToString());
	  if (!Program.WindowShown)
	  {
		e.Handled = true;
		Program.ExitCode = 4;
		Exit();
	  }
	};
  }

  protected override void OnLaunched(LaunchActivatedEventArgs args)
  {
	Resources.MergedDictionaries.Add(new XamlControlsResources());
	window = new SetupWindow(options);
	window.Activated += (_, _) => Program.WindowShown = true;
  }

  public IXamlType GetXamlType(Type type) => provider.GetXamlType(type);

  public IXamlType GetXamlType(string fullName) => provider.GetXamlType(fullName);

  public XmlnsDefinition[] GetXmlnsDefinitions() => provider.GetXmlnsDefinitions();
}
