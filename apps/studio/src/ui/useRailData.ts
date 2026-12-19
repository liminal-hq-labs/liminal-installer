// What a rail draws is read from the backend commands the screens already use; these hooks only ask and wait.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { errorMessage, type Api } from '../lib/api';
import type { Flow, FlowInfo, InstallTree, Layout } from '../lib/types';

export interface Loaded<T> {
	data: T | null;
	error: string | null;
	loading: boolean;
}

/**
 * Runs `load` again whenever `key` changes and gives the newest answer. An answer that arrives after a
 * newer request, or after the rail has gone, is dropped, and nothing is left pending on unmount.
 */
export function useLoaded<T>(
	load: (() => Promise<T>) | null,
	key: string,
	refresh: unknown,
): Loaded<T> {
	const [state, setState] = useState<Loaded<T>>({ data: null, error: null, loading: false });
	useEffect(() => {
		if (!load) {
			setState({ data: null, error: null, loading: false });
			return;
		}
		let live = true;
		setState((s) => ({ ...s, loading: true }));
		// A call that throws at once (no such command in this backend) is an error to show, not a crash.
		Promise.resolve()
			.then(load)
			.then(
				(data) => live && setState({ data, error: null, loading: false }),
				(e) => live && setState({ data: null, error: errorMessage(e), loading: false }),
			);
		return () => {
			live = false;
		};
		// `load` is rebuilt every render; `key` and `refresh` say when what it reads has changed.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [key, refresh]);
	return state;
}

/** The install tree of `target` as the backend works it out, read again when `key` changes. */
export function useRailTree(api: Api, target: string, key: unknown): Loaded<InstallTree> {
	return useLoaded(target ? () => api.getInstallTree(target) : null, target, key);
}

/** A page as a target draws it: its layout, the stage around it and the step it is a page of. */
export interface RailPage {
	flow: string;
	step: { id: string; kind: string };
	layout: Layout;
	stage: Layout | null;
	/** The flow's steps, for the "Step N of M" a Windows 95 page shows. */
	steps?: { id: string; kind: string; layout: string | null }[];
}

/** The flow's id and the step's id a rail draws, or null when no step qualifies. */
export type RailPick = { flow: string; step: string } | null;

/**
 * The page `pick` chooses among the project's flows, drawn as `target` would draw it: the layout and
 * stage come from the backend's `get_layout_choice`. `pick` returns the flow's id and the step's id
 * from the flows read, or null when no step qualifies.
 */
export function useRailPage(
	api: Api,
	flows: FlowInfo[],
	target: string,
	pick: ((flows: Flow[]) => RailPick | Promise<RailPick>) | null,
	/** Names what `pick` looks for, so a different choice reads again. */
	what: string,
	key: unknown,
): Loaded<RailPage | null> {
	const ready = pick !== null && target !== '' && flows.length > 0;
	return useLoaded(
		ready
			? async () => {
					const read = await Promise.all(flows.map((f) => api.getFlow(f.id)));
					const chosen = await pick!(read.map((v) => v.flow));
					if (!chosen) return null;
					const flow = read.find((v) => v.flow.id === chosen.flow)!.flow;
					const step = flow.steps.find((s) => s.id === chosen.step)!;
					const name = step.layout ?? step.id;
					const choice = await api.getLayoutChoice(target, name);
					const [layout, stage] = await Promise.all([
						api.getLayout(choice.id),
						choice.stage ? api.getLayout(choice.stage) : Promise.resolve(null),
					]);
					return {
						flow: flow.id,
						step: { id: step.id, kind: step.type },
						layout,
						stage,
						steps: flow.steps.map((s) => ({ id: s.id, kind: s.type, layout: s.layout ?? null })),
					};
				}
			: null,
		`${target}|${what}|${flows.map((f) => f.id).join(',')}`,
		key,
	);
}
