// The web runner's wire types, read and written as JSON: what li_setup.dll sends and takes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Text.Json.Nodes;
using System.Text.Json.Serialization;

namespace LiminalSetup;

// These mirror `crates/li-render-web/src/wire.rs` (generated for TypeScript in `packages/protocol`). Only
// the members the shell reads are here; JSON members it does not know are ignored.

public sealed class RunProduct
{
  public string Id { get; set; } = "";
  public string Name { get; set; } = "";
  public string Publisher { get; set; } = "";
  public string Version { get; set; } = "";
}

public sealed class RunComponent
{
  public string Id { get; set; } = "";
  public string Name { get; set; } = "";
  public bool Required { get; set; }
}

/// The window the run asks for: the size the theme's look opens at and the target's `[target.window]` settings
/// (`titlebar` is `native` or `custom`, `backdrop` is `mica`, `acrylic` or `none`, `accent` is `system` or `theme`).
public sealed class RunWindow
{
  public int Width { get; set; }
  public int Height { get; set; }
  public string? Titlebar { get; set; }
  public string? Backdrop { get; set; }
  public string? Accent { get; set; }
}

public sealed class RunInfo
{
  public string Mode { get; set; } = "install";
  public RunProduct Product { get; set; } = new();
  public string Target { get; set; } = "";
  public string Renderer { get; set; } = "";
  public string? Theme { get; set; }
  public string Look { get; set; } = "";
  public RunWindow Window { get; set; } = new();
  public string InstallDir { get; set; } = "";
  public List<RunComponent> Components { get; set; } = new();
}

/// One layout node. `Props` holds the node's open properties as JSON.
public sealed class Node
{
  public string Kind { get; set; } = "";
  public string? Bind { get; set; }
  public JsonObject? Props { get; set; }
  public List<Node>? Children { get; set; }
}

public sealed class PageView
{
  public string Step { get; set; } = "";
  /// `page`, `commit` or `finish`.
  public string Kind { get; set; } = "page";
  public int Index { get; set; }
  public Node? Layout { get; set; }
  public JsonObject State { get; set; } = new();
  public Dictionary<string, string> Vars { get; set; } = new();
  public List<string> Problems { get; set; } = new();
  public List<string> Disabled { get; set; } = new();
}

public sealed class ProgressView
{
  public string Phase { get; set; } = "";
  public string? File { get; set; }
  public int FilesDone { get; set; }
  public int FilesTotal { get; set; }
  public double Total { get; set; }
  public double FileFraction { get; set; }
  public double FreeFraction { get; set; } = 1;
  public bool LowSpace { get; set; }
  public Dictionary<string, string> Vars { get; set; } = new();
}

public sealed class PageAnswer
{
  public string Action { get; set; } = "next";
  public JsonObject State { get; set; } = new();
}

public sealed class PageUpdate
{
  public List<string> Disabled { get; set; } = new();
  public Dictionary<string, string> Vars { get; set; } = new();
}

[JsonSourceGenerationOptions(
	PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower,
	PropertyNameCaseInsensitive = true,
	DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
	ReadCommentHandling = System.Text.Json.JsonCommentHandling.Skip
)]
[JsonSerializable(typeof(RunInfo))]
[JsonSerializable(typeof(PageView))]
[JsonSerializable(typeof(ProgressView))]
[JsonSerializable(typeof(PageAnswer))]
[JsonSerializable(typeof(PageUpdate))]
[JsonSerializable(typeof(List<string>))]
internal sealed partial class WireJson : JsonSerializerContext
{
}
