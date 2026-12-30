// The setup window: Mica, a side rail, the page the engine sent and a footer, drawn from its layout tree.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics;
using Windows.System;

namespace LiminalSetup;

public sealed partial class SetupWindow : Window, IRunView, IPageHost
{
  const string Ns =
	  "xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'";

  // The shell is XAML read at run time (no XAML compiler), so its brushes are ThemeResources and follow a
  // light or dark switch while the window is open.
  const string ShellXaml = $$"""
		<Grid {{Ns}}>
			<Grid.RowDefinitions>
				<RowDefinition x:Name="TitleRow" Height="Auto"/>
				<RowDefinition Height="*"/>
			</Grid.RowDefinitions>
			<Grid.ColumnDefinitions>
				<ColumnDefinition x:Name="SideColumn" Width="Auto"/>
				<ColumnDefinition Width="*"/>
			</Grid.ColumnDefinitions>
			<Grid x:Name="TitleBar" Grid.ColumnSpan="2" Height="32" Background="Transparent" Visibility="Collapsed">
				<StackPanel Orientation="Horizontal" Margin="16,0,0,0" Spacing="12" VerticalAlignment="Center">
					<Image x:Name="TitleIcon" Width="16" Height="16"/>
					<TextBlock x:Name="TitleText" Style="{StaticResource CaptionTextBlockStyle}" VerticalAlignment="Center"/>
				</StackPanel>
			</Grid>
			<ScrollViewer x:Name="SideScroll" Grid.Row="1" Width="220" VerticalScrollBarVisibility="Auto" Visibility="Collapsed">
				<ContentControl x:Name="SideHost" Padding="20,16,16,16" HorizontalContentAlignment="Stretch" IsTabStop="False"/>
			</ScrollViewer>
			<Border Grid.Row="1" Grid.Column="1" Background="{ThemeResource LayerFillColorDefaultBrush}"
				BorderBrush="{ThemeResource CardStrokeColorDefaultBrush}" BorderThickness="1,1,0,0" CornerRadius="8,0,0,0">
				<Grid>
					<Grid.RowDefinitions>
						<RowDefinition Height="*"/>
						<RowDefinition Height="Auto"/>
						<RowDefinition Height="Auto"/>
					</Grid.RowDefinitions>
					<ScrollViewer x:Name="BodyScroll" VerticalScrollBarVisibility="Auto" IsTabStop="False">
						<ContentControl x:Name="PageHost" Padding="28,20,28,16" IsTabStop="False" HorizontalContentAlignment="Stretch">
							<ContentControl.ContentTransitions>
								<TransitionCollection>
									<ContentThemeTransition HorizontalOffset="24" VerticalOffset="0"/>
								</TransitionCollection>
							</ContentControl.ContentTransitions>
						</ContentControl>
					</ScrollViewer>
					<ContentControl x:Name="StatusHost" Grid.Row="1" Padding="28,0,28,12" HorizontalContentAlignment="Stretch" IsTabStop="False"/>
					<Border Grid.Row="2" Background="{ThemeResource SolidBackgroundFillColorBaseBrush}"
						BorderBrush="{ThemeResource CardStrokeColorDefaultBrush}" BorderThickness="0,1,0,0" Padding="24,16,24,16">
						<Grid ColumnSpacing="16">
							<Grid.ColumnDefinitions>
								<ColumnDefinition Width="*"/>
								<ColumnDefinition Width="Auto"/>
							</Grid.ColumnDefinitions>
							<ContentControl x:Name="NoteHost" IsTabStop="False" VerticalAlignment="Center"/>
							<StackPanel x:Name="ButtonHost" Grid.Column="1" Orientation="Horizontal" Spacing="8"/>
						</Grid>
					</Border>
				</Grid>
			</Border>
		</Grid>
		""";

  readonly Options options;
  readonly Grid root;
  readonly ContentControl pageHost, sideHost, statusHost, noteHost;
  readonly ScrollViewer sideScroll;
  readonly StackPanel buttonHost;
  readonly Run run;
  RunInfo? info;
  PageBuilder? builder;
  BuiltPage? built;
  PageView? page;
  Action<string?>? answer;
  ProgressView? progress;
  bool sawFinish;
  bool ended;
  bool shown;
  bool dialogOpen;
  bool leaving;
  int exitCode = 1;
  string endKind = "";
  string endText = "";
  ProgressBar? synthBar;
  TextBlock? synthFile;

  [LibraryImport("user32.dll")]
  private static partial uint GetDpiForWindow(nint hwnd);

