// @vitest-environment happy-dom
// Tests direct manipulation on the Layouts screen: drag in the tree, every keyboard equivalent, the insert panel and refused drops.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterAll, afterEach, describe, expect, it } from 'vitest';
import { endDrag } from '@liminal-hq/installer-renderer/edit';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';
import { startApp, type App } from '../../app/startApp';
import { createChromeStore } from '../../chrome/chromeStore';
import { SCREEN_ACTIONS } from '../../chrome/menuModel';
import { noTerminal, type Api } from '../../lib/api';
import { demoInsertNode, demoMoveNode } from '../../lib/demoLayouts';
import { browserSettings } from '../../lib/settings';
import { tauriViewFixture } from '../../lib/tauriFixture';
import type { Flow, Layout, LayoutEntry, ProjectSummary } from '../../lib/types';
import { setDropHint } from './dropHint';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const flow: Flow = {
	version: 1,
	id: 'install',
	start: 'welcome',
	steps: [
		{ id: 'welcome', type: 'page', next: 'done' },
		{ id: 'done', type: 'finish' },
	],
};
/** window [ stack [ Back, Next ], text Hello, button Cancel ] */
const start = (): Layout => ({
	version: 1,
	id: 'welcome',
	root: {
		kind: 'window',
		props: { title: 'Welcome' },
		children: [
			{
				kind: 'stack',
				children: [
					{ kind: 'button', props: { label: 'Back', action: 'back' } },
					{ kind: 'button', props: { label: 'Next', action: 'next' } },
				],
			},
			{ kind: 'text', props: { text: 'Hello' } },
			{ kind: 'button', props: { label: 'Cancel', action: 'cancel' } },
		],
	},
});
const entries: LayoutEntry[] = [
	{
		id: 'welcome',
		group: '',
		name: 'welcome',
		path: 'layouts/welcome.layout.json',
		step: 0,
		stage: false,
		also_in: [],
	},
];
const summary = {
	root: '/p',
	id: 'p',
	name: 'P',
	publisher: 'x',
	version: '1.0.0',
	default_theme: null,
	targets: [],
	components: [],
	themes: [],
	flows: [{ id: 'install', steps: 2, errors: 0 }],
	layouts: ['welcome'],
	scripts: [],
} as unknown as ProjectSummary;

type Call = { op: string; args: unknown[]; label: string };

/** A backend that applies moves and inserts by the demo's copy of the rules, and records each call. */
function fake() {
	let current = start();
	const calls: Call[] = [];
	const api = {
		openProject: async () => summary,
		projectSummary: async () => summary,
		listTargets: async () => [],
		listLayouts: async () => entries,
		listBinds: async () => [],
		getNodeSchema: async () => NODE_SCHEMA,
		listPickableFiles: async () => [],
		listArtPresets: async () => [],
		listSwatches: async () => [],
		listPlaceholders: async () => [],
		checkProp: async () => ({ ok: true, notes: [] }),
		checkCondition: async () => ({ ok: true, unknown_components: [], completions: [] }),
		getFlow: async () => ({ flow, errors: [] }),
		getLayout: async () => current,
		setLayout: async (_id: string, next: Layout, label: string) => {
			current = next;
			calls.push({ op: 'save', args: [], label });
			return next;
		},
		moveNode: async (
			_id: string,
			path: number[],
			target: number[],
			placement: 'inside' | 'before' | 'after',
			label: string,
		) => {
			const done = demoMoveNode(NODE_SCHEMA, current, path, target, placement);
			calls.push({ op: 'move', args: [path, target, placement], label });
			current = done.layout;
			return done;
		},
		insertNode: async (
			_id: string,
			target: number[],
			placement: 'inside' | 'before' | 'after' | 'auto',
			nodes: Layout['root'][],
			label: string,
		) => {
			const done = demoInsertNode(NODE_SCHEMA, current, target, placement, nodes);
			calls.push({ op: 'insert', args: [target, placement, nodes.map((n) => n.kind)], label });
			current = done.layout;
			return done;
		},
		...noTerminal,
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
	return { api, calls, layout: () => current };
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

const rows = (root: HTMLElement) => [...root.querySelectorAll<HTMLElement>('[role="treeitem"]')];
const row = (root: HTMLElement, label: string) =>
	rows(root).find((r) => r.querySelector('span:nth-child(2)')?.textContent?.startsWith(label))!;
const selectedLabel = (root: HTMLElement) =>
	rows(root).find((r) => r.getAttribute('aria-selected') === 'true')?.textContent ?? '';
const click = (el: HTMLElement) =>
	act(async () => {
		el.click();
	});
const key = (el: HTMLElement, name: string, init: KeyboardEventInit = {}) =>
	act(async () => {
		el.dispatchEvent(
			new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, ...init }),
		);
	});
