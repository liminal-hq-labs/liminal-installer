// @vitest-environment happy-dom
// Tests the Layouts screen's picker (flow order, group labels, source file, override note) and its Bind combobox.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { startApp, type App } from '../app/startApp';
import { createChromeStore } from '../chrome/chromeStore';
import { SCREEN_ACTIONS } from '../chrome/menuModel';
import { noFlowEdit, noLook, noTerminal, type Api } from '../lib/api';
import { browserSettings } from '../lib/settings';
import { tauriViewFixture } from '../lib/tauriFixture';
import { resetActiveLocale, setActiveLocale } from '../i18n/active';
import { enMessages } from '../i18n/messages';
import { accentMessage, pseudoCatalogue } from '../i18n/pseudo';
import type { BindSuggestion, Flow, Layout, LayoutEntry, ProjectSummary } from '../lib/types';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const flow: Flow = {
	version: 1,
	id: 'install',
	start: 'welcome',
	steps: [
		{ id: 'welcome', type: 'page', next: 'copy' },
		{ id: 'copy', type: 'commit', next: 'done' },
		{ id: 'done', type: 'finish' },
	],
};
const layout: Layout = {
	version: 1,
	id: 'welcome',
	root: {
		kind: 'window',
		props: { title: 'Welcome' },
		children: [
			{ kind: 'meter', bind: 'engine.meter.file', props: { source: 'file' } },
			{ kind: 'checklist' },
		],
	},
};
const entry = (id: string, over: Partial<LayoutEntry> & { step?: number } = {}): LayoutEntry => {
	const [group, name] = id.includes('/') ? (id.split('/') as [string, string]) : ['', id];
	return {
		id,
		group,
		name,
		path: group ? `themes/${group}/layouts/${name}.layout.json` : `layouts/${name}.layout.json`,
		stage: false,
		also_in: [],
		...over,
	};
};
// Already in the order the backend returns.
const entries: LayoutEntry[] = [
	entry('welcome', { step: 0, also_in: ['fizz/welcome'] }),
	entry('copy', { step: 1 }),
	entry('done', { step: 2 }),
	entry('extra'),
	entry('fizz/stage', { stage: true }),
	entry('fizz/welcome', { step: 0, also_in: ['welcome'] }),
];
const suggestions: Record<string, BindSuggestion[]> = {
	meter: [
		{
			bind: 'engine.meter.file',
			description: 'Progress of the file being copied.',
			origin: 'engine',
		},
		{ bind: 'engine.meter.total', description: 'Progress across the package.', origin: 'engine' },
	],
	checklist: [
		{ bind: 'components.selected', description: 'The ticked components.', origin: 'engine' },
		{ bind: 'my.extras', description: 'Already bound by `extras`.', origin: 'project' },
	],
};
const summary = {
	root: '/p',
	id: 'p',
	name: 'P',
	publisher: 'x',
	version: '1.0.0',
	default_theme: null,
	targets: [],
	components: [],
	themes: [{ id: 'fizz', name: 'Fizz', renderers: ['canvas'] }],
	flows: [{ id: 'install', steps: 3, errors: 0 }],
	layouts: entries.map((e) => e.id),
	scripts: [],
} as unknown as ProjectSummary;

function fake() {
	const binds: string[] = [];
	const asked: string[] = [];
	const api = {
		openProject: async () => summary,
		projectSummary: async () => summary,
		listTargets: async () => [],
		listLayouts: async () => entries,
		listBinds: async (kind: string) => {
			asked.push(kind);
			return suggestions[kind] ?? [];
		},
		getNodeSchema: async () => NODE_SCHEMA,
		getFlow: async () => ({ flow, errors: [], rows: [] }),
		getLayout: async () => layout,
		setLayout: async (_id: string, next: Layout, label: string) => {
			binds.push(`${label}|${JSON.stringify(next.root.children?.map((c) => c.bind ?? null))}`);
			return next;
		},
		...noTerminal,
		...noFlowEdit,
		...noLook,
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
	return { api, binds, asked };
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
	return { ...f, root };
}

const select = (root: HTMLElement) =>
	root.querySelector<HTMLSelectElement>('select:has(optgroup)')!;
const bindInput = (root: HTMLElement) =>
	root.querySelector<HTMLInputElement>('input[role="combobox"]')!;
const type = (input: HTMLInputElement, value: string) =>
	act(async () => {
		const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
		setter.call(input, value);
		input.dispatchEvent(new Event('input', { bubbles: true }));
	});
const key = (input: HTMLInputElement, name: string) =>
	act(async () => {
		input.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true }));
	});
