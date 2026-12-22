// Turns a page's layout tree into WinUI controls: the node kinds the web runner draws, minus `custom`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Globalization;
using System.Text.Json.Nodes;
using Microsoft.UI;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.UI;
using Colors = Microsoft.UI.Colors;

namespace LiminalSetup;

/// What the page's controls ask of the window that holds them.
internal interface IPageHost
{
  /// A control changed: remember the value and ask the engine which nodes are on now.
  void Changed(string key, JsonNode? value);

  /// A button was pressed.
  void Act(string action);

  /// Shows the folder picker, returns the install folder the pick stands for, or null.
  Task<string?> PickFolder();
}

/// A page, split the way the renderer's frames split it: the side rail, the body, the status meters and the footer.
internal sealed class BuiltPage
{
  public UIElement? Side;
  public UIElement Body = null!;
  public UIElement? Status;
  public UIElement? Note;
  public List<Button> Buttons = new();
  public Button? Default;
  public string Heading = "";
  public string Title = "";
}

internal sealed class PageBuilder
{
  readonly PageView page;
  readonly RunInfo info;
  readonly IPageHost host;
  readonly Dictionary<Node, string> paths;
  readonly Dictionary<string, string> vars;
  readonly JsonObject values;
  HashSet<string> disabled;
  readonly List<(TextBlock Block, string Template)> texts = new();
  readonly List<(string Path, Control Control)> gated = new();
  readonly List<(ProgressBar Bar, TextBlock? Caption, string Template, Node Node)> meters = new();
  readonly List<DispatcherQueueTimer> timers = new();
  ProgressView? progress;

  public PageBuilder(PageView page, RunInfo info, IPageHost host, ProgressView? progress)
  {
	this.page = page;
	this.info = info;
	this.host = host;
	this.progress = progress;
	paths = page.Layout is null ? new(ReferenceEqualityComparer.Instance) : Placeholders.Paths(page.Layout);
	vars = new Dictionary<string, string>(page.Vars);
	if (progress is not null)
	{
	  foreach (var (k, v) in progress.Vars)
	  {
		vars[k] = v;
	  }
	}
	values = (JsonObject)page.State.DeepClone();
	disabled = new HashSet<string>(page.Disabled);
  }

  public JsonObject Values => values;

  /// Stops what the page started (the billboard's timer).
  public void Dispose()
  {
	foreach (var timer in timers)
	{
	  timer.Stop();
	}
	timers.Clear();
  }

  // -------------------------------------------------------------------------------------------
  // Props

  static JsonNode? Prop(Node n, string key) => n.Props is { } p && p.TryGetPropertyValue(key, out var v) ? v : null;

  static string Str(Node n, string key) => Prop(n, key) is JsonValue v && v.TryGetValue<string>(out var s) ? s : "";

  static double Num(Node n, string key, double fallback) =>
	  Prop(n, key) is JsonValue v && v.TryGetValue<double>(out var d) ? d : fallback;

  static bool Flag(Node n, string key) => Prop(n, key) is JsonValue v && v.TryGetValue<bool>(out var b) && b;

  static string Region(Node n) => Str(n, "region");

  string Text(string template) => Placeholders.Fill(template, vars);

  // -------------------------------------------------------------------------------------------
  // The frame

  sealed record Parts(Node Frame, List<Node> Side, List<Node> Footer, List<Node> Status, List<Node> Body);

  /// The backdrop's frame and what it holds, sorted by `region` (the renderer's `split`).
  static Parts Split(Node root)
  {
	var backdrop = root.Kind == "backdrop" ? root : null;
	var inner = backdrop is null ? [root] : backdrop.Children ?? [];
	var frame = inner.FirstOrDefault(n => n.Kind is "dialog" or "window")
		?? new Node { Kind = "window", Children = inner.Where(n => n.Kind != "meter" && Region(n).Length == 0).ToList() };
	var behind = backdrop?.Children ?? [];
	var all = behind.Concat(frame.Children ?? []).ToList();
	bool OnBackdrop(Node n, bool inBackdrop) =>
		n.Kind == "meter"
		&& (Str(n, "place") == "backdrop" || Region(n) == "status" || (inBackdrop && Str(n, "place") != "dialog"));
	var status = all.Where(n => OnBackdrop(n, behind.Contains(n))).ToList();
	var inDialog = behind.Where(n => n.Kind == "meter" && !status.Contains(n) && Region(n).Length == 0);
	return new Parts(
		frame,
		all.Where(n => Region(n) == "side").ToList(),
		all.Where(n => Region(n) == "footer").ToList(),
		status,
		(frame.Children ?? []).Where(n => Region(n).Length == 0 && !status.Contains(n)).Concat(inDialog).ToList()
	);
  }

