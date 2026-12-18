// Which page a rail draws: the first step of the project's main flow, or the step a script serves.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { Flow, FlowInfo } from '../../lib/types';

type Pick = { flow: string; step: string } | null;

/** The flow the first page comes from: `install` when the project has it, else its first flow. */
export const mainFlow = (flows: FlowInfo[]): FlowInfo[] => {
	const main = flows.find((f) => f.id === 'install') ?? flows[0];
	return main ? [main] : [];
};

/** The first step of the flow it is given. */
export const firstStep = (flows: Flow[]): Pick => {
	const flow = flows[0];
	const step = flow?.steps[0];
	return flow && step ? { flow: flow.id, step: step.id } : null;
};

/**
 * The step whose `on_enter` names `script` (as `path` or `path#hook`), in the first flow that has one.
 * The hook after `#` is the engine's to run; only the file is matched here.
 */
export const stepServedBy =
	(script: string) =>
	(flows: Flow[]): Pick => {
		for (const flow of flows) {
			const step = flow.steps.find((s) => (s.on_enter ?? '').split('#')[0] === script);
			if (step) return { flow: flow.id, step: step.id };
		}
		return null;
	};
