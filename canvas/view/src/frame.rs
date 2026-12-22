// A page drawn with no window: the CPU backend in its golden mode, the bundled fonts, PNG frames and the accessibility tree.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`Headless`] runs a [`PageApp`] in a Lintel runtime with no window and no GPU. It draws with the
//! CPU backend's golden mode, which gives the same bytes on every CPU, and Lintel's bundled fonts,
//! so a frame drawn on Linux is the frame Windows draws, apart from the window's own shadow and
//! corners and the antialiasing differences of the backend's faster screen mode. The Studio's real
//! render and the runner's `--shot` use it; the tests drive keys through it.

use li_model::Accent;
use li_render_web::{PageView, ProgressView, RunInfo};
use lintel_core::a11y;
use lintel_core::event::{Event, Key, KeyEvent, Modifiers};
use lintel_core::geometry::{Rect, Size};
use lintel_core::runtime::Runtime;
use lintel_core::task::Command;
use lintel_render::{Backend, CpuBackend, Frame, Target};
use lintel_scene::{Brush, Colour, DisplayList};
use lintel_tokens::Rgba;

use crate::app::PageApp;
use crate::page::{Effect, Page};
use crate::text::FrameText;
use crate::theme::{self, Look, Overrides, Scheme};
use crate::view::Chrome;

/// What to draw: the run, the page, the commit's reading and the theme.
#[derive(Clone, Debug)]
pub struct Shot {
	/// The run (look, window size, accent setting).
	pub info: RunInfo,
	/// The page.
	pub page: PageView,
	/// The commit's reading, for a commit page.
	pub progress: Option<ProgressView>,
	/// Light or dark.
	pub scheme: Scheme,
	/// The theme's own override files.
	pub overrides: Overrides,
	/// The system's accent colour, used when the target's `accent` is `system`.
	pub system_accent: Option<Rgba>,
}

/// A page in a Lintel runtime with no window.
pub struct Headless {
	runtime: Runtime<PageApp>,
	size: Size,
	backend: CpuBackend,
	/// What the theme left out, from [`theme::resolve`].
	pub notes: Vec<String>,
}

impl Headless {
	/// The page of `shot` at the run's window size, with the Windows 11 title bar.
	pub fn new(shot: Shot) -> Headless {
		let look = Look::from_run(&shot.info.look);
		let accent: Accent = shot.info.window.accent;
		let resolved = theme::resolve(
			look,
			shot.scheme,
			&shot.overrides,
			accent,
			shot.system_accent,
		);
		let chrome = Chrome::win11(&resolved.theme);
		let size = Size::new(
			f64::from(shot.info.window.width),
			f64::from(shot.info.window.height) + chrome.bar_height,
		);
		let mut page = Page::new(shot.page, shot.info);
		if let Some(reading) = shot.progress {
			let _ = page.apply_progress(reading);
		}
		let mut runtime =
			Runtime::new(PageApp::new(page, chrome), resolved.theme, FrameText::new());
		runtime.set_viewport(size, 1.0);
		let mut out = Headless {
			runtime,
			size,
			backend: CpuBackend::golden(),
			notes: resolved.notes,
		};
		out.runtime.pump();
		out
	}

	/// The window's logical size: the page's area and the title bar above it.
	pub fn size(&self) -> Size {
		self.size
	}

	/// The runtime, for what this does not wrap.
	pub fn runtime(&mut self) -> &mut Runtime<PageApp> {
		&mut self.runtime
	}

	/// The app.
	pub fn app(&self) -> &PageApp {
		self.runtime.app()
	}

	/// Presses and releases a key with `modifiers` held, then runs what it asked for.
	pub fn press(&mut self, key: Key, modifiers: Modifiers) -> &mut Self {
		let down = KeyEvent::press(key).with(modifiers);
		let up = KeyEvent {
			pressed: false,
			..down.clone()
		};
		self.runtime
			.handle_event(Event::ModifiersChanged(modifiers));
		self.runtime.handle_event(Event::Key(down));
		self.runtime.handle_event(Event::Key(up));
		self.runtime
			.handle_event(Event::ModifiersChanged(Modifiers::NONE));
		self.runtime.pump();
		self
	}

	/// The effects the page asked the window for since the last call.
	pub fn take_effects(&mut self) -> Vec<Effect> {
		self.runtime.app_mut_for_tests().take_effects()
	}

	/// The commands the app sent the shell since the last call (announcements and the like).
	pub fn take_commands(&mut self) -> Vec<Command> {
		self.runtime.take_commands()
	}

	/// The name of the focused node, if it has one.
	pub fn focused_name(&mut self) -> Option<String> {
		let update = self.runtime.accessibility();
		let focus = update.focus;
		update
			.nodes
			.iter()
			.find(|(id, _)| *id == focus)
			.and_then(|(_, node)| node.label().map(str::to_string))
	}

	/// The accessibility tree as text, in Lintel's golden format.
	pub fn a11y_text(&mut self) -> String {
		self.runtime.collapse_announcements();
		a11y::dump(&self.runtime.accessibility())
	}

	/// The accessibility tree.
	pub fn accessibility(&mut self) -> accesskit::TreeUpdate {
		self.runtime.collapse_announcements();
		self.runtime.accessibility()
	}

	/// Focusable nodes with no name.
	pub fn unnamed_focusable(&mut self) -> Vec<String> {
		a11y::unnamed_focusable(&self.accessibility())
	}

	/// Draws the window at `scale` over the theme's ground, as the shell does.
	pub fn frame(&mut self, scale: f64) -> Frame {
		self.runtime.set_viewport(self.size, scale);
		let ground = self.runtime.theme().ground();
		let mut list = DisplayList::new();
		list.fill(
			Rect::new(0.0, 0.0, self.size.width, self.size.height),
			Brush::Solid(Colour::from_rgba8(ground.r, ground.g, ground.b, ground.a)),
		);
		for item in self.runtime.frame().items() {
			list.push(item.clone());
		}
		self.backend
			.render(
				&list,
				Target::from_logical(self.size.width, self.size.height, scale),
			)
			.expect("the CPU backend draws the frame");
		let frame = self.backend.read_frame().expect("a frame was drawn");
		self.runtime.set_viewport(self.size, 1.0);
		frame
	}

	/// The window at `scale` as a PNG.
	pub fn png(&mut self, scale: f64) -> Vec<u8> {
		encode_png(&self.frame(scale))
	}
}

/// Encodes a frame as an 8-bit RGBA PNG with straight alpha.
pub fn encode_png(frame: &Frame) -> Vec<u8> {
	let mut out = Vec::new();
	let mut encoder = png::Encoder::new(&mut out, frame.width, frame.height);
	encoder.set_color(png::ColorType::Rgba);
	encoder.set_depth(png::BitDepth::Eight);
	encoder.set_compression(png::Compression::Best);
	let mut writer = encoder.write_header().expect("a PNG header");
	writer
		.write_image_data(&frame.to_straight())
		.expect("PNG data");
	writer.finish().expect("a finished PNG");
	out
}

/// Decodes an 8-bit RGBA PNG to its size and straight-alpha bytes.
pub fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
	let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
	let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
	let mut buffer = vec![0; reader.output_buffer_size()];
	let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
	if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
		return Err(format!(
			"not 8-bit RGBA: {:?} {:?}",
			info.color_type, info.bit_depth
		));
	}
	buffer.truncate(info.buffer_size());
	Ok((info.width, info.height, buffer))
}
