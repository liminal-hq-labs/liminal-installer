// The window itself: its size, icon and title bar, the child dialogs and the folder chooser.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, Instant};

use li_canvas_view::FrameText;
use li_canvas_view::theme::Resolved;
use li_canvas_view::view::Chrome;
use li_render_web::{RunMode, Session};
use lintel_i18n::UiText;
use lintel_shell::Native;
use lintel_shell::app::{AppearanceNotify, NativeWindow, ShellOptions, WindowHooks};
use lintel_shell::child::ChildSpec;
use lintel_shell::clipboard::Clipboard;
use lintel_shell::dialog_window::{self, AnswerSlot, DialogWindow, FileDialogRequest, FileKind};
use lintel_shell::popup::PopupHost;
use lintel_shell::proxy::ShellProxy;
use lintel_shell::window::{Presenter, Session as Windowing, WindowConfig, WindowIcon};
use lintel_tokens::Rgba;
use lintel_widgets::button::ButtonVariant;
use lintel_widgets::dialog::{
	ACTION, CANCEL, DialogAnswer, DialogButton, DialogSpec, MessageDialog,
};
use lintel_widgets::window_buttons::ControlsStyle;
use winit::dpi::PhysicalPosition;
use winit::raw_window_handle::HasDisplayHandle;
use winit::window::{Window, WindowAttributes, WindowButtons};

use crate::EXIT_NO_WINDOW;
use crate::app::{Desktop, Inbound, Looks, Post, RunnerApp, opening};
use crate::cli::CanvasCli;
use crate::sidecar::Sidecars;
use crate::words;

/// What the window shares with the app's desktop once it exists.
#[derive(Clone, Default)]
struct Handles {
	window: Arc<OnceLock<Weak<Window>>>,
	shell: Arc<OnceLock<Arc<ShellProxy>>>,
	shown: Arc<AtomicBool>,
}

/// The platform's window hooks, with the runner's own: no maximise, centred, and the window kept
/// for the folder chooser's parent.
struct Hooks {
	native: Native,
	handles: Handles,
}

impl WindowHooks for Hooks {
	fn session(&self, display: &dyn HasDisplayHandle) -> Windowing {
		self.native.session(display)
	}

	fn configure(
		&self,
		attributes: WindowAttributes,
		config: &WindowConfig,
		child: Option<&ChildSpec>,
	) -> WindowAttributes {
		let attributes = self.native.configure(attributes, config, child);
		match child {
			// The window is a fixed size: no maximise, by the button or a double click.
			None => attributes.with_enabled_buttons(WindowButtons::CLOSE | WindowButtons::MINIMIZE),
			Some(_) => attributes,
		}
	}

	fn presenter(
		&self,
		window: Arc<Window>,
		ground: [u8; 3],
		child: bool,
	) -> Result<Box<dyn Presenter>, String> {
		if !child {
			centre(&window);
		}
		let presenter = self.native.presenter(Arc::clone(&window), ground, child)?;
		if !child {
			let _ = self.handles.window.set(Arc::downgrade(&window));
			self.handles.shown.store(true, Ordering::SeqCst);
		}
		Ok(presenter)
	}

	fn clipboard(&self, window: &Window) -> Box<dyn Clipboard> {
		let clipboard = self.native.clipboard(window);
		if cfg!(target_os = "linux") {
			Box::new(NeverDropped(ManuallyDrop::new(clipboard)))
		} else {
			clipboard
		}
	}

	fn popup_host(&self, window: &Arc<Window>) -> Option<Box<dyn PopupHost>> {
		self.native.popup_host(window)
	}

	fn appearance(&self) -> lintel_core::appearance::Appearance {
		WindowHooks::appearance(&self.native)
	}

	fn watch_appearance(
		&self,
		initial: &lintel_core::appearance::Appearance,
		notify: AppearanceNotify,
	) -> Option<Box<dyn Send>> {
		self.native.watch_appearance(initial, notify)
	}

	fn transient(&self, window: &Window, parent: &Window) {
		self.native.transient(window, parent);
	}

	fn attach(
		&self,
		window: &Window,
		config: &WindowConfig,
		child: Option<&ChildSpec>,
	) -> Option<Box<dyn NativeWindow>> {
		self.native.attach(window, config, child)
	}
}

/// The shell's clipboard, kept until the process ends. Under Wayland its worker thread releases its
/// objects when the clipboard is dropped, which Lintel's shell does after the event loop has closed
/// the display, and the program would end with a segmentation fault instead of its exit code.
struct NeverDropped(ManuallyDrop<Box<dyn Clipboard>>);

impl Clipboard for NeverDropped {
	fn set_text(&mut self, text: &str) {
		self.0.set_text(text);
	}

