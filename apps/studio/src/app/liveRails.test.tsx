// @vitest-environment happy-dom
// Tests the live view rails through the app: what each one draws from the backend, the setting that hides them, and the fold kept for each screen.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import { noBuild, noFlowEdit, noLook, noTerminal, type Api } from '../lib/api';
import { browserSettings } from '../lib/settings';
import { tauriViewFixture } from '../lib/tauriFixture';
import type { InstallTree, Layout, ProjectSummary, ScriptReport } from '../lib/types';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';
import { railStore } from '../ui/railState';
import { startApp, type App } from './startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const summary: ProjectSummary = {
	root: '/a',
	id: 'p',
	name: 'Plume',
	publisher: 'Plume Labs',
	version: '1.0.0',
	default_theme: null,
	targets: [
		{
			full_id: 'windows-x86:win32-classic',
			id: 'windows-x86',
			renderer: 'win32-classic',
			theme: null,
			outputs: ['zip'],
			components: ['app'],
		},
		{
			full_id: 'linux-x86_64:web',
			id: 'linux-x86_64',
			renderer: 'web',
			theme: null,
			outputs: ['deb'],
			components: ['app'],
		},
	],
	components: [
		{
			id: 'app',
			name: 'Plume',
			required: true,
			default: true,
			targets: [],
			files: 2,
			system_folders: [],
		},
	],
	themes: [],
	flows: [{ id: 'install', steps: 2, errors: 0 }],
	layouts: ['welcome'],
	scripts: ['scripts/sound.lua'],
};

const layout = (id: string): Layout => ({
	version: 1,
	id,
	root: { kind: 'stack', children: [{ kind: 'heading', props: { text: `Page ${id}` } }] },
});

/** A tree whose size says which target it is for. */
const treeFor = (target: string): InstallTree => {
	const web = target.endsWith(':web');
	return {
		target,
		renderer: web ? 'web' : 'win32-classic',
		product: 'Plume',
		source: 'plan',
		components: [
			{
				id: 'app',
				name: 'Plume',
				required: true,
				on: true,
				default_on: true,
				files: 2,
				bytes: web ? 2000 : 1000,
				unknown: 0,
			},
		],
		roots: [
			{
				placeholder: '{install}',
				sample: 'C:\\PLUME',
				bytes: web ? 2000 : 1000,
				unknown: 0,
				entries: [
					{
						path: 'plume.exe',
						kind: 'file',
						size: 1000,
						staged: true,
						component: 'app',
						source: 'plume.exe',
						backup: null,
						dest: null,
						from_script: web ? false : true,
						change: null,
						disks: [],
						estimate: false,
					},
				],
			},
		],
		registrations: [
			{
				kind: 'shortcut',
				label: 'Plume',
				detail: 'plume.exe',
				place: '{start_menu}',
				component: 'app',
				dropped: null,
				from_script: false,
				change: null,
			},
		],
		totals: {
			files: 1,
			folders: 0,
			bytes: web ? 2000 : 1000,
			unknown: 0,
			free_sample: 10_000,
			fits: true,
			registrations: 1,
			dropped: 0,
		},
		notes: [],
		compared: false,
	};
};

const report: ScriptReport = {
	ok: true,
	hooks: [{ name: 'detect', when: 'A page opens', present: true }],
	capabilities: [],
	diagnostics: [],
	output: [],
	target: null,
	tests: [
		{ hook: 'detect', ok: true, summary: 'ok, set sound.card', lines: ['sound.card = sb16'] },
		{ hook: 'on_commit', ok: true, summary: 'ok, added 1', lines: ['write_file PLUME.INI'] },
	],
};

