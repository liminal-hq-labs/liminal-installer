// Vector art and step marks, drawn as the renderer's `ArtSvg` draws them: `rects` and free `shapes` in a view box.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use accesskit::{Node, Role};
use kurbo::{Affine, BezPath, Circle, Point, Rect, RoundedRect, Shape as _};
use lintel_core::geometry::Size;
use lintel_core::widget::{Access, AccessCx, Bounds, MeasureCx, PaintCx, Widget};
use lintel_tokens::Rgba;
use serde_json::Value;

/// How much of the curve flattening tolerance a circle gets, in view-box units.
const TOLERANCE: f64 = 0.05;

/// The height of a hero picture, in logical pixels.
pub const HERO_HEIGHT: f64 = 150.0;

/// The padding around art on a coloured panel.
const PANEL_PAD: f64 = 8.0;

/// One thing to draw, in view-box units.
#[derive(Clone, Debug, PartialEq)]
enum Item {
	Fill(BezPath, Rgba),
	Stroke(BezPath, f64, Rgba),
}

/// How the art sits on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
	/// At its own size times its scale.
	Plain,
	/// On a rounded panel of a colour, padded.
	Panel,
	/// Across the width of the page on a panel, fitted inside [`HERO_HEIGHT`].
	Hero,
	/// Across the space given, at this share of the way.
	Along(f64),
}

/// An `art` property ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Art {
	view: Rect,
	scale: f64,
	items: Vec<Item>,
	label: String,
	frame: Frame,
	panel: Option<Rgba>,
	ground: Option<Rgba>,
}

/// Reads a colour as the renderer does: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, a few names.
/// `none` and anything unreadable are `None`.
pub fn colour(text: &str) -> Option<Rgba> {
	let text = text.trim();
	if text.is_empty() || text.eq_ignore_ascii_case("none") || text == "transparent" {
		return None;
	}
	Rgba::parse(text).or_else(|| {
		Some(match text.to_ascii_lowercase().as_str() {
			"white" => Rgba::rgb(255, 255, 255),
			"black" => Rgba::rgb(0, 0, 0),
			"red" => Rgba::rgb(255, 0, 0),
			"green" => Rgba::rgb(0, 128, 0),
			"blue" => Rgba::rgb(0, 0, 255),
			"yellow" => Rgba::rgb(255, 255, 0),
			"gray" | "grey" => Rgba::rgb(128, 128, 128),
			_ => return None,
		})
	})
}

fn num(value: Option<&Value>) -> f64 {
	value.and_then(Value::as_f64).unwrap_or(0.0)
}

