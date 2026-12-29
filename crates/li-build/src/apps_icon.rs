// The Installed apps icon of an engine-driven Windows install: the main program's own, else the product's icon in the `.lip`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! An engine-driven Windows install names the product's main program (the first shortcut that
//! starts an `.exe`) as its Installed apps icon. When that program has no icon, or there is none,
//! the row would be blank or show the kept runner's, so the build adds the product's icon, the one it
//! stamps into setup programs (the bundled Liminal icon when the product names none), to the `.lip`
//! as `_project/icon.ico`; the plan installs it beside the receipt and names it instead (D282).
//! Deciding here keeps PE reading out of the runners.

use li_engine::{LipPayload, Payload};
use li_model::Operation;

use crate::BuildRequest;

/// The icon to bundle for the target, or `None` when the main program shows its own or the target
/// is not Windows.
pub(crate) fn icon_for(req: &BuildRequest, plain_lip: &[u8]) -> Option<Vec<u8>> {
	if !req.target.id.starts_with("windows") {
		return None;
	}
	let payload = LipPayload::from_bytes(plain_lip).ok()?;
	let every: Vec<String> = req
		.project
		.components
		.components
		.iter()
		.filter(|c| c.applies_to(&req.target.id))
		.map(|c| c.id.clone())
		.collect();
	let plan = li_engine::build_plan(req.project, &payload, &req.target.id, &every, None).ok()?;
	if main_program_has_icon(&plan.ops, &payload) {
		return None;
	}
	let product = &req.project.installer.product;
	let own = product
		.icon
		.as_deref()
		.map(str::trim)
		.filter(|i| !i.is_empty())
		.and_then(|i| std::fs::read(req.project.dir.join(i)).ok());
	Some(own.unwrap_or_else(|| crate::identity::DEFAULT_SETUP_ICON.to_vec()))
}

/// Whether the first shortcut that starts an `.exe` starts a payload file with an icon group.
fn main_program_has_icon(ops: &[Operation], payload: &dyn Payload) -> bool {
	let Some(target) = ops.iter().find_map(|o| match o {
		Operation::Shortcut { target, .. } if target.to_ascii_lowercase().ends_with(".exe") => {
			Some(target)
		}
		_ => None,
	}) else {
		return false;
	};
	ops.iter()
		.find_map(|o| match o {
			Operation::Copy { from, to, .. } if to == target => payload.read(from).ok(),
			_ => None,
		})
		.is_some_and(|bytes| matches!(li_stamp::read::pe_has_icon(&bytes), Ok(true)))
}