function fakeApi() {
	const calls = {
		getInstallTree: vi.fn(async (target: string) => treeFor(target)),
		getLayoutChoice: vi.fn(async (_t: string, name: string) => ({ id: name })),
	};
	const api = {
		openProject: async () => summary,
		projectSummary: async () => summary,
		getFlow: async () => ({
			flow: {
				id: 'install',
				steps: [
					{ id: 'welcome', type: 'page', layout: 'welcome', next: 'sound' },
					{ id: 'sound', type: 'page', on_enter: 'scripts/sound.lua#detect' },
				],
			},
			errors: [],
			rows: [],
		}),
		getLayout: async (id: string) => layout(id),
		getPreview: async () => null,
		// The backend finds the step a script serves; this fake answers for the one script it has.
		getScriptStep: async (script: string) =>
			script === 'scripts/sound.lua' ? { flow: 'install', step: 'sound', hook: 'detect' } : null,
		getNodeSchema: async () => NODE_SCHEMA,
		...noTerminal,
		...noFlowEdit,
		...noLook,
		...noBuild,
		getLayoutChoice: calls.getLayoutChoice,
		getInstallTree: calls.getInstallTree,
		listMedia: async () => [],
		getMediaPlan: async () => {
			throw new Error('no plan');
		},
		readScript: async () => '-- sound\nfunction detect(page) end\n',
		testScript: async () => report,
		checkScriptSyntax: async () => [],
		checkProject: async () => [
			{ severity: 'warning', scope: 'target:linux-x86_64:web', message: 'a finding' },
		],
		history: async () => ({ entries: [], can_undo: false, can_redo: false }),
		mcpInfo: async () => null,
		mcpError: async () => null,
		onChange: async () => () => undefined,
		pickProject: async () => null,
		getTauri: async () => tauriViewFixture(),
	} as unknown as Api;
	return { api, calls };
}

async function mount(screen: string) {
	const f = fakeApi();
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api: f.api });
	});
	const go = (id: string) =>
		act(async () => {
			await app.dispatch(id as 'view.project');
		});
	await go(screen);
	const click = (el: Element | null | undefined) => act(async () => (el as HTMLElement).click());
	const button = (name: string) =>
		[...root.querySelectorAll('button')].find((b) => b.textContent === name);
	const rail = () => root.querySelector<HTMLElement>('aside[aria-label="Live view"]');
	const settle = async () => {
		for (let i = 0; i < 6; i++) await act(async () => undefined);
	};
	return { ...f, app, chrome, root, go, click, button, rail, settle };
}

beforeEach(() => {
	railStore.setState({ folded: {} });
});

afterEach(() => {
	document.body.replaceChildren();
});

describe('the Overview rail', () => {
	it('draws a card per target with its size, medium and problems, from the backend', async () => {
		const m = await mount('view.project');
		await m.settle();
		const cards = [...m.root.querySelectorAll('[data-testid^="rail-target-"]')];
		expect(cards.map((c) => c.getAttribute('data-testid'))).toEqual([
			'rail-target-windows-x86:win32-classic',
			'rail-target-linux-x86_64:web',
		]);
		expect(cards[0]!.textContent).toContain('Installs 1,000 bytes');
		expect(cards[0]!.textContent).toContain('No problems');
		expect(cards[0]!.textContent).toContain('Not on a disk');
		expect(cards[1]!.textContent).toContain('Installs 2,000 bytes');
		expect(cards[1]!.textContent).toContain('1 problem');
		// The first page of each target is drawn from the layout the backend chose for it.
		expect(m.calls.getLayoutChoice).toHaveBeenCalledWith('windows-x86:win32-classic', 'welcome');
		expect(m.root.querySelectorAll('[role="img"][aria-label^="First page on"]').length).toBe(2);
		// The fidelity badge says what the picture is.
		expect(cards[0]!.querySelector('[data-fidelity="approximate"]')).not.toBeNull();
		expect(cards[1]!.querySelector('[data-fidelity="same"]')).not.toBeNull();
	});

	it('shows what the chosen target installs and follows a click on another card', async () => {
		const m = await mount('view.project');
		await m.settle();
		const body = () => m.rail()!.querySelector('[data-testid="rail-body"]')!.textContent!;
		expect(body()).toContain('C:\\PLUME');
		expect(body()).toContain('1,000');
		await m.click(m.root.querySelector('[data-testid="rail-target-linux-x86_64:web"]'));
		await m.settle();
		expect(
			m.root
				.querySelector('[data-testid="rail-target-linux-x86_64:web"] [aria-pressed]')!
				.getAttribute('aria-pressed'),
		).toBe('true');
		expect(m.calls.getInstallTree).toHaveBeenCalledWith('linux-x86_64:web');
	});

	it('says so when the backend cannot answer', async () => {
		const f = fakeApi();
		f.calls.getInstallTree.mockRejectedValue(new Error('the tree needs the desktop Studio'));
		const chrome = createChromeStore(browserSettings(undefined));
		await chrome.init();
		const root = document.createElement('div');
		document.body.append(root);
		await act(async () => {
			await startApp(root, chrome, { header: false, api: f.api });
		});
		await act(async () => undefined);
		expect(root.textContent).toContain('Size not known');
		expect(root.querySelector('[role="alert"]')?.textContent).toContain('needs the desktop Studio');
	});
});