impl Art {
	/// The art in `value` (an `art` or `icon` property), or `None` when it is not an object or
	/// draws nothing.
	pub fn parse(value: Option<&Value>, label: &str) -> Option<Art> {
		let art = value?.as_object()?;
		let view_box: Vec<f64> = art
			.get("viewBox")
			.and_then(Value::as_array)
			.map(|b| b.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
			.unwrap_or_default();
		let (x, y, w, h) = match view_box.as_slice() {
			[w, h] => (0.0, 0.0, *w, *h),
			[x, y, w, h, ..] => (*x, *y, *w, *h),
			_ => (0.0, 0.0, num(art.get("width")), num(art.get("height"))),
		};
		let (w, h) = (
			if w > 0.0 { w } else { 16.0 },
			if h > 0.0 { h } else { 16.0 },
		);
		let scale = match num(art.get("scale")) {
			s if s > 0.0 => s,
			_ => 1.0,
		};
		let mut items = Vec::new();
		for rect in art
			.get("rects")
			.and_then(Value::as_array)
			.into_iter()
			.flatten()
		{
			if let Some(r) = rect.as_array().filter(|r| r.len() >= 5)
				&& let Some(fill) = r[4].as_str().and_then(colour)
			{
				let (rx, ry) = (num(r.first()), num(r.get(1)));
				let shape = Rect::new(rx, ry, rx + num(r.get(2)), ry + num(r.get(3)));
				items.push(Item::Fill(shape.to_path(TOLERANCE), fill));
			}
		}
		for shape in art
			.get("shapes")
			.and_then(Value::as_array)
			.into_iter()
			.flatten()
		{
			if let Some(shape) = shape.as_object() {
				Art::shape(shape, &mut items);
			}
		}
		if items.is_empty() {
			return None;
		}
		Some(Art {
			view: Rect::new(x, y, x + w, y + h),
			scale,
			items,
			label: label.to_string(),
			frame: Frame::Plain,
			panel: None,
			ground: None,
		})
	}

	fn shape(shape: &serde_json::Map<String, Value>, items: &mut Vec<Item>) {
		let paint = |key: &str| shape.get(key).and_then(Value::as_str).and_then(colour);
		let width = match num(shape.get("width")) {
			w if w > 0.0 => w,
			_ => 1.0,
		};
		let path = if let Some(r) = shape
			.get("rect")
			.and_then(Value::as_array)
			.filter(|r| r.len() >= 4)
		{
			let (x, y) = (num(r.first()), num(r.get(1)));
			let rect = Rect::new(x, y, x + num(r.get(2)), y + num(r.get(3)));
			RoundedRect::from_rect(rect, num(shape.get("rx"))).to_path(TOLERANCE)
		} else if let Some(c) = shape
			.get("circle")
			.and_then(Value::as_array)
			.filter(|c| c.len() >= 3)
		{
			Circle::new(Point::new(num(c.first()), num(c.get(1))), num(c.get(2))).to_path(TOLERANCE)
		} else if let Some(data) = shape.get("path").and_then(Value::as_str) {
			match BezPath::from_svg(data) {
				Ok(path) => path,
				Err(_) => return,
			}
		} else {
			return;
		};
		if let Some(fill) = paint("fill") {
			items.push(Item::Fill(path.clone(), fill));
		}
		if let Some(stroke) = paint("stroke") {
			items.push(Item::Stroke(path, width, stroke));
		}
	}

	/// Draws the art on a rounded panel of `panel`.
	pub fn on_panel(mut self, panel: Option<Rgba>) -> Art {
		self.panel = panel;
		self.frame = if panel.is_some() {
			Frame::Panel
		} else {
			Frame::Plain
		};
		self
	}

	/// Draws the art across the page on a panel, with `ground` as a band along its foot.
	pub fn hero(mut self, panel: Option<Rgba>, ground: Option<Rgba>) -> Art {
		self.panel = panel;
		self.ground = ground;
		self.frame = Frame::Hero;
		self
	}

	/// Draws the art the full width given, moved along it as far as `fraction` says: at the start
	/// for 0, against the far end for 1.
	pub fn along(mut self, fraction: f32) -> Art {
		self.frame = Frame::Along(f64::from(fraction.clamp(0.0, 1.0)));
		self
	}

	/// Sets the art's size in logical pixels, keeping its shape (for an icon beside a heading).
	pub fn sized(mut self, height: f64) -> Art {
		self.scale = height / self.view.height();
		self
	}

	fn art_size(&self) -> Size {
		Size::new(
			self.view.width() * self.scale,
			self.view.height() * self.scale,
		)
	}
}

impl<Msg: 'static> From<Art> for lintel_core::element::Element<Msg> {
	fn from(art: Art) -> Self {
		lintel_core::element::Element::new(art)
	}
}

impl<Msg: 'static> Widget<Msg> for Art {
	fn measure(&self, _cx: &MeasureCx<'_>, bounds: Bounds) -> Size {
		let art = self.art_size();
		match self.frame {
			Frame::Plain => art,
			Frame::Along(_) => {
				let width = bounds
					.known_width
					.or(bounds.max_width)
					.map_or(art.width, f64::from);
				Size::new(width, art.height)
			}
			Frame::Panel => Size::new(art.width + 2.0 * PANEL_PAD, art.height + 2.0 * PANEL_PAD),
			Frame::Hero => {
				let width = bounds
					.known_width
					.or(bounds.max_width)
					.map_or(art.width, f64::from);
				Size::new(width, HERO_HEIGHT)
			}
		}
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let inner = match self.frame {
			Frame::Plain | Frame::Along(_) => rect,
			Frame::Panel | Frame::Hero => {
				if let Some(panel) = self.panel {
					cx.fill(RoundedRect::from_rect(rect, 8.0), panel);
				}
				if let (Frame::Hero, Some(ground)) = (self.frame, self.ground) {
					let band = Rect::new(rect.x0, rect.y1 - rect.height() * 0.22, rect.x1, rect.y1);
					cx.push_clip(RoundedRect::from_rect(rect, 8.0));
					cx.fill(band, ground);
					cx.pop_clip();
				}
				rect.inset(-PANEL_PAD)
			}
		};
		// Fit the view box inside, keeping its shape: centred for a hero, at the start otherwise.
		let fit = (inner.width() / self.view.width()).min(inner.height() / self.view.height());
		let scale = match self.frame {
			Frame::Hero => fit,
			_ => fit.min(self.scale),
		};
		let (w, h) = (self.view.width() * scale, self.view.height() * scale);
		let origin = match self.frame {
			Frame::Hero => Point::new(
				inner.x0 + (inner.width() - w) / 2.0,
				inner.y0 + (inner.height() - h) / 2.0,
			),
			Frame::Along(at) => Point::new(inner.x0 + (inner.width() - w).max(0.0) * at, inner.y0),
			_ => Point::new(inner.x0, inner.y0),
		};
		let place = Affine::translate(origin.to_vec2())
			* Affine::scale(scale)
			* Affine::translate(-self.view.origin().to_vec2());
		cx.push_clip(Rect::new(origin.x, origin.y, origin.x + w, origin.y + h));
		for item in &self.items {
			match item {
				Item::Fill(path, colour) => cx.fill(place * path.clone(), *colour),
				Item::Stroke(path, width, colour) => {
					cx.stroke(place * path.clone(), width * scale, *colour)
				}
			}
		}
		cx.pop_clip();
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		if self.label.is_empty() {
			return None;
		}
		let mut node = Node::new(Role::Image);
		node.set_label(self.label.clone());
		Some(Access::new(node))
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

/// Where a step or task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
	/// Finished: a tick in an accent disc.
	Done,
	/// Under way: an accent ring around a dot.
	Current,
	/// Not reached: a quiet ring.
	Todo,
}