const drag = (el: HTMLElement, type: 'dragstart' | 'dragover' | 'drop' | 'dragend') =>
	act(async () => {
		el.dispatchEvent(new Event(type, { bubbles: true, cancelable: true }));
	});
const hint = (root: HTMLElement) => root.querySelector('[data-testid="drop-hint"]')?.textContent;

afterEach(async () => {
	endDrag();
	await act(async () => setDropHint(null));
});

// Let anything the screen left pending finish before the environment goes away.
afterAll(async () => {
	await act(async () => {
		await new Promise((resolve) => setTimeout(resolve, 300));
	});
});

describe('the tree as an ARIA tree', () => {
	it('keeps one row in the tab order and moves selection with the arrow keys', async () => {
		const { root } = await boot();
		expect(rows(root).filter((r) => r.tabIndex === 0)).toHaveLength(1);
		await click(row(root, 'window'));
		expect(rows(root).filter((r) => r.tabIndex === 0)[0]!.textContent).toContain('window');
		await key(row(root, 'window'), 'ArrowDown');
		expect(selectedLabel(root)).toContain('stack');
		await key(row(root, 'stack'), 'End');
		expect(selectedLabel(root)).toContain('button · Cancel');
		await key(row(root, 'button · Cancel'), 'Home');
		expect(selectedLabel(root)).toContain('window');
		await key(row(root, 'window'), 'ArrowUp');
		expect(selectedLabel(root)).toContain('window');
	});

	it('opens and closes a branch with Right and Left, and Left goes to the parent', async () => {
		const { root } = await boot();
		await click(row(root, 'stack'));
		expect(row(root, 'stack').getAttribute('aria-expanded')).toBe('true');
		await key(row(root, 'stack'), 'ArrowLeft');
		expect(row(root, 'stack').getAttribute('aria-expanded')).toBe('false');
		expect(rows(root).map((r) => r.textContent)).not.toContain('button · Back');
		expect(rows(root).some((r) => r.textContent?.includes('Back'))).toBe(false);
		await key(row(root, 'stack'), 'ArrowRight');
		expect(row(root, 'stack').getAttribute('aria-expanded')).toBe('true');
		await key(row(root, 'stack'), 'ArrowRight');
		expect(selectedLabel(root)).toContain('Back');
		await key(row(root, 'button · Back'), 'ArrowLeft');
		expect(selectedLabel(root)).toContain('stack');
	});

	it('selects the parent with Escape and finds a row by typing its name', async () => {
		const { root } = await boot();
		await click(row(root, 'button · Next'));
		await key(row(root, 'button · Next'), 'Escape');
		expect(selectedLabel(root)).toContain('stack');
		await key(row(root, 'stack'), 't');
		expect(selectedLabel(root)).toContain('text · Hello');
	});
});