describe('hiding and folding the rail', () => {
	it('Hide takes the rail away on every screen and the button above the screen brings it back', async () => {
		const m = await mount('view.project');
		expect(m.rail()).not.toBeNull();
		await m.click(m.button('Hide'));
		expect(m.rail()).toBeNull();
		expect(m.chrome.get().settings.liveRail).toBe(false);
		await m.go('view.tauri');
		expect(m.rail()).toBeNull();
		await m.click(m.button('Show the live view'));
		expect(m.chrome.get().settings.liveRail).toBe(true);
		expect(m.rail()).not.toBeNull();
	});

	it('keeps the fold for each screen apart from the others', async () => {
		const m = await mount('view.project');
		await m.click(m.root.querySelector('button[aria-label="Fold the live view"]'));
		expect(m.rail()!.querySelector('[data-testid="rail-body"]')).toBeNull();
		expect(m.rail()!.querySelector('button')!.getAttribute('aria-expanded')).toBe('false');
		await m.go('view.tauri');
		expect(m.rail()!.querySelector('[data-testid="rail-body"]')).not.toBeNull();
		await m.go('view.project');
		expect(m.rail()!.querySelector('[data-testid="rail-body"]')).toBeNull();
		await m.click(m.root.querySelector('button[aria-label="Open the live view"]'));
		expect(m.rail()!.querySelector('[data-testid="rail-body"]')).not.toBeNull();
	});
});

describe('the Scripts rail', () => {
	it('draws the page the script serves and what the last test run set and added', async () => {
		const m = await mount('view.script');
		await m.settle();
		const text = () => m.rail()!.textContent!;
		expect(text()).toContain('Step sound of the install flow runs this script.');
		expect(m.rail()!.querySelector('[aria-label="The page of step sound"]')).not.toBeNull();
		expect(text()).toContain('Run a test to see what detect sets.');
		await m.click(m.button('Test run'));
		await m.settle();
		expect(text()).toContain('sound.card = sb16');
		expect(text()).toContain('write_file PLUME.INI');
		// What scripts add to the install tree comes from the tree rows the backend marked.
		const additions = m
			.rail()!
			.querySelector('[aria-label="What scripts add to the install tree"]')!;
		expect(additions.textContent).toContain('plume.exe');
	});
});

describe('the Tauri rail', () => {
	it('lists what the install registers and draws the first page', async () => {
		const m = await mount('view.tauri');
		await m.settle();
		const registrations = m.rail()!.querySelector('[aria-label="Registrations"]')!;
		expect(registrations.textContent).toContain('Plume');
		expect(registrations.textContent).toContain('{start_menu}');
		expect(m.rail()!.querySelector('[role="img"]')).not.toBeNull();
	});
});