impl Mark {
	/// The mark for a node's `state`.
	pub fn from_state(state: &str) -> Mark {
		match state {
			"done" => Mark::Done,
			"current" => Mark::Current,
			_ => Mark::Todo,
		}
	}
}

/// The side of a mark.
const MARK: f64 = 16.0;

impl<Msg: 'static> From<Mark> for lintel_core::element::Element<Msg> {
	fn from(mark: Mark) -> Self {
		lintel_core::element::Element::new(mark)
	}
}

impl<Msg: 'static> Widget<Msg> for Mark {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::new(MARK, MARK)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let centre = Point::new(rect.x0 + MARK / 2.0, rect.y0 + rect.height() / 2.0);
		let accent = cx.theme().accent.accent;
		match self {
			Mark::Done => {
				cx.fill(Circle::new(centre, 7.0).to_path(TOLERANCE), accent);
				let mut tick = BezPath::new();
				tick.move_to((centre.x - 3.5, centre.y + 0.2));
				tick.line_to((centre.x - 1.0, centre.y + 2.7));
				tick.line_to((centre.x + 3.6, centre.y - 2.4));
				let on_accent = crate::theme::on_accent(accent);
				cx.stroke(tick, 1.6, on_accent);
			}
			Mark::Current => {
				cx.stroke(Circle::new(centre, 6.25).to_path(TOLERANCE), 1.5, accent);
				cx.fill(Circle::new(centre, 3.0).to_path(TOLERANCE), accent);
			}
			Mark::Todo => {
				let quiet = cx.theme().text.muted;
				cx.stroke(Circle::new(centre, 6.25).to_path(TOLERANCE), 1.2, quiet);
			}
		}
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn art_reads_rects_shapes_and_both_view_box_forms() {
		let art = Art::parse(
			Some(&serde_json::json!({
				"viewBox": [24, 24],
				"rects": [[0, 0, 4, 4, "#ff0000"], [1, 1, 1, 1, "none"]],
				"shapes": [
					{ "path": "M12 3l8 4v10l-8 4-8-4V7z", "stroke": "#1d4ed8", "width": 1.6 },
					{ "circle": [12, 12, 3], "fill": "white" },
					{ "rect": [2, 2, 6, 6], "rx": 1, "fill": "#0f7a7a", "stroke": "black" },
					{ "path": "not a path", "fill": "#000" }
				]
			})),
			"",
		)
		.unwrap();
		assert_eq!(art.view, Rect::new(0.0, 0.0, 24.0, 24.0));
		assert_eq!(art.items.len(), 5);
		let four = Art::parse(
			Some(
				&serde_json::json!({ "viewBox": [2, 3, 10, 20], "rects": [[0, 0, 1, 1, "#000"]] }),
			),
			"",
		)
		.unwrap();
		assert_eq!(four.view, Rect::new(2.0, 3.0, 12.0, 23.0));
		assert!(Art::parse(Some(&serde_json::json!({ "rects": [] })), "").is_none());
		assert!(Art::parse(Some(&serde_json::json!("art")), "").is_none());
	}

	#[test]
	fn colours_read_as_the_renderer_reads_them() {
		assert_eq!(colour("#fff"), Some(Rgba::rgb(255, 255, 255)));
		assert_eq!(colour("Grey"), Some(Rgba::rgb(128, 128, 128)));
		assert_eq!(colour("none"), None);
		assert_eq!(colour("mauve-ish"), None);
	}
}
