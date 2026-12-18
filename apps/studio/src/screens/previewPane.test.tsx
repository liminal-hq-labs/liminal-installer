// @vitest-environment happy-dom
// Tests the Layouts preview: it draws what the target's theme draws, starts as the first target's renderer, and names the project's product.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { startApp, type App } from '../app/startApp';
import { createChromeStore } from '../chrome/chromeStore';
import { SCREEN_ACTIONS } from '../chrome/menuModel';
import { noLook, noTerminal, type Api } from '../lib/api';
import { browserSettings } from '../lib/settings';
import { tauriViewFixture } from '../lib/tauriFixture';
import { resetActiveLocale } from '../i18n/active';
import type { Layout, LayoutChoice, LayoutEntry, ProjectSummary } from '../lib/types';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const page = (id: string, title: string): Layout => ({
	version: 1,
	id,
	root: {
		kind: 'window',
		props: { title },
		children: [{ kind: 'text', props: { text: 'Welcome to {product.name}' } }],
	},
});
const layouts: Record<string, Layout> = {
	welcome: page('welcome', 'Shared welcome'),
	'classic/welcome': page('classic/welcome', 'Classic welcome'),
	'classic/stage': {
		version: 1,
		id: 'classic/stage',
		root: { kind: 'backdrop', children: [{ kind: 'slot' }] },
	},
};
const entry = (id: string, step?: number): LayoutEntry => {
	const [group, name] = id.includes('/') ? (id.split('/') as [string, string]) : ['', id];
	return {
		id,
		group,
		name,
		path: `layouts/${name}.layout.json`,
		stage: name === 'stage',
		also_in: [],
		...(step === undefined ? {} : { step }),
	};
};
const entries = [entry('welcome', 0), entry('classic/stage'), entry('classic/welcome', 0)];

const projectWith = (root: string, name: string, renderers: string[]): ProjectSummary =>
	({
		root,
		id: root,
		name,
		publisher: 'Liminal HQ',
		version: '1.0.0',
		default_theme: null,
		targets: renderers.map((renderer) => ({
			full_id: `t-${renderer}:${renderer}`,
			id: `t-${renderer}`,
			renderer,
			theme: 'classic',
			outputs: [],
			components: [],
		})),
		components: [],
		themes: [{ id: 'classic', name: 'Classic', renderers: ['win16', 'win32-classic', 'canvas'] }],
		flows: [{ id: 'install', steps: 1, errors: 0 }],
		layouts: Object.keys(layouts),
		scripts: [],
	}) as unknown as ProjectSummary;

const withWin16 = projectWith('/with', 'Lieutenant Fizz', ['win16', 'win32-classic']);
const withoutWin16 = projectWith('/without', 'Other Game', ['web']);

function fake() {
	let current = withWin16;
	const asked: string[] = [];
	const api = {
		openProject: async (path: string) => (current = path === '/without' ? withoutWin16 : withWin16),
		projectSummary: async () => current,
		listTargets: async () => current.targets,
		listLayouts: async () => entries,
		listBinds: async () => [],
		getNodeSchema: async () => NODE_SCHEMA,
		getFlow: async () => ({
			flow: {
				version: 1,
				id: 'install',
				start: 'welcome',
				steps: [{ id: 'welcome', type: 'page' }],
			},
			errors: [],
		}),
		getLayout: async (id: string) => layouts[id]!,
		...noTerminal,
		...noLook,
		// The Windows target's theme has its own welcome page; nothing else does.
		getLayoutChoice: async (_target: string, name: string): Promise<LayoutChoice> => {
			asked.push(name);
			return name === 'welcome'
				? { id: 'classic/welcome', stage: 'classic/stage', theme: 'classic' }
				: { id: name, stage: 'classic/stage', theme: 'classic' };
		},
		getCompiledPage: async () => {
			throw new Error('not asked');
		},
		realRenderTools: async () => [],
		realRenderKey: async () => ({ key: 'k', runtime: 'win16', cached: false }),
		getPreview: async () => null,
		checkProject: async () => [],
		history: async () => ({ entries: [], can_undo: false, can_redo: false }),
		undo: async () => ({ entries: [], can_undo: false, can_redo: false }),
		redo: async () => ({ entries: [], can_undo: false, can_redo: false }),
		mcpInfo: async () => null,
		mcpError: async () => null,
		onChange: async () => () => undefined,
		pickProject: async () => null,
		getTauri: async () => tauriViewFixture(),
	} as unknown as Api;
	return { api, asked };
}

async function boot() {
	const f = fake();
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api: f.api });
	});
	await act(async () => {
		await app.dispatch(SCREEN_ACTIONS.layouts);
	});
	return { ...f, root, app };
}

const rendererSelect = (root: HTMLElement) =>
	[...root.querySelectorAll('label')]
		.find((label) => label.textContent?.startsWith('Preview as'))!
		.querySelector('select')!;
const settle = () => act(async () => void (await new Promise((r) => setTimeout(r, 0))));

afterEach(() => {
	document.body.replaceChildren();
	resetActiveLocale();
});

describe('the Layouts preview', () => {
	it('starts as the first target’s renderer, and offers only the renderers the targets use', async () => {
		const { root } = await boot();
		const select = rendererSelect(root);
		expect(select.value).toBe('win16');
		expect([...select.options].map((o) => o.value)).toEqual(['win16', 'win32-classic']);
		expect(
			root
				.querySelector('[aria-label="Live preview"]')!
				.querySelector('[data-look]')
				?.getAttribute('data-look'),
		).toBe('win31');
	});

	it('goes back to the first target’s renderer when another project is opened', async () => {
		const { root, app } = await boot();
		await act(async () => {
			rendererSelect(root).value = 'win32-classic';
			rendererSelect(root).dispatchEvent(new Event('change', { bubbles: true }));
		});
		expect(rendererSelect(root).value).toBe('win32-classic');
		await act(async () => {
			await app.openPath('/without');
		});
		await act(async () => {
			await app.dispatch(SCREEN_ACTIONS.layouts);
		});
		await settle();
		expect(rendererSelect(root).value).toBe('web');
		expect([...rendererSelect(root).options].map((o) => o.value)).toEqual(['web']);
	});

	it('draws the layout the target’s theme has, not the shared one, and says so', async () => {
		const { root, asked } = await boot();
		await settle();
		expect(asked).toContain('welcome');
		const preview = root
			.querySelector('[aria-label="Live preview"]')!
			.querySelector('[data-look="win31"]')!;
		expect(preview.textContent).toContain('Classic welcome');
		expect(preview.textContent).not.toContain('Shared welcome');
		expect(root.querySelector('[data-testid="drawn-elsewhere"]')?.textContent).toContain(
			'classic/welcome',
		);
	});

	it('names the project’s product in the preview instead of a sample one', async () => {
		const { root } = await boot();
		await settle();
		const text = root
			.querySelector('[aria-label="Live preview"]')!
			.querySelector('[data-look="win31"]')!.textContent!;
		expect(text).toContain('Welcome to Lieutenant Fizz');
		expect(text).not.toContain('Sample Product');
	});
});
