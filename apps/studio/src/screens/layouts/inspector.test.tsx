// @vitest-environment happy-dom
// Tests the typed inspector: a field per schema property, each picker, checks from the backend and Reset to base.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterAll, afterEach, describe, expect, it } from 'vitest';
import { startApp, type App } from '../../app/startApp';
import { createChromeStore } from '../../chrome/chromeStore';
import { SCREEN_ACTIONS } from '../../chrome/menuModel';
import { noTerminal, type Api } from '../../lib/api';
import { browserSettings } from '../../lib/settings';
import { tauriViewFixture } from '../../lib/tauriFixture';
import { resetActiveLocale, setActiveLocale } from '../../i18n/active';
import { enMessages } from '../../i18n/messages';
import { accentMessage, pseudoCatalogue, rightToLeftMessage } from '../../i18n/pseudo';
import type {
	ArtPreset,
	Flow,
	Layout,
	LayoutEntry,
	LayoutNode,
	PropCheck,
	ProjectSummary,
	Swatch,
} from '../../lib/types';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';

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
const PRESET: ArtPreset = {
	id: 'disk',
	name: 'A floppy disk',
	art: { width: 2, height: 2, scale: 4, rects: [[0, 0, 2, 2, '#000000']] },
};
const start = (): Layout => ({
	version: 1,
	id: 'welcome',
	root: {
		kind: 'window',
		props: { title: 'Welcome' },
		children: [
			{ kind: 'button', props: { label: 'Next', action: 'next' } },
			{ kind: 'image', props: { label: 'Logo', panel: '#ffffff' } },
			{ kind: 'checklist', props: { items: [{ id: 'game', label: 'Game' }] } },
			{ kind: 'text', props: { text: 'Hello' } },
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
const SWATCHES: Swatch[] = [
	{ name: 'Black', hex: '#000000' },
	{ name: 'Blue', hex: '#0000aa' },
];

/** What the backend's `check_prop` says for the few values these tests use. */
function check(_kind: string, name: string, value: unknown, renderer?: string): PropCheck {
	const notes: PropCheck['notes'] = [];
	const out: PropCheck = { ok: true, notes };
	if (name === 'panel' || name === 'ground') {
		const hex = String(value);
		if (!/^#[0-9a-f]{6}$/i.test(hex)) {
			notes.push({ severity: 'error', code: 'bad-colour', message: `${hex} is not a colour.` });
		} else {
			out.contrast = 4.5;
			if (renderer === 'tui-retro' && hex === '#0000b0') {
				out.snapped = '#0000aa';
				notes.push({ severity: 'info', code: 'vga-snap', message: 'Drawn as #0000aa.' });
			}
		}
	}
	if (name === 'items' && Array.isArray(value)) {
		const ids = (value as { id: string }[]).map((v) => v.id);
		if (new Set(ids).size !== ids.length)
			notes.push({
				severity: 'error',
				code: 'duplicate-item-id',
				message: 'The id is used twice.',
			});
	}
	out.ok = !notes.some((n) => n.severity === 'error');
	return out;
}

function fake() {
	let current = start();
	const saved: { label: string; layout: Layout }[] = [];
	const asked: string[] = [];
	const conditions: string[] = [];
	const api = {
		openProject: async () => summary,
		projectSummary: async () => summary,
		listTargets: async () => [],
		listLayouts: async () => entries,
		listBinds: async () => [],
		getNodeSchema: async () => NODE_SCHEMA,
		listPickableFiles: async (kind: string) =>
			kind === 'picture'
				? [{ path: 'assets/logo.svg', kind: 'picture', bytes: 10n }]
				: [{ path: 'LICENCE.TXT', kind: 'text', bytes: 10n }],
		listArtPresets: async () => [PRESET],
		listSwatches: async () => SWATCHES,
		listPlaceholders: async () => [
			{ name: 'product.name', help: 'The product’s name.' },
			{ name: 'product.version', help: 'The product’s version.' },
		],
		checkProp: async (kind: string, name: string, value: unknown, renderer?: string) => {
			asked.push(`${kind}.${name}@${renderer}`);
			return check(kind, name, value, renderer);
		},
		checkCondition: async (text: string) => {
			conditions.push(text);
			return text.trim().endsWith('==')
				? {
						ok: false,
						message: 'unexpected end',
						span: { start: 0, end: text.length },
						unknown_components: [],
						completions: [],
					}
				: { ok: true, unknown_components: [], completions: [] };
		},
		getFlow: async () => ({ flow, errors: [] }),
		getLayout: async () => current,
		setLayout: async (_id: string, next: Layout, label: string) => {
			current = next;
			saved.push({ label, layout: next });
			return next;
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
	return { api, saved, asked, conditions };
}

async function boot(select?: string) {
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
	if (select) await pickNode(root, select);
	return { ...f, root };
}

const pickNode = (root: HTMLElement, label: string) =>
	act(async () => {
		[...root.querySelectorAll<HTMLElement>('[role="treeitem"]')]
			.find((li) => li.textContent?.startsWith(label))!
			.click();
	});
const field = (root: HTMLElement, name: string) =>
	root.querySelector<HTMLElement>(`[data-testid="field-${name}"]`)!;
const input = (root: HTMLElement, name: string) =>
	field(root, name).querySelector<HTMLInputElement>('input[type="text"], input:not([type])')!;
const type = (el: HTMLInputElement | HTMLTextAreaElement, value: string) =>
	act(async () => {
		const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
		Object.getOwnPropertyDescriptor(proto.prototype, 'value')!.set!.call(el, value);
		el.dispatchEvent(new Event('input', { bubbles: true }));
	});
const blur = (el: HTMLElement) =>
	act(async () => {
		el.focus();
		el.blur();
	});
const press = (el: HTMLElement, key: string) =>
	act(async () => {
		el.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
	});
const click = (el: HTMLElement) =>
	act(async () => {
		el.click();
	});
const lastNode = (saved: { layout: Layout }[], index: number): LayoutNode =>
	saved.at(-1)!.layout.root.children![index]!;

// The condition box checks a moment after the last key (120 ms); let that finish before the
// environment goes away, or the late timer updates a tree with no window left.
afterAll(async () => {
	await act(async () => {
		await new Promise((resolve) => setTimeout(resolve, 200));
	});
});

afterEach(() => {
	document.body.replaceChildren();
	resetActiveLocale();
});

describe('the typed inspector', () => {
	it('draws a field for each property of the kind, grouped, with the schema help', async () => {
		const { root } = await boot('button');
		for (const name of ['label', 'action', 'default', 'enabled_when', 'region'])
			expect(field(root, name), name).toBeTruthy();
		const headings = [...root.querySelectorAll('h3')].map((h) => h.textContent);
		expect(headings).toEqual(expect.arrayContaining(['Content', 'Layout and look', 'Behaviour']));
		const enabled = NODE_SCHEMA.kinds
			.find((k) => k.kind === 'button')!
			.props.find((p) => p.name === 'enabled_when')!;
		expect(field(root, 'enabled_when').textContent).toContain(enabled.help);
		expect(field(root, 'label').querySelector('label')!.textContent).toBe('label');
	});

	it('saves text once, on blur or Enter, and not for an unchanged or escaped edit', async () => {
		const { root, saved } = await boot('button');
		const label = input(root, 'label');
		await type(label, 'N');
		await type(label, 'Ne');
		await type(label, 'Next >');
		expect(saved).toHaveLength(0);
		await press(label, 'Enter');
		await blur(label);
		expect(saved).toHaveLength(1);
		expect(saved[0]!.label).toBe('Edit label in welcome');
		expect(lastNode(saved, 0).props!.label).toBe('Next >');
		await blur(input(root, 'label'));
		expect(saved).toHaveLength(1);
		const action = input(root, 'action');
		await type(action, 'back');
		await press(action, 'Escape');
		expect(saved).toHaveLength(1);
		expect(input(root, 'action').value).toBe('next');
	});

	it('removes a property when its text is cleared', async () => {
		const { root, saved } = await boot('button');
		const action = input(root, 'action');
		await type(action, '');
		await blur(action);
		expect(lastNode(saved, 0).props).not.toHaveProperty('action');
	});

	it('saves a choice and an on or off at once', async () => {
		const { root, saved } = await boot('button');
		const region = field(root, 'region').querySelector('select')!;
		await act(async () => {
			region.value = 'footer';
			region.dispatchEvent(new Event('change', { bubbles: true }));
		});
		expect(lastNode(saved, 0).props!.region).toBe('footer');
		const def = field(root, 'default').querySelector('select')!;
		await act(async () => {
			def.value = 'true';
			def.dispatchEvent(new Event('change', { bubbles: true }));
		});
		expect(lastNode(saved, 0).props!.default).toBe(true);
	});

	it('does not read a property of another kind: a text has no items field', async () => {
		const { root } = await boot('text');
		expect(field(root, 'items')).toBeNull();
		expect(field(root, 'text')).toBeTruthy();
	});
});

describe('the colour picker', () => {
	it('offers the look’s swatches, saves a pick and shows the contrast note', async () => {
		const { root, saved } = await boot('image');
		const swatches = [...field(root, 'panel').querySelectorAll<HTMLButtonElement>('button')];
		expect(swatches.map((b) => b.getAttribute('aria-label'))).toEqual([
			'Black #000000',
			'Blue #0000aa',
		]);
		expect(field(root, 'panel').textContent).toContain('Contrast against the panel: 4.5:1');
		await click(swatches[1]!);
		expect(lastNode(saved, 1).props!.panel).toBe('#0000aa');
	});

	it('refuses a value the backend calls an error and says why', async () => {
		const { root, saved } = await boot('image');
		const panel = input(root, 'panel');
		await type(panel, 'blue');
		await blur(panel);
		expect(saved).toHaveLength(0);
		expect(field(root, 'panel').querySelector('[role="alert"]')!.textContent).toBe(
			'blue is not a colour.',
		);
	});

	it('shows the DOS snap on a DOS look and saves the snapped colour only in a DOS override', async () => {
		const { root, saved, asked } = await boot('image');
		expect(asked.some((key) => /^image\.panel@(?!$)/.test(key))).toBe(true);
		const editFor = [...root.querySelectorAll('select')].find((s) =>
			[...s.options].some((o) => o.value === 'tui-retro'),
		)!;
		await act(async () => {
			editFor.value = 'tui-retro';
			editFor.dispatchEvent(new Event('change', { bubbles: true }));
		});
		await click(root.querySelector<HTMLInputElement>('input[type="checkbox"]')!);
		expect(saved.at(-1)!.layout.root.children![1]!.overrides).toHaveProperty('tui-retro');
		const panel = input(root, 'panel');
		await type(panel, '#0000b0');
		expect(field(root, 'panel').textContent).toContain('Drawn as #0000aa.');
		await blur(panel);
		expect(lastNode(saved, 1).overrides!['tui-retro']!.props!.panel).toBe('#0000aa');
		expect(lastNode(saved, 1).props!.panel).toBe('#ffffff');
	});
});

describe('the art picker', () => {
	it('opens a list of presets with drawings and saves the chosen art', async () => {
		const { root, saved } = await boot('image');
		const artField = field(root, 'art');
		const open = [...artField.querySelectorAll<HTMLButtonElement>('button')].find(
			(b) => b.textContent === 'Choose art…',
		)!;
		await click(open);
		const preset = artField.querySelector<HTMLButtonElement>('[role="group"] button')!;
		expect(preset.textContent).toBe('A floppy disk');
		expect(preset.querySelector('svg rect')).toBeTruthy();
		await click(preset);
		expect(lastNode(saved, 1).props!.art).toEqual(PRESET.art);
		expect(artField.querySelector('[role="group"]')).toBeNull();
	});

	it('says when the art JSON is not valid and does not save it', async () => {
		const { root, saved } = await boot('image');
		const area = field(root, 'art').querySelector('textarea')!;
		await type(area, '{ nope');
		await blur(area);
		expect(saved).toHaveLength(0);
		expect(field(root, 'art').querySelector('[role="alert"]')!.textContent).toBe(
			'This is not valid JSON.',
		);
	});
});

describe('the items table', () => {
	it('edits an entry and adds one, each a single save', async () => {
		const { root, saved } = await boot('checklist');
		const label = field(root, 'items').querySelector<HTMLInputElement>(
			'input[aria-label="Label of entry 1"]',
		)!;
		await type(label, 'The game');
		await blur(label);
		expect(saved).toHaveLength(1);
		expect(lastNode(saved, 2).props!.items).toEqual([{ id: 'game', label: 'The game' }]);
		const add = [...field(root, 'items').querySelectorAll<HTMLButtonElement>('button')].find(
			(b) => b.textContent === 'Add entry',
		)!;
		await click(add);
		expect(lastNode(saved, 2).props!.items).toHaveLength(2);
		const required = field(root, 'items').querySelector<HTMLInputElement>(
			'input[aria-label="Entry 1 is required"]',
		)!;
		await click(required);
		expect((lastNode(saved, 2).props!.items as { required?: boolean }[])[0]!.required).toBe(true);
	});

	it('saves badges as { text } entries, however they are typed', async () => {
		const { root, saved } = await boot('checklist');
		const badges = field(root, 'items').querySelector<HTMLInputElement>(
			'input[aria-label="Badges of entry 1"]',
		)!;
		await type(badges, 'optional, ');
		expect(saved).toHaveLength(0);
		await type(badges, 'optional, 12 MB');
		await blur(badges);
		expect(saved).toHaveLength(1);
		expect((lastNode(saved, 2).props!.items as { badges: unknown }[])[0]!.badges).toEqual([
			{ text: 'optional' },
			{ text: '12 MB' },
		]);
	});

	it('refuses a repeated id and shows the backend’s message', async () => {
		const { root, saved } = await boot('checklist');
		await click(
			[...field(root, 'items').querySelectorAll<HTMLButtonElement>('button')].find(
				(b) => b.textContent === 'Add entry',
			)!,
		);
		const count = saved.length;
		const second = field(root, 'items').querySelector<HTMLInputElement>(
			'input[aria-label="Id of entry 2"]',
		)!;
		await type(second, 'game');
		await blur(second);
		expect(saved).toHaveLength(count);
		expect(field(root, 'items').querySelector('[role="alert"]')!.textContent).toBe(
			'The id is used twice.',
		);
	});

	it('switches to the name of a list', async () => {
		const { root, saved } = await boot('checklist');
		const mode = field(root, 'items').querySelector('select')!;
		await act(async () => {
			mode.value = 'named';
			mode.dispatchEvent(new Event('change', { bubbles: true }));
		});
		expect(lastNode(saved, 2).props!.items).toBe('components');
		expect(
			field(root, 'items').querySelector<HTMLInputElement>('input[aria-label="List name"]')!.value,
		).toBe('components');
	});
});

describe('the condition box', () => {
	it('is the flow editor’s box, asking check_condition, and saves the text when left', async () => {
		const { root, saved, conditions } = await boot('button');
		const box = field(root, 'enabled_when').querySelector<HTMLInputElement>(
			'input[role="combobox"]',
		)!;
		await type(box, 'state.accepted ==');
		await act(async () => {
			await new Promise((r) => setTimeout(r, 200));
		});
		expect(conditions).toContain('state.accepted ==');
		expect(field(root, 'enabled_when').textContent).toContain('unexpected end');
		await type(box, 'state.accepted == true');
		await blur(box);
		expect(lastNode(saved, 0).props!.enabled_when).toBe('state.accepted == true');
	});
});

describe('the file picker', () => {
	it('lists the project’s pictures for an image and text files for a text', async () => {
		const { root, saved } = await boot('image');
		const list = field(root, 'source').querySelector('select')!;
		expect([...list.options].map((o) => o.textContent)).toEqual(['(no file)', 'assets/logo.svg']);
		await act(async () => {
			list.value = 'assets/logo.svg';
			list.dispatchEvent(new Event('change', { bubbles: true }));
		});
		expect(lastNode(saved, 1).props!.source).toBe('assets/logo.svg');
		document.body.replaceChildren();
		const again = await boot('text');
		const texts = field(again.root, 'source').querySelector('select')!;
		expect([...texts.options].map((o) => o.textContent)).toEqual(['(no file)', 'LICENCE.TXT']);
	});
});

describe('placeholder completion', () => {
	it('offers the names after a brace and inserts the chosen one', async () => {
		const { root, saved } = await boot('text');
		const box = input(root, 'text');
		await type(box, 'Version {product.v');
		const options = [...field(root, 'text').querySelectorAll('[role="option"]')];
		expect(options.map((o) => o.querySelector('span')!.textContent)).toEqual(['{product.version}']);
		await press(box, 'Enter');
		expect(input(root, 'text').value).toBe('Version {product.version}');
		expect(saved).toHaveLength(0);
		await blur(input(root, 'text'));
		expect(lastNode(saved, 3).props!.text).toBe('Version {product.version}');
	});

	it('offers nothing outside a brace', async () => {
		const { root } = await boot('text');
		await type(input(root, 'text'), 'Plain words');
		expect(field(root, 'text').querySelector('[role="option"]')).toBeNull();
	});
});

describe('per-renderer overrides', () => {
	it('marks a field that differs from the base and resets it to the base value', async () => {
		const { root, saved } = await boot('button');
		const editFor = [...root.querySelectorAll('select')].find((s) =>
			[...s.options].some((o) => o.value === 'win16'),
		)!;
		await act(async () => {
			editFor.value = 'win16';
			editFor.dispatchEvent(new Event('change', { bubbles: true }));
		});
		await click(root.querySelector<HTMLInputElement>('input[type="checkbox"]')!);
		expect(field(root, 'label').dataset.differs).toBeUndefined();
		const label = input(root, 'label');
		await type(label, 'Continue');
		await blur(label);
		expect(lastNode(saved, 0).overrides!.win16!.props!.label).toBe('Continue');
		expect(lastNode(saved, 0).props!.label).toBe('Next');
		expect(field(root, 'label').dataset.differs).toBe('true');
		expect(field(root, 'label').querySelector('[role="img"]')!.getAttribute('aria-label')).toBe(
			'Differs from the base node',
		);
		const reset = [...field(root, 'label').querySelectorAll<HTMLButtonElement>('button')].find(
			(b) => b.textContent === 'Reset to base',
		)!;
		await click(reset);
		expect(lastNode(saved, 0).overrides!.win16!.props!.label).toBe('Next');
		expect(saved.at(-1)!.label).toBe('Reset label in welcome to the base node');
		expect(field(root, 'label').dataset.differs).toBeUndefined();
	});
});

describe('the pseudo-locales', () => {
	it('draws accented field text', async () => {
		setActiveLocale('en-XA', pseudoCatalogue(enMessages, accentMessage));
		const { root } = await boot('button');
		expect(root.querySelector('h3')!.textContent).not.toBe('Node');
		expect(field(root, 'region').querySelector('option')!.textContent).toMatch(/[^\x00-\x7f]/);
	});

	it('draws the mirrored catalogue with logical spacing, so the fields flip', async () => {
		setActiveLocale('ar-XB', pseudoCatalogue(enMessages, rightToLeftMessage));
		const { root } = await boot('button');
		expect(field(root, 'region').querySelector('option')!.textContent).not.toBe('(default)');
	});
});