describe('keyboard moves, each one backend call with a label', () => {
	it('Alt+Down and Alt+Up move among siblings', async () => {
		const { root, calls, layout } = await boot();
		await click(row(root, 'stack'));
		await key(row(root, 'stack'), 'ArrowDown', { altKey: true });
		expect(calls.at(-1)).toEqual({
			op: 'move',
			args: [[0], [1], 'after'],
			label: "Move stack after text 'Hello'",
		});
		expect(layout().root.children!.map((c) => c.kind)).toEqual(['text', 'stack', 'button']);
		expect(selectedLabel(root)).toContain('stack');
		await key(row(root, 'stack'), 'ArrowUp', { altKey: true });
		expect(layout().root.children!.map((c) => c.kind)).toEqual(['stack', 'text', 'button']);
		// At the top there is nowhere further to go: no call is made.
		const count = calls.length;
		await key(row(root, 'stack'), 'ArrowUp', { altKey: true });
		expect(calls).toHaveLength(count);
	});

	it('Alt+Right indents into the previous sibling and Alt+Left outdents', async () => {
		const { root, calls, layout } = await boot();
		await click(row(root, 'button · Cancel'));
		// The previous sibling is a text, which holds no children: the backend says no and nothing changes.
		await key(row(root, 'button · Cancel'), 'ArrowRight', { altKey: true });
		expect(root.textContent).toContain(
			'A text holds no children, so a button cannot go inside it.',
		);
		expect(layout().root.children).toHaveLength(3);
		await click(row(root, 'text · Hello'));
		await key(row(root, 'text · Hello'), 'ArrowRight', { altKey: true });
		expect(calls.at(-1)!.args).toEqual([[1], [0], 'inside']);
		expect(layout().root.children![0]!.children).toHaveLength(3);
		await key(row(root, 'text · Hello'), 'ArrowLeft', { altKey: true });
		expect(calls.at(-1)!.args).toEqual([[0, 2], [0], 'after']);
		expect(layout().root.children!.map((c) => c.kind)).toEqual(['stack', 'text', 'button']);
	});

	it('Ctrl+D duplicates, Ctrl+C then Ctrl+V pastes, Ctrl+X cuts and Delete removes', async () => {
		const { root, calls, layout } = await boot();
		await click(row(root, 'text · Hello'));
		await key(row(root, 'text · Hello'), 'd', { ctrlKey: true });
		expect(calls.at(-1)).toEqual({
			op: 'insert',
			args: [[1], 'after', ['text']],
			label: "Duplicate text 'Hello'",
		});
		expect(layout().root.children!.map((c) => c.kind)).toEqual(['stack', 'text', 'text', 'button']);
		await click(row(root, 'button · Cancel'));
		await key(row(root, 'button · Cancel'), 'c', { ctrlKey: true });
		await click(row(root, 'stack'));
		await key(row(root, 'stack'), 'v', { ctrlKey: true });
		expect(calls.at(-1)!.args).toEqual([[0], 'auto', ['button']]);
		expect(layout().root.children![0]!.children).toHaveLength(3);
		await click(row(root, 'button · Cancel'));
		await key(row(root, 'button · Cancel'), 'x', { ctrlKey: true });
		expect(calls.at(-1)!.label).toBe("Cut button 'Cancel' from welcome");
		// The first Cancel in tree order is the pasted copy inside the stack, so that is the one cut.
		expect(layout().root.children![0]!.children).toHaveLength(2);
		expect(layout().root.children!.map((c) => c.kind)).toEqual(['stack', 'text', 'text', 'button']);
		await click(row(root, 'text · Hello'));
		await key(row(root, 'text · Hello'), 'Delete');
		expect(calls.at(-1)!.label).toBe("Remove text 'Hello' from welcome");
		expect(layout().root.children).toHaveLength(3);
	});

	it('never moves, cuts, duplicates or removes the root', async () => {
		const { root, calls } = await boot();
		await click(row(root, 'window'));
		for (const [k, init] of [
			['ArrowDown', { altKey: true }],
			['x', { ctrlKey: true }],
			['d', { ctrlKey: true }],
			['Delete', {}],
		] as const)
			await key(row(root, 'window'), k, init);
		expect(calls).toEqual([]);
	});
});

