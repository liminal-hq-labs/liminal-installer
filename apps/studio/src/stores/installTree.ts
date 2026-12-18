// The install tree store: what lands where for the Dry run's target, and the components ticked in it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createStore, type StoreApi } from 'zustand/vanilla';
import { errorMessage, type Api } from '../lib/api';
import type { InstallTree } from '../lib/types';

export interface InstallTreeState {
	/** The target the tree is for, as `os-arch:renderer`; empty before the first read. */
	target: string;
	/** The optional components ticked, or null for the target's default choice. */
	ticked: string[] | null;
	tree: InstallTree | null;
	loading: boolean;
	error: string | null;
	/** The file (its name in the compiled project, such as `SOUND\ADLIB.DRV`) to bring into view and mark. */
	focus: string | null;
}

export const initialInstallTreeState: InstallTreeState = {
	target: '',
	ticked: null,
	tree: null,
	loading: false,
	error: null,
	focus: null,
};

export type InstallTreeStore = StoreApi<InstallTreeState>;

export interface InstallTrees {
	readonly store: InstallTreeStore;
	/** Reads the tree of `target` with the default choice of components. A newer read wins over an older one in flight. */
	load(target: string, focus?: string | null): Promise<void>;
	/** Reads it again for the same target and ticks, as a change to the project needs. */
	refresh(): Promise<void>;
	/** Ticks or unticks an optional component and reads the tree compared with the default choice. */
	toggle(id: string): Promise<void>;
	/** Back to the default choice. */
	reset(): Promise<void>;
	clearFocus(): void;
	/** Forgets everything, as closing the project or opening another does. */
	clear(): void;
}

export function createInstallTrees(api: Api): InstallTrees {
	const store = createStore<InstallTreeState>(() => ({ ...initialInstallTreeState }));
	let generation = 0;

	async function read(target: string, ticked: string[] | null, focus: string | null) {
		const mine = ++generation;
		store.setState({ target, ticked, loading: true, focus });
		try {
			// Rows that came or went are marked against the choice the target starts with.
			const base = ticked
				? (store.getState().tree?.components ?? [])
						.filter((c) => c.default_on && !c.required)
						.map((c) => c.id)
				: null;
			const tree = await api.getInstallTree(target, ticked, base);
			if (mine === generation) store.setState({ tree, loading: false, error: null });
		} catch (e) {
			if (mine === generation) store.setState({ loading: false, error: errorMessage(e) });
		}
	}

	return {
		store,
		load: (target, focus = null) => read(target, null, focus),
		refresh: async () => {
			const s = store.getState();
			if (s.target) await read(s.target, s.ticked, s.focus);
		},
		toggle: async (id) => {
			const s = store.getState();
			const components = s.tree?.components ?? [];
			const now = components.filter((c) => c.on && !c.required).map((c) => c.id);
			const next = now.includes(id) ? now.filter((x) => x !== id) : [...now, id];
			await read(s.target, next, null);
		},
		reset: async () => {
			const s = store.getState();
			if (s.target) await read(s.target, null, null);
		},
		clearFocus: () => store.setState({ focus: null }),
		clear() {
			generation++;
			store.setState({ ...initialInstallTreeState });
		},
	};
}
