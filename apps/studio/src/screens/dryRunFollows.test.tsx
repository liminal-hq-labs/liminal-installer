// @vitest-environment happy-dom
// Tests that the Dry run follows edits: the first visit runs it, the backend's events update it and Run again runs it by hand.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { startApp, type App } from '../app/startApp';
import { createChromeStore } from '../chrome/chromeStore';
import { SCREEN_ACTIONS } from '../chrome/menuModel';
import { demoApi } from '../lib/demoApi';
import type { Api } from '../lib/api';
import { browserSettings } from '../lib/settings';
import type { ChangeEvent, Preview, PreviewEvent } from '../lib/types';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

/** The demo project with the backend's two events under the test's control, and a count of runs. */
async function boot() {
	const base = demoApi();
	const changes = new Set<(e: ChangeEvent) => void>();
	const previews = new Set<(e: PreviewEvent) => void>();
	let runs = 0;
	let last: Preview | null = null;
	const api: Api = {
		...base,
		runPreview: async (target) => {
			runs += 1;
			last = await base.runPreview(target);
			return last;
		},
		onChange: async (handler) => {
			changes.add(handler);
			return () => changes.delete(handler);
		},
		onPreview: async (handler) => {
			previews.add(handler);
			return () => previews.delete(handler);
		},
	};
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api });
	});
	const send = (e: Partial<ChangeEvent>) =>
		act(async () => {
			changes.forEach((h) =>
				h({
					kind: 'edit',
					doc: { type: 'layout', id: 'welcome' },
					label: 'Edit',
					source: 'ui',
					can_undo: true,
					can_redo: false,
					...e,
				}),
			);
		});
	const say = (e: PreviewEvent) =>
		act(async () => {
			previews.forEach((h) => h(e));
		});
	await act(async () => {
		await app.dispatch(SCREEN_ACTIONS.preview);
	});
	return { root, app, send, say, runs: () => runs, last: () => last!, previews, changes };
}

afterEach(() => {
	document.body.replaceChildren();
});

const buttons = (root: HTMLElement) => [...root.querySelectorAll('button')];

describe('the Dry run follows edits', () => {
	it('runs on the first visit without a click, once', async () => {
		const { root, runs } = await boot();
		expect(root.querySelector('[aria-label="Steps"]')).not.toBeNull();
		expect(runs()).toBe(1);
		expect(buttons(root).some((b) => b.textContent === 'Run again')).toBe(true);
	});

	it('says it is updating when the change event names a rerun, and shows the new preview when it ends', async () => {
		const { root, send, say, last, runs } = await boot();
		const target = last().target;
		await send({ preview_rerun: target });
		expect(root.querySelector('[role="status"]')?.textContent).toBe('Updating…');
		const next = {
			...last(),
			problems: [{ scope: 'layout:welcome', message: 'Fresh', severity: 'warning' as const }],
		};
		await say({ target, outcome: 'done', preview: next });
		expect(root.querySelector('[role="status"]')).toBeNull();
		expect(root.textContent).toContain('Fresh');
		// The screen only showed what the backend said; it ran nothing itself.
		expect(runs()).toBe(1);
	});

	it('keeps the last good preview and says why a rerun failed', async () => {
		const { root, say, last } = await boot();
		await say({
			target: last().target,
			outcome: 'failed',
			error: { kind: 'backend', message: 'the engine stopped' },
		});
		expect(root.querySelector('[role="alert"]')?.textContent).toContain('the engine stopped');
		expect(root.querySelector('[aria-label="Steps"]')).not.toBeNull();
	});

	it('Run again runs it by hand and clears the failure', async () => {
		const { root, say, last, runs } = await boot();
		await say({
			target: last().target,
			outcome: 'failed',
			error: { kind: 'backend', message: 'boom' },
		});
		await act(async () => {
			buttons(root)
				.find((b) => b.textContent === 'Run again')!
				.click();
		});
		expect(runs()).toBe(2);
		expect(root.querySelector('[role="alert"]')).toBeNull();
	});
});
