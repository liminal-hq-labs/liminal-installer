// @vitest-environment happy-dom
// Tests the Flow screen's editor: the Steps list, conditions, Add page and the filmstrip, against a fake backend that answers as the Rust one does.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterAll, afterEach, describe, expect, it } from 'vitest';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';
import { createChromeStore } from '../chrome/chromeStore';
import { SCREEN_ACTIONS } from '../chrome/menuModel';
import { StudioError, noLook, noMedia, noTerminal, type Api } from '../lib/api';
import { browserSettings } from '../lib/settings';
import { tauriViewFixture } from '../lib/tauriFixture';
import type {
	ConditionCheck,
	Flow,
	FlowCompare,
	FlowView,
	FlowWalk,
	Layout,
	Preview,
	ProjectSummary,
	Scenario,
	TemplateRequest,
} from '../lib/types';
import { startApp, type App } from '../app/startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const flow: Flow = {
	version: 1,
	id: 'install',
	start: 'welcome',
	steps: [
		{ id: 'welcome', type: 'page', layout: 'welcome', next: 'pick' },
		{
			id: 'pick',
			type: 'branch',
			branches: [{ when: "'extras' in components", next: 'extras' }],
			next: 'copy',
		},
		{ id: 'extras', type: 'page', layout: 'welcome', when: 'state.x ==', next: 'copy' },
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
		children: [{ kind: 'text', props: { text: 'Hello' } }],
	},
};
const summary = {
	root: '/p',
	id: 'p',
	name: 'P',
	publisher: 'x',
	version: '1.0.0',
	default_theme: null,
	targets: [
		{
			full_id: 'linux-x86_64:tui',
			id: 'linux-x86_64',
			renderer: 'tui',
			theme: null,
			outputs: [],
			components: [],
		},
	],
	components: [],
	themes: [],
	flows: [{ id: 'install', steps: 5, errors: 1 }],
	layouts: ['welcome'],
	scripts: [],
} as unknown as ProjectSummary;
const preview = {
	target: 'linux-x86_64:tui',
	renderer: 'tui',
	theme: null,
	plan: { ops: [] },
	problems: [],
	steps: [
		{
			id: 'welcome',
			kind: 'page',
			layout: 'welcome',
			skipped: false,
			layout_tree: layout.root,
			state: {},
		},
		{
			id: 'extras',
			kind: 'page',
			layout: 'welcome',
			skipped: true,
			layout_tree: layout.root,
			state: {},
		},
		{ id: 'copy', kind: 'commit', skipped: false, state: {} },
	],
	vars: {},
} as unknown as Preview;

const rows = [
	{ id: 'welcome', depth: 0, reachable: true },
	{ id: 'pick', depth: 0, reachable: true },
	{ id: 'extras', depth: 1, reachable: true, via: "'extras' in components" },
	{ id: 'copy', depth: 0, reachable: true },
	{ id: 'done', depth: 0, reachable: true },
];
const view: FlowView = {
	flow,
	rows,
	errors: [
		{
			severity: 'error',
			scope: 'flow:install',
			step: 'extras',
			message: '`state.x ==`: unexpected end of expression',
		},
	],
};

/** What the engine answers for the sample flow: `extras` is skipped, and `pick` goes by the answer. */
function walkOf(scenario: Scenario): FlowWalk {
	const yes = scenario.state['extras.wanted'] === 'true';
	return {
		flow: 'install',
		scenario: { ...scenario, components: [] },
		system: { installed: 'false', os: 'linux' },
		problems: [],
		steps: [
			{
				id: 'welcome',
				kind: 'page',
				taken: true,
				number: 1,
				screen: 'welcome',
				screen_missing: false,
			},
			{
				id: 'pick',
				kind: 'branch',
				taken: true,
				number: 2,
				screen_missing: false,
				branch_taken: yes ? { when: 'state.extras.wanted', next: 'extras' } : { next: 'copy' },
			},
			{
				id: 'extras',
				kind: 'page',
				taken: yes,
				...(yes ? { number: 3 } : { skipped_because: 'state.x ==' }),
				screen: 'welcome',
				screen_missing: false,
			},
			{ id: 'copy', kind: 'commit', taken: true, number: yes ? 4 : 3, screen_missing: false },
		],
	};
}
const comparison: FlowCompare = {
	flow: 'install',
	steps: ['welcome', 'extras'],
	targets: [
		{
			target: 'linux-x86_64:tui',
			cells: [{ status: 'shown' }, { status: 'skipped', why: 'state.x ==' }],
		},
	],
};