  public SetupWindow(Options options)
  {
	this.options = options;
	root = (Grid)XamlReader.Load(ShellXaml);
	Content = root;
	pageHost = (ContentControl)root.FindName("PageHost");
	sideHost = (ContentControl)root.FindName("SideHost");
	statusHost = (ContentControl)root.FindName("StatusHost");
	noteHost = (ContentControl)root.FindName("NoteHost");
	sideScroll = (ScrollViewer)root.FindName("SideScroll");
	buttonHost = (StackPanel)root.FindName("ButtonHost");

	ApplyWindow(options.Titlebar, options.Backdrop);
	root.ActualThemeChanged += (_, _) => ColourCaptionButtons();
	ColourCaptionButtons();
	if (Icon.Find() is { } icon)
	{
	  AppWindow.SetIcon(icon);
	  try
	  {
		((Image)root.FindName("TitleIcon")).Source = new BitmapImage(new Uri(icon));
	  }
	  catch (Exception)
	  {
		// A title bar with no icon is fine.
	  }
	}
	if (AppWindow.Presenter is OverlappedPresenter presenter)
	{
	  presenter.IsResizable = false;
	  presenter.IsMaximizable = false;
	}

	AddAccelerator(VirtualKey.Enter, EnterPressed);
	AddAccelerator(VirtualKey.Escape, EscapePressed);
	AddAccelerator(VirtualKey.Left, BackPressed, VirtualKeyModifiers.Menu);
	AppWindow.Closing += (sender, e) =>
	{
	  if (!ended && !leaving)
	  {
		e.Cancel = true;
		_ = ConfirmCancel();
	  }
	};

	ShowStarting();
	run = new Run(DispatcherQueue, this, options.RunnerArgs);
	run.Start();
  }

  // -------------------------------------------------------------------------------------------
  // The run's events

  public void Info(RunInfo run)
  {
	info = run;
	var title = Strings.Title(run.Mode, run.Product.Name);
	Title = title;
	((TextBlock)root.FindName("TitleText")).Text = title;
	AutomationProperties.SetName(root, title);
	ApplyWindow(options.Titlebar ?? run.Window.Titlebar, options.Backdrop ?? run.Window.Backdrop);
	Place(run.Window);
	if (!shown)
	{
	  shown = true;
	  Activate();
	}
  }

  public void Page(PageView next, Action<string?> reply)
  {
	builder?.Dispose();
	page = next;
	answer = next.Kind == "commit" ? null : reply;
	sawFinish |= next.Kind == "finish";
	if (info is null || next.Layout is null)
	{
	  return;
	}
	builder = new PageBuilder(next, info, this, next.Kind == "commit" ? progress : null);
	built = builder.Build();
	Show(built);
  }

  public void Progress(ProgressView reading)
  {
	progress = reading;
	builder?.Apply(reading);
	if (synthBar is not null)
	{
	  synthBar.Value = reading.Total * 100;
	}
	if (synthFile is not null)
	{
	  synthFile.Text = reading.File ?? "";
	}
  }

  public void Ended(int code, string kind, string text)
  {
	ended = true;
	exitCode = code;
	endKind = kind;
	endText = text;
	answer = null;
	// A project's own failure page was the goodbye too.
	if (code == 3 || (code == 0 && sawFinish) || (kind.Length == 0 && code == 0) || (code != 0 && page?.Step == "failed"))
	{
	  Leave(code);
	}
	else if (code == 0)
	{
	  ShowSynth("done");
	}
	else
	{
	  ShowSynth("failed");
	}
  }

  // -------------------------------------------------------------------------------------------
  // What the page asks

  public void Changed(string key, JsonNode? value)
  {
	if (builder is null)
	{
	  return;
	}
	builder.Values[key] = value?.DeepClone();
	if (run.Update(builder.Values.ToJsonString()) is { } update)
	{
	  builder.Apply(update);
	}
  }

  public void Act(string action)
  {
	switch (action)
	{
	  case "close":
		Leave(exitCode);
		break;
	  case "cancel":
		_ = ConfirmCancel();
		break;
	  case "back":
		Answer("back");
		break;
	  case "next":
	  case "commit":
	  case "finish":
	  case "skip":
		if (page?.Kind != "commit")
		{
		  Answer("next");
		}
		break;
	}
  }

  void Answer(string action)
  {
	if (answer is not { } reply || builder is null)
	{
	  return;
	}
	answer = null;
	var json = JsonSerializer.Serialize(new PageAnswer { Action = action, State = builder.Values }, WireJson.Default.PageAnswer);
	reply(json);
  }

