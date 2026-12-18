// Which step a script serves: the step whose `on_enter` names the script's file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A step's `on_enter` is `path#hook` for a script and `builtin:name` for a built-in action. The
//! rails and agents ask which step a script file serves; the format of `on_enter` is read only here.

use serde::Serialize;

use crate::error::StudioError;
use crate::studio::Studio;

/// The step a script serves, and the flow it is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ScriptStep {
	pub flow: String,
	pub step: String,
	/// The hook the step runs on entry, such as `detect`; empty when `on_enter` names only the file.
	pub hook: String,
}

impl Studio {
	/// The first step, in the first flow (by id) that has one, whose `on_enter` names `script`
	/// (as `path` or `path#hook`), or none when no step does.
	pub fn get_script_step(&self, script: &str) -> Result<Option<ScriptStep>, StudioError> {
		self.with_project(|p| {
			for (flow_id, flow) in &p.flows {
				for step in &flow.steps {
					let Some(spec) = step.on_enter.as_deref() else {
						continue;
					};
					let (file, hook) = spec.split_once('#').unwrap_or((spec, ""));
					if file == script {
						return Ok(Some(ScriptStep {
							flow: flow_id.clone(),
							step: step.id.clone(),
							hook: hook.to_owned(),
						}));
					}
				}
			}
			Ok(None)
		})
	}
}

#[cfg(test)]
mod tests {
	use crate::history::Source;
	use crate::studio::testutil::open_example;

	#[test]
	fn a_script_names_the_step_that_runs_it() {
		let (_dir, studio, _root) = open_example("lt-fizz");
		assert_eq!(studio.get_script_step("scripts/mine.lua").unwrap(), None);
		let mut flow = studio.get_flow("install").unwrap().flow;
		flow.steps[0].on_enter = Some("scripts/mine.lua#detect".into());
		let id = flow.steps[0].id.clone();
		studio
			.set_flow("install", flow, "Serve a script", Source::Ui)
			.unwrap();
		let served = studio.get_script_step("scripts/mine.lua").unwrap().unwrap();
		assert_eq!(
			(
				served.flow.as_str(),
				served.step.as_str(),
				served.hook.as_str()
			),
			("install", id.as_str(), "detect")
		);
		// Another file that only starts with the same text is not it.
		assert_eq!(studio.get_script_step("scripts/mine.lu").unwrap(), None);
	}
}