	fn get_text(&mut self) -> Option<String> {
		self.0.get_text()
	}
}

/// Centres a new window on its monitor. Wayland places windows itself and ignores this.
fn centre(window: &Window) {
	let Some(monitor) = window
		.current_monitor()
		.or_else(|| window.primary_monitor())
	else {
		return;
	};
	let (screen, at) = (monitor.size(), monitor.position());
	let size = window.outer_size();
	let half = |screen: u32, size: u32| i32::try_from(screen.saturating_sub(size) / 2).unwrap_or(0);
	window.set_outer_position(PhysicalPosition::new(
		at.x + half(screen.width, size.width),
		at.y + half(screen.height, size.height),
	));
}

/// The platform for a main window whose title bar is `bar` pixels high with no maximise button.
#[cfg(windows)]
fn native(bar: f64) -> Native {
	use lintel_shell::windows::ChromeLayout;
	Native::with_layout(ChromeLayout {
		title_bar_height: bar,
		button_count: 2,
		// The maximise button's place is off the window, so Windows never treats Minimise as it
		// (no snap flyout, no maximise on a click).
		buttons_after_maximise: 1000,
		resizable: false,
		..ChromeLayout::default()
	})
}

#[cfg(not(windows))]
fn native(_bar: f64) -> Native {
	Native::default()
}

fn controls_style() -> ControlsStyle {
	if cfg!(windows) {
		ControlsStyle::Win11
	} else {
		ControlsStyle::Gnome
	}
}

struct SystemDesktop {
	handles: Handles,
}

impl SystemDesktop {
	fn dialog(
		&self,
		resolved: &Resolved,
		spec: DialogSpec,
		done: impl FnOnce(DialogAnswer) + Send + 'static,
	) {
		let Some(shell) = self.handles.shell.get() else {
			return;
		};
		let window = DialogWindow::new(spec.window_size()).focus_on(spec.default_label());
		let style = controls_style();
		let slot = AnswerSlot::new(done);
		dialog_window::open(
			shell,
			window,
			resolved.theme.clone(),
			FrameText::new,
			slot,
			DialogAnswer::Dismissed,
			move |slot: AnswerSlot<DialogAnswer>| {
				MessageDialog::new(
					spec,
					style,
					Arc::new(move |answer| {
						slot.send(answer);
					}),
				)
			},
		);
	}
}

/// The confirmation: staying is the default, so a reflexive Enter does not throw the install away.
fn exit_spec() -> DialogSpec {
	DialogSpec::custom(UiText::data(words::CONFIRM_TITLE))
		.message(UiText::data(words::CONFIRM_BODY))
		.detail(UiText::data(words::CONFIRM_DETAIL))
		.button(DialogButton::new(CANCEL, UiText::data(words::CONFIRM_STAY)))
		.button(
			DialogButton::new(ACTION, UiText::data(words::CONFIRM_EXIT))
				.variant(ButtonVariant::Primary),
		)
		.default_button(CANCEL)
		.size((440.0, 200.0))
}

/// A chooser that answers faster than a person could is no chooser.
const TOO_FAST: Duration = Duration::from_millis(400);

impl Desktop for SystemDesktop {
	fn confirm_exit(&mut self, resolved: &Resolved, post: Post) {
		self.dialog(resolved, exit_spec(), move |answer| {
			post.send(Inbound::Exit(answer == DialogAnswer::Button(ACTION)));
		});
	}

	fn pick_folder(&mut self, key: String, start: Option<PathBuf>, post: Post) {
		let parent = self.handles.window.get().and_then(Weak::upgrade);
		let request = FileDialogRequest {
			kind: FileKind::Folder,
			title: words::CHOOSE_FOLDER.into(),
			directory: start,
			..FileDialogRequest::default()
		};
		std::thread::spawn(move || {
			let began = Instant::now();
			let picked = dialog_window::pick(&request, parent.as_deref());
			// The Windows chooser is part of the system; elsewhere it needs a portal or zenity.
			let missing = picked.is_none() && !cfg!(windows) && began.elapsed() < TOO_FAST;
			post.send(Inbound::Folder {
				key,
				picked,
				missing,
			});
		});
	}

	fn no_chooser(&mut self, resolved: &Resolved) {
		let spec = DialogSpec::info(
			UiText::data(words::NO_CHOOSER_TITLE),
			UiText::data(words::NO_CHOOSER_BODY),
		)
		.detail(UiText::data(words::NO_CHOOSER_DETAIL));
		self.dialog(resolved, spec, |_| {});
	}
}