function fake() {
	const calls = {
		moves: [] as [string, string, boolean][],
		applied: [] as TemplateRequest[],
		saved: [] as Flow[],
		checks: [] as string[],
		opened: [] as string[],
		walks: [] as Scenario[],
	};
	const api = {
		openProject: async () => summary,
		projectSummary: async () => summary,
		listTargets: async () => summary.targets,
		listLayouts: async () => [],
		listBinds: async () => [],
		getNodeSchema: async () => NODE_SCHEMA,
		getFlow: async () => view,
		setFlow: async (_id: string, next: Flow) => {
			calls.saved.push(next);
			return { ...view, flow: next };
		},
		getLayout: async (id: string) => {
			calls.opened.push(id);
			return layout;
		},
		setLayout: async (_id: string, next: Layout) => next,
		readScript: async () => '',
		writeScript: async () => undefined,
		testScript: async () => ({}),
		checkScriptSyntax: async () => [],
		runPreview: async () => preview,
		getPreview: async () => null,
		...noTerminal,
		...noLook,
		...noMedia,
		moveStep: async (_f: string, step: string, anchor: string, after: boolean) => {
			calls.moves.push([step, anchor, after]);
			if (step === 'copy')
				throw new StudioError('invalid_input', 'the commit step `copy` keeps its place');
			return view;
		},
		checkCondition: async (text: string): Promise<ConditionCheck> => {
			calls.checks.push(text);
			const completions = [
				{
					text: 'state.licence.accepted',
					group: 'state',
					detail: 'Whether the licence was accepted.',
				},
				{ text: 'system.installed', group: 'system', detail: 'Whether the product is installed.' },
			];
			return text.endsWith('==')
				? {
						ok: false,
						message: 'unexpected end of expression',
						span: { start: 8, end: 10 },
						unknown_components: [],
						completions,
					}
				: { ok: true, unknown_components: [], completions };
		},
		listPageTemplates: async () => [
			{
				kind: 'page',
				id: 'licence',
				version: 1,
				name: 'Licence',
				description: 'The licence text',
				renderers: [],
				params: [],
			},
			{
				kind: 'page',
				id: 'readme',
				version: 1,
				name: 'Read me',
				description: 'Notes',
				renderers: [],
				params: [],
			},
		],
		planPage: async (request: TemplateRequest) => {
			if (request.at === 'extras')
				throw new StudioError('invalid_input', 'nothing can follow the finish step');
			return {
				kind: 'page',
				id: request.id,
				writes: [
					{ path: 'flows/install.flow.json', bytes: 10, replaces: true },
					{ path: `layouts/${request.id}.layout.json`, bytes: 10, replaces: false },
				],
				renamed: [],
				made: request.id,
				flow: 'install',
			};
		},
		addPage: async (request: TemplateRequest) => {
			calls.applied.push(request);
			return {
				kind: 'page',
				id: request.id,
				writes: [],
				renamed: [],
				made: request.id,
				flow: 'install',
			};
		},
		walkFlow: async (_flow: string, scenario: Scenario) => {
			calls.walks.push(scenario);
			return walkOf(scenario);
		},
		compareFlowTargets: async () => comparison,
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
	return { api, calls };
}

async function boot(flowView?: 'steps') {
	const f = fake();
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	if (flowView) await chrome.updateSettings({ flowView });
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api: f.api });
	});
	await act(async () => {
		await app.dispatch(SCREEN_ACTIONS.flow);
	});
	return { ...f, chrome, root };
}

const button = (root: HTMLElement, name: string) =>
	[...root.querySelectorAll('button')].find((b) => b.textContent === name)!;
const tick = () => act(async () => new Promise((r) => setTimeout(r, 250)));

// The condition box checks a moment after the last key (120 ms); let that finish before the
// environment goes away, or the late timer updates a tree with no window left.
afterAll(async () => {
	await act(async () => {
		await new Promise((resolve) => setTimeout(resolve, 200));
	});
});

afterEach(() => {
	document.body.replaceChildren();
});