  public BuiltPage Build()
  {
	var built = new BuiltPage();
	if (page.Layout is null)
	{
	  built.Body = new StackPanel();
	  return built;
	}
	var parts = Split(page.Layout);
	built.Title = Text(Str(parts.Frame, "title"));
	built.Heading = Text(Str(parts.Frame, "label"));
	var body = new StackPanel { Spacing = 14 };
	foreach (var node in parts.Body)
	{
	  if (Draw(node) is { } element)
	  {
		body.Children.Add(element);
	  }
	}
	built.Body = body;
	if (parts.Side.Count > 0)
	{
	  var side = new StackPanel { Spacing = 6 };
	  foreach (var node in parts.Side)
	  {
		if (Draw(node) is { } element)
		{
		  side.Children.Add(element);
		}
	  }
	  built.Side = side;
	}
	if (parts.Status.Count > 0)
	{
	  var status = new StackPanel { Spacing = 8 };
	  foreach (var node in parts.Status)
	  {
		if (Draw(node) is { } element)
		{
		  status.Children.Add(element);
		}
	  }
	  built.Status = status;
	}
	var notes = new StackPanel { Spacing = 2, VerticalAlignment = VerticalAlignment.Center };
	foreach (var footer in parts.Footer)
	{
	  foreach (var child in footer.Children ?? [])
	  {
		if (child.Kind == "button")
		{
		  var button = NewButton(child, Flag(child, "default"));
		  built.Buttons.Add(button);
		  if (Flag(child, "default"))
		  {
			built.Default = button;
		  }
		}
		else if (Draw(child) is { } element)
		{
		  notes.Children.Add(element);
		}
	  }
	}
	built.Note = notes.Children.Count > 0 ? notes : null;
	Refresh();
	return built;
  }

  // -------------------------------------------------------------------------------------------
  // Live values

  /// The engine's answer to a change: the nodes that are off now, and the new `{placeholder}` values.
  public void Apply(PageUpdate update)
  {
	disabled = new HashSet<string>(update.Disabled);
	foreach (var (k, v) in update.Vars)
	{
	  vars[k] = v;
	}
	Refresh();
  }

  /// The commit's reading: the meters move and the `{progress.*}` texts follow.
  public void Apply(ProgressView reading)
  {
	progress = reading;
	foreach (var (k, v) in reading.Vars)
	{
	  vars[k] = v;
	}
	Refresh();
  }

  void Refresh()
  {
	foreach (var (block, template) in texts)
	{
	  block.Text = Text(template);
	}
	foreach (var (path, control) in gated)
	{
	  control.IsEnabled = !disabled.Contains(path);
	}
	foreach (var (bar, caption, template, node) in meters)
	{
	  bar.Value = Fraction(node) * 100;
	  if (caption is not null)
	  {
		caption.Text = Text(template);
	  }
	}
  }

  double Fraction(Node node)
  {
	var source = Str(node, "source");
	if (source.Length == 0)
	{
	  source = Str(node, "meter");
	}
	if (progress is not null)
	{
	  return Math.Clamp(source switch
	  {
		"file" => progress.FileFraction,
		"free_space" => progress.FreeFraction,
		_ => progress.Total,
	  }, 0, 1);
	}
	return source == "free_space" ? 1 : 0;
  }

  static string KeyOf(Node node, IReadOnlyDictionary<Node, string> paths) =>
	  node.Bind ?? (paths.TryGetValue(node, out var p) ? p : "");

  // -------------------------------------------------------------------------------------------
  // Nodes