  public async Task<string?> PickFolder()
  {
	var picker = new Windows.Storage.Pickers.FolderPicker();
	picker.FileTypeFilter.Add("*");
	WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
	var picked = (await picker.PickSingleFolderAsync())?.Path;
	// The engine adds the product's own folder to what was picked.
	return picked is null ? null : run.Browsed(picked);
  }

  /// Asks before cancelling, as the Windows installers do, and cancels the page or the commit.
  async Task ConfirmCancel()
  {
	if (ended || dialogOpen)
	{
	  return;
	}
	dialogOpen = true;
	try
	{
	  var dialog = new ContentDialog
	  {
		XamlRoot = root.XamlRoot,
		Style = (Style)Application.Current.Resources["DefaultContentDialogStyle"],
		Title = Strings.ExitTitle,
		Content = Strings.ExitBody,
		PrimaryButtonText = Strings.Yes,
		CloseButtonText = Strings.No,
		DefaultButton = ContentDialogButton.Close,
	  };
	  if (await dialog.ShowAsync() == ContentDialogResult.Primary && !ended)
	  {
		answer = null;
		run.Cancel();
	  }
	}
	finally
	{
	  dialogOpen = false;
	}
  }

  void Leave(int code)
  {
	leaving = true;
	Program.ExitCode = code;
	Application.Current.Exit();
  }

  // -------------------------------------------------------------------------------------------
  // Keys

  void AddAccelerator(VirtualKey key, Action action, VirtualKeyModifiers modifiers = VirtualKeyModifiers.None)
  {
	var accelerator = new KeyboardAccelerator { Key = key, Modifiers = modifiers };
	accelerator.Invoked += (_, e) =>
	{
	  // A button, link or list takes its own Enter.
	  if (key == VirtualKey.Enter && FocusManager.GetFocusedElement(root.XamlRoot) is Button or HyperlinkButton or ComboBox or RadioButtons)
	  {
		return;
	  }
	  e.Handled = true;
	  action();
	};
	root.KeyboardAccelerators.Add(accelerator);
	root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;
  }

  /// The enabled button on the page that carries `action`, if any.
  Button? ButtonFor(string action) =>
	  built?.Buttons.FirstOrDefault(b => b.IsEnabled && b.Tag as string == action);

  void EnterPressed()
  {
	if (built?.Default is { IsEnabled: true } main)
	{
	  Act((string)main.Tag);
	}
	else if (ended)
	{
	  Leave(exitCode);
	}
  }

  void EscapePressed()
  {
	if (page?.Kind != "commit" && ButtonFor("cancel") is not null)
	{
	  Act("cancel");
	}
	else if (ended)
	{
	  Leave(exitCode);
	}
  }

  void BackPressed()
  {
	if (ButtonFor("back") is not null)
	{
	  Act("back");
	}
  }

  // -------------------------------------------------------------------------------------------
  // Drawing

  void Show(BuiltPage next)
  {
	if (!string.IsNullOrEmpty(next.Title))
	{
	  Title = next.Title;
	  ((TextBlock)root.FindName("TitleText")).Text = next.Title;
	}
	synthBar = null;
	synthFile = null;
	pageHost.Content = next.Body;
	sideHost.Content = next.Side;
	sideScroll.Visibility = next.Side is null ? Visibility.Collapsed : Visibility.Visible;
	statusHost.Content = next.Status;
	noteHost.Content = next.Note;
	buttonHost.Children.Clear();
	foreach (var button in next.Buttons)
	{
	  buttonHost.Children.Add(button);
	}
	if (next.Heading.Length > 0)
	{
	  AutomationProperties.SetName(pageHost, next.Heading);
	}
	// Focus the first control of the page, else its default button, as a dialog does.
	if (next.Body is FrameworkElement body)
	{
	  body.Loaded += (_, _) =>
	  {
		// A radio group takes its first choice when focused, so a page that starts on one keeps focus on its default button.
		var first = FocusManager.FindFirstFocusableElement(body) as Control;
		var onRadio = first is RadioButton or RadioButtons;
		(onRadio ? next.Default : first ?? next.Default)?.Focus(FocusState.Programmatic);
	  };
	}
  }