describe('the Steps list', () => {
	it('starts on the graph, switches to the list and remembers it in the settings', async () => {
		const { root, chrome } = await boot();
		expect(root.querySelector('svg[role="group"]')).not.toBeNull();
		expect(root.querySelector('ol[aria-label^="Steps of"]')).toBeNull();
		await act(async () => button(root, 'Steps').click());
		expect(
			root.querySelector('ol[aria-label="Steps of install, in the order they run"]'),
		).not.toBeNull();
		expect(chrome.get().settings.flowView).toBe('steps');
	});

	it('lists steps in walk order with the branch nested, its condition and the problem on its step', async () => {
		const { root } = await boot('steps');
		const items = [...root.querySelectorAll('ol[aria-label^="Steps of"] > li')];
		expect(items.map((li) => li.getAttribute('aria-label'))).toEqual([
			'page step welcome',
			'branch step pick',
			'page step extras',
			'commit step copy',
			'finish step done',
		]);
		const extras = items[2]!;
		expect(extras.textContent).toContain("'extras' in components");
		expect(extras.textContent).toContain('unexpected end of expression');
		expect(items[0]!.textContent).not.toContain('unexpected');
	});

	it('moves a step with Alt+Down and says why when the backend refuses', async () => {
		const { root, calls } = await boot('steps');
		const rowOf = (name: string) => root.querySelector<HTMLElement>(`li[aria-label="${name}"]`)!;
		await act(async () => {
			rowOf('page step welcome').dispatchEvent(
				new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }),
			);
		});
		expect(calls.moves).toEqual([['welcome', 'pick', true]]);
		await act(async () => {
			rowOf('commit step copy').dispatchEvent(
				new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true }),
			);
		});
		expect(calls.moves.at(-1)).toEqual(['copy', 'extras', false]);
		expect(root.querySelector('[role="status"]')?.textContent).toContain('keeps its place');
	});

	it('moves a step dropped on another, after it when dragged downwards', async () => {
		const { root, calls } = await boot('steps');
		const rowOf = (name: string) => root.querySelector<HTMLElement>(`li[aria-label="${name}"]`)!;
		const data: Record<string, string> = {};
		const transfer = {
			effectAllowed: '',
			setData: (k: string, v: string) => (data[k] = v),
			getData: (k: string) => data[k] ?? '',
		};
		const fire = (el: HTMLElement, type: string) => {
			const e = new Event(type, { bubbles: true, cancelable: true });
			Object.assign(e, { dataTransfer: transfer });
			el.dispatchEvent(e);
		};
		await act(async () => {
			fire(rowOf('page step welcome'), 'dragstart');
			fire(rowOf('commit step copy'), 'dragover');
			fire(rowOf('commit step copy'), 'drop');
		});
		expect(calls.moves).toEqual([['welcome', 'copy', true]]);
	});
});

describe('the condition box', () => {
	it('marks the span the backend gives, offers completions and saves on leaving', async () => {
		const { root, calls } = await boot();
		await act(async () => {
			root
				.querySelector<SVGGElement>('g[aria-label="page step extras"]')!
				.dispatchEvent(new MouseEvent('click', { bubbles: true }));
		});
		await tick();
		const box = root.querySelector<HTMLInputElement>('input[role="combobox"]')!;
		expect(box.value).toBe('state.x ==');
		expect(box.getAttribute('aria-invalid')).toBe('true');
		expect(root.querySelector('mark')?.textContent).toBe('==');
		expect(root.textContent).toContain('unexpected end of expression');

		await act(async () => {
			box.focus();
			const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
			set.call(box, 'sys');
			box.setSelectionRange(3, 3);
			box.dispatchEvent(new Event('input', { bubbles: true }));
		});
		expect(root.querySelector('[role="option"]')?.textContent).toContain('system.installed');
		await act(async () => {
			box.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
		});
		await act(async () => {
			box.dispatchEvent(
				new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }),
			);
		});
		expect(box.value).toBe('system.installed');
		await act(async () => box.blur());
		expect(calls.saved.at(-1)?.steps.find((s) => s.id === 'extras')?.when).toBe('system.installed');
	});
});