  static T Themed<T>(string element, string attributes = "") where T : class =>
	  (T)XamlReader.Load(
		  $"<{element} xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' {attributes}/>"
	  );

  static Style Resource(string key) => (Style)Application.Current.Resources[key];

  UIElement? Draw(Node node)
  {
	switch (node.Kind)
	{
	  case "backdrop":
	  case "window":
	  case "dialog":
	  case "stack":
	  case "grid":
		return Stack(node);
	  case "text":
		return TextNode(node);
	  case "image":
		return ImageNode(node);
	  case "billboard":
		return Billboard(node);
	  case "meter":
	  case "progress":
		return Meter(node);
	  case "button":
		return BodyButton(node);
	  case "checklist":
	  case "radio":
		return Choices(node);
	  case "field":
	  case "path":
		return Field(node);
	  case "custom":
		return new TextBlock { Text = Strings.NotDrawn, TextWrapping = TextWrapping.Wrap, Opacity = 0.6 };
	  default:
		return null;
	}
  }

  UIElement Stack(Node node)
  {
	var row = Str(node, "direction") is "row" or "horizontal";
	var gap = Num(node, "gap", 1);
	var panel = new StackPanel
	{
	  Orientation = row ? Orientation.Horizontal : Orientation.Vertical,
	  Spacing = Math.Max(0, gap) * 6,
	};
	if (Str(node, "align") == "end" && row)
	{
	  panel.HorizontalAlignment = HorizontalAlignment.Right;
	}
	var label = Str(node, "label");
	if (label.Length > 0)
	{
	  AutomationProperties.SetName(panel, Text(label));
	}
	foreach (var child in node.Children ?? [])
	{
	  if (Draw(child) is { } element)
	  {
		panel.Children.Add(element);
	  }
	}
	return panel;
  }

  TextBlock Block(string template, string style)
  {
	var block = new TextBlock { TextWrapping = TextWrapping.Wrap, Style = Resource(style) };
	texts.Add((block, template));
	return block;
  }

