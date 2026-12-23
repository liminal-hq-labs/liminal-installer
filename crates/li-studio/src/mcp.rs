// The Studio's MCP server: JSON-RPC over HTTP on 127.0.0.1, guarded by a token that can be replaced.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use li_model::{Flow, Layout, Node};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::{ErrorKind, StudioError};
use crate::history::Source;
use crate::layout_move::Placement;
use crate::studio::Studio;
use crate::tui::{TuiFrame, TuiKey, TuiOutcome};

const PROTOCOL_VERSION: &str = "2025-03-26";

fn schema(props: Value, required: &[&str]) -> Value {
	json!({"type": "object", "properties": props, "required": required})
}

/// The tools behind the Layouts screen's drag, keys and insert palette (their own list, for the macro's depth).
fn layout_edit_tools() -> Vec<Value> {
	let id = json!({"type": "string"});
	let label = json!({"type": "string", "description": "Name shown in the undo history."});
	let path = json!({"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "Child indexes from the layout's root; [] is the root."});
	vec![
		json!({"name": "move_node", "description": "Move the node at `path` of layout `id` to `target` by `placement` (`inside` as the last child, `before` or `after` as a sibling). Checked against the node schema: the root does not move, a node does not go into itself and a container takes only the kinds the schema lists; a refused move says why and changes nothing. One undo entry. Returns the layout and the node's new `path`.", "inputSchema": schema(json!({"id": id, "path": path, "target": path, "placement": {"type": "string", "enum": ["inside", "before", "after"]}, "label": label}), &["id", "path", "target", "placement"])}),
		json!({"name": "insert_node", "description": "Insert `nodes` into layout `id` at `target` by `placement` (`inside`, `before`, `after`, or `auto`: inside the target when it accepts them all, otherwise just after it). Checked against the node schema like move_node. One undo entry. Returns the layout and the first new node's `path`.", "inputSchema": schema(json!({"id": id, "target": path, "placement": {"type": "string", "enum": ["inside", "before", "after", "auto"]}, "nodes": {"type": "array", "items": {"type": "object"}}, "label": label}), &["id", "target", "placement", "nodes"])}),
	]
}

/// The tools the Layouts inspector's pickers read (its own list, so the main one stays within the macro's depth).
fn inspector_tools() -> Vec<Value> {
	vec![
		json!({"name": "list_pickable_files", "description": "List the files below installer/ a node property can name: `kind` is `picture` (bitmaps and SVG, for an image's `source`) or `text` (for a text's `source`), each with its path and size.", "inputSchema": schema(json!({"kind": {"type": "string", "enum": ["picture", "text"]}}), &["kind"])}),
		json!({"name": "list_art_presets", "description": "List the pixel art presets an image can start from, each an `art` value. Needs no open project.", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "list_swatches", "description": "List the colours a look offers: the 16 VGA colours for `tui-retro` and `tui`, a general set otherwise. Needs no open project.", "inputSchema": schema(json!({"renderer": {"type": "string"}}), &[])}),
		json!({"name": "list_placeholders", "description": "List the {placeholders} a text may hold, such as product.version, each with what it fills in. Needs no open project.", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "check_prop", "description": "Check one property value of a node `kind`: its type, accepted choices, a condition's syntax, a file's place in the project, a colour's contrast against the look's panel and what a DOS look draws instead. Returns `ok` (false when it cannot be saved), notes with codes, and the normal form of the value when it differs.", "inputSchema": schema(json!({"kind": {"type": "string"}, "name": {"type": "string"}, "value": {}, "renderer": {"type": "string"}}), &["kind", "name", "value"])}),
	]
}

/// The tools of the spec's Table 8, with their input schemas.
pub fn tool_list() -> Value {
	let id = json!({"type": "string"});
	let label = json!({"type": "string", "description": "Name shown in the undo history."});
	let mut tools = json!([
		{"name": "get_project", "description": "Read the project: product, targets, components, themes, flows, layouts and scripts.", "inputSchema": schema(json!({}), &[])},
		{"name": "list_targets", "description": "List the project's targets (variations) with theme, outputs and the components each gets.", "inputSchema": schema(json!({}), &[])},
		{"name": "get_flow", "description": "Read a flow graph and its validation problems.", "inputSchema": schema(json!({"id": id}), &["id"])},
		{"name": "update_flow", "description": "Replace a flow (`flow`) or patch it with a JSON merge patch (`patch`). Returns the flow and its validation problems.", "inputSchema": schema(json!({"id": id, "flow": {"type": "object"}, "patch": {"type": "object"}, "label": label}), &["id"])},
		{"name": "get_layout", "description": "Read a layout, optionally resolved for one renderer (overrides applied).", "inputSchema": schema(json!({"id": id, "renderer": {"type": "string"}}), &["id"])},
		{"name": "update_layout", "description": "Replace a layout (`layout`), patch it (`patch`), or replace the node at `path` (child indexes) with `node`. With `renderer`, `node` becomes that renderer's override of the node; with `renderer` and no `node`, the override is removed.", "inputSchema": schema(json!({"id": id, "layout": {"type": "object"}, "patch": {"type": "object"}, "path": {"type": "array", "items": {"type": "integer"}}, "renderer": {"type": "string"}, "node": {"type": "object"}, "label": label}), &["id"])},
		{"name": "list_layouts", "description": "List the project's layouts in the order the flow (default `install`) shows them: id, theme group, file below installer/, the step position (absent when the flow does not use it), whether it is a stage, and the other layouts with the same name.", "inputSchema": schema(json!({"flow": id}), &[])},
		{"name": "list_binds", "description": "List the binds a layout node of `kind` can take, such as engine.meter.file for a meter or components.selected for a checklist, each with a one-line description. Any other value is also accepted.", "inputSchema": schema(json!({"kind": {"type": "string"}}), &["kind"])},
		{"name": "get_script_step", "description": "The step a script serves: the first step whose `on_enter` names the script file (as `path` or `path#hook`), with its flow and hook, or null when no step does.", "inputSchema": schema(json!({"script": {"type": "string"}}), &["script"])},
		{"name": "get_node_schema", "description": "Read the layout node schema: every node kind, the properties each reads (type, accepted values, renderers, help) and the children each container accepts. Needs no open project.", "inputSchema": schema(json!({}), &[])},
		{"name": "get_layout_choice", "description": "The layout a target draws for a page name, and the stage around it: the target's theme's own layout, then the themes on its `fallback` chain, then the shared one. Returns the layout id, the stage id when the theme chain has one, and the theme the layout came from.", "inputSchema": schema(json!({"target": {"type": "string"}, "name": {"type": "string"}}), &["target", "name"])},
		{"name": "read_script", "description": "Read a Lua script by its path under installer/, such as scripts/sound-setup.lua.", "inputSchema": schema(json!({"path": {"type": "string"}}), &["path"])},
		{"name": "write_script", "description": "Create or replace a Lua script.", "inputSchema": schema(json!({"path": {"type": "string"}, "source": {"type": "string"}, "label": label}), &["path", "source"])},
		{"name": "test_script", "description": "Run a script's tests; `source` tests unsaved text instead of the file, and `target` (os-arch:renderer) runs them against that target's machine and components.", "inputSchema": schema(json!({"path": {"type": "string"}, "source": {"type": "string"}, "target": {"type": "string"}}), &["path"])},
		{"name": "check_script_syntax", "description": "Check Lua source without running it: syntax errors with line and column, and warnings for capabilities used but not declared and for features the retro Lua subset lacks.", "inputSchema": schema(json!({"source": {"type": "string"}}), &["source"])},
		{"name": "run_preview", "description": "Dry-run a target (os-arch:renderer): the plan, problems and an image of each step.", "inputSchema": schema(json!({"target": {"type": "string"}}), &["target"])},
		{"name": "get_preview", "description": "The last preview, or null if the project changed since it ran.", "inputSchema": schema(json!({}), &[])},
		{"name": "tui_render", "description": "Open a live terminal session on a `tui` target (os-arch:renderer) and return the real terminal screen as text and ANSI. `page` is an install-flow step or a layout id; `state` is the page state; `keys` are pressed first (names such as Tab, Enter, Escape, ArrowDown, Space, or single characters). Returns the session id for `tui_key`; pass `close` to free it at once.", "inputSchema": schema(json!({"target": {"type": "string"}, "page": {"type": "string"}, "state": {"type": "object"}, "keys": {"type": "array", "items": {"type": "string"}}, "cols": {"type": "integer"}, "rows": {"type": "integer"}, "close": {"type": "boolean"}, "grid": {"type": "boolean", "description": "Also return the cell grid, for clients that draw their own terminal."}}), &["target", "page"])},
		{"name": "tui_key", "description": "Press keys in a terminal session and return the real screen as text and ANSI, with what the last key did: nothing, a changed value, a chosen button (`activate`) or Esc (`cancel`). Pass `close` to free the session afterwards.", "inputSchema": schema(json!({"session": {"type": "string"}, "key": {"type": "string"}, "keys": {"type": "array", "items": {"type": "string"}}, "close": {"type": "boolean"}, "grid": {"type": "boolean"}}), &["session"])},
		{"name": "get_compiled_page", "description": "What the real runtime of a retro target (tui-retro, win16, win32-classic) puts on a page, with no emulator: the flow is compiled as `liminst build` does and run on the host to the step. Returns the title, \"Step n of m\", every widget's text and kind, check and radio states, field values, which buttons are enabled, the DOS cells, the layout nodes the runtime does not draw, and the compiler's warnings for the layout. `state` holds text values for the page's controls (not the first page).", "inputSchema": schema(json!({"target": {"type": "string"}, "step": {"type": "string"}, "state": {"type": "object"}}), &["target", "step"])},
		{"name": "real_render_tools", "description": "Which runtimes can be rendered for real on this machine (win32, win16, dos, canvas): what is missing (wine, xvfb-run, xdotool, ImageMagick, DOSBox, the runtime's SETUP.EXE, the canvas runner built for this machine) and what to install.", "inputSchema": schema(json!({}), &[])},
		{"name": "real_render_key", "description": "The cache key a real render of this page has now, and whether a picture is cached. A picture held with another key is stale. `lintel` and `scheme` as for `real_render`.", "inputSchema": schema(json!({"target": {"type": "string"}, "step": {"type": "string"}, "state": {"type": "object"}, "lintel": {"type": "boolean"}, "scheme": {"type": "string", "enum": ["light", "dark"]}}), &["target", "step"])},
		{"name": "real_render", "description": "Run the real runtime headless (Wine and Xvfb, or DOSBox; a `canvas` target's page is drawn by this machine's canvas runner with `--shot`) to one page and save a picture, cached by its inputs under ~/.cache/liminal-installer/realshots. `lintel` draws any target's page as the Lintel window would; `scheme` (light or dark) is the Lintel frame's. Linux only for the retro runtimes. With `wait` it returns when the job ends (seconds); otherwise poll `real_render_status`. The result has the picture's `path`; `png` adds it base64.", "inputSchema": schema(json!({"target": {"type": "string"}, "step": {"type": "string"}, "state": {"type": "object"}, "lintel": {"type": "boolean"}, "scheme": {"type": "string", "enum": ["light", "dark"]}, "wait": {"type": "boolean"}, "png": {"type": "boolean"}}), &["target", "step"])},
		{"name": "real_render_status", "description": "Where a real render job is (queued, running, done, failed, cancelled) with its picture when done.", "inputSchema": schema(json!({"job": {"type": "string"}, "png": {"type": "boolean"}}), &["job"])},
		{"name": "real_render_cancel", "description": "Stop a queued or running real render; only its own processes are ended.", "inputSchema": schema(json!({"job": {"type": "string"}}), &["job"])},
		{"name": "get_build_plan", "description": "What a build of a target needs before it starts: the version it would use and whether one must be entered (a project that reads its version from a git tag and has none), the outputs and where they go, each runtime it carries and whether it was found (the Studio never builds one), and the errors that would refuse the build.", "inputSchema": schema(json!({"target": {"type": "string"}}), &["target"])},
		{"name": "build_target", "description": "Build one target as a cancellable job, writing to `<root>/build/<target id>/` as `liminst build` does. The checks run first: with errors nothing starts and the status is `refused`, with each error as a cause naming its row. A missing runtime fails with a message naming how to supply one. Pass `version` when the project reads it from a git tag and has none, and `save_version` to keep it as the project's version (one undo entry). With `wait` it returns when the build ends; otherwise poll `build_status`.", "inputSchema": schema(json!({"target": {"type": "string"}, "version": {"type": "string"}, "save_version": {"type": "boolean"}, "outputs": {"type": "array", "items": {"type": "string"}}, "wait": {"type": "boolean"}}), &["target"])},
		{"name": "build_all", "description": "Build every target one at a time in the order `installer.toml` lists them, as one job. A target the checks refuse or that fails does not stop the rest; the status ends with a summary and one result per target. Takes `version`, `save_version` and `wait` as `build_target` does.", "inputSchema": schema(json!({"version": {"type": "string"}, "save_version": {"type": "boolean"}, "wait": {"type": "boolean"}}), &[])},
		{"name": "build_status", "description": "Where a build is: its state (pending, running, done, failed, cancelled, refused), phase (check, compile, pack, runtime, write, package), bytes, the log tail and, per target, the report (each output with its path, size and SHA-256) or the causes.", "inputSchema": schema(json!({"job": {"type": "string"}}), &["job"])},
		{"name": "build_cancel", "description": "Stop a running build. Nothing it was writing is left in the output folder and the last good outputs stay; a build all stops after the target it is on.", "inputSchema": schema(json!({"job": {"type": "string"}}), &["job"])},
		{"name": "list_builds", "description": "The builds of this session, newest first.", "inputSchema": schema(json!({}), &[])},
		{"name": "get_build_runtimes", "description": "The SETUP.EXE of each retro runtime (dos, win32, win16), the web runner, the WinUI 3 shell folder, the Lintel runners (the Windows program, and this machine's for previews) and `liminal-engine` a build can carry: what Preferences names, whether it is found and where, and what is missing.", "inputSchema": schema(json!({}), &[])},
		{"name": "set_build_runtime", "description": "Name the file a build carries for `runtime` (dos, win32, win16, web-runner, engine, winui-shell, canvas-runner or canvas-host-runner; winui-shell is a folder), kept in Preferences; omit `path` to clear it. The file must exist.", "inputSchema": schema(json!({"runtime": {"type": "string"}, "path": {"type": "string"}}), &["runtime"])},
		{"name": "get_tauri", "description": "Read the Tauri state: what `tauri.conf.json` was imported, whether it drifted since (and what importing again would change), the product fields and which are overridden, the WebView2 choice with each mode's cost, the Windows install mode (native or wrap) and the update settings.", "inputSchema": schema(json!({}), &[])},
		{"name": "import_tauri", "description": "Import a Tauri 2 `tauri.conf.json` (default: the one `[tauri] config` names; a relative path is read from installer/): writes tauri.json, fills [product] and the generated components, and returns what changed. One undoable change.", "inputSchema": schema(json!({"config": {"type": "string"}, "label": label}), &[])},
		{"name": "update_tauri_settings", "description": "Change the project's Tauri settings: `windows` (native or wrap), `overrides` (product fields the project keeps over the import), `webview2` (replaces [tauri.webview2]: mode downloadBootstrapper, embedBootstrapper, offlineInstaller, fixedRuntime or skip, plus silent, path, min_version; {} drops the override) and `updates` (replaces [updates]: mode none, liminal, tauri or both, with feed, channel and check_interval_hours). One undoable change.", "inputSchema": schema(json!({"windows": {"type": "string", "enum": ["native", "wrap"]}, "overrides": {"type": "array", "items": {"type": "string"}}, "webview2": {"type": "object"}, "updates": {"type": "object"}, "label": label}), &[])},
		{"name": "list_media", "description": "List the project's media (`[[media]]` entries): the floppies and discs it ships on, each with its label, serial, excluded components, overflow rule, reserve and targets.", "inputSchema": schema(json!({}), &[])},
		{"name": "get_media_layout", "description": "The plan of one medium, worked out from the project's real files: the disks and what is on each (every file's raw, packed and on-disk bytes), how full it is, every component's size and what switching it would change, and the warnings. A SETUP.EXE that is not found is counted at a budget and a target whose files are not staged adds nothing; the warnings say so.", "inputSchema": schema(json!({"id": id}), &["id"])},
		{"name": "estimate_media", "description": "The plan of one medium with an unsaved change (`overrides`, the same fields as `set_media`'s `edit`) applied. Nothing is written.", "inputSchema": schema(json!({"id": id, "overrides": {"type": "object"}}), &["id"])},
		{"name": "set_media", "description": "Change one medium: `edit` holds only the fields to change (label, serial, common, exclude, overflow, reserve, readme, extra, autorun, targets as [{target, dir}]); an empty readme or autorun clears it. One undoable change; a label, serial or folder that breaks the rules is refused.", "inputSchema": schema(json!({"id": id, "edit": {"type": "object"}, "label": label}), &["id", "edit"])},
		{"name": "add_media", "description": "Add a medium of `kind` (floppy-1440 or cdrom) with every retro target of the project in its usual folder. One undoable change; returns the entry.", "inputSchema": schema(json!({"kind": {"type": "string", "enum": ["floppy-1440", "cdrom"]}, "label": label}), &["kind"])},
		{"name": "remove_media", "description": "Remove a medium and its targets from installer.toml. One undoable change.", "inputSchema": schema(json!({"id": id, "label": label}), &["id"])},
		{"name": "list_templates", "description": "List the templates: `project` (a new project), `page` (a step with its layouts, added to a flow) and `theme` (a new theme folder), each with its parameters. Without `kind`, all of them.", "inputSchema": schema(json!({"kind": {"type": "string", "enum": ["project", "page", "theme"]}}), &[])},
		{"name": "plan_template", "description": "Say what a template would write, without writing it: every file with its text, the ids it would rename and the step it would add. A `page` template takes `at` (the step to insert after; default the one before the flow's commit step) and `flow` (default `install`); a `project` template takes `dest`, the folder the project goes in; a `theme` template takes `theme.id` and `theme.name` in `params`, and `use_for` (`project` or a target's os-arch:renderer) to make it that theme. A page the flow cannot take, such as a second commit step or a script hook on a DOS target, is refused with the reason.", "inputSchema": schema(json!({"kind": {"type": "string", "enum": ["project", "page", "theme"]}, "id": id, "params": {"type": "object"}, "at": {"type": "string"}, "flow": id, "dest": {"type": "string"}, "use_for": {"type": "string"}}), &["kind", "id"])},
		{"name": "apply_template", "description": "Apply a page or theme template to the open project (or make a project from a project template). A page inserts one step after `at`, renames an id the project already uses (`licence` becomes `licence-2`, and its layout follows), and writes its layouts: the shared one, and a theme family's own version into each project theme of that family. A theme writes a new `themes/<id>/` folder. The flow, layouts and theme folder are one undoable change.", "inputSchema": schema(json!({"kind": {"type": "string", "enum": ["project", "page", "theme"]}, "id": id, "params": {"type": "object"}, "at": {"type": "string"}, "flow": id, "dest": {"type": "string"}, "use_for": {"type": "string"}, "label": label}), &["kind", "id"])},
		{"name": "check_template", "description": "Check the `params` of a template request, without an open project: every answer that does not fit its parameter, one per parameter with `param`, `kind` (`invalid_param`, `missing_param` or `unknown_param`) and `message`. An empty list means `plan_template` and `apply_template` accept the answers.", "inputSchema": schema(json!({"kind": {"type": "string", "enum": ["project", "page", "theme"]}, "id": id, "params": {"type": "object"}}), &["kind", "id"])},
		{"name": "preview_template", "description": "The first page of the project a `project` template would make: the step its `preview.json` names, run for its target with a normal preview (`layout_tree`, vars and the target's renderer and theme). Answers that are missing or do not fit are replaced by samples, so it works while a form is half filled. Writes nothing and needs no open project.", "inputSchema": schema(json!({"id": id, "params": {"type": "object"}}), &["id"])},
		{"name": "new_theme", "description": "Make a theme from a theme template: `template`, the new theme's `id` and optional `name`, any template `params`, and `use_for` (`project` or a target's os-arch:renderer) to switch to it. One undoable change.", "inputSchema": schema(json!({"template": id, "id": id, "name": {"type": "string"}, "params": {"type": "object"}, "use_for": {"type": "string"}, "label": label}), &["template", "id"])},
		{"name": "list_themes", "description": "List the project's themes: id, name, renderers, fallback, the targets that use each, whether it is the default or has a stage, its side picture, layouts, asset count and finding count.", "inputSchema": schema(json!({}), &[])},
		{"name": "get_theme", "description": "Read one theme: its `theme.toml` as written (comments kept), its pages, music, assets (name, kind, size, pixel size, what uses each), the Win32 side picture with the wizard's size and how light its foot is, and the findings (`bad-side-image`, `light-foot`, `missing-music`, `missing-layout`).", "inputSchema": schema(json!({"id": id}), &["id"])},
		{"name": "update_theme", "description": "Change a theme's `theme.toml` with a format-keeping edit: `name`, `renderers`, `fallback`, `pages` (the whole [pages] table as rows of id, layout, before, after, skippable), `music` and `side_image` (an empty string clears `fallback`, `music` and `side_image`), or `toml` to replace the whole file. One undoable change; returns the theme.", "inputSchema": schema(json!({"id": id, "name": {"type": "string"}, "renderers": {"type": "array", "items": {"type": "string"}}, "fallback": {"type": "string"}, "pages": {"type": "array", "items": {"type": "object"}}, "music": {"type": "string"}, "side_image": {"type": "string"}, "toml": {"type": "string"}, "label": label}), &["id"])},
		{"name": "import_asset", "description": "Copy the file at `source` into a theme as `name` (default `assets/<file name>`), replacing an asset of that name. A replacement of the theme's side picture must be a usable bitmap, or it is refused as `bad-side-image`. One undoable change up to 1 MiB; a larger file is written with no undo entry and the result says `undoable: false`.", "inputSchema": schema(json!({"theme": id, "source": {"type": "string"}, "name": {"type": "string"}, "label": label}), &["theme", "source"])},
		{"name": "remove_asset", "description": "Remove an asset (a path below the theme's folder, as `get_theme` lists it). One undoable change up to 1 MiB.", "inputSchema": schema(json!({"theme": id, "name": {"type": "string"}, "label": label}), &["theme", "name"])},
		{"name": "get_install_tree", "description": "What lands where for a target (os-arch:renderer or its short id) with `components` ticked (required ones are always on; leave out for the default choice): roots by placeholder with a sample path, every folder and file with its size, component and the disks it ships on, the registrations (shortcuts, Program Manager groups, file types, registry values, programs to run before an uninstall, the receipt), the totals against the sample machine's free space and the notes. A modern target shows the engine's plan; a retro target (tui-retro, win16, win32-classic) shows the real li-retro install of the compiled project, run on the host in a temporary folder, with operations the retro build drops struck through (`dropped`) and labelled with the check's code. A file whose source is not staged has no size (`staged: false`) and is counted as unknown. `against` is another choice of components to compare with: rows only this choice has carry `change: added`, rows only the other has are listed as `removed`. Writes nothing.", "inputSchema": schema(json!({"target": {"type": "string"}, "components": {"type": "array", "items": {"type": "string"}}, "against": {"type": "array", "items": {"type": "string"}}}), &["target"])},
		{"name": "get_history", "description": "The undo history: each entry's label, source and every document it changed, and whether it is applied. A template or a new theme is one entry.", "inputSchema": schema(json!({}), &[])},
		{"name": "check_condition", "description": "Check a condition (a step's `when`, a branch's `when` or a button's `enabled_when`) with the engine's own parser: whether it reads, the span of the error as UTF-16 offsets into `text`, components it names that the project lacks, and what could be typed next (target fields, components, the state the flow's layouts bind, system facts). `flow` (optional) limits the state to that flow's layouts.", "inputSchema": schema(json!({"text": {"type": "string"}, "flow": id}), &["text"])},
		{"name": "move_step", "description": "Move a step of a flow just before or after another (`after` true for after), rewiring the `next` links of the run it leaves and the run it joins. Refused with a reason across a branch or the commit step, for a step with several ways in, and for a branch, commit or finish step. Returns the flow, its problems and its steps in walk order.", "inputSchema": schema(json!({"flow": id, "step": id, "anchor": id, "after": {"type": "boolean"}, "label": label}), &["flow", "step", "anchor"])},
		{"name": "walk_flow", "description": "Walk a flow for a scenario with the engine's own walker, the one the Dry run uses: for each step reached, whether it was taken, its place on the path, the `when` that skipped it, the condition that decided a branch, and the layout it draws (or `screen_missing` when the target has no page for it). `scenario` is `target` (os-arch:renderer), optional `components` (default: the target's), `state` (values for `state.*`, as text; JSON such as `true` is read as JSON) and `system` (values for `system.os`, `system.arch`, `system.free_space`, `system.installed`). Nothing is saved.", "inputSchema": schema(json!({"flow": {"type": "string"}, "scenario": {"type": "object", "properties": {"target": {"type": "string"}, "components": {"type": "array", "items": {"type": "string"}}, "state": {"type": "object", "additionalProperties": {"type": "string"}}, "system": {"type": "object", "additionalProperties": {"type": "string"}}}, "required": ["target"]}}), &["flow", "scenario"])},
		{"name": "compare_flow_targets", "description": "Walk a flow for every target with its default scenario and line the results up by step: for each target and step, `shown`, `skipped` (with the `when`), `missing_layout` or `not_reached`.", "inputSchema": schema(json!({"flow": {"type": "string"}}), &["flow"])},
		{"name": "check_project", "description": "The same checks as `liminst check`: the CLI's own checks and the engine's, worded as `liminst check` words them, with the component, rule, target, step or layout at fault in `at`.", "inputSchema": schema(json!({}), &[])}
	]);
	if let Value::Array(list) = &mut tools {
		list.extend(inspector_tools());
		// Components, targets and staged files.
		list.extend(crate::mcp_authoring::tools());
		list.extend(layout_edit_tools());
	}
	tools
}

/// Where the agent server listens. The UI reads it to show the address; the token is a separate request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct McpInfo {
	pub url: String,
	pub port: u16,
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, StudioError> {
	args.get(key)
		.and_then(Value::as_str)
		.ok_or_else(|| StudioError::invalid("arguments", format!("`{key}` is required")))
}

/// A list of names, or `None` when the argument is absent.
fn names_arg(args: &Value, key: &str) -> Result<Option<Vec<String>>, StudioError> {
	match args.get(key) {
		None | Some(Value::Null) => Ok(None),
		Some(Value::Array(items)) => items
			.iter()
			.map(|v| {
				v.as_str().map(str::to_owned).ok_or_else(|| {
					StudioError::invalid("arguments", format!("`{key}` holds names"))
				})
			})
			.collect::<Result<Vec<_>, _>>()
			.map(Some),
		Some(_) => Err(StudioError::invalid(
			"arguments",
			format!("`{key}` is a list of names"),
		)),
	}
}

fn to_value<T: serde::Serialize>(v: &T) -> Result<Value, StudioError> {
	serde_json::to_value(v).map_err(|e| StudioError::invalid("result", e))
}

fn parse<T: for<'de> Deserialize<'de>>(v: &Value, what: &str) -> Result<T, StudioError> {
	serde_json::from_value(v.clone()).map_err(|e| StudioError::invalid(what, e))
}

fn key_list(args: &Value) -> Result<Vec<TuiKey>, StudioError> {
	let mut out = Vec::new();
	for v in args.get("key").into_iter().chain(
		args.get("keys")
			.and_then(Value::as_array)
			.into_iter()
			.flatten(),
	) {
		let name = v
			.as_str()
			.ok_or_else(|| StudioError::invalid("keys", "each key is a string"))?;
		out.push(TuiKey::named(name));
	}
	Ok(out)
}

fn size_arg(args: &Value, key: &str) -> Result<Option<u16>, StudioError> {
	match args.get(key).and_then(Value::as_u64) {
		Some(n) => u16::try_from(n)
			.map(Some)
			.map_err(|_| StudioError::invalid("size", format!("`{key}` is too large"))),
		None => Ok(None),
	}
}

/// A frame as an agent reads it: the text and ANSI of the screen, and the cell grid when asked.
fn frame_json(
	session: &str,
	frame: &TuiFrame,
	outcome: Option<&TuiOutcome>,
	with_grid: bool,
) -> Result<Value, StudioError> {
	let mut v = json!({
		"session": session,
		"text": frame.grid.to_text(),
		"ansi": frame.grid.to_ansi(),
		"focus": frame.focus,
		"state": frame.state,
	});
	if let Some(o) = outcome {
		v["outcome"] = to_value(o)?;
	}
	if with_grid {
		v["grid"] = to_value(&frame.grid)?;
	}
	Ok(v)
}

fn press(
	studio: &Studio,
	session: &str,
	keys: &[TuiKey],
	with_grid: bool,
) -> Result<Value, StudioError> {
	let mut last = None;
	for k in keys {
		last = Some(studio.tui_session_key(session, k)?);
	}
	match last {
		Some(r) => frame_json(session, &r.frame, Some(&r.outcome), with_grid),
		None => frame_json(
			session,
			&studio.tui_session_frame(session)?,
			None,
			with_grid,
		),
	}
}

fn state_arg(args: &Value) -> Result<Map<String, Value>, StudioError> {
	match args.get("state") {
		Some(Value::Object(o)) => Ok(o.clone()),
		None | Some(Value::Null) => Ok(Map::new()),
		Some(_) => Err(StudioError::invalid("state", "must be an object")),
	}
}

/// A job without its picture's bytes: an agent reads the `path`.
fn strip_png(mut job: crate::RealRenderJob) -> crate::RealRenderJob {
	if let Some(img) = &mut job.image {
		img.png_base64.clear();
	}
	job
}

fn job_value(job: crate::RealRenderJob, args: &Value) -> Result<Value, StudioError> {
	if args.get("png").and_then(Value::as_bool) == Some(true) {
		to_value(&job)
	} else {
		to_value(&strip_png(job))
	}
}

/// `lintel` and `scheme`, for a Lintel frame.
fn render_options(args: &Value) -> Result<crate::RenderOptions, StudioError> {
	let scheme = match args.get("scheme").and_then(Value::as_str) {
		None => None,
		Some("light") => Some(crate::Scheme::Light),
		Some("dark") => Some(crate::Scheme::Dark),
		Some(other) => {
			return Err(StudioError::invalid(
				"scheme",
				format!("`{other}` is not light or dark"),
			));
		}
	};
	Ok(crate::RenderOptions {
		lintel: args.get("lintel").and_then(Value::as_bool) == Some(true),
		scheme,
	})
}

fn real_render(studio: &Studio, args: &Value) -> Result<Value, StudioError> {
	let mut job = studio.real_render_start_with(
		str_arg(args, "target")?,
		str_arg(args, "step")?,
		&state_arg(args)?,
		&render_options(args)?,
	)?;
	if args.get("wait").and_then(Value::as_bool) == Some(true) {
		while matches!(
			job.state,
			crate::RenderState::Queued | crate::RenderState::Running
		) {
			std::thread::sleep(std::time::Duration::from_millis(100));
			job = studio.real_render_status(&job.job)?;
		}
	}
	job_value(job, args)
}

fn string_list(args: &Value, key: &str) -> Result<Vec<String>, StudioError> {
	match args.get(key) {
		None | Some(Value::Null) => Ok(Vec::new()),
		Some(Value::Array(items)) => items
			.iter()
			.map(|v| {
				v.as_str()
					.map(str::to_owned)
					.ok_or_else(|| StudioError::invalid(key, "each item is a string"))
			})
			.collect(),
		Some(_) => Err(StudioError::invalid(key, "must be a list of strings")),
	}
}

/// A build's status, once it has ended when the call asks to `wait`.
fn build_value(
	studio: &Studio,
	mut status: crate::BuildStatus,
	args: &Value,
) -> Result<Value, StudioError> {
	if args.get("wait").and_then(Value::as_bool) == Some(true) {
		while matches!(
			status.state,
			crate::BuildState::Pending | crate::BuildState::Running
		) {
			std::thread::sleep(std::time::Duration::from_millis(50));
			status = studio.build_status(&status.job)?;
		}
	}
	to_value(&status)
}

fn tui_render(studio: &Studio, args: &Value) -> Result<Value, StudioError> {
	let state = match args.get("state") {
		Some(Value::Object(o)) => o.clone(),
		None | Some(Value::Null) => Map::new(),
		Some(_) => return Err(StudioError::invalid("state", "must be an object")),
	};
	let size = match (size_arg(args, "cols")?, size_arg(args, "rows")?) {
		(None, None) => None,
		(c, r) => Some((c.unwrap_or(80), r.unwrap_or(24))),
	};
	let opened = studio.tui_session_open(
		str_arg(args, "target")?,
		str_arg(args, "page")?,
		state,
		size,
	)?;
	let session = opened.session;
	let keys = key_list(args)?;
	let with_grid = args.get("grid").and_then(Value::as_bool) == Some(true);
	let out = if keys.is_empty() {
		frame_json(&session, &opened.frame, None, with_grid)
	} else {
		press(studio, &session, &keys, with_grid)
	};
	if args.get("close").and_then(Value::as_bool) == Some(true) || out.is_err() {
		studio.tui_session_close(&session);
	}
	out
}

fn tui_key(studio: &Studio, args: &Value) -> Result<Value, StudioError> {
	let session = str_arg(args, "session")?;
	let out = press(
		studio,
		session,
		&key_list(args)?,
		args.get("grid").and_then(Value::as_bool) == Some(true),
	);
	if args.get("close").and_then(Value::as_bool) == Some(true) {
		studio.tui_session_close(session);
	}
	out
}

/// Runs one tool against the studio. Changes are recorded with source [`Source::Mcp`].
pub fn call_tool(studio: &Studio, name: &str, args: &Value) -> Result<Value, StudioError> {
	let label = |default: String| {
		args.get("label")
			.and_then(Value::as_str)
			.map(str::to_owned)
			.unwrap_or(default)
	};
	match name {
		"get_project" => to_value(&studio.project_summary()?),
		"list_targets" => to_value(&studio.list_targets()?),
		"get_flow" => to_value(&studio.get_flow(str_arg(args, "id")?)?),
		"update_flow" => {
			let id = str_arg(args, "id")?;
			let label = label(format!("Agent: update flow `{id}`"));
			let view = match (args.get("flow"), args.get("patch")) {
				(Some(f), None) => {
					studio.set_flow(id, parse::<Flow>(f, "flow")?, &label, Source::Mcp)?
				}
				(None, Some(p)) => studio.patch_flow(id, p, &label, Source::Mcp)?,
				_ => {
					return Err(StudioError::invalid(
						"arguments",
						"give exactly one of `flow` and `patch`",
					));
				}
			};
			to_value(&view)
		}
		"get_layout" => to_value(&studio.get_layout(
			str_arg(args, "id")?,
			args.get("renderer").and_then(Value::as_str),
		)?),
		"list_layouts" => to_value(&studio.list_layouts(args.get("flow").and_then(Value::as_str))?),
		"list_binds" => to_value(&studio.list_binds(str_arg(args, "kind")?)?),
		"get_node_schema" => to_value(&studio.get_node_schema()),
		"get_script_step" => to_value(&studio.get_script_step(str_arg(args, "script")?)?),
		"get_layout_choice" => {
			to_value(&studio.get_layout_choice(str_arg(args, "target")?, str_arg(args, "name")?)?)
		}
		"move_node" => {
			let id = str_arg(args, "id")?;
			let path: Vec<usize> = parse(args.get("path").unwrap_or(&Value::Null), "path")?;
			let target: Vec<usize> = parse(args.get("target").unwrap_or(&Value::Null), "target")?;
			let label = label(format!("Agent: move a node of layout `{id}`"));
			to_value(&studio.move_node(
				id,
				&path,
				&target,
				Placement::parse(str_arg(args, "placement")?)?,
				&label,
				Source::Mcp,
			)?)
		}
		"insert_node" => {
			let id = str_arg(args, "id")?;
			let target: Vec<usize> = parse(args.get("target").unwrap_or(&Value::Null), "target")?;
			let nodes: Vec<Node> = parse(args.get("nodes").unwrap_or(&Value::Null), "nodes")?;
			let label = label(format!("Agent: insert into layout `{id}`"));
			to_value(&studio.insert_node(
				id,
				&target,
				Placement::parse(str_arg(args, "placement")?)?,
				nodes,
				&label,
				Source::Mcp,
			)?)
		}
		"list_pickable_files" => to_value(&studio.list_pickable_files(str_arg(args, "kind")?)?),
		"list_art_presets" => to_value(&studio.list_art_presets()),
		"list_swatches" => {
			to_value(&studio.list_swatches(args.get("renderer").and_then(Value::as_str)))
		}
		"list_placeholders" => to_value(&studio.list_placeholders()),
		"check_prop" => to_value(
			&studio.check_prop(
				str_arg(args, "kind")?,
				str_arg(args, "name")?,
				args.get("value")
					.ok_or_else(|| StudioError::invalid("arguments", "`value` is required"))?,
				args.get("renderer").and_then(Value::as_str),
			)?,
		),
		"update_layout" => {
			let id = str_arg(args, "id")?;
			let label = label(format!("Agent: update layout `{id}`"));
			let renderer = args.get("renderer").and_then(Value::as_str);
			let layout = if args.get("path").is_some() || renderer.is_some() {
				let path: Vec<usize> = match args.get("path") {
					Some(p) => parse(p, "path")?,
					None => Vec::new(),
				};
				let node: Option<Node> = match args.get("node") {
					Some(n) if !n.is_null() => Some(parse(n, "node")?),
					_ => None,
				};
				studio.set_layout_node(id, &path, renderer, node, &label, Source::Mcp)?
			} else {
				match (args.get("layout"), args.get("patch")) {
					(Some(l), None) => {
						studio.set_layout(id, parse::<Layout>(l, "layout")?, &label, Source::Mcp)?
					}
					(None, Some(p)) => studio.patch_layout(id, p, &label, Source::Mcp)?,
					_ => {
						return Err(StudioError::invalid(
							"arguments",
							"give `layout`, `patch`, or `path` with `node`",
						));
					}
				}
			};
			to_value(&layout)
		}
		"read_script" => Ok(
			json!({"path": str_arg(args, "path")?, "source": studio.read_script(str_arg(args, "path")?)?}),
		),
		"write_script" => {
			let path = str_arg(args, "path")?;
			studio.write_script(
				path,
				str_arg(args, "source")?,
				&label(format!("Agent: write `{path}`")),
				Source::Mcp,
			)?;
			Ok(json!({"path": path, "written": true}))
		}
		"test_script" => to_value(&studio.test_script(
			str_arg(args, "path")?,
			args.get("source").and_then(Value::as_str),
			args.get("target").and_then(Value::as_str),
		)?),
		"check_script_syntax" => to_value(&studio.check_script_syntax(str_arg(args, "source")?)),
		"run_preview" => to_value(&studio.run_preview(str_arg(args, "target")?)?),
		"get_preview" => to_value(&studio.get_preview()?),
		"get_tauri" => to_value(&studio.tauri_view()?),
		"import_tauri" => to_value(&studio.tauri_import(
			args.get("config").and_then(Value::as_str),
			&label("Agent: import tauri.conf.json".to_owned()),
			Source::Mcp,
		)?),
		"update_tauri_settings" => {
			let change: crate::tauri::TauriSettingsChange = parse(args, "arguments")?;
			to_value(&studio.tauri_set(
				change,
				&label("Agent: change Tauri settings".to_owned()),
				Source::Mcp,
			)?)
		}
		"list_media" => to_value(&studio.list_media()?),
		"get_media_layout" => to_value(&studio.media_plan(str_arg(args, "id")?, None)?),
		"estimate_media" => {
			let overrides: Option<li_media::MediaEdit> = match args.get("overrides") {
				Some(o) if !o.is_null() => Some(parse(o, "overrides")?),
				_ => None,
			};
			to_value(&studio.media_plan(str_arg(args, "id")?, overrides.as_ref())?)
		}
		"set_media" => {
			let id = str_arg(args, "id")?;
			let edit: li_media::MediaEdit =
				parse(args.get("edit").unwrap_or(&Value::Null), "edit")?;
			to_value(&studio.set_media(
				id,
				&edit,
				&label(format!("Agent: change medium `{id}`")),
				Source::Mcp,
			)?)
		}
		"add_media" => {
			let kind: li_media::MediaKind =
				parse(args.get("kind").unwrap_or(&Value::Null), "kind")?;
			to_value(&studio.add_media(
				kind,
				&label("Agent: add a medium".to_owned()),
				Source::Mcp,
			)?)
		}
		"remove_media" => {
			let id = str_arg(args, "id")?;
			studio.remove_media(
				id,
				&label(format!("Agent: remove medium `{id}`")),
				Source::Mcp,
			)?;
			Ok(json!({"id": id, "removed": true}))
		}
		"list_templates" => {
			let kind: Option<crate::templates::TemplateKind> = match args.get("kind") {
				Some(k) if !k.is_null() => Some(parse(k, "kind")?),
				_ => None,
			};
			to_value(&studio.list_templates(kind))
		}
		"plan_template" => {
			let request: crate::templates::TemplateRequest = parse(args, "arguments")?;
			to_value(&studio.plan_template(&request)?)
		}
		"apply_template" => {
			let request: crate::templates::TemplateRequest = parse(args, "arguments")?;
			let text = args.get("label").and_then(Value::as_str).map(str::to_owned);
			let default = format!("Agent: apply template `{}`", request.id);
			to_value(&studio.apply_template(
				&request,
				Some(text.as_deref().unwrap_or(&default)),
				Source::Mcp,
			)?)
		}
		"check_template" => {
			let request: crate::templates::TemplateRequest = parse(args, "arguments")?;
			to_value(&studio.check_template(&request)?)
		}
		"preview_template" => {
			let mut request: serde_json::Map<String, Value> =
				args.as_object().cloned().unwrap_or_default();
			request.insert("kind".into(), json!("project"));
			let request: crate::templates::TemplateRequest =
				parse(&Value::Object(request), "arguments")?;
			to_value(&studio.preview_template(&request)?)
		}
		"new_theme" => {
			let theme: crate::templates::NewTheme = parse(args, "arguments")?;
			let text = args.get("label").and_then(Value::as_str).map(str::to_owned);
			let default = format!("Agent: new theme `{}`", theme.id);
			to_value(&studio.new_theme(
				&theme,
				Some(text.as_deref().unwrap_or(&default)),
				Source::Mcp,
			)?)
		}
		"list_themes" => to_value(&studio.list_themes()?),
		"get_theme" => to_value(&studio.get_theme(str_arg(args, "id")?)?),
		"update_theme" => {
			let id = str_arg(args, "id")?;
			let edit: crate::theme_edit::ThemeEdit = parse(args, "arguments")?;
			to_value(&studio.update_theme(
				id,
				&edit,
				&label(format!("Agent: change theme `{id}`")),
				Source::Mcp,
			)?)
		}
		"import_asset" => {
			let theme = str_arg(args, "theme")?;
			let source = str_arg(args, "source")?;
			let name = args.get("name").and_then(Value::as_str);
			to_value(&studio.import_asset(
				theme,
				std::path::Path::new(source),
				name,
				&label(format!("Agent: import an asset into theme `{theme}`")),
				Source::Mcp,
			)?)
		}
		"remove_asset" => {
			let theme = str_arg(args, "theme")?;
			let name = str_arg(args, "name")?;
			to_value(&studio.remove_asset(
				theme,
				name,
				&label(format!("Agent: remove `{name}` from theme `{theme}`")),
				Source::Mcp,
			)?)
		}
		"get_install_tree" => to_value(&studio.install_tree(
			str_arg(args, "target")?,
			names_arg(args, "components")?.as_deref(),
			names_arg(args, "against")?.as_deref(),
		)?),
		"get_history" => to_value(&studio.history()),
		"check_condition" => to_value(&studio.check_condition(
			str_arg(args, "text")?,
			args.get("flow").and_then(Value::as_str),
		)?),
		"walk_flow" => {
			let scenario = args
				.get("scenario")
				.ok_or_else(|| StudioError::invalid("arguments", "`scenario` is required"))?;
			to_value(&studio.walk_flow(str_arg(args, "flow")?, &parse(scenario, "scenario")?)?)
		}
		"compare_flow_targets" => to_value(&studio.compare_flow_targets(str_arg(args, "flow")?)?),
		"move_step" => {
			let (flow, step, anchor) = (
				str_arg(args, "flow")?,
				str_arg(args, "step")?,
				str_arg(args, "anchor")?,
			);
			let after = args.get("after").and_then(Value::as_bool).unwrap_or(true);
			let label = label(format!("Agent: move step `{step}`"));
			to_value(&studio.move_step(flow, step, anchor, after, &label, Source::Mcp)?)
		}
		"check_project" => to_value(&studio.check_project()?),
		"tui_render" => tui_render(studio, args),
		"tui_key" => tui_key(studio, args),
		"get_compiled_page" => to_value(&studio.compiled_page(
			str_arg(args, "target")?,
			str_arg(args, "step")?,
			&state_arg(args)?,
		)?),
		"real_render_tools" => to_value(&studio.real_render_tools()),
		"real_render_key" => to_value(&studio.real_render_key_with(
			str_arg(args, "target")?,
			str_arg(args, "step")?,
			&state_arg(args)?,
			&render_options(args)?,
		)?),
		"real_render" => real_render(studio, args),
		"real_render_status" => {
			let job = studio.real_render_status(str_arg(args, "job")?)?;
			job_value(job, args)
		}
		"real_render_cancel" => to_value(&strip_png(
			studio.real_render_cancel(str_arg(args, "job")?)?,
		)),
		"get_build_plan" => to_value(&studio.get_build_plan(str_arg(args, "target")?)?),
		"build_target" => {
			let status = studio.build_target(
				str_arg(args, "target")?,
				args.get("version").and_then(Value::as_str),
				args.get("save_version").and_then(Value::as_bool) == Some(true),
				&string_list(args, "outputs")?,
				Source::Mcp,
			)?;
			build_value(studio, status, args)
		}
		"build_all" => {
			let status = studio.build_all(
				args.get("version").and_then(Value::as_str),
				args.get("save_version").and_then(Value::as_bool) == Some(true),
				Source::Mcp,
			)?;
			build_value(studio, status, args)
		}
		"build_status" => to_value(&studio.build_status(str_arg(args, "job")?)?),
		"build_cancel" => to_value(&studio.build_cancel(str_arg(args, "job")?)?),
		"list_builds" => to_value(&studio.list_builds()),
		"get_build_runtimes" => to_value(&studio.get_build_runtimes()?),
		"set_build_runtime" => to_value(&studio.set_build_runtime(
			crate::build_jobs::RuntimeKind::parse(str_arg(args, "runtime")?)?,
			args.get("path").and_then(Value::as_str),
		)?),
		other => crate::mcp_authoring::call(studio, other, args)
			.unwrap_or_else(|| Err(StudioError::NotFound(format!("tool `{other}`")))),
	}
}

/// A JSON-RPC error. `data` carries the same `{ kind, message }` the Tauri commands reject with.
fn rpc_error(id: &Value, code: i64, kind: ErrorKind, message: &str) -> Value {
	json!({"jsonrpc": "2.0", "id": id, "error": {
		"code": code,
		"message": message,
		"data": {"kind": kind, "message": message}
	}})
}

/// Handles one JSON-RPC message. Returns `None` for notifications, which get no reply.
pub fn handle_rpc(studio: &Studio, request: &Value) -> Option<Value> {
	let id = request.get("id").cloned()?;
	let method = request.get("method").and_then(Value::as_str).unwrap_or("");
	let params = request.get("params").cloned().unwrap_or(Value::Null);
	Some(match method {
		"initialize" => json!({"jsonrpc": "2.0", "id": id, "result": {
			"protocolVersion": PROTOCOL_VERSION,
			"capabilities": {"tools": {"listChanged": false}},
			"serverInfo": {"name": "liminal-installer-studio", "version": env!("CARGO_PKG_VERSION")}
		}}),
		"ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
		"tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tool_list()}}),
		"tools/call" => {
			let Some(name) = params.get("name").and_then(Value::as_str) else {
				return Some(rpc_error(
					&id,
					-32602,
					ErrorKind::InvalidInput,
					"`name` is required",
				));
			};
			let args = params
				.get("arguments")
				.cloned()
				.unwrap_or_else(|| json!({}));
			// A failed tool is a result with `isError`, as MCP has it, so the agent can read the
			// message; `structuredContent` carries the same `{ kind, message }` as the JSON-RPC errors.
			match call_tool(studio, name, &args) {
				Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": {
					"content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}],
					"isError": false
				}}),
				Err(e) => json!({"jsonrpc": "2.0", "id": id, "result": {
					"content": [{"type": "text", "text": e.to_string()}],
					"structuredContent": e.payload(),
					"isError": true
				}}),
			}
		}
		_ => rpc_error(&id, -32601, ErrorKind::NotFound, "method not found"),
	})
}