describe('Add page', () => {
	it('lists the page templates, shows what would be written and adds one after the chosen step', async () => {
		const { root, calls } = await boot();
		await act(async () => button(root, 'Add page…').click());
		await tick();
		expect(root.textContent).toContain('The licence text');
		expect(root.textContent).toContain('layouts/licence.layout.json');
		expect(root.textContent).toContain('replaces the file');
		const after = [...root.querySelectorAll('select')].find((s) =>
			s.textContent?.includes('before the commit step'),
		)!;
		await act(async () => {
			const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!;
			set.call(after, 'welcome');
			after.dispatchEvent(new Event('change', { bubbles: true }));
		});
		await tick();
		await act(async () => button(root, 'Add page').click());
		expect(calls.applied).toEqual([
			{ kind: 'page', id: 'licence', params: {}, flow: 'install', at: 'welcome' },
		]);
		expect(root.textContent).not.toContain('Add a page from a template');
	});

	it('shows the backend reason when a page cannot go there and disables Add', async () => {
		const { root } = await boot();
		await act(async () => button(root, 'Add page…').click());
		await tick();
		const after = [...root.querySelectorAll('select')].find((s) =>
			s.textContent?.includes('before the commit step'),
		)!;
		await act(async () => {
			const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!;
			set.call(after, 'extras');
			after.dispatchEvent(new Event('change', { bubbles: true }));
		});
		await tick();
		expect(root.querySelector('[role="alert"]')?.textContent).toContain(
			'nothing can follow the finish step',
		);
		expect(button(root, 'Add page').disabled).toBe(true);
	});
});

describe('the filmstrip', () => {
	it('draws each page the target shows and opens its layout', async () => {
		const { root, calls } = await boot();
		await tick();
		const frames = [
			...root.querySelectorAll('ol[aria-label^="Pages of the install flow"] [role="button"]'),
		];
		// `extras` is skipped for the walk-through's scenario, so the strip leaves its page out.
		expect(frames.map((b) => b.getAttribute('aria-label'))).toEqual([
			'Open the layout welcome of step welcome',
		]);
		await act(async () => (frames[0] as HTMLElement).click());
		expect(calls.opened).toContain('welcome');
		expect(root.querySelector('main h1')?.textContent).toBe('Layouts');
	});
});

describe('the walk-through', () => {
	it("shows the engine's path: numbered steps, why one is skipped and which way the branch went", async () => {
		const { root, calls } = await boot();
		await tick();
		expect(calls.walks.at(-1)).toMatchObject({ target: 'linux-x86_64:tui', state: {} });
		const path = root.querySelector(
			'ol[aria-label="Path of the install flow on linux-x86_64:tui"]',
		)!;
		const items = [...path.querySelectorAll(':scope > li')];
		expect(items[0]!.textContent).toContain('1');
		expect(items[1]!.textContent).toContain('no condition held, so it went on to copy');
		expect(items[2]!.textContent).toContain('skipped: state.x == is false');
		expect(items[2]!.textContent).toContain('–');
	});

	it('walks again with an answer the person adds, and says which condition then decided', async () => {
		const { root, calls } = await boot();
		await tick();
		const input = (label: string) =>
			root.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
		const type = (el: HTMLInputElement, value: string) => {
			const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
			set.call(el, value);
			el.dispatchEvent(new Event('input', { bubbles: true }));
		};
		await act(async () => type(input('Name, such as update.available'), 'extras.wanted'));
		await act(async () => type(input('Value'), 'true'));
		await act(async () => button(root, 'Add answer').click());
		await tick();
		expect(calls.walks.at(-1)!.state).toEqual({ 'extras.wanted': 'true' });
		expect(root.textContent).toContain('went to extras because state.extras.wanted');
		await act(async () => button(root, 'Back to the defaults').click());
		await tick();
		expect(calls.walks.at(-1)!.state).toEqual({});
	});

	it('compares the targets in a table and keeps only the walked pages in the strip', async () => {
		const { root } = await boot();
		await tick();
		await act(async () => button(root, 'Compare targets').click());
		await tick();
		const table = root.querySelector(
			'table[aria-label="Each step of the install flow on every target"]',
		)!;
		expect(table.textContent).toContain('linux-x86_64:tui');
		const cells = [...table.querySelectorAll('tbody td')].map((td) => td.textContent);
		expect(cells).toEqual(['shown', 'skipped']);
		// `extras` is skipped for the walk, so its page is not in the strip.
		const strip = root.querySelector('ol[aria-label^="Pages of the install flow"]')!;
		expect(strip.textContent).toContain('welcome');
		expect(strip.textContent).not.toContain('extras');
	});
});