fn mode_of(command: &li_runner::Command) -> RunMode {
	match command {
		li_runner::Command::Update(_) => RunMode::Update,
		li_runner::Command::Modify(_) => RunMode::Modify,
		li_runner::Command::Repair => RunMode::Repair,
		li_runner::Command::Uninstall(_) => RunMode::Uninstall,
		_ => RunMode::Install,
	}
}

/// Whether the desktop can be reached at all, with no run started: exit 0, or 4 with the reason.
/// A run with no flow, such as a repair, begins its work before there is a window, so a caller
/// with a terminal engine to fall back to asks this first.
pub fn probe() -> ExitCode {
	// winit panics, not only errors, when a system library is missing.
	let made = std::panic::catch_unwind(|| winit::event_loop::EventLoop::new().map(drop));
	let why = match made {
		Ok(Ok(())) => return ExitCode::SUCCESS,
		Ok(Err(error)) => error.to_string(),
		Err(_) => "a library the window needs is missing".to_owned(),
	};
	eprintln!("liminal-canvas: cannot show a window: {why}");
	ExitCode::from(EXIT_NO_WINDOW)
}

/// Opens the window over a new session and runs until it closes; returns the run's exit code, or 4
/// when there is no window to show.
pub fn run(cli: CanvasCli) -> ExitCode {
	let events = match &cli.web.events {
		Some(path) => match std::fs::File::create(path) {
			Ok(file) => Some(file),
			Err(error) => {
				eprintln!("liminal-canvas: {}: {error}", path.display());
				return ExitCode::from(1);
			}
		},
		None => None,
	};
	let mode = mode_of(&cli.web.runner.command);
	let sidecars = Sidecars::load(cli.web.runner.install_dir.as_deref());
	let looks = Looks {
		overrides: sidecars.overrides(),
		forced: cli.theme.map(crate::cli::Theme::scheme),
	};
	let session = Arc::new(Session::spawn(cli.web.runner));
	let first = opening(&session, mode);
	if let Some(code) = first.silent {
		let _ = session.finish();
		return ExitCode::from(code);
	}
	let info = first.info.clone();

	let handles = Handles::default();
	// The system's appearance before there is a window, so the first frame is right.
	let appearance = WindowHooks::appearance(&Native::default());
	let accent = appearance.accent.map(|[r, g, b]| Rgba::rgb(r, g, b));
	let resolved = looks.resolve(&info, appearance.scheme, accent);
	for note in &resolved.notes {
		eprintln!("liminal-canvas: {note}");
	}
	let chrome = Chrome::for_host(&resolved.theme);
	let size = (
		f64::from(info.window.width),
		f64::from(info.window.height) + chrome.bar_height,
	);
	let desktop = SystemDesktop {
		handles: handles.clone(),
	};
	let mut app = RunnerApp::new(
		Arc::clone(&session),
		first,
		looks,
		resolved.clone(),
		chrome,
		desktop,
	);
	if let Some(file) = events {
		app.record_events(file);
	}
	let icon = sidecars.icon();
	app.carry(sidecars);
	let outcome = app.outcome();
	let icon = icon.and_then(|image| WindowIcon::new(image.width, image.height, image.rgba));
	let ready = handles.shell.clone();
	let options = ShellOptions {
		window: WindowConfig {
			title: lintel_core::app::App::title(&app).resolve(),
			size,
			min_size: size,
			resizable: false,
			app_id: info.product.id.clone(),
			icon,
			..WindowConfig::default()
		},
		theme: resolved.theme,
		follow_system_theme: false,
		theme_override: Some(resolved.over),
		on_ready: Some(Box::new(move |shell| {
			let _ = ready.set(shell);
		})),
	};
	let hooks = Hooks {
		native: native(chrome.bar_height),
		handles: handles.clone(),
	};
	// winit panics, not only errors, on some systems with no usable display.
	let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
		lintel_shell::app::run(app, FrameText::new(), options, hooks)
	}));
	let failed = match ran {
		Ok(Ok(())) => None,
		Ok(Err(error)) => Some(error.to_string()),
		Err(_) => Some("the window stopped unexpectedly".to_string()),
	};
	let shown = handles.shown.load(Ordering::SeqCst);
	// Whatever ended the window, the run ends too, and a commit under way rolls back first.
	if outcome.code().is_none() {
		session.cancel();
	}
	let _ = session.finish();
	match (failed, outcome.code()) {
		(Some(why), _) if !shown => {
			eprintln!("liminal-canvas: cannot show a window: {why}");
			ExitCode::from(EXIT_NO_WINDOW)
		}
		(_, Some(code)) => ExitCode::from(code),
		(Some(why), None) => {
			eprintln!("liminal-canvas: {why}");
			ExitCode::from(1)
		}
		(None, None) => ExitCode::from(3),
	}
}