  void ShowStarting()
  {
	pageHost.Content = new ProgressRing { IsActive = true, Width = 32, Height = 32, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 120, 0, 0) };
	AutomationProperties.SetName(pageHost, Strings.Starting);
  }

  /// The screens the shell makes for itself: progress with no flow, the end of a run, an error.
  void ShowSynth(string kind)
  {
	builder?.Dispose();
	builder = null;
	built = null;
	page = null;
	var name = info?.Product.Name ?? "";
	var mode = info?.Mode ?? "install";
	var heading = kind switch
	{
	  "done" => Strings.Done(mode, name),
	  "failed" => Strings.FailedTitle,
	  _ => Strings.Working(mode, name),
	};
	var body = kind switch
	{
	  "done" => Strings.DoneBody,
	  "failed" => string.IsNullOrEmpty(endText) ? Strings.FailedBody : endText,
	  _ => Strings.WorkingBody,
	};
	var panel = new StackPanel { Spacing = 12 };
	var title = new TextBlock { Text = heading, Style = (Style)Application.Current.Resources["SubtitleTextBlockStyle"] };
	AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
	panel.Children.Add(title);
	panel.Children.Add(new TextBlock { Text = body, TextWrapping = TextWrapping.Wrap, Style = (Style)Application.Current.Resources["BodyTextBlockStyle"] });
	if (kind == "status")
	{
	  synthBar = new ProgressBar { Minimum = 0, Maximum = 100, Value = (progress?.Total ?? 0) * 100 };
	  AutomationProperties.SetName(synthBar, Strings.Progress);
	  synthFile = new TextBlock { Text = progress?.File ?? "", Style = (Style)Application.Current.Resources["CaptionTextBlockStyle"] };
	  panel.Children.Add(synthBar);
	  panel.Children.Add(synthFile);
	}
	pageHost.Content = panel;
	sideHost.Content = null;
	sideScroll.Visibility = Visibility.Collapsed;
	statusHost.Content = null;
	noteHost.Content = null;
	buttonHost.Children.Clear();
	var button = new Button { Content = kind == "status" ? Strings.Cancel : Strings.Close, MinWidth = 96 };
	if (kind != "status")
	{
	  button.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
	  button.Click += (_, _) => Leave(exitCode);
	}
	else
	{
	  button.Click += (_, _) => _ = ConfirmCancel();
	}
	buttonHost.Children.Add(button);
	button.Tag = kind == "status" ? "cancel" : "close";
	built = new BuiltPage { Body = panel, Default = kind == "status" ? null : button, Buttons = { button } };
	button.Loaded += (_, _) => button.Focus(FocusState.Programmatic);
  }

  /// `[target.window]`: `titlebar` is `native` (the system's, the default) or `custom` (the content reaches the top);
  /// `backdrop` is `mica` (the default), `acrylic` or `none`.
  void ApplyWindow(string? titlebar, string? backdrop)
  {
	SystemBackdrop = backdrop switch
	{
	  "none" => null,
	  "acrylic" => new DesktopAcrylicBackdrop(),
	  _ => new MicaBackdrop(),
	};
	var custom = titlebar == "custom";
	ExtendsContentIntoTitleBar = custom;
	ColourCaptionButtons();
	var bar = (UIElement)root.FindName("TitleBar");
	bar.Visibility = custom ? Visibility.Visible : Visibility.Collapsed;
	if (custom)
	{
	  SetTitleBar(bar);
	}
  }

  /// With a custom title bar the caption buttons follow the theme the window is in (WinUI leaves them in the colours of the theme it started in).
  void ColourCaptionButtons()
  {
	// The system's own title bar keeps the system's colours; only a custom one is ours to colour.
	if (!ExtendsContentIntoTitleBar)
	{
	  return;
	}
	var dark = root.ActualTheme == ElementTheme.Dark;
	var bar = AppWindow.TitleBar;
	var foreground = dark ? Colors.White : Colors.Black;
	bar.ButtonForegroundColor = foreground;
	bar.ButtonHoverForegroundColor = foreground;
	bar.ButtonPressedForegroundColor = foreground;
	bar.ButtonInactiveForegroundColor = dark ? Colors.Gray : Colors.DimGray;
	bar.ButtonBackgroundColor = Colors.Transparent;
	bar.ButtonInactiveBackgroundColor = Colors.Transparent;
  }

  /// The window's size from the theme, in device pixels, kept inside the work area and centred.
  void Place(RunWindow wanted)
  {
	var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
	var scale = GetDpiForWindow(hwnd) / 96.0;
	var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
	var width = Math.Min((int)Math.Round(Math.Max(wanted.Width, 640) * scale), (int)(area.Width * 0.94));
	var height = Math.Min((int)Math.Round(Math.Max(wanted.Height, 480) * scale), (int)(area.Height * 0.94));
	AppWindow.ResizeClient(new SizeInt32(width, height));
	var outer = AppWindow.Size;
	AppWindow.Move(new PointInt32(area.X + (area.Width - outer.Width) / 2, area.Y + (area.Height - outer.Height) / 2));
  }
}