#[derive(Clone)]
struct AppState {
	studio: Arc<Studio>,
	token: Arc<RwLock<String>>,
}

fn token_matches(given: &str, expected: &str) -> bool {
	given.len() == expected.len()
		&& given
			.bytes()
			.zip(expected.bytes())
			.fold(0u8, |acc, (a, b)| acc | (a ^ b))
			== 0
}

fn origin_is_local(headers: &HeaderMap) -> bool {
	match headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
		None => true,
		Some(origin) => {
			let host = origin.split("://").nth(1).unwrap_or(origin);
			let host = host.split(['/', ':']).next().unwrap_or("");
			matches!(
				host,
				"127.0.0.1" | "localhost" | "tauri.localhost" | "[::1]"
			)
		}
	}
}

#[derive(Deserialize)]
struct TokenQuery {
	token: Option<String>,
}

async fn mcp_post(
	State(state): State<AppState>,
	Query(q): Query<TokenQuery>,
	headers: HeaderMap,
	body: String,
) -> Response {
	if !origin_is_local(&headers) {
		return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
	}
	let bearer = headers
		.get(header::AUTHORIZATION)
		.and_then(|v| v.to_str().ok())
		.and_then(|v| v.strip_prefix("Bearer "))
		.map(str::to_owned);
	let given = bearer.or(q.token).unwrap_or_default();
	let expected = state.token.read().map(|t| t.clone()).unwrap_or_default();
	if !token_matches(&given, &expected) {
		return (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response();
	}
	let Ok(request) = serde_json::from_str::<Value>(&body) else {
		let err = rpc_error(&Value::Null, -32700, ErrorKind::InvalidInput, "parse error");
		return (StatusCode::OK, axum::Json(err)).into_response();
	};
	let studio = state.studio.clone();
	let reply = tokio::task::spawn_blocking(move || match &request {
		Value::Array(batch) => {
			let replies: Vec<Value> = batch
				.iter()
				.filter_map(|r| handle_rpc(&studio, r))
				.collect();
			(!replies.is_empty()).then_some(Value::Array(replies))
		}
		single => handle_rpc(&studio, single),
	})
	.await
	.ok()
	.flatten();
	match reply {
		Some(v) => axum::Json(v).into_response(),
		None => StatusCode::ACCEPTED.into_response(),
	}
}

/// A running server. Dropping it stops it.
pub struct McpServer {
	pub addr: SocketAddr,
	token: Arc<RwLock<String>>,
	shutdown: Option<tokio::sync::oneshot::Sender<()>>,
	thread: Option<JoinHandle<()>>,
}

fn random_token() -> std::io::Result<String> {
	let mut bytes = [0u8; 24];
	getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
	Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl McpServer {
	/// Binds `127.0.0.1:port` (0 picks a free port) and serves in a background thread.
	pub fn start(studio: Arc<Studio>, port: u16) -> std::io::Result<McpServer> {
		let listener = TcpListener::bind(("127.0.0.1", port))?;
		listener.set_nonblocking(true)?;
		let addr = listener.local_addr()?;
		let token = Arc::new(RwLock::new(random_token()?));
		let state = AppState {
			studio,
			token: token.clone(),
		};
		let (tx, rx) = tokio::sync::oneshot::channel::<()>();
		let thread = std::thread::Builder::new()
			.name("studio-mcp".into())
			.spawn(move || {
				let rt = tokio::runtime::Builder::new_multi_thread()
					.worker_threads(2)
					.enable_all()
					.build()
					.expect("tokio runtime");
				rt.block_on(async move {
					let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
					let app = Router::new()
						.route("/mcp", post(mcp_post))
						.with_state(state);
					let _ = axum::serve(listener, app)
						.with_graceful_shutdown(async {
							let _ = rx.await;
						})
						.await;
				});
			})?;
		Ok(McpServer {
			addr,
			token,
			shutdown: Some(tx),
			thread: Some(thread),
		})
	}

	/// The token a client must send. Shown only when a person asks for it; it is never logged.
	pub fn token(&self) -> String {
		self.token.read().map(|t| t.clone()).unwrap_or_default()
	}

	/// Replaces the token. Clients holding the old one are refused from the next request on.
	pub fn regenerate_token(&self) -> std::io::Result<String> {
		let fresh = random_token()?;
		let mut guard = self
			.token
			.write()
			.map_err(|_| std::io::Error::other("token lock poisoned"))?;
		guard.clone_from(&fresh);
		Ok(fresh)
	}

	/// The line printed at start: where the server listens. It leaves the token out, because a log is not a place for a secret.
	pub fn banner(&self) -> String {
		format!("Studio MCP server: http://{}/mcp", self.addr)
	}
}

/// Blocks the calling thread until the process is interrupted (Ctrl+C, or SIGINT).
pub fn wait_for_interrupt() -> std::io::Result<()> {
	tokio::runtime::Builder::new_current_thread()
		.enable_all()
		.build()?
		.block_on(tokio::signal::ctrl_c())
}

impl Drop for McpServer {
	fn drop(&mut self) {
		if let Some(tx) = self.shutdown.take() {
			let _ = tx.send(());
		}
		if let Some(t) = self.thread.take() {
			let _ = t.join();
		}
	}
}

#[cfg(test)]
mod tests {
	use std::io::{Read, Write};
	use std::net::TcpStream;

	use super::*;
	use crate::studio::testutil::open_example;

	fn call(s: &Studio, name: &str, args: Value) -> (bool, Value) {
		let r = handle_rpc(
			s,
			&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}),
		)
		.unwrap();
		let res = &r["result"];
		let text = res["content"][0]["text"].as_str().unwrap();
		let value = serde_json::from_str(text).unwrap_or(Value::String(text.into()));
		(res["isError"].as_bool().unwrap(), value)
	}

	#[test]
	fn errors_carry_their_kind_in_data_and_in_structured_content() {
		let (_d, s, _r) = open_example("neutral");
		let r = handle_rpc(&s, &json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).unwrap();
		assert_eq!(
			r["error"]["data"],
			json!({"kind": "not_found", "message": "method not found"})
		);
		let r = handle_rpc(
			&s,
			&json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {}}),
		)
		.unwrap();
		assert_eq!(r["error"]["data"]["kind"], "invalid_input");

		let r = handle_rpc(
			&s,
			&json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call",
				"params": {"name": "get_flow", "arguments": {"id": "missing"}}}),
		)
		.unwrap();
		assert_eq!(r["result"]["isError"], true);
		assert_eq!(r["result"]["structuredContent"]["kind"], "not_found");
		assert_eq!(
			r["result"]["structuredContent"]["message"],
			r["result"]["content"][0]["text"]
		);
		let r = handle_rpc(
			&s,
			&json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
				"params": {"name": "nope", "arguments": {}}}),
		)
		.unwrap();
		assert_eq!(r["result"]["structuredContent"]["kind"], "not_found");
		let r = handle_rpc(
			&s,
			&json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call",
				"params": {"name": "read_script", "arguments": {}}}),
		)
		.unwrap();
		assert_eq!(r["result"]["structuredContent"]["kind"], "invalid_input");
	}

	#[test]
	fn lists_every_tool_in_table_8() {
		let (_d, s, _r) = open_example("neutral");
		let r = handle_rpc(
			&s,
			&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
		)
		.unwrap();
		let names: Vec<&str> = r["result"]["tools"]
			.as_array()
			.unwrap()
			.iter()
			.map(|t| t["name"].as_str().unwrap())
			.collect();
		assert_eq!(
			names,
			[
				"get_project",
				"list_targets",
				"get_flow",
				"update_flow",
				"get_layout",
				"update_layout",
				"list_layouts",
				"list_binds",
				"get_script_step",
				"get_node_schema",
				"get_layout_choice",
				"read_script",
				"write_script",
				"test_script",
				"check_script_syntax",
				"run_preview",
				"get_preview",
				"tui_render",
				"tui_key",
				"get_compiled_page",
				"real_render_tools",
				"real_render_key",
				"real_render",
				"real_render_status",
				"real_render_cancel",
				"get_build_plan",
				"build_target",
				"build_all",
				"build_status",
				"build_cancel",
				"list_builds",
				"get_build_runtimes",
				"set_build_runtime",
				"get_tauri",
				"import_tauri",
				"update_tauri_settings",
				"list_media",
				"get_media_layout",
				"estimate_media",
				"set_media",
				"add_media",
				"remove_media",
				"list_templates",
				"plan_template",
				"apply_template",
				"check_template",
				"preview_template",
				"new_theme",
				"list_themes",
				"get_theme",
				"update_theme",
				"import_asset",
				"remove_asset",
				"get_install_tree",
				"get_history",
				"check_condition",
				"move_step",
				"walk_flow",
				"compare_flow_targets",
				"check_project",
				"list_pickable_files",
				"list_art_presets",
				"list_swatches",
				"list_placeholders",
				"check_prop",
				"target_catalogue",
				"outputs_for",
				"list_dest_placeholders",
				"list_shortcut_places",
				"get_components",
				"add_component",
				"update_component",
				"move_component",
				"rename_component",
				"split_component_for_target",
				"remove_component",
				"get_targets",
				"add_target",
				"update_target",
				"move_target",
				"rename_target",
				"remove_target",
				"set_target_components",
				"list_runtime_options",
				"get_target_runtime",
				"set_target_runtime",
				"set_target_runtime_field",
				"check_runtime_field",
				"set_target_fallback",
				"add_classic_fallback",
				"get_product",
				"set_product_field",
				"set_product_icon",
				"installer_identity",
				"match_sources",
				"expand_component",
				"expand_target",
				"list_unstaged",
				"stage_files",
				"stage_status",
				"stage_cancel",
				"list_staged",
				"unstage_files",
				"refresh_staged",
				"move_node",
				"insert_node",
			]
		);
	}

	#[test]
	fn an_agent_walks_a_flow_and_compares_targets() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (err, walk) = call(
			&s,
			"walk_flow",
			json!({"flow": "update", "scenario": {
				"target": "windows-x86_64:win32-classic",
				"state": {"update.available": "true"}
			}}),
		);
		assert!(!err, "{walk}");
		let branch = walk["steps"]
			.as_array()
			.unwrap()
			.iter()
			.find(|x| x["id"] == "has-update")
			.unwrap();
		assert_eq!(branch["branch_taken"]["when"], "state.update.available");
		let (err, bad) = call(&s, "walk_flow", json!({"flow": "update"}));
		assert!(err, "{bad}");
		let (err, bad) = call(
			&s,
			"walk_flow",
			json!({"flow": "nope", "scenario": {"target": "dos-x86:tui-retro"}}),
		);
		assert!(err, "{bad}");
		let (err, table) = call(&s, "compare_flow_targets", json!({"flow": "install"}));
		assert!(!err, "{table}");
		assert!(!table["targets"].as_array().unwrap().is_empty());
	}

	#[test]
	fn an_agent_reads_what_lands_where_and_compares_two_choices() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (is_err, tree) = call(&s, "get_install_tree", json!({"target": "win16-x86"}));
		assert!(!is_err, "{tree}");
		assert_eq!(tree["source"], "compiled");
		assert_eq!(tree["roots"][0]["placeholder"], "{install}");
		let (_, bonus) = call(
			&s,
			"get_install_tree",
			json!({"target": "linux-x86_64", "components": ["bonus"], "against": []}),
		);
		assert_eq!(bonus["source"], "plan");
		assert_eq!(bonus["compared"], true);
		let added = bonus["roots"][0]["entries"]
			.as_array()
			.unwrap()
			.iter()
			.any(|e| e["change"] == "added" && e["path"] == "BONUS/BONUS1.LVL");
		assert!(added, "{bonus}");
		let (is_err, bad) = call(&s, "get_install_tree", json!({"target": "nope"}));
		assert!(is_err);
		assert!(bad.as_str().unwrap().contains("target `nope`"), "{bad}");
		let (is_err, bad) = call(
			&s,
			"get_install_tree",
			json!({"target": "dos-x86", "components": [3]}),
		);
		assert!(is_err);
		assert!(bad.as_str().unwrap().contains("holds names"), "{bad}");
	}

	#[test]
	fn an_agent_checks_a_condition_and_moves_a_step() {
		let (_d, s, _r) = open_example("neutral");
		let (bad, check) = call(&s, "check_condition", json!({"text": "state.x and )"}));
		assert!(!bad, "{check}");
		assert_eq!(check["ok"], false);
		assert_eq!(check["span"], json!({"start": 12, "end": 13}));
		let (_, fine) = call(
			&s,
			"check_condition",
			json!({"text": "system.installed", "flow": "install"}),
		);
		assert_eq!(fine["ok"], true);

		let (_, flow) = call(&s, "get_flow", json!({"id": "install"}));
		let first = flow["rows"][0]["id"].as_str().unwrap().to_owned();
		let second = flow["rows"][1]["id"].as_str().unwrap().to_owned();
		let (is_err, moved) = call(
			&s,
			"move_step",
			json!({"flow": "install", "step": second, "anchor": first, "after": false}),
		);
		assert!(!is_err, "{moved}");
		assert_eq!(moved["rows"][0]["id"], json!(second));
		let (is_err, refused) = call(
			&s,
			"move_step",
			json!({"flow": "install", "step": "nope", "anchor": first}),
		);
		assert!(is_err, "{refused}");
	}

	#[test]
	fn an_agent_sees_the_real_terminal_screen_and_presses_keys() {
		let s = Studio::new(Box::new(crate::EngineBackend));
		s.open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz"))
			.unwrap();
		let (err, r) = call(
			&s,
			"tui_render",
			json!({"target": "dos-x86:tui-retro", "page": "components"}),
		);
		assert!(!err, "{r}");
		assert!(r["text"].as_str().unwrap().contains("Game program"));
		assert!(r["ansi"].as_str().unwrap().contains("\u{1b}["));
		assert_eq!(r["focus"], "Next, button");
		assert!(r.get("grid").is_none());
		let id = r["session"].as_str().unwrap();
		let (err, k) = call(&s, "tui_key", json!({"session": id, "keys": ["Tab"]}));
		assert!(!err);
		assert_ne!(k["focus"], "Next, button");
		let (_, k) = call(
			&s,
			"tui_key",
			json!({"session": id, "key": "Escape", "close": true, "grid": true}),
		);
		assert_eq!(k["grid"]["width"], 80);
		assert_eq!(k["outcome"]["kind"], "cancel");
		let (err, e) = call(&s, "tui_key", json!({"session": id, "key": "Tab"}));
		assert!(err);
		assert!(e.as_str().unwrap().contains("not found"), "{e}");
		let (err, e) = call(
			&s,
			"tui_render",
			json!({"target": "dos-x86:tui-retro", "page": "welcome", "keys": ["Hyper"]}),
		);
		assert!(err);
		assert!(e.as_str().unwrap().contains("not a key"), "{e}");
		assert_eq!(s.tui_session_count(), 0);
	}

	#[test]
	fn notifications_get_no_reply_and_unknown_methods_error() {
		let (_d, s, _r) = open_example("neutral");
		assert!(
			handle_rpc(
				&s,
				&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
			)
			.is_none()
		);
		let r = handle_rpc(&s, &json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).unwrap();
		assert_eq!(r["error"]["code"], -32601);
		let init = handle_rpc(
			&s,
			&json!({"jsonrpc": "2.0", "id": 5, "method": "initialize", "params": {}}),
		)
		.unwrap();
		assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);
	}

	#[test]
	fn an_agent_moves_and_inserts_nodes_and_a_refusal_says_why() {
		let (_d, s, _r) = open_example("neutral");
		let (err, ins) = call(
			&s,
			"insert_node",
			json!({"id": "welcome", "target": [], "placement": "auto", "nodes": [{"kind": "text", "props": {"text": "Hi"}}]}),
		);
		assert!(!err, "{ins}");
		let at = ins["path"].clone();
		let (err, moved) = call(
			&s,
			"move_node",
			json!({"id": "welcome", "path": at, "target": [0], "placement": "before"}),
		);
		assert!(!err, "{moved}");
		assert_eq!(moved["path"], json!([0]));
		let (err, no) = call(
			&s,
			"move_node",
			json!({"id": "welcome", "path": [0], "target": [0], "placement": "inside"}),
		);
		assert!(err);
		assert!(no.to_string().contains("into itself"), "{no}");
	}

	#[test]
	fn layouts_and_binds_are_listed() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (err, layouts) = call(&s, "list_layouts", json!({}));
		assert!(!err);
		let layouts = layouts.as_array().unwrap();
		assert_eq!(layouts[0]["id"], "welcome");
		assert_eq!(layouts[0]["step"], 0);
		assert_eq!(layouts[0]["path"], "layouts/welcome.layout.json");
		let themed = layouts
			.iter()
			.find(|l| l["id"] == "fizz-win95/welcome")
			.unwrap();
		assert!(
			themed["also_in"]
				.as_array()
				.unwrap()
				.contains(&json!("welcome"))
		);
		let (err, binds) = call(&s, "list_binds", json!({"kind": "meter"}));
		assert!(!err);
		assert_eq!(binds[0]["bind"], "engine.meter.file");
		assert_eq!(binds[0]["origin"], "engine");
		let (err, _) = call(&s, "list_binds", json!({}));
		assert!(err);
	}

	#[test]
	fn the_node_schema_is_served_to_agents() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (err, schema) = call(&s, "get_node_schema", json!({}));
		assert!(!err);
		let kinds = schema["kinds"].as_array().unwrap();
		assert!(kinds.iter().any(|k| k["kind"] == "button"));
		assert!(
			schema["common"]
				.as_array()
				.unwrap()
				.iter()
				.any(|p| p["name"] == "label")
		);
	}

	#[test]
	fn read_tools_return_project_data() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (err, project) = call(&s, "get_project", json!({}));
		assert!(!err);
		assert_eq!(project["id"], "hq.liminal.lt-fizz");
		let (_, targets) = call(&s, "list_targets", json!({}));
		assert_eq!(targets.as_array().unwrap().len(), 6);
		let (_, flow) = call(&s, "get_flow", json!({"id": "install"}));
		assert_eq!(flow["errors"].as_array().unwrap().len(), 0);
		let (_, layout) = call(
			&s,
			"get_layout",
			json!({"id": "fizz-dos/welcome", "renderer": "tui-retro"}),
		);
		assert_eq!(layout["root"]["kind"], "dialog");
		let (_, stage) = call(
			&s,
			"get_layout",
			json!({"id": "fizz-dos/stage", "renderer": "tui-retro"}),
		);
		assert_eq!(stage["root"]["props"]["style"], "text-mode");
		assert!(layout["root"].get("overrides").is_none());
		let (_, script) = call(
			&s,
			"read_script",
			json!({"path": "scripts/sound-setup.lua"}),
		);
		assert!(
			script["source"]
				.as_str()
				.unwrap()
				.contains("function detect(")
		);
		let (_, check) = call(&s, "check_project", json!({}));
		assert!(
			check
				.as_array()
				.unwrap()
				.iter()
				.all(|p| p["severity"] != "error")
		);
	}

	#[test]
	fn update_flow_goes_through_the_history_and_reports_errors() {
		let (_d, s, _r) = open_example("neutral");
		let (err, view) = call(
			&s,
			"update_flow",
			json!({"id": "install", "patch": {"steps": []}, "label": "Agent empties flow"}),
		);
		assert!(!err);
		assert_eq!(view["errors"].as_array().unwrap().len(), 1);
		let h = s.history();
		assert_eq!(h.entries.len(), 1);
		assert_eq!(h.entries[0].source, Source::Mcp);
		assert_eq!(h.entries[0].label, "Agent empties flow");
		s.undo(Source::Ui).unwrap();
		assert!(s.get_flow("install").unwrap().errors.is_empty());
	}

	#[test]
	fn an_agent_applies_a_page_template_as_one_history_entry() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (err, list) = call(&s, "list_templates", json!({"kind": "page"}));
		assert!(!err);
		assert!(
			list.as_array()
				.unwrap()
				.iter()
				.any(|t| t["id"] == "licence")
		);
		let request = json!({"kind": "page", "id": "licence", "at": "welcome"});
		let (err, plan) = call(&s, "plan_template", request.clone());
		assert!(!err, "{plan}");
		assert_eq!(plan["made"], "licence-2");
		assert!(s.history().entries.is_empty(), "a plan changes nothing");
		let (err, applied) = call(&s, "apply_template", request);
		assert!(!err, "{applied}");
		assert_eq!(applied["renamed"][0]["to"], "licence-2");
		let (_, history) = call(&s, "get_history", json!({}));
		let entries = history["entries"].as_array().unwrap();
		assert_eq!(entries.len(), 1);
		assert_eq!(entries[0]["source"], "mcp");
		assert_eq!(entries[0]["label"], "Agent: apply template `licence`");
		assert_eq!(entries[0]["docs"].as_array().unwrap().len(), 5);
		let (err, refused) = call(
			&s,
			"apply_template",
			json!({"kind": "page", "id": "copying", "at": "welcome"}),
		);
		assert!(err);
		assert!(
			refused.as_str().unwrap().contains("already has one"),
			"{refused}"
		);
		s.undo(Source::Ui).unwrap();
		assert!(s.get_layout("licence-2", None).is_err());
	}

	#[test]
	fn update_layout_sets_a_renderer_override_at_a_path() {
		let (_d, s, _r) = open_example("neutral");
		let (err, _) = call(
			&s,
			"update_layout",
			json!({"id": "welcome", "path": [], "renderer": "web", "node": {"kind": "dialog"}}),
		);
		assert!(!err);
		let (_, web) = call(
			&s,
			"get_layout",
			json!({"id": "welcome", "renderer": "web"}),
		);
		assert_eq!(web["root"]["kind"], "dialog");
		let (_, canvas) = call(
			&s,
			"get_layout",
			json!({"id": "welcome", "renderer": "canvas"}),
		);
		assert_eq!(canvas["root"]["kind"], "window");
		let (_, patched) = call(
			&s,
			"update_layout",
			json!({"id": "welcome", "patch": {"root": {"props": {"title": "Patched"}}}}),
		);
		assert_eq!(patched["root"]["props"]["title"], "Patched");
		assert_eq!(s.history().entries.len(), 2);
	}

	#[test]
	fn scripts_can_be_written_and_tested() {
		let (_d, s, _r) = open_example("neutral");
		let src = "local env = require(\"li.env\")\nfunction detect(page) end\n";
		let (err, _) = call(
			&s,
			"write_script",
			json!({"path": "scripts/hello.lua", "source": src}),
		);
		assert!(!err);
		let (_, back) = call(&s, "read_script", json!({"path": "scripts/hello.lua"}));
		assert_eq!(back["source"], src);
		let (_, report) = call(&s, "test_script", json!({"path": "scripts/hello.lua"}));
		assert_eq!(report["ok"], true);
		assert_eq!(report["capabilities"], json!(["li.env"]));
		let (_, bad) = call(
			&s,
			"test_script",
			json!({"path": "scripts/hello.lua", "source": "-- empty"}),
		);
		assert_eq!(bad["ok"], false);
	}

	#[test]
	fn script_syntax_is_checked_without_running_it() {
		let (_d, s, _r) = open_example("neutral");
		let (err, found) = call(
			&s,
			"check_script_syntax",
			json!({"source": "function detect(page)\n\tlocal a = li.env.get('x')\n"}),
		);
		assert!(!err);
		assert_eq!(found[0]["code"], "syntax");
		assert_eq!(found[0]["severity"], "error");
		assert_eq!(found[0]["line"], 2);
		let (_, warned) = call(
			&s,
			"check_script_syntax",
			json!({"source": "function detect(page)\n\tlocal a = li.env.get('x')\nend\n"}),
		);
		assert_eq!(warned[0]["code"], "undeclared-capability");
		assert_eq!(warned[0]["severity"], "warning");
		assert_eq!(
			(warned[0]["line"].clone(), warned[0]["column"].clone()),
			(json!(2), json!(12))
		);
	}

	#[test]
	fn previews_are_served_until_the_project_changes() {
		let (_d, s, _r) = open_example("lt-fizz");
		let (_, none) = call(&s, "get_preview", json!({}));
		assert!(none.is_null());
		let (err, pv) = call(&s, "run_preview", json!({"target": "dos-x86:tui-retro"}));
		assert!(!err);
		assert_eq!(pv["target"], "dos-x86:tui-retro");
		let (_, again) = call(&s, "get_preview", json!({}));
		assert_eq!(again["target"], "dos-x86:tui-retro");
		let (err, e) = call(&s, "run_preview", json!({"target": "nope"}));
		assert!(err);
		assert!(e.as_str().unwrap().contains("unknown target"));
	}

	#[test]
	fn bad_arguments_are_tool_errors_not_crashes() {
		let (_d, s, _r) = open_example("neutral");
		assert!(call(&s, "get_flow", json!({})).0);
		assert!(call(&s, "get_flow", json!({"id": "nope"})).0);
		assert!(call(&s, "update_flow", json!({"id": "install"})).0);
		assert!(
			call(
				&s,
				"write_script",
				json!({"path": "../x.lua", "source": ""})
			)
			.0
		);
		assert!(call(&s, "no_such_tool", json!({})).0);
	}

	fn post(addr: SocketAddr, auth: Option<&str>, origin: Option<&str>, body: &str) -> String {
		let mut stream = TcpStream::connect(addr).unwrap();
		let mut req = format!(
			"POST /mcp HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n",
			body.len()
		);
		if let Some(a) = auth {
			req.push_str(&format!("Authorization: Bearer {a}\r\n"));
		}
		if let Some(o) = origin {
			req.push_str(&format!("Origin: {o}\r\n"));
		}
		req.push_str("\r\n");
		req.push_str(body);
		stream.write_all(req.as_bytes()).unwrap();
		let mut out = String::new();
		stream.read_to_string(&mut out).unwrap();
		out
	}

	#[test]
	fn the_http_server_requires_the_token_and_serves_tools() {
		let (_d, s, _r) = open_example("neutral");
		let server = McpServer::start(Arc::new(s), 0).unwrap();
		assert!(server.addr.ip().is_loopback());
		assert!(!server.banner().contains(&server.token()));
		let token = server.token();
		let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

		let no_token = post(server.addr, None, None, body);
		assert!(no_token.starts_with("HTTP/1.1 401"), "{no_token}");
		let wrong = post(server.addr, Some("nope"), None, body);
		assert!(wrong.starts_with("HTTP/1.1 401"));
		let foreign = post(
			server.addr,
			Some(&token),
			Some("https://evil.example"),
			body,
		);
		assert!(foreign.starts_with("HTTP/1.1 403"));

		let ok = post(server.addr, Some(&token), None, body);
		assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
		assert!(ok.contains("check_project"));
		let note = post(
			server.addr,
			Some(&token),
			None,
			r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
		);
		assert!(note.starts_with("HTTP/1.1 202"));
	}

	#[test]
	fn tokens_are_long_random_hex_and_regeneration_refuses_the_old_one() {
		let (_d, s, _r) = open_example("neutral");
		let server = McpServer::start(Arc::new(s), 0).unwrap();
		let first = server.token();
		assert_eq!(first.len(), 48);
		assert!(first.bytes().all(|b| b.is_ascii_hexdigit()));
		let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
		assert!(post(server.addr, Some(&first), None, body).starts_with("HTTP/1.1 200"));

		let second = server.regenerate_token().unwrap();
		assert_ne!(first, second);
		assert_eq!(server.token(), second);
		assert!(post(server.addr, Some(&first), None, body).starts_with("HTTP/1.1 401"));
		assert!(post(server.addr, Some(&second), None, body).starts_with("HTTP/1.1 200"));
	}
}
