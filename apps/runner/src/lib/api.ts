// The runner's side of the Tauri commands, and a double for tests and the browser.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { PageAnswer } from '@liminal-hq/installer-protocol/generated/PageAnswer';
import type { PageUpdate } from '@liminal-hq/installer-protocol/generated/PageUpdate';
import type { RunEvent } from '@liminal-hq/installer-protocol/generated/RunEvent';
import type { ShellError } from '@liminal-hq/installer-protocol/generated/ShellError';

/** Where the shell sends each event of the run. */
export const EVENT = 'runner://event';

/** Which backdrops the system can draw, as the window-effects plugin reports them. */
export interface EffectsStatus {
	mica: boolean;
	acrylic: boolean;
}

/** The window's backdrop (Mica or Acrylic behind a transparent page), through the window-effects plugin. */
export interface Effects {
	status(): Promise<EffectsStatus>;
	/** Asks the system for the material; `dark` is the page's current scheme. */
	apply(kind: 'mica' | 'acrylic', dark: boolean): Promise<void>;
	clear(): Promise<void>;
	/** Calls `handler` when the window gains or loses focus; the result stops listening. */
	onFocus(handler: (focused: boolean) => void): Promise<() => void>;
}

/** What the page asks of the shell; `tauriApi` is the real one. */
export interface RunnerApi {
	/** Starts the run (once) and returns the events already sent, so a reload starts where it was. */
	start(): Promise<RunEvent[]>;
	/** Calls `handler` for each event after `start`; the result stops listening. */
	onEvent(handler: (event: RunEvent) => void): Promise<() => void>;
	answer(answer: PageAnswer): Promise<void>;
	/** Cancels: the shell stops the commit at its next operation and the engine rolls back. */
	cancel(): Promise<void>;
	/** Which nodes are switched off, and the values that follow, once the page's values are `state`. */
	update(state: Record<string, unknown>): Promise<PageUpdate>;
	/** Asks for a folder with the system's chooser; null when the person declines. */
	chooseFolder(current: string): Promise<string | null>;
	/** The install folder a chooser's answer stands for: the shell adds the product's own folder. */
	browsed(folder: string): Promise<string>;
	setTitle(title: string): Promise<void>;
	/** Ends the program with the run's exit code. */
	exit(): Promise<void>;
	/** The window's backdrop; absent where there is no window to give one (a browser, a test). */
	effects?: Effects;
}

/** Whether this page runs inside the Tauri shell. */
export const inTauri = (): boolean =>
	typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** The text of a failed command: the shell's `{ kind, message }`, or whatever else was thrown. */
export function describeError(e: unknown): string {
	if (typeof e === 'object' && e !== null && 'message' in e) {
		return String((e as ShellError).message);
	}
	return String(e);
}

/** The commands of `src-tauri`. */
export async function tauriApi(): Promise<RunnerApi> {
	const { invoke } = await import('@tauri-apps/api/core');
	const { listen } = await import('@tauri-apps/api/event');
	const { getCurrentWindow } = await import('@tauri-apps/api/window');
	return {
		start: () => invoke<RunEvent[]>('runner_start'),
		onEvent: (handler) => listen<RunEvent>(EVENT, (e) => handler(e.payload)),
		answer: (answer) => invoke('runner_answer', { answer }),
		cancel: () => invoke('runner_cancel'),
		update: (state) => invoke<PageUpdate>('runner_update', { state }),
		chooseFolder: async (current) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({ directory: true, multiple: false, defaultPath: current });
			return typeof picked === 'string' ? picked : null;
		},
		browsed: (folder) => invoke<string>('runner_browsed', { folder }),
		setTitle: (title) => getCurrentWindow().setTitle(title),
		exit: () => invoke('runner_exit'),
		effects: {
			status: async () => {
				const effects = await import('@liminal-hq/plugin-window-effects');
				const status = await effects.getStatus();
				return {
					mica: effects.hasFeature(status, 'mica'),
					acrylic: effects.hasFeature(status, 'acrylic'),
				};
			},
			apply: async (kind, dark) => {
				const effects = await import('@liminal-hq/plugin-window-effects');
				await effects.apply('main', { kind, dark, region: null });
			},
			clear: async () => {
				const effects = await import('@liminal-hq/plugin-window-effects');
				await effects.clear('main');
			},
			onFocus: (handler) => getCurrentWindow().onFocusChanged((e) => handler(e.payload)),
		},
	};
}
