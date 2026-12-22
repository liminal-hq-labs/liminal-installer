// li_setup.dll from C#: the callback table, the exported functions and the run on its worker thread.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.UI.Dispatching;

namespace LiminalSetup;

/// The callback table of `crates/li-setup-ffi` (`LiCallbacks`), field for field.
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct LiCallbacks
{
  public uint Size;
  public nint User;
  public delegate* unmanaged[Cdecl]<nint, byte*, void> Info;
  public delegate* unmanaged[Cdecl]<nint, byte*, byte*> Page;
  public delegate* unmanaged[Cdecl]<nint, byte*, int> Progress;
  public delegate* unmanaged[Cdecl]<nint, byte*, byte*, void> Message;
  public delegate* unmanaged[Cdecl]<nint, byte*, void> Release;
}

internal static unsafe partial class Native
{
  public const uint AbiVersion = 2;

  [LibraryImport("li_setup")]
  public static partial uint li_abi_version();

  [LibraryImport("li_setup")]
  public static partial int li_run(byte* argsJson, LiCallbacks* callbacks);

  [LibraryImport("li_setup")]
  public static partial byte* li_update(byte* stateJson);

  [LibraryImport("li_setup")]
  public static partial byte* li_browsed(byte* folder);

  [LibraryImport("li_setup")]
  public static partial void li_free(byte* text);

  [LibraryImport("li_setup")]
  public static partial void li_cancel();
}

/// What the run shows its window: the events of one `li_run`, delivered on the UI thread.
internal interface IRunView
{
  void Info(RunInfo info);
  /// A page. For a page that waits, `answer` takes the person's `PageAnswer` as JSON (null cancels).
  void Page(PageView page, Action<string?> answer);
  void Progress(ProgressView progress);
  /// The run ended: its exit code, how it ended (`done`, `cancelled` or `failed`) and the failure's text.
  void Ended(int code, string kind, string text);
}

/// One `li_run` on a worker thread. The library calls back on that thread; each callback posts to the UI
/// thread and, for a page that waits, blocks until the window answers.
internal sealed unsafe class Run
{
  readonly DispatcherQueue ui;
  readonly IRunView view;
  readonly string argsJson;
  string endKind = "";
  string endText = "";
  volatile bool keepGoing = true;
  TaskCompletionSource<string?>? waiting;

  public Run(DispatcherQueue ui, IRunView view, IReadOnlyList<string> args)
  {
	this.ui = ui;
	this.view = view;
	argsJson = JsonSerializer.Serialize(args.ToList(), WireJson.Default.ListString);
  }

  public void Start()
  {
	var thread = new Thread(Work) { Name = "li-setup run", IsBackground = true };
	thread.Start();
  }

  /// Cancels the page that waits or the commit; the engine rolls back and the run ends with `cancelled`.
  public void Cancel()
  {
	keepGoing = false;
	Native.li_cancel();
	waiting?.TrySetResult(null);
  }

  /// What changed on the page when its values became `state`.
  public PageUpdate? Update(string stateJson)
  {
	var bytes = Utf8(stateJson);
	fixed (byte* state = bytes)
	{
	  var reply = Native.li_update(state);
	  if (reply is null)
	  {
		return null;
	  }
	  try
	  {
		return JsonSerializer.Deserialize(Marshal.PtrToStringUTF8((nint)reply)!, WireJson.Default.PageUpdate);
	  }
	  finally
	  {
		Native.li_free(reply);
	  }
	}
  }

  /// The install folder a picked folder stands for; the pick itself when the library has no run.
  public string Browsed(string picked)
  {
	var bytes = Utf8(picked);
	fixed (byte* folder = bytes)
	{
	  var reply = Native.li_browsed(folder);
	  if (reply is null)
	  {
		return picked;
	  }
	  try
	  {
		return Marshal.PtrToStringUTF8((nint)reply)!;
	  }
	  finally
	  {
		Native.li_free(reply);
	  }
	}
  }

  static byte[] Utf8(string text) => System.Text.Encoding.UTF8.GetBytes(text + "\0");

  void Work()
  {
	var handle = GCHandle.Alloc(this);
	int code;
	try
	{
	  var table = new LiCallbacks
	  {
		Size = (uint)sizeof(LiCallbacks),
		User = GCHandle.ToIntPtr(handle),
		Info = &OnInfo,
		Page = &OnPage,
		Progress = &OnProgress,
		Message = &OnMessage,
		Release = &OnRelease,
	  };
	  fixed (byte* args = Utf8(argsJson))
	  {
		code = Native.li_run(args, &table);
	  }
	}
	catch (Exception e)
	{
	  endKind = "failed";
	  endText = e.Message;
	  code = 1;
	}
	finally
	{
	  handle.Free();
	}
	ui.TryEnqueue(() => view.Ended(code, endKind, endText));
  }

  static Run Of(nint user) => (Run)GCHandle.FromIntPtr(user).Target!;

  static string Read(byte* text) => Marshal.PtrToStringUTF8((nint)text) ?? "";

  [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
  static void OnInfo(nint user, byte* json)
  {
	var run = Of(user);
	var info = JsonSerializer.Deserialize(Read(json), WireJson.Default.RunInfo);
	if (info is not null)
	{
	  run.ui.TryEnqueue(() => run.view.Info(info));
	}
  }

  [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
  static byte* OnPage(nint user, byte* json)
  {
	var run = Of(user);
	var page = JsonSerializer.Deserialize(Read(json), WireJson.Default.PageView);
	if (page is null)
	{
	  return null;
	}
	if (page.Kind == "commit")
	{
	  run.ui.TryEnqueue(() => run.view.Page(page, _ => { }));
	  return null;
	}
	var answer = new TaskCompletionSource<string?>(TaskCreationOptions.RunContinuationsAsynchronously);
	run.waiting = answer;
	if (!run.ui.TryEnqueue(() => run.view.Page(page, text => answer.TrySetResult(text))))
	{
	  return null;
	}
	var reply = answer.Task.GetAwaiter().GetResult();
	run.waiting = null;
	return reply is null ? null : (byte*)Marshal.StringToCoTaskMemUTF8(reply);
  }

  [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
  static int OnProgress(nint user, byte* json)
  {
	var run = Of(user);
	var progress = JsonSerializer.Deserialize(Read(json), WireJson.Default.ProgressView);
	if (progress is not null)
	{
	  run.ui.TryEnqueue(() => run.view.Progress(progress));
	}
	return run.keepGoing ? 1 : 0;
  }

  [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
  static void OnMessage(nint user, byte* kind, byte* text)
  {
	var run = Of(user);
	run.endKind = Read(kind);
	run.endText = Read(text);
  }

  [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
  static void OnRelease(nint user, byte* text) => Marshal.FreeCoTaskMem((nint)text);
}