  UIElement? TextNode(Node node)
  {
	var role = Str(node, "role");
	var template = Str(node, "text");
	switch (role)
	{
	  case "heading":
		{
		  var heading = Block(template, "SubtitleTextBlockStyle");
		  AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level1);
		  return heading;
		}
	  case "caption":
	  case "note":
		{
		  var block = Themed<TextBlock>("TextBlock", "Foreground='{ThemeResource TextFillColorSecondaryBrush}' TextWrapping='Wrap'");
		  block.Style = Resource("CaptionTextBlockStyle");
		  texts.Add((block, template));
		  return block;
		}
	  case "step-item":
	  case "task":
		return StepItem(node, template);
	  case "error":
		if (template.Length == 0)
		{
		  return null;
		}
		var error = Themed<TextBlock>("TextBlock", "Foreground='{ThemeResource SystemFillColorCriticalBrush}' TextWrapping='Wrap'");
		texts.Add((error, template));
		return error;
	  case "document":
	  case "summary":
		{
		  // AcceptsReturn before Text: a single-line TextBox keeps only the first line.
		  var box = new TextBox { AcceptsReturn = true, IsReadOnly = true, TextWrapping = TextWrapping.Wrap, Height = role == "document" ? 220 : 120 };
		  box.Text = Text(template);
		  ScrollViewer.SetVerticalScrollBarVisibility(box, ScrollBarVisibility.Auto);
		  var label = Str(node, "label");
		  if (label.Length > 0)
		  {
			AutomationProperties.SetName(box, Text(label));
		  }
		  return box;
		}
	  default:
		return Block(template, "BodyTextBlockStyle");
	}
  }

  UIElement StepItem(Node node, string template)
  {
	var state = Str(node, "state");
	var done = state == "done";
	var current = state == "current";
	var mark = done ? "\uE73E" : current ? "\uECCB" : "\uECCA";
	var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10 };
	var glyph = new FontIcon { Glyph = mark, FontSize = 12, VerticalAlignment = VerticalAlignment.Center };
	if (current)
	{
	  glyph.Foreground = (Brush)Application.Current.Resources["AccentTextFillColorPrimaryBrush"];
	}
	row.Children.Add(glyph);
	var block = Block(template, current ? "BodyStrongTextBlockStyle" : "BodyTextBlockStyle");
	if (!current && !done)
	{
	  block.Opacity = 0.6;
	}
	row.Children.Add(block);
	AutomationProperties.SetName(row, Text(template));
	return row;
  }

  // ---- Art

  static Color ParseColour(string text)
  {
	if (text.StartsWith('#'))
	{
	  var hex = text[1..];
	  if (hex.Length is 3 or 4)
	  {
		hex = string.Concat(hex.Select(c => $"{c}{c}"));
	  }
	  if (hex.Length == 6 && uint.TryParse(hex, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var rgb))
	  {
		return Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);
	  }
	  if (hex.Length == 8 && uint.TryParse(hex, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var rgba))
	  {
		return Color.FromArgb((byte)rgba, (byte)(rgba >> 24), (byte)(rgba >> 16), (byte)(rgba >> 8));
	  }
	}
	return text.ToLowerInvariant() switch
	{
	  "white" => Colors.White,
	  "black" => Colors.Black,
	  "red" => Colors.Red,
	  "green" => Colors.Green,
	  "blue" => Colors.Blue,
	  "yellow" => Colors.Yellow,
	  "gray" or "grey" => Colors.Gray,
	  _ => Colors.Transparent,
	};
  }

  static double Number(JsonNode? node) => node is JsonValue v && v.TryGetValue<double>(out var d) ? d : 0;

  /// Draws an `art` property the way the renderer's `ArtSvg` does: `rects` of `[x, y, w, h, colour]` and free `shapes`.
  static UIElement? Art(JsonNode? art, string label)
  {
	if (art is not JsonObject a)
	{
	  return null;
	}
	var box = a["viewBox"] as JsonArray;
	var width = Number(box?[2] ?? a["width"]);
	var height = Number(box?[3] ?? a["height"]);
	var scale = Number(a["scale"]);
	width = width > 0 ? width : 16;
	height = height > 0 ? height : 16;
	scale = scale > 0 ? scale : 1;
	var canvas = new Canvas { Width = width, Height = height };
	foreach (var rect in a["rects"] as JsonArray ?? [])
	{
	  if (rect is JsonArray r && r.Count >= 5)
	  {
		var square = new Rectangle
		{
		  Width = Number(r[2]),
		  Height = Number(r[3]),
		  Fill = new SolidColorBrush(ParseColour(r[4]?.GetValue<string>() ?? "")),
		};
		Canvas.SetLeft(square, Number(r[0]));
		Canvas.SetTop(square, Number(r[1]));
		canvas.Children.Add(square);
	  }
	}
	foreach (var shape in a["shapes"] as JsonArray ?? [])
	{
	  if (shape is JsonObject s && Shape(s) is { } element)
	  {
		canvas.Children.Add(element);
	  }
	}
	var view = new Viewbox { Child = canvas, Width = width * scale, Height = height * scale, Stretch = Stretch.Uniform, HorizontalAlignment = HorizontalAlignment.Left };
	if (label.Length > 0)
	{
	  AutomationProperties.SetName(view, label);
	}
	return view;
  }

  static UIElement? Shape(JsonObject s)
  {
	Brush Paint(string key) => s[key] is JsonValue v && v.TryGetValue<string>(out var c) && c != "none"
		? new SolidColorBrush(ParseColour(c))
		: new SolidColorBrush(Colors.Transparent);
	var stroke = Number(s["width"]) > 0 ? Number(s["width"]) : 1;
	if (s["rect"] is JsonArray r && r.Count >= 4)
	{
	  var rect = new Rectangle
	  {
		Width = Number(r[2]),
		Height = Number(r[3]),
		RadiusX = Number(s["rx"]),
		RadiusY = Number(s["rx"]),
		Fill = Paint("fill"),
		Stroke = Paint("stroke"),
		StrokeThickness = stroke,
	  };
	  Canvas.SetLeft(rect, Number(r[0]));
	  Canvas.SetTop(rect, Number(r[1]));
	  return rect;
	}
	if (s["circle"] is JsonArray c && c.Count >= 3)
	{
	  var radius = Number(c[2]);
	  var circle = new Ellipse { Width = radius * 2, Height = radius * 2, Fill = Paint("fill"), Stroke = Paint("stroke"), StrokeThickness = stroke };
	  Canvas.SetLeft(circle, Number(c[0]) - radius);
	  Canvas.SetTop(circle, Number(c[1]) - radius);
	  return circle;
	}
	if (s["path"] is JsonValue p && p.TryGetValue<string>(out var data) && data.All(ch => !"<>&\"'".Contains(ch)))
	{
	  var path = Themed<Microsoft.UI.Xaml.Shapes.Path>("Path", $"Data='{data}'");
	  path.Fill = Paint("fill");
	  path.Stroke = Paint("stroke");
	  path.StrokeThickness = stroke;
	  return path;
	}
	return null;
  }

  UIElement? ImageNode(Node node)
  {
	var label = Text(Str(node, "alt").Length > 0 ? Str(node, "alt") : Str(node, "label"));
	var art = Art(Prop(node, "art"), label);
	if (art is null)
	{
	  return null;
	}
	if (Str(node, "panel") is { Length: > 0 } panel)
	{
	  return new Border
	  {
		Background = new SolidColorBrush(ParseColour(panel)),
		CornerRadius = new CornerRadius(8),
		Padding = new Thickness(8),
		Child = art,
		HorizontalAlignment = HorizontalAlignment.Left,
	  };
	}
	return art;
  }

  UIElement Billboard(Node node)
  {
	var captions = new List<(string Title, string Text, JsonNode? Art)>();
	if (Prop(node, "captions") is JsonArray list)
	{
	  foreach (var item in list.OfType<JsonObject>())
	  {
		captions.Add((item["title"]?.GetValue<string>() ?? "", item["text"]?.GetValue<string>() ?? "", item["art"]));
	  }
	}
	else if (Str(node, "text").Length > 0)
	{
	  captions.Add(("", Str(node, "text"), null));
	}
	var panel = new StackPanel { Spacing = 6 };
	AutomationProperties.SetName(panel, Text(Str(node, "label")));
	var art = new ContentControl();
	var title = new TextBlock { Style = Resource("BodyStrongTextBlockStyle"), TextWrapping = TextWrapping.Wrap };
	var text = new TextBlock { Style = Resource("BodyTextBlockStyle"), TextWrapping = TextWrapping.Wrap };
	panel.Children.Add(art);
	panel.Children.Add(title);
	panel.Children.Add(text);
	var index = 0;
	void Show()
	{
	  if (captions.Count == 0)
	  {
		return;
	  }
	  var caption = captions[index % captions.Count];
	  title.Text = Text(caption.Title);
	  text.Text = Text(caption.Text);
	  art.Content = Art(caption.Art ?? Prop(node, "art"), "");
	}
	Show();
	if (captions.Count > 1)
	{
	  var timer = DispatcherQueue.GetForCurrentThread().CreateTimer();
	  timer.Interval = TimeSpan.FromSeconds(Math.Max(2, Num(node, "interval_seconds", 6)));
	  timer.Tick += (_, _) =>
	  {
		index++;
		Show();
	  };
	  timer.Start();
	  timers.Add(timer);
	}
	return panel;
  }

  UIElement Meter(Node node)
  {
	var label = Text(Str(node, "label"));
	var steps = node.Kind == "progress" && Str(node, "role") == "steps";
	var panel = new StackPanel { Spacing = 4 };
	var bar = new ProgressBar { Minimum = 0, Maximum = 100 };
	AutomationProperties.SetName(bar, label);
	if (steps)
	{
	  var max = Num(node, "max", 8);
	  var value = Num(node, "value", 1);
	  bar.Value = value / Math.Max(1, max) * 100;
	  var line = Block(Str(node, "text").Length > 0 ? Str(node, "text") : $"Step {value} of {max}", "CaptionTextBlockStyle");
	  panel.Children.Add(line);
	  panel.Children.Add(bar);
	  return panel;
	}
	if (label.Length > 0)
	{
	  panel.Children.Add(new TextBlock { Text = label, Style = Resource("BodyTextBlockStyle") });
	}
	panel.Children.Add(bar);
	TextBlock? caption = null;
	var captionTemplate = Prop(node, "caption") is JsonValue c && c.TryGetValue<string>(out var s) ? s : "";
	if (captionTemplate.Length > 0)
	{
	  caption = Block(captionTemplate, "CaptionTextBlockStyle");
	  texts.Remove(texts[^1]);
	  panel.Children.Add(caption);
	}
	meters.Add((bar, caption, captionTemplate, node));
	return panel;
  }

  // ---- Buttons

  Button NewButton(Node node, bool accent)
  {
	var label = Text(Str(node, "label"));
	var button = new Button { Content = label, MinWidth = 96 };
	var hotkey = Str(node, "hotkey");
	if (hotkey.Length == 1)
	{
	  button.AccessKey = hotkey.ToUpperInvariant();
	}
	if (accent)
	{
	  button.Style = Resource("AccentButtonStyle");
	}
	var action = Str(node, "action").Length > 0 ? Str(node, "action") : "next";
	button.Tag = action;
	button.Click += (_, _) => host.Act(action);
	if (paths.TryGetValue(node, out var path))
	{
	  gated.Add((path, button));
	}
	return button;
  }

  UIElement BodyButton(Node node)
  {
	if (Str(node, "variant") == "link")
	{
	  var link = new HyperlinkButton { Content = Text(Str(node, "label")) };
	  var action = Str(node, "action");
	  link.Click += (_, _) => host.Act(action);
	  if (paths.TryGetValue(node, out var path))
	  {
		gated.Add((path, link));
	  }
	  return link;
	}
	return NewButton(node, Flag(node, "default"));
  }

  // ---- Controls

  sealed record Choice(string Id, string Label, string Description, bool Checked, bool Required);

  List<Choice> Items(Node node)
  {
	var raw = Prop(node, "items") ?? Prop(node, "options");
	var out_ = new List<Choice>();
	if (raw is JsonValue v && v.TryGetValue<string>(out var name))
	{
	  if (name == "components")
	  {
		out_.AddRange(info.Components.Select(c => new Choice(c.Id, c.Name, "", true, c.Required)));
	  }
	  else if (values[name] is JsonArray fromState)
	  {
		out_.AddRange(fromState.Select(ToChoice));
	  }
	}
	else if (raw is JsonArray array)
	{
	  out_.AddRange(array.Select(ToChoice));
	}
	return out_;
  }

  static Choice ToChoice(JsonNode? item, int index)
  {
	if (item is JsonObject o)
	{
	  var id = o["id"]?.ToString() ?? index.ToString(CultureInfo.InvariantCulture);
	  return new Choice(
		  id,
		  o["label"]?.ToString() ?? o["name"]?.ToString() ?? id,
		  o["description"]?.ToString() ?? "",
		  o["checked"] is JsonValue c && c.TryGetValue<bool>(out var on) && on,
		  o["required"] is JsonValue r && r.TryGetValue<bool>(out var req) && req
	  );
	}
	return new Choice(item?.ToString() ?? "", item?.ToString() ?? "", "", false, false);
  }

  UIElement Choices(Node node)
  {
	var check = node.Kind == "checklist";
	var key = KeyOf(node, paths);
	var items = Items(node);
	var label = Text(Str(node, "label"));
	var panel = new StackPanel { Spacing = 4 };
	if (label.Length > 0)
	{
	  panel.Children.Add(new TextBlock { Text = label, Style = Resource("BodyStrongTextBlockStyle") });
	}
	if (!check)
	{
	  var dflt = Str(node, "default");
	  var chosen = values[key] is JsonValue sv && sv.TryGetValue<string>(out var s) ? s : dflt.Length > 0 ? dflt : null;
	  var radios = new RadioButtons { Header = null };
	  foreach (var item in items)
	  {
		radios.Items.Add(Text(item.Label));
	  }
	  radios.SelectedIndex = items.FindIndex(i => i.Id == chosen);
	  AutomationProperties.SetName(radios, label);
	  radios.SelectionChanged += (_, _) =>
	  {
		if (radios.SelectedIndex >= 0 && radios.SelectedIndex < items.Count)
		{
		  host.Changed(key, items[radios.SelectedIndex].Id);
		}
	  };
	  Gate(node, radios);
	  panel.Children.Add(radios);
	  return panel;
	}
	HashSet<string> on = values[key] is JsonArray array
		? array.Select(i => i?.ToString() ?? "").ToHashSet()
		: items.Where(i => i.Checked).Select(i => i.Id).ToHashSet();
	foreach (var item in items.Where(i => i.Required))
	{
	  on.Add(item.Id);
	}
	var toggle = Str(node, "control") == "toggle";
	foreach (var item in items)
	{
	  var row = new StackPanel();
	  Control control;
	  if (toggle)
	  {
		var swatch = new ToggleSwitch { Header = Text(item.Label), IsOn = on.Contains(item.Id), IsEnabled = !item.Required, OnContent = "", OffContent = "" };
		swatch.Toggled += (_, _) => Flip(swatch.IsOn, item.Id);
		control = swatch;
	  }
	  else
	  {
		var box = new CheckBox { Content = Text(item.Label), IsChecked = on.Contains(item.Id), IsEnabled = !item.Required };
		box.Checked += (_, _) => Flip(true, item.Id);
		box.Unchecked += (_, _) => Flip(false, item.Id);
		control = box;
	  }
	  row.Children.Add(control);
	  if (item.Description.Length > 0)
	  {
		var description = Themed<TextBlock>("TextBlock", "Foreground='{ThemeResource TextFillColorSecondaryBrush}' TextWrapping='Wrap' Margin='28,-4,0,6'");
		description.Text = Text(item.Description);
		row.Children.Add(description);
	  }
	  panel.Children.Add(row);
	}
	void Flip(bool isOn, string id)
	{
	  if (isOn)
	  {
		on.Add(id);
	  }
	  else
	  {
		on.Remove(id);
	  }
	  host.Changed(key, new JsonArray(items.Where(i => on.Contains(i.Id)).Select(i => (JsonNode?)JsonValue.Create(i.Id)).ToArray()));
	}
	return panel;
  }

  void Gate(Node node, Control control)
  {
	if (paths.TryGetValue(node, out var path))
	{
	  gated.Add((path, control));
	}
  }

  UIElement Field(Node node)
  {
	var key = KeyOf(node, paths);
	var label = Text(Str(node, "label"));
	var current = values[key] is JsonValue v && (v.TryGetValue<string>(out var s) ? s : v.ToString()) is { } text
		? text
		: Str(node, "default");
	if (Prop(node, "options") is JsonArray options)
	{
	  var choices = options.Select(ToChoice).ToList();
	  var combo = new ComboBox { Header = label, HorizontalAlignment = HorizontalAlignment.Stretch };
	  foreach (var choice in choices)
	  {
		combo.Items.Add(Text(choice.Label));
	  }
	  combo.SelectedIndex = choices.FindIndex(c => c.Id == current);
	  combo.SelectionChanged += (_, _) =>
	  {
		if (combo.SelectedIndex >= 0)
		{
		  host.Changed(key, choices[combo.SelectedIndex].Id);
		}
	  };
	  Gate(node, combo);
	  return combo;
	}
	var box = new TextBox { Header = label, Text = Text(current) };
	AutomationProperties.SetName(box, label);
	box.TextChanged += (_, _) => host.Changed(key, box.Text);
	Gate(node, box);
	if (node.Kind != "path" || Str(node, "browse").Length == 0)
	{
	  return box;
	}
	var grid = new Grid { ColumnSpacing = 8 };
	grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
	grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
	grid.Children.Add(box);
	var browse = new Button { Content = Text(Str(node, "browse")), VerticalAlignment = VerticalAlignment.Bottom, MinWidth = 96 };
	var hotkey = Str(node, "hotkey");
	if (hotkey.Length == 1)
	{
	  browse.AccessKey = hotkey.ToUpperInvariant();
	}
	browse.Click += async (_, _) =>
	{
	  if (await host.PickFolder() is { } folder)
	  {
		box.Text = folder;
	  }
	};
	Grid.SetColumn(browse, 1);
	grid.Children.Add(browse);
	return grid;
  }
}