describe('drag and drop in the tree', () => {
	it('drops a node inside a container as one move', async () => {
		const { root, calls, layout } = await boot();
		await drag(row(root, 'button · Cancel'), 'dragstart');
		expect(row(root, 'button · Cancel').dataset.dragging).toBe('true');
		await drag(row(root, 'stack'), 'dragover');
		expect(row(root, 'stack').dataset.drop).toBe('inside');
		await drag(row(root, 'stack'), 'drop');
		expect(calls).toEqual([
			{
				op: 'move',
				args: [[2], [0], 'inside'],
				label: "Move button 'Cancel' into stack",
			},
		]);
		expect(layout().root.children![0]!.children).toHaveLength(3);
		expect(row(root, 'stack').dataset.drop).toBeUndefined();
	});

	it('refuses a node into itself with the reason and changes nothing', async () => {
		const { root, calls } = await boot();
		await drag(row(root, 'stack'), 'dragstart');
		await drag(row(root, 'button · Back'), 'dragover');
		expect(row(root, 'button · Back').dataset.drop).toBe('refused');
		expect(hint(root)).toBe('A stack cannot go into itself.');
		await drag(row(root, 'button · Back'), 'drop');
		await drag(row(root, 'stack'), 'dragend');
		expect(calls).toEqual([]);
		expect(hint(root)).toBeUndefined();
	});
});

describe('the insert panel', () => {
	it('filters by search, and inserts at the selection by the backend', async () => {
		const { root, calls, layout } = await boot();
		const search = root.querySelector<HTMLInputElement>('input[type="search"]')!;
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
				search,
				'checklist',
			);
			search.dispatchEvent(new Event('input', { bubbles: true }));
		});
		expect(root.querySelector('[data-testid="insert-checklist"]')).not.toBeNull();
		expect(root.querySelector('[data-testid="insert-button"]')).toBeNull();
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
				search,
				'zzzz',
			);
			search.dispatchEvent(new Event('input', { bubbles: true }));
		});
		expect(root.textContent).toContain('Nothing matches “zzzz”.');
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(search, '');
			search.dispatchEvent(new Event('input', { bubbles: true }));
		});
		// A container selected: the item goes inside it. A leaf selected: just after it.
		await click(row(root, 'stack'));
		await click(root.querySelector<HTMLElement>('[data-testid="insert-button"]')!);
		expect(calls.at(-1)).toEqual({
			op: 'insert',
			args: [[0], 'auto', ['button']],
			label: 'Add button to welcome',
		});
		expect(layout().root.children![0]!.children).toHaveLength(3);
		await click(row(root, 'text · Hello'));
		await click(root.querySelector<HTMLElement>('[data-testid="insert-heading"]')!);
		expect(calls.at(-1)!.args).toEqual([[1], 'auto', ['text']]);
		expect(layout().root.children!.map((c) => c.kind)).toEqual(['stack', 'text', 'text', 'button']);
		expect(selectedLabel(root)).toContain('text');
	});

	it('inserts what is dragged onto a tree row, and refuses a container a leaf cannot hold', async () => {
		const { root, calls } = await boot();
		await drag(root.querySelector<HTMLElement>('[data-testid="insert-text"]')!, 'dragstart');
		await drag(row(root, 'stack'), 'dragover');
		await drag(row(root, 'stack'), 'drop');
		expect(calls.at(-1)).toEqual({
			op: 'insert',
			args: [[0], 'inside', ['text']],
			label: 'Add text to welcome',
		});
		await drag(root.querySelector<HTMLElement>('[data-testid="insert-dialog"]')!, 'dragstart');
		await drag(row(root, 'stack'), 'dragover');
		expect(row(root, 'stack').dataset.drop).toBe('refused');
		expect(hint(root)).toBe('A stack does not take a dialog as a child.');
		const count = calls.length;
		await drag(row(root, 'stack'), 'drop');
		expect(calls).toHaveLength(count);
	});

	it('inserts with the keyboard and puts the search in reach with a slash', async () => {
		const { root, calls } = await boot();
		await click(row(root, 'stack'));
		await key(row(root, 'stack'), '/');
		expect(document.activeElement).toBe(root.querySelector('input[type="search"]'));
		await key(root.querySelector<HTMLElement>('[data-testid="insert-text"]')!, 'Enter');
		expect(calls.at(-1)!.args).toEqual([[0], 'auto', ['text']]);
	});
});
