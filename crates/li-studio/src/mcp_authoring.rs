// The MCP tools for components, targets and staged files (WP-STU-20), beside the Tauri commands that call the same functions.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::Deserialize;
use serde_json::{Value, json};

use crate::components_edit::{ComponentData, ComponentPatch};
use crate::error::StudioError;
use crate::history::Source;
use crate::staging::{StageMode, StageRequest, wait_for};
use crate::studio::Studio;
use crate::targets_edit::{TargetData, TargetPatch};

fn schema(props: Value, required: &[&str]) -> Value {
	json!({"type": "object", "properties": props, "required": required})
}

/// The tools this module answers, in the order they are listed.
pub fn tools() -> Vec<Value> {
	let id = json!({"type": "string"});
	let label = json!({"type": "string", "description": "Name shown in the undo history."});
	let target =
		json!({"type": "string", "description": "A target as `os-arch` or `os-arch:renderer`."});
	let component = json!({"type": "object", "description": "A component: id, name, required, default, targets, files [{from, to}], shortcut [{name, target, in, args}], file_types [{extension, name, open_with}], url_schemes, path."});
	let index = json!({"type": "integer", "minimum": 0, "description": "The 0-based position it takes once it is out of the list."});
	vec![
		json!({"name": "target_catalogue", "description": "The `os-arch` target ids a project may declare: each one's operating system family, the renderers that suit it (the most usual first), whether a build of it is exercised by the project's own checks, and a note for the ones that are placeholders. The same table `liminst check` and `build` read.", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "outputs_for", "description": "The outputs a build of a target writes: name, one-line description, the tools each needs and whether they are installed, and whether the build writes the finished file or only what a vendor tool turns into one. `target` is one of the project's, or an `os-arch` id with `renderer`.", "inputSchema": schema(json!({"target": target, "renderer": id}), &["target"])}),
		json!({"name": "list_dest_placeholders", "description": "The folders a file rule's `to` may start with on a target (`{install}`, `{windows}`, `{system}`, `{user_data}` and the rest), each with what it is on that target, whether it is allowed there and, when it is not, the `check` code and the reason.", "inputSchema": schema(json!({"target": target}), &["target"])}),
		json!({"name": "list_shortcut_places", "description": "The places a shortcut may go on a target (`start_menu`, `desktop`, `startup`), whether each is allowed there with the `check` code and reason when it is not, and whether the target's launcher takes `args`.", "inputSchema": schema(json!({"target": target}), &["target"])}),
		json!({"name": "get_components", "description": "Every component in file order: its fields, whether the Tauri import generated it (read-only), and the checks that point at it.", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "add_component", "description": "Add a component after the others. `component` needs `id` and `name`; the rest has the defaults `components.toml` has. A format-keeping edit; one undoable change.", "inputSchema": schema(json!({"component": component, "label": label}), &["component"])}),
		json!({"name": "update_component", "description": "Change the fields `patch` names (name, required, default, targets, files, shortcut, file_types, url_schemes, path); a list given empty is taken out of the file. A format-keeping edit; one undoable change. A generated component is refused.", "inputSchema": schema(json!({"id": id, "patch": {"type": "object"}, "label": label}), &["id", "patch"])}),
		json!({"name": "move_component", "description": "Move a component to position `index` (0-based, once it is out of the list). Comments above each component move with it. One undoable change.", "inputSchema": schema(json!({"id": id, "index": index, "label": label}), &["id", "index"])}),
		json!({"name": "rename_component", "description": "Rename a component, and the media `exclude` lists that name it, as one undoable change. Flow conditions that name it are listed and not rewritten.", "inputSchema": schema(json!({"id": id, "new_id": id, "label": label}), &["id", "new_id"])}),
		json!({"name": "split_component_for_target", "description": "Give one target a component of its own: a copy (`<id>-<target>`, placed after the original) that applies to `target` only, with its own file rules, shortcuts and file types, while the original keeps the other targets. Use it before `stage_files` when a rule is shared by several targets and one of them needs another file name. One undoable change; returns the copy. A generated component, or one that serves only that target, is refused.", "inputSchema": schema(json!({"component": id, "target": target, "label": label}), &["component", "target"])}),
		json!({"name": "remove_component", "description": "Remove a component and its name from every medium's `exclude`, as one undoable change. Conditions that name it are listed; staged files only it used stay in `dist/` and are listed.", "inputSchema": schema(json!({"id": id, "label": label}), &["id"])}),
		json!({"name": "get_targets", "description": "Every target in file order: its fields, `os-arch:renderer`, the components it gets, whether its id is in the catalogue and the checks that point at it.", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "add_target", "description": "Add a target after the others: `target` has `id`, `renderer`, and optionally `theme` (the first theme that lists the renderer when left out) and `outputs`. One undoable change.", "inputSchema": schema(json!({"target": {"type": "object"}, "label": label}), &["target"])}),
		json!({"name": "update_target", "description": "Change a target's `renderer`, `theme` (an empty one takes the key out) or `outputs`; an output the renderer does not build is refused. One undoable change.", "inputSchema": schema(json!({"target": target, "patch": {"type": "object"}, "label": label}), &["target", "patch"])}),
		json!({"name": "move_target", "description": "Move a target to position `index`. The first target is the one the dry run and the preview start with. One undoable change.", "inputSchema": schema(json!({"target": target, "index": index, "label": label}), &["target", "index"])}),
		json!({"name": "rename_target", "description": "Rename a target's `os-arch` id, and the components' `targets` lists and the media that name it, as one undoable change. Conditions that name it are listed and not rewritten.", "inputSchema": schema(json!({"target": target, "new_id": id, "label": label}), &["target", "new_id"])}),
		json!({"name": "remove_target", "description": "Remove a target, and its name from the components' lists and the media that carry it, as one undoable change. A component that named only this target keeps naming it, and the report says so.", "inputSchema": schema(json!({"target": target, "label": label}), &["target"])}),
		json!({"name": "set_target_components", "description": "Choose which components a target gets by writing their `targets` lists: leaving out a component that applied to every target names the other targets, and naming every target gives it an empty list again. One undoable change; a component that would apply to no target is refused.", "inputSchema": schema(json!({"target": target, "components": {"type": "array", "items": {"type": "string"}}, "label": label}), &["target", "components"])}),
		json!({"name": "list_runtime_options", "description": "The runtime options a target may choose (`dos-text`, `win16`, `win32-classic`, `win32-modern`, `web-native`, `winui3`, `lintel`): each one's status, measured or estimated size (with its source), what it needs, the Windows it reaches, what happens below that, the settings it reads, whether it is the target's choice and why choosing it is refused now.", "inputSchema": schema(json!({"target": target}), &["target"])}),
		json!({"name": "get_target_runtime", "description": "A target's runtime choice in one answer: the chosen option, its settings as they are in force and whether each is written, the fallback, every option (as `list_runtime_options`), what each kind of Windows shows and which target runs it, the targets a fallback may name, whether a classic fallback can be added, and the runtime checks that point at it (the codes `liminst check` gives).", "inputSchema": schema(json!({"target": target}), &["target"])}),
		json!({"name": "set_target_runtime", "description": "Choose a runtime option for a target by writing its renderer and look into `installer.toml`, keeping comments. When the renderer changes, `theme` names a theme that lists it and `outputs` the outputs it builds; refused with a code when the option is unknown, a placeholder, not for the target's id, the theme cannot draw it, an output is not built, or another target names this one as its fallback. One undoable change.", "inputSchema": schema(json!({"target": target, "option": id, "theme": id, "outputs": {"type": "array", "items": {"type": "string"}}, "label": label}), &["target", "option"])}),
		json!({"name": "set_target_runtime_field", "description": "Write one setting of the target's chosen option (`win32.look`, `win32.accent`, `window.titlebar`, `window.backdrop`, `window.solid_when_unfocused`, `window.accent`, `window.webview2`); an empty value takes the key out. A format-keeping edit; one undoable change.", "inputSchema": schema(json!({"target": target, "key": id, "value": {"type": "string"}, "label": label}), &["target", "key", "value"])}),
		json!({"name": "check_runtime_field", "description": "Whether a value suits a setting of the target's chosen option, without writing it: `ok`, the refusal (`code`, `message`) when not, and the warnings `liminst check` would give.", "inputSchema": schema(json!({"target": target, "key": id, "value": {"type": "string"}}), &["target", "key", "value"])}),
		json!({"name": "set_target_fallback", "description": "Name the target's fallback as `os-arch:renderer` (the target a setup runs where this one cannot), or take it out with an empty `fallback`. Refused with the `fallback-*` code of `liminst check`. One undoable change.", "inputSchema": schema(json!({"target": target, "fallback": id, "label": label}), &["target"])}),
		json!({"name": "add_classic_fallback", "description": "Add `windows-x86:win32-classic` with the project's classic theme and a `zip` (unless the project has it) and link it as the target's fallback, as one undoable change.", "inputSchema": schema(json!({"target": target, "label": label}), &["target"])}),
		json!({"name": "get_product", "description": "The `[product]` fields (name, publisher, description, homepage, support, copyright, licence, licence_id, readme, icon, uninstall_icon), whether each icon is the bundled Liminal one, the checks that name a field, and the targets that build a setup program with an identity. Icon images are left out unless `images` is true.", "inputSchema": schema(json!({"images": {"type": "boolean"}}), &[])}),
		json!({"name": "set_product_field", "description": "Set one `[product]` text field (`name`, `publisher`, `description`, `homepage`, `support`, `copyright`, `licence`, `licence_id`, `readme`); an empty value takes the key out, except for `name` and `publisher`. A format-keeping edit; one undoable change.", "inputSchema": schema(json!({"field": id, "value": {"type": "string"}, "label": label}), &["field", "value"])}),
		json!({"name": "set_product_icon", "description": "Choose the setup (`icon`) or uninstall (`uninstall_icon`) icon from an absolute `path` to an `.ico`, copied beside `installer.toml` unless it is already inside the project, or clear the field by leaving `path` out. A file that is not a good icon is accepted and `get_product` shows the checks about it. One undoable change.", "inputSchema": schema(json!({"field": id, "path": {"type": "string"}, "label": label}), &["field"])}),
		json!({"name": "installer_identity", "description": "What a build of a target will show, from the same code the build stamps with: the Version tab strings, both icon sets (and whether each is the Liminal default), the window titles, the Add or Remove Programs values, the Start menu entries, the output names, which values come from a default, and the warnings and errors. Icon images are left out unless `images` is true.", "inputSchema": schema(json!({"target": target, "images": {"type": "boolean"}}), &["target"])}),
		json!({"name": "match_sources", "description": "What a rule's `from` matches for a target, with sizes: the files below `installer/` that the plan and the build would copy.", "inputSchema": schema(json!({"from": {"type": "string"}, "target": target}), &["from", "target"])}),
		json!({"name": "expand_component", "description": "Where each file of a component lands on a target: source, whether it is staged, the destination as the plan writes it and with the target's sample folders, and its size. A rule that matches nothing is one row that is not staged.", "inputSchema": schema(json!({"component": id, "target": target}), &["component", "target"])}),
		json!({"name": "expand_target", "description": "Where every file of every component a target gets lands, with the bytes per root (`{install}`, `{windows}`) and the media that carry the target.", "inputSchema": schema(json!({"target": target}), &["target"])}),
		json!({"name": "list_unstaged", "description": "One row per file rule and target that matches nothing yet, from the same checks as `check_project`: the component, the rule, what it needs for the target and what to pick (file, files or folder).", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "stage_files", "description": "Copy files into `installer/dist/` for one rule (`component`, `rule` index, `target`, absolute `paths`; a folder for a rule that names a tree). A name that differs from an exact source is kept and the rule, its shortcuts and its file types follow (`mode` `keep_name`, the default) unless `mode` is `rule_name`. A file that is there and differs is refused unless `replace`. The rule edit is one undoable change; the copied bytes are not in the history. With `wait` (the default) it returns when the copy ends; otherwise poll `stage_status`.", "inputSchema": schema(json!({"component": id, "rule": {"type": "integer", "minimum": 0}, "target": target, "paths": {"type": "array", "items": {"type": "string"}}, "mode": {"type": "string", "enum": ["keep_name", "rule_name"]}, "replace": {"type": "boolean"}, "wait": {"type": "boolean"}, "label": label}), &["component", "rule", "target", "paths"])}),
		json!({"name": "stage_status", "description": "Where a staging job is: running, done (with what it wrote), failed or cancelled.", "inputSchema": schema(json!({"job": id}), &["job"])}),
		json!({"name": "stage_cancel", "description": "Stop a running staging job; what it had copied is taken back.", "inputSchema": schema(json!({"job": id}), &["job"])}),
		json!({"name": "list_staged", "description": "Every file below `installer/dist/` with its size, the rules that use it, where it was copied from on this machine and whether that changed, and a note when `installer/dist/` is in a git checkout and not ignored (never written for you).", "inputSchema": schema(json!({}), &[])}),
		json!({"name": "unstage_files", "description": "Delete staged files (paths below `installer/`, from `list_staged`). A file a rule still uses is kept unless `force`. Not in the undo history.", "inputSchema": schema(json!({"paths": {"type": "array", "items": {"type": "string"}}, "force": {"type": "boolean"}}), &["paths"])}),
		json!({"name": "refresh_staged", "description": "Copy again from where staged files came from: the `paths` named, or every file whose origin changed. With `wait` (the default) it returns when the copy ends.", "inputSchema": schema(json!({"paths": {"type": "array", "items": {"type": "string"}}, "wait": {"type": "boolean"}}), &[])}),
	]
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, StudioError> {
	args.get(key)
		.and_then(Value::as_str)
		.ok_or_else(|| StudioError::invalid("arguments", format!("`{key}` is required")))
}

fn usize_arg(args: &Value, key: &str) -> Result<usize, StudioError> {
	args.get(key)
		.and_then(Value::as_u64)
		.map(|n| n as usize)
		.ok_or_else(|| {
			StudioError::invalid(
				"arguments",
				format!("`{key}` is required and a whole number"),
			)
		})
}

fn parse<T: for<'de> Deserialize<'de>>(v: &Value, what: &str) -> Result<T, StudioError> {
	serde_json::from_value(v.clone()).map_err(|e| StudioError::invalid(what, e))
}

fn to_value<T: serde::Serialize>(v: &T) -> Result<Value, StudioError> {
	serde_json::to_value(v).map_err(|e| StudioError::invalid("result", e))
}

fn strings(args: &Value, key: &str) -> Result<Vec<String>, StudioError> {
	parse(
		args.get(key)
			.ok_or_else(|| StudioError::invalid("arguments", format!("`{key}` is required")))?,
		key,
	)
}

/// Takes the pictures (`previews` and `sixteen_colour`, PNG data URLs) out of an answer unless the caller asked for them (`images`).
fn images(mut v: Value, args: &Value) -> Result<Value, StudioError> {
	fn strip(v: &mut Value) {
		match v {
			Value::Object(map) => {
				map.remove("previews");
				map.remove("sixteen_colour");
				map.values_mut().for_each(strip);
			}
			Value::Array(items) => items.iter_mut().for_each(strip),
			_ => {}
		}
	}
	if !args.get("images").and_then(Value::as_bool).unwrap_or(false) {
		strip(&mut v);
	}
	Ok(v)
}

/// Runs one of this module's tools, or `None` when `name` is not one of them.
pub fn call(studio: &Studio, name: &str, args: &Value) -> Option<Result<Value, StudioError>> {
	let label = |default: String| {
		args.get("label")
			.and_then(Value::as_str)
			.map(str::to_owned)
			.unwrap_or(default)
	};
	let run = || -> Result<Value, StudioError> {
		match name {
			"target_catalogue" => to_value(&studio.target_catalogue()),
			"outputs_for" => to_value(&studio.outputs_for(
				str_arg(args, "target")?,
				args.get("renderer").and_then(Value::as_str),
			)?),
			"list_dest_placeholders" => {
				to_value(&studio.list_dest_placeholders(str_arg(args, "target")?)?)
			}
			"list_shortcut_places" => {
				to_value(&studio.list_shortcut_places(str_arg(args, "target")?)?)
			}
			"get_components" => to_value(&studio.get_components()?),
			"add_component" => {
				let data: ComponentData =
					parse(args.get("component").unwrap_or(&Value::Null), "component")?;
				let label = label(format!("Agent: add component `{}`", data.id));
				to_value(&studio.add_component(data, &label, Source::Mcp)?)
			}
			"update_component" => {
				let id = str_arg(args, "id")?;
				let patch: ComponentPatch =
					parse(args.get("patch").unwrap_or(&Value::Null), "patch")?;
				to_value(&studio.update_component(
					id,
					&patch,
					&label(format!("Agent: change component `{id}`")),
					Source::Mcp,
				)?)
			}
			"move_component" => {
				let id = str_arg(args, "id")?;
				to_value(&studio.move_component(
					id,
					usize_arg(args, "index")?,
					&label(format!("Agent: move component `{id}`")),
					Source::Mcp,
				)?)
			}
			"rename_component" => {
				let (id, new_id) = (str_arg(args, "id")?, str_arg(args, "new_id")?);
				to_value(&studio.rename_component(
					id,
					new_id,
					&label(format!("Agent: rename component `{id}` to `{new_id}`")),
					Source::Mcp,
				)?)
			}
			"split_component_for_target" => {
				let (id, target) = (str_arg(args, "component")?, str_arg(args, "target")?);
				to_value(&studio.split_component_for_target(
					id,
					target,
					&label(format!(
						"Agent: split component `{id}` for target `{target}`"
					)),
					Source::Mcp,
				)?)
			}
			"remove_component" => {
				let id = str_arg(args, "id")?;
				to_value(&studio.remove_component(
					id,
					&label(format!("Agent: remove component `{id}`")),
					Source::Mcp,
				)?)
			}
			"get_targets" => to_value(&studio.get_targets()?),
			"add_target" => {
				let data: TargetData = parse(args.get("target").unwrap_or(&Value::Null), "target")?;
				let label = label(format!("Agent: add target `{}`", data.id));
				to_value(&studio.add_target(data, &label, Source::Mcp)?)
			}
			"update_target" => {
				let target = str_arg(args, "target")?;
				let patch: TargetPatch = parse(args.get("patch").unwrap_or(&Value::Null), "patch")?;
				to_value(&studio.update_target(
					target,
					&patch,
					&label(format!("Agent: change target `{target}`")),
					Source::Mcp,
				)?)
			}
			"move_target" => {
				let target = str_arg(args, "target")?;
				to_value(&studio.move_target(
					target,
					usize_arg(args, "index")?,
					&label(format!("Agent: move target `{target}`")),
					Source::Mcp,
				)?)
			}
			"rename_target" => {
				let (target, new_id) = (str_arg(args, "target")?, str_arg(args, "new_id")?);
				to_value(&studio.rename_target(
					target,
					new_id,
					&label(format!("Agent: rename target `{target}` to `{new_id}`")),
					Source::Mcp,
				)?)
			}
			"remove_target" => {
				let target = str_arg(args, "target")?;
				to_value(&studio.remove_target(
					target,
					&label(format!("Agent: remove target `{target}`")),
					Source::Mcp,
				)?)
			}
			"set_target_components" => {
				let target = str_arg(args, "target")?;
				to_value(&studio.set_target_components(
					target,
					&strings(args, "components")?,
					&label(format!("Agent: choose the components of target `{target}`")),
					Source::Mcp,
				)?)
			}
			"list_runtime_options" => {
				to_value(&studio.list_runtime_options(str_arg(args, "target")?)?)
			}
			"get_target_runtime" => to_value(&studio.get_target_runtime(str_arg(args, "target")?)?),
			"set_target_runtime" => {
				let target = str_arg(args, "target")?;
				let option = str_arg(args, "option")?;
				let outputs = match args.get("outputs") {
					Some(v) if !v.is_null() => Some(strings(args, "outputs")?),
					_ => None,
				};
				to_value(&studio.set_target_runtime(
					target,
					option,
					args.get("theme").and_then(Value::as_str),
					outputs.as_deref(),
					&label(format!("Agent: choose `{option}` for target `{target}`")),
					Source::Mcp,
				)?)
			}
			"set_target_runtime_field" => {
				let (target, key) = (str_arg(args, "target")?, str_arg(args, "key")?);
				to_value(&studio.set_target_runtime_field(
					target,
					key,
					str_arg(args, "value")?,
					&label(format!("Agent: set `{key}` of target `{target}`")),
					Source::Mcp,
				)?)
			}
			"check_runtime_field" => to_value(&studio.check_runtime_field(
				str_arg(args, "target")?,
				str_arg(args, "key")?,
				str_arg(args, "value")?,
			)?),
			"set_target_fallback" => {
				let target = str_arg(args, "target")?;
				to_value(&studio.set_target_fallback(
					target,
					args.get("fallback").and_then(Value::as_str),
					&label(format!("Agent: set the fallback of target `{target}`")),
					Source::Mcp,
				)?)
			}
			"add_classic_fallback" => {
				let target = str_arg(args, "target")?;
				to_value(&studio.add_classic_fallback(
					target,
					&label(format!(
						"Agent: add a classic fallback for target `{target}`"
					)),
					Source::Mcp,
				)?)
			}
			"get_product" => images(to_value(&studio.get_product()?)?, args),
			"set_product_field" => {
				let field = str_arg(args, "field")?;
				to_value(&studio.set_product_field(
					field,
					str_arg(args, "value")?,
					&label(format!("Agent: set product `{field}`")),
					Source::Mcp,
				)?)
			}
			"set_product_icon" => {
				let field = str_arg(args, "field")?;
				let path = args
					.get("path")
					.and_then(Value::as_str)
					.filter(|p| !p.is_empty())
					.map(std::path::Path::new);
				to_value(&studio.set_product_icon(
					field,
					path,
					&label(format!("Agent: set product `{field}`")),
					Source::Mcp,
				)?)
			}
			"installer_identity" => images(
				to_value(&studio.installer_identity(str_arg(args, "target")?)?)?,
				args,
			),
			"match_sources" => {
				to_value(&studio.match_sources(str_arg(args, "from")?, str_arg(args, "target")?)?)
			}
			"expand_component" => to_value(
				&studio.expand_component(str_arg(args, "component")?, str_arg(args, "target")?)?,
			),
			"expand_target" => to_value(&studio.expand_target(str_arg(args, "target")?)?),
			"list_unstaged" => to_value(&studio.list_unstaged()?),
			"stage_files" => {
				let mode: StageMode = match args.get("mode") {
					Some(m) if !m.is_null() => parse(m, "mode")?,
					_ => StageMode::default(),
				};
				let req = StageRequest {
					component: str_arg(args, "component")?.to_owned(),
					rule: usize_arg(args, "rule")?,
					target: str_arg(args, "target")?.to_owned(),
					paths: strings(args, "paths")?,
					mode,
					replace: args
						.get("replace")
						.and_then(Value::as_bool)
						.unwrap_or(false),
				};
				let started = studio.stage_files(
					&req,
					&label(format!("Agent: stage files for `{}`", req.component)),
					Source::Mcp,
				)?;
				if args.get("wait").and_then(Value::as_bool).unwrap_or(true) {
					let done = wait_for(studio, &started.job, 120)?;
					Ok(json!({"started": to_value(&started)?, "job": to_value(&done)?}))
				} else {
					to_value(&started)
				}
			}
			"stage_status" => to_value(&studio.stage_status(str_arg(args, "job")?)?),
			"stage_cancel" => Ok(json!({"cancelled": studio.stage_cancel(str_arg(args, "job")?)?})),
			"list_staged" => to_value(&studio.list_staged()?),
			"unstage_files" => to_value(&studio.unstage_files(
				&strings(args, "paths")?,
				args.get("force").and_then(Value::as_bool).unwrap_or(false),
				&label("Agent: remove staged files".to_owned()),
				Source::Mcp,
			)?),
			"refresh_staged" => {
				let paths: Option<Vec<String>> = match args.get("paths") {
					Some(p) if !p.is_null() => Some(parse(p, "paths")?),
					_ => None,
				};
				let started = studio.refresh_staged(
					paths.as_deref(),
					&label("Agent: refresh staged files".to_owned()),
					Source::Mcp,
				)?;
				if args.get("wait").and_then(Value::as_bool).unwrap_or(true) {
					let done = wait_for(studio, &started.job, 120)?;
					Ok(json!({"started": to_value(&started)?, "job": to_value(&done)?}))
				} else {
					to_value(&started)
				}
			}
			_ => unreachable!("checked below"),
		}
	};
	let known = tools()
		.iter()
		.any(|t| t.get("name").and_then(Value::as_str) == Some(name));
	known.then(run)
}
