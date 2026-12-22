// The canvas renderer's page view: a page of the flow as Lintel elements, with no window.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The `canvas` renderer draws a setup's pages with Lintel. This crate is everything about a page
//! that is not the window:
//!
//! - [`Page`] holds one `PageView` from `li_render_web::Session` with the run's `RunInfo`: the
//!   values its controls bind, what `enabled_when` switched off, the `{placeholder}` values and the
//!   commit's progress. [`Page::update`] answers each [`Msg`] with the [`Effect`] the window must
//!   carry out (answer the session, ask it what changed, confirm a cancel, pick a folder).
//! - [`view::build`] turns the page into Lintel elements: the frame split by `region` (side rail,
//!   body, status meters, footer), every node kind the web runner draws, the title bar last in the
//!   Tab order, and the keys (Enter and Ctrl+Enter, Esc, Alt+Left, access keys).
//! - [`theme`] holds the looks' light and dark themes, a theme's override files and the accent rule.
//! - [`PageApp`] is the page as a Lintel app, and [`Headless`] draws it with no window: PNG frames
//!   and the accessibility tree, the same on every host.
//!
//! The runner (`canvas/runner`) owns the window, the session thread and the dialogs.

pub mod app;
pub mod art;
pub mod fill;
pub mod frame;
pub mod page;
mod text;
pub mod theme;
pub mod view;
pub mod words;

pub use app::PageApp;
pub use frame::{Headless, Shot};
pub use page::{ButtonInfo, Effect, Msg, Page};
pub use text::FrameText;
pub use theme::{Look, Overrides, Scheme, ThemeFile};
pub use view::Chrome;
