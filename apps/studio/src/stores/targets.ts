// The Targets table's store: the targets as the editor reads them, the catalogue and what each one writes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Every list and rule is the backend's (D159, D160). This store reads them and sends edits; it checks nothing.

import { createStore, type StoreApi } from 'zustand/vanilla';
import { errorMessage, type Api } from '../lib/api';
import type {
	OutputSpec,
	RenameReport,
	TargetData,
	TargetKind,
	TargetLanding,
	TargetPatch,
	TargetView,
} from '../lib/types';

export interface TargetsState {
	loaded: boolean;
	views: TargetView[];
	catalogue: TargetKind[];
	/** What each target can write, by full id. */
	outputs: Record<string, OutputSpec[]>;
	/** Where each target's files land in total, by full id; absent when it could not be read. */
	landing: Record<string, TargetLanding>;
	/** The runtime option each target has chosen, by full id (null for a renderer with none); absent when it could not be read. */
	runtimes: Record<string, string | null>;
	error: string | null;
}

export const initialTargetsState: TargetsState = {
	loaded: false,
	views: [],
	catalogue: [],
	outputs: {},
	landing: {},
	runtimes: {},
	error: null,
};

export type TargetsStore = StoreApi<TargetsState>;

export interface Targets {
	readonly store: TargetsStore;
	/** Reads the targets, what each writes and where its files land. A newer read wins over one in flight. */
	load(): Promise<void>;
	/** Reads again when read before, as a change from elsewhere (an agent, an undo) needs. */
	refresh(): Promise<void>;
	add(target: TargetData, label: string): Promise<TargetView>;
	update(target: string, patch: TargetPatch, label: string): Promise<TargetView>;
	move(target: string, index: number, label: string): Promise<void>;
	rename(target: string, newId: string, label: string): Promise<RenameReport>;
	remove(target: string, label: string): Promise<RenameReport>;
	setComponents(target: string, components: string[], label: string): Promise<TargetView>;
	clear(): void;
}

export function createTargets(api: Api): Targets {
	const store = createStore<TargetsState>(() => ({ ...initialTargetsState }));
	let generation = 0;

	async function load(): Promise<void> {
		const mine = ++generation;
		try {
			const [views, catalogue] = await Promise.all([api.getTargets(), api.targetCatalogue()]);
			const outputs: Record<string, OutputSpec[]> = {};
			const landing: Record<string, TargetLanding> = {};
			const runtimes: Record<string, string | null> = {};
			await Promise.all(
				views.map(async (view) => {
					const [out, land, runtime] = await Promise.allSettled([
						api.outputsFor(view.target.id, view.target.renderer),
						api.expandTarget(view.full_id),
						api.getTargetRuntime(view.full_id),
					]);
					if (out.status === 'fulfilled') outputs[view.full_id] = out.value;
					if (land.status === 'fulfilled') landing[view.full_id] = land.value;
					if (runtime.status === 'fulfilled') runtimes[view.full_id] = runtime.value.option;
				}),
			);
			if (mine === generation) {
				store.setState({ loaded: true, views, catalogue, outputs, landing, runtimes, error: null });
			}
		} catch (e) {
			if (mine === generation) store.setState({ loaded: true, error: errorMessage(e) });
		}
	}

	/** An edit, then a fresh read, so the table shows what the backend wrote. */
	async function edited<T>(work: () => Promise<T>): Promise<T> {
		const result = await work();
		await load();
		return result;
	}

	return {
		store,
		load,
		refresh: async () => {
			if (store.getState().loaded) await load();
		},
		add: (target, label) => edited(() => api.addTarget(target, label)),
		update: (target, patch, label) => edited(() => api.updateTarget(target, patch, label)),
		move: async (target, index, label) => {
			await edited(() => api.moveTarget(target, index, label));
		},
		rename: (target, newId, label) => edited(() => api.renameTarget(target, newId, label)),
		remove: (target, label) => edited(() => api.removeTarget(target, label)),
		setComponents: (target, components, label) =>
			edited(() => api.setTargetComponents(target, components, label)),
		clear: () => {
			generation++;
			store.setState({ ...initialTargetsState });
		},
	};
}
