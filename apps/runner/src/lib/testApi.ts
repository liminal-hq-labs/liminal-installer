// A scripted stand-in for the shell: tests (and a browser, in development) drive the page with it, no window needed.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { PageAnswer } from '@liminal-hq/installer-protocol/generated/PageAnswer';
import type { PageUpdate } from '@liminal-hq/installer-protocol/generated/PageUpdate';
import type { RunEvent } from '@liminal-hq/installer-protocol/generated/RunEvent';
import type { Effects, EffectsStatus, RunnerApi } from './api';

/** What the test double saw the page ask for. */
export interface TestApi extends RunnerApi {
	effects: TestEffects;
	answers: PageAnswer[];
	cancels: number;
	exits: number;
	titles: string[];
	updates: Record<string, unknown>[];
	/** Sends an event as the shell would. */
	emit(event: RunEvent): void;
	/** What `update` answers next. */
	nextUpdate: PageUpdate;
	/** What the folder chooser answers next. */
	folder: string | null;
}

/** The backdrop double: what the system can do, and what the page asked of it. */
export interface TestEffects extends Effects {
	available: EffectsStatus;
	/** The kinds applied, in order, with the scheme asked for. */
	applied: { kind: 'mica' | 'acrylic'; dark: boolean }[];
	clears: number;
	/** Tells the page the window gained or lost focus. */
	focus(focused: boolean): void;
}

/** A double that starts with `initial` already seen. */
export function createTestApi(initial: RunEvent[] = []): TestApi {
	const handlers = new Set<(event: RunEvent) => void>();
	const focusHandlers = new Set<(focused: boolean) => void>();
	const effects: TestEffects = {
		available: { mica: true, acrylic: true },
		applied: [],
		clears: 0,
		status: async () => effects.available,
		apply: async (kind, dark) => {
			effects.applied.push({ kind, dark });
		},
		clear: async () => {
			effects.clears += 1;
		},
		onFocus: async (handler) => {
			focusHandlers.add(handler);
			return () => focusHandlers.delete(handler);
		},
		focus: (focused) => focusHandlers.forEach((h) => h(focused)),
	};
	const api: TestApi = {
		effects,
		answers: [],
		cancels: 0,
		exits: 0,
		titles: [],
		updates: [],
		nextUpdate: { disabled: [], vars: {} },
		folder: null,
		emit: (event) => handlers.forEach((h) => h(event)),
		start: async () => initial,
		onEvent: async (handler) => {
			handlers.add(handler);
			return () => handlers.delete(handler);
		},
		answer: async (answer) => {
			api.answers.push(answer);
		},
		cancel: async () => {
			api.cancels += 1;
		},
		update: async (state) => {
			api.updates.push(state);
			return api.nextUpdate;
		},
		chooseFolder: async () => api.folder,
		// Stands in for the shell's rule, which the Rust tests cover.
		browsed: async (folder) => `${folder}/Product`,
		setTitle: async (title) => {
			api.titles.push(title);
		},
		exit: async () => {
			api.exits += 1;
		},
	};
	return api;
}