const pickNode = (root: HTMLElement, label: string) =>
	act(async () => {
		[...root.querySelectorAll<HTMLElement>('[role="treeitem"]')]
			.find((li) => li.textContent?.startsWith(label))!
			.click();
	});

afterEach(() => {
	document.body.replaceChildren();
	resetActiveLocale();
});

describe('the layout picker', () => {
	it('lists each group in the order the backend gives, with clear group labels', async () => {
		const { root } = await boot();
		const groups = [...select(root).querySelectorAll('optgroup')];
		expect(groups.map((g) => g.label)).toEqual([
			'Shared by every theme (project layouts/)',
			'Theme: fizz (themes/fizz/layouts/)',
		]);
		expect([...groups[0]!.querySelectorAll('option')].map((o) => o.textContent)).toEqual([
			'welcome',
			'copy',
			'done',
			'extra (not in this flow)',
		]);
		// The theme's stage is used by every page, so it carries no note.
		expect([...groups[1]!.querySelectorAll('option')].map((o) => o.textContent)).toEqual([
			'stage',
			'welcome',
		]);
	});

	it('explains the lookup chain and names the file of the open layout', async () => {
		const { root } = await boot();
		expect(root.querySelector('[data-testid="layout-group-help"]')?.textContent).toContain(
			'then from each theme on the fallback chain, and last from the shared layouts',
		);
		const source = root.querySelector('[data-testid="layout-source"]')!.textContent!;
		expect(source).toContain('File: layouts/welcome.layout.json');
		expect(source).toContain('Same layout also defined in theme fizz');
	});

	it('says when a theme layout overrides a shared one', async () => {
		const { root } = await boot();
		await act(async () => {
			const s = select(root);
			s.value = 'fizz/welcome';
			s.dispatchEvent(new Event('change', { bubbles: true }));
		});
		const source = root.querySelector('[data-testid="layout-source"]')!.textContent!;
		expect(source).toContain('File: themes/fizz/layouts/welcome.layout.json');
		expect(source).toContain('Overrides the shared layout');
		expect(source).toContain('Same layout also defined in Shared');
	});

	it('shows the pseudo-locale for the new labels', async () => {
		setActiveLocale('en-XA', pseudoCatalogue(enMessages, accentMessage));
		const { root } = await boot();
		const label = select(root).querySelector('optgroup')!.label;
		expect(label).not.toBe('Shared by every theme (project layouts/)');
		expect(label).toMatch(/[^\x00-\x7f]/);
	});
});

describe('the Bind combobox', () => {
	it('suggests the binds for a meter, with a description under each', async () => {
		const { root, asked } = await boot();
		await pickNode(root, 'meter');
		expect(asked).toContain('meter');
		const input = bindInput(root);
		expect(input.value).toBe('engine.meter.file');
		await act(async () => input.focus());
		const options = [...root.querySelectorAll('[role="option"]')];
		expect(options.map((o) => o.querySelector('span')?.textContent)).toEqual([
			'engine.meter.file',
			'engine.meter.total',
		]);
		expect(options[1]!.textContent).toContain('Progress across the package.');
	});

	it('suggests other binds for a checklist and saves a chosen one', async () => {
		const { root, binds } = await boot();
		await pickNode(root, 'checklist');
		const input = bindInput(root);
		await act(async () => input.focus());
		expect(
			[...root.querySelectorAll('[role="option"]')].map(
				(o) => o.querySelector('span')?.textContent,
			),
		).toEqual(['components.selected', 'my.extras']);
		await key(input, 'ArrowDown');
		await key(input, 'ArrowDown');
		await key(input, 'Enter');
		expect(binds.at(-1)).toBe('Bind node in welcome|["engine.meter.file","my.extras"]');
	});

	it('keeps a typed custom value, narrowing the suggestions as it is typed', async () => {
		const { root, binds } = await boot();
		await pickNode(root, 'checklist');
		const input = bindInput(root);
		await act(async () => input.focus());
		await type(input, 'extra');
		expect([...root.querySelectorAll('[role="option"]')].length).toBe(1);
		await type(input, 'my.custom.list');
		expect(root.querySelectorAll('[role="option"]').length).toBe(0);
		await key(input, 'Enter');
		expect(binds.at(-1)).toBe('Bind node in welcome|["engine.meter.file","my.custom.list"]');
	});

	it('does not save when the value is unchanged', async () => {
		const { root, binds } = await boot();
		await pickNode(root, 'meter');
		const input = bindInput(root);
		await act(async () => input.focus());
		await key(input, 'Enter');
		expect(binds).toEqual([]);
	});
});
