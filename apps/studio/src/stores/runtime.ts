// The Runtime screen's store: the target shown, what the backend says its runtime choice is, and the edits that change it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Every rule is the backend's (D241): which options a target may choose, why one is refused, what a setting accepts,
// which targets may be a fallback and what each Windows shows. This store reads those answers and sends the edits.

import { createStore, type StoreApi } from 'zustand/vanilla';
import { t } from '../i18n/messages';
import { errorMessage, type Api } from '../lib/api';
import { optionName } from '../lib/runtimeWording';
import type { FieldCheck, RuntimeRefusal, TargetInfo, TargetRuntime } from '../lib/types';

export interface RuntimeState {
	/** The project's targets, for the picker. */
	targets: TargetInfo[];
	/** The full id of the target shown, or null with none. */
	target: string | null;
	/** What the backend answers for it: choices, settings, matrix, fallback candidates and checks. */
	view: TargetRuntime | null;
	loaded: boolean;
	loading: boolean;
	/** A change is in flight. */
	busy: boolean;
	/** Why the last read failed. */
	error: string | null;
	/** Why the last choice was refused, and which option it was for. */
	refused: { option: string; refusal: RuntimeRefusal } | null;
	/** Counts reads and changes, so the page the previews draw is read again. */
	revision: number;
}

export const initialRuntimeState: RuntimeState = {
	targets: [],
	target: null,
	view: null,
	loaded: false,
	loading: false,
	busy: false,
	error: null,
	refused: null,
	revision: 0,
};

export type RuntimeStore = StoreApi<RuntimeState>;

export interface Runtime {
	readonly store: RuntimeStore;
	/** Reads the targets and the shown one's runtime. A newer read wins over an older one in flight. */
	load(): Promise<void>;
	/** Reads again when read before, as a change from elsewhere (an undo, an agent) needs. */
	refresh(): Promise<void>;
	/** Shows another target and reads its runtime. */
	select(target: string): Promise<void>;
	/** Names the target the screen opens on, as a link from the Overview does; the screen reads it when it shows. */
	show(target: string): void;
	/** Chooses an option for the target shown; `theme` goes with a renderer the target's own theme cannot draw. True when it worked. */
	choose(option: string, theme?: string): Promise<boolean>;
	/** Whether a value suits a setting, without writing it. */
	check(key: string, value: string): Promise<FieldCheck>;
	/** Writes a setting (an empty value takes it out). The check says why not when it is refused. */
	setField(key: string, value: string): Promise<FieldCheck>;
	/** Names the fallback, or takes it out with an empty name. True when it worked. */
	setFallback(fallback: string): Promise<boolean>;
	addClassicFallback(): Promise<boolean>;
	/** Forgets everything, as closing the project or opening another does. */
	clear(): void;
}

/** A refusal as a failed command words it: `code: message`. */
export function refusalOf(e: unknown): RuntimeRefusal {
	const message = errorMessage(e);
	const at = message.indexOf(': ');
	const code = at > 0 ? message.slice(0, at) : '';
	return /^[a-z0-9-]+$/.test(code)
		? { code, message: message.slice(at + 2) }
		: { code: '', message };
}

export function createRuntime(api: Api, changed: () => void = () => undefined): Runtime {
	const store = createStore<RuntimeState>(() => ({ ...initialRuntimeState }));
	let generation = 0;

	/** The target to show after a change: the one that was, else the first. */
	const keep = (targets: TargetInfo[], wanted: string | null): string | null =>
		targets.some((x) => x.full_id === wanted) ? wanted : (targets[0]?.full_id ?? null);

	async function read(wanted: string | null) {
		const targets = await api.listTargets();
		const target = keep(targets, wanted);
		const view = target ? await api.getTargetRuntime(target) : null;
		return { targets, target, view };
	}

	async function load(): Promise<void> {
		const mine = ++generation;
		store.setState({ loading: true });
		try {
			const found = await read(store.getState().target);
			if (mine !== generation) return;
			store.setState((s) => ({
				...found,
				loaded: true,
				loading: false,
				error: null,
				revision: s.revision + 1,
			}));
		} catch (e) {
			if (mine === generation) store.setState({ loading: false, error: errorMessage(e) });
		}
	}

	/** Runs an edit that answers the runtime it made, shows that, and tells the rest of the Studio. */
	async function edit(work: () => Promise<TargetRuntime>): Promise<TargetRuntime> {
		store.setState({ busy: true });
		try {
			const view = await work();
			generation++;
			const targets = await api.listTargets();
			store.setState((s) => ({
				targets,
				target: view.target,
				view,
				busy: false,
				error: null,
				refused: null,
				revision: s.revision + 1,
			}));
			changed();
			return view;
		} catch (e) {
			store.setState({ busy: false });
			throw e;
		}
	}

	const labelFor = (
		key: 'field' | 'fallback' | 'addFallback',
		extra: Record<string, string> = {},
	) =>
		t(
			key === 'field'
				? 'runtime.history.field'
				: key === 'fallback'
					? 'runtime.history.fallback'
					: 'runtime.history.addFallback',
			{ target: store.getState().target ?? '', ...extra },
		);
	const shown = (): string => store.getState().target ?? '';

	return {
		store,
		load,
		async refresh() {
			if (store.getState().loaded) await load();
		},
		show(target) {
			store.setState({ target, refused: null });
		},
		async select(target) {
			if (target === store.getState().target && store.getState().view) return;
			store.setState({ target, refused: null });
			await load();
		},
		async choose(option, theme) {
			const label = t('runtime.history.choose', {
				option: optionName(option),
				target: shown(),
			});
			try {
				await edit(() => api.setTargetRuntime(shown(), option, label, theme));
				return true;
			} catch (e) {
				store.setState({ refused: { option, refusal: refusalOf(e) } });
				return false;
			}
		},
		check: (key, value) => api.checkRuntimeField(shown(), key, value),
		async setField(key, value) {
			const checked = await api.checkRuntimeField(shown(), key, value);
			if (!checked.ok) return checked;
			await edit(() => api.setTargetRuntimeField(shown(), key, value, labelFor('field', { key })));
			return checked;
		},
		async setFallback(fallback) {
			await edit(() => api.setTargetFallback(shown(), fallback || null, labelFor('fallback')));
			return true;
		},
		async addClassicFallback() {
			await edit(() => api.addClassicFallback(shown(), labelFor('addFallback')));
			return true;
		},
		clear() {
			generation++;
			store.setState({ ...initialRuntimeState });
		},
	};
}
