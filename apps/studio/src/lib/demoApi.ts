// An in-browser stand-in for the backend, built from an example project, for development.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { fakeRuntime } from './fakeRuntime';
import { lex } from '../editor/luaLex';
import { resolveForRenderer } from './layoutEdit';
import { composeScreen } from '@liminal-hq/installer-renderer';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';
import type { Api } from './api';
import { noAuthoring, type AuthoringApi } from './authoringApi';
import { demoBuilds, demoTargets } from './demoBuild';
import {
	demoApplyPage,
	demoCheckCondition,
	demoFlowProblems,
	demoMoveStep,
	demoPageTemplates,
	demoRows,
} from './demoFlow';
import { demoInsertNode, demoListBinds, demoListLayouts, demoMoveNode } from './demoLayouts';
import {
	demoArtPresets,
	demoCheckProp,
	demoPickableFiles,
	demoPlaceholders,
	demoSwatches,
} from './demoInspector';
import { demoAuthoring, type DemoAuthoring } from './demoAuthoring';
import { demoInstallTree } from './demoInstallTree';
import { demoMedia } from './demoMedia';
import { demoProduct } from './demoProduct';
import { demoThemes, type DemoAsset, type DemoThemeState, type DemoThemes } from './demoThemes';
import { MEDIA_DOC } from './media';
import { demoTauri } from './demoTauri';
import { demoLook } from './demoLook';
import { demoTerminal } from './demoTerminal';
import { demoCompareFlowTargets, demoWalkFlow } from './demoWalk';
import type {
	ChangeEvent,
	PreviewEvent,
	ConditionCompletion,
	DocKey,
	Flow,
	HistoryEntry,
	Layout,
	Preview,
	Problem,
	ProjectSummary,
	ScriptDiagnostic,
	ScriptReport,
	Source,
	TargetInfo,
} from './types';

const files = import.meta.glob(
	'../../../../examples/lt-fizz/installer/{*.toml,flows/*.json,layouts/*.json,themes/*/layouts/*.json,themes/*/theme.toml,themes/*/assets/*,scripts/*.lua}',
	{
		query: '?raw',
		import: 'default',
		eager: true,
	},
) as Record<string, string>;

const byName = (suffix: string) => Object.entries(files).filter(([k]) => k.includes(suffix));
const stem = (path: string) =>
	path
		.split('/')
		.pop()!
		.replace(/\.(flow|layout)\.json$/, '');
/** A layout's id: the file stem, with a theme's own layouts prefixed `theme/`. */
const layoutId = (path: string) => {
	const theme = /\/themes\/([^/]+)\/layouts\//.exec(path)?.[1];
	return theme ? `${theme}/${stem(path)}` : stem(path);
};

/** Reads `[[name]]` tables of `key = value` lines; enough for the example manifests. */
function tables(text: string, name: string): Record<string, string>[] {
	const out: Record<string, string>[] = [];
	let current: Record<string, string> | null = null;
	for (const line of text.split('\n')) {
		const t = line.trim();
		if (t.startsWith('[[')) current = t === `[[${name}]]` ? (out[out.push({}) - 1] ?? null) : null;
		else if (t.startsWith('[')) current = null;
		else if (current && t.includes('=')) {
			const i = t.indexOf('=');
			current[t.slice(0, i).trim()] = t.slice(i + 1).trim();
		}
	}
	return out;
}

const unquote = (s: string | undefined) => (s ?? '').replace(/^"|"$/g, '');
const list = (s: string | undefined) => [...(s ?? '').matchAll(/"([^"]*)"/g)].map((m) => m[1]!);

/** The example's themes: each `theme.toml` and the files in its `assets/` folder. */
function exampleThemes(): Record<string, DemoThemeState> {
	const out: Record<string, DemoThemeState> = {};
	for (const [path, raw] of Object.entries(files)) {
		const m = /\/themes\/([^/]+)\/(theme\.toml|assets\/[^/]+)$/.exec(path);
		if (!m) continue;
		const theme = (out[m[1]!] ??= { toml: '', assets: [] });
		if (m[2] === 'theme.toml') theme.toml = raw;
		else {
			const asset: DemoAsset = {
				name: m[2]!,
				size: new TextEncoder().encode(raw).length,
				url: m[2]!.endsWith('.svg') ? `data:image/svg+xml;utf8,${encodeURIComponent(raw)}` : '',
			};
			theme.assets.push(asset);
		}
	}
	return out;
}

type Doc = DocKey;
const isThemeDoc = (d: Doc) => d.type === 'theme' || d.type === 'themetoml' || d.type === 'asset';
const isMedia = (d: Doc): d is { type: 'media' } => d.type === 'media';
interface Entry extends HistoryEntry {
	before: string | undefined;
	after: string | undefined;
}

/** The fields a demo `detect` sets: `page.fields.name = 'text'` and `page.fields.name = 5` lines. */
function demoDetectFields(source: string): Record<string, unknown> {
	const fields: Record<string, unknown> = {};
	for (const m of source.matchAll(/page\.fields\.(\w+)\s*=\s*(?:'([^']*)'|(\d+))/g)) {
		fields[m[1]!] = m[2] ?? Number(m[3]);
	}
	return fields;
}

/**
 * The browser demo's backend. `fresh` starts it as a new project is: everything is staged but the game's program for two
 * targets, so the Overview's guided card has two files to ask for.
 */
export function demoApi(options: { fresh?: boolean } = {}): Api {
	const flows = new Map<string, Flow>(
		byName('/flows/').map(([k, v]) => [stem(k), JSON.parse(v) as Flow]),
	);
	const layouts = new Map<string, Layout>(
		byName('/layouts/').map(([k, v]) => [
			layoutId(k),
			{ ...(JSON.parse(v) as Layout), id: layoutId(k) },
		]),
	);
	const scripts = new Map<string, string>(
		byName('/scripts/').map(([k, v]) => [`scripts/${k.split('/').pop()}`, v]),
	);
	const installer = byName('installer.toml')[0]?.[1] ?? '';
	const components = byName('components.toml')[0]?.[1] ?? '';
	const listeners = new Set<(e: ChangeEvent) => void>();
	const componentIds = () => componentsDemo.list().map((c) => c.id);
	const flowView = (flow: Flow) => ({
		flow,
		errors: demoFlowProblems(flow, componentIds()),
		// The demo's stand-in for the backend's choice: the first layout no step of any flow uses.
		new_page_layout: [...layouts.keys()].find(
			(id) => ![...flows.values()].some((f) => f.steps.some((x) => x.layout === id)),
		),
		rows: demoRows(flow),
	});
	/** What a person could type in a condition: the demo's stand-in for the backend's list. */
	const completions = (): ConditionCompletion[] => [
		...['id', 'renderer', 'os', 'arch'].map((f) => ({
			text: `target.${f}`,
			group: 'target',
			detail: `The target's ${f}.`,
		})),
		...componentsDemo.list().map((c) => ({
			text: `'${c.id}' in components`,
			group: 'component',
			detail: c.name,
		})),
		...['checklist', 'radio', 'field', 'path']
			.flatMap((kind) => demoListBinds(layouts, kind))
			.filter((b, i, all) => all.findIndex((x) => x.bind === b.bind) === i)
			.map((b) => ({ text: `state.${b.bind}`, group: 'state', detail: b.description })),
		...['os', 'arch', 'free_space', 'installed'].map((f) => ({
			text: `system.${f}`,
			group: 'system',
			detail: `The ${f.replace('_', ' ')} of the machine.`,
		})),
	];
	let entries: Entry[] = [];
	let cursor = 0;
	let preview: Preview | null = null;
	// The browser demo stands in for the backend's rerun after an edit (D166): the same wait, the same events.
	let liveTarget: string | null = null;
	let liveTimer: ReturnType<typeof setTimeout> | undefined;
	const previewListeners = new Set<(e: PreviewEvent) => void>();

	const tauri = demoTauri();
	const media = demoMedia();
	let themesDemo!: DemoThemes;
	let componentsDemo!: DemoAuthoring;
	const read = (d: Doc): string | undefined =>
		isThemeDoc(d)
			? themesDemo.snapshot()
			: isMedia(d)
				? media.snapshot()
				: d.type === 'installer'
					? authoring.snapshot()
					: d.type === 'icon'
						? product.snapshot()
						: d.type === 'components'
							? componentsDemo.snapshot()
							: d.type === 'tauri'
								? tauri.snapshot()
								: d.type === 'flow'
									? json(flows.get(d.id))
									: d.type === 'layout'
										? json(layouts.get(d.id))
										: scripts.get(d.id);
	const json = (v: unknown) => (v === undefined ? undefined : JSON.stringify(v));
	const write = (d: Doc, text: string | undefined) => {
		if (isThemeDoc(d)) themesDemo.restore(text);
		else if (isMedia(d)) media.restore(text);
		else if (d.type === 'installer') authoring.restore(text);
		else if (d.type === 'icon') product.restore(text);
		else if (d.type === 'components') componentsDemo.restore(text);
		else if (d.type === 'tauri') tauri.restore(text);
		else if (d.type === 'script')
			text === undefined ? scripts.delete(d.id) : scripts.set(d.id, text);
		else {
			const map = (d.type === 'flow' ? flows : layouts) as Map<string, unknown>;
			text === undefined ? map.delete(d.id) : map.set(d.id, JSON.parse(text));
		}
	};
	const view = () => ({
		entries: entries.map((e, i) => ({ ...e, index: i, applied: i < cursor })),
		can_undo: cursor > 0,
		can_redo: cursor < entries.length,
	});
	const emit = (kind: ChangeEvent['kind'], doc: Doc | undefined, label: string, source: Source) => {
		const target = liveTarget;
		listeners.forEach((l) =>
			l({
				kind,
				doc: doc ?? null,
				label,
				source,
				can_undo: cursor > 0,
				can_redo: cursor < entries.length,
				...(target ? { preview_rerun: target } : {}),
			}),
		);
		clearTimeout(liveTimer);
		if (target)
			liveTimer = setTimeout(() => {
				const run = () => api.runPreview(target);
				void run().then(
					(done) => previewListeners.forEach((l) => l({ target, outcome: 'done', preview: done })),
					(e) =>
						previewListeners.forEach((l) =>
							l({
								target,
								outcome: 'failed',
								error: { kind: 'backend', message: e instanceof Error ? e.message : String(e) },
							}),
						),
				);
			}, 300);
	};
	const edit = (doc: Doc, after: string, label: string, before: string | undefined = read(doc)) => {
		if (before === after) return;
		write(doc, after);
		entries = [
			...entries.slice(0, cursor),
			{ index: 0, label, source: 'ui', doc, applied: true, before, after },
		];
		cursor = entries.length;
		preview = null;
		emit('edit', doc, label, 'ui');
	};
	const authoring = demoTargets(
		{
			targets: tables(installer, 'target').map((x) => ({
				id: unquote(x.id),
				renderer: unquote(x.renderer),
				...(unquote(x.theme) ? { theme: unquote(x.theme) } : {}),
				outputs: list(x.outputs),
			})),
			components: tables(components, 'component').map((c) => ({
				id: unquote(c.id),
				targets: list(c.targets),
			})),
		},
		(label, before) => edit({ type: 'installer' }, authoring.snapshot(), label, before),
	);
	// The product's fields and icons are one document in the demo's history, as the installer text and the icon files are in Rust's.
	const product = demoProduct(
		{
			installer,
			targets: () =>
				authoring.views().map((v) => ({
					full_id: v.full_id,
					id: v.target.id,
					renderer: v.target.renderer,
				})),
		},
		(label, before) => edit({ type: 'icon', id: 'product' }, product.snapshot(), label, before),
	);
	const { snapshot: _snapshot, restore: _restore, ...productCalls } = product;
	const step = (dir: -1 | 1) => {
		const entry = dir < 0 ? entries[cursor - 1] : entries[cursor];
		if (!entry) throw new Error(`nothing to ${dir < 0 ? 'undo' : 'redo'}`);
		write(entry.doc, dir < 0 ? entry.before : entry.after);
		cursor += dir;
		preview = null;
		emit(dir < 0 ? 'undo' : 'redo', entry.doc, entry.label, 'ui');
		return view();
	};

	const targets = (): TargetInfo[] =>
		authoring.views().map((v) => ({
			full_id: v.full_id,
			id: v.target.id,
			renderer: v.target.renderer,
			theme: v.target.theme ?? themesDemo.themeFor(v.full_id) ?? 'fizz-win95',
			outputs: v.target.outputs,
			components: v.components,
		}));
	const summary = (): ProjectSummary => ({
		root: 'examples/lt-fizz/installer (demo)',
		id: 'hq.liminal.lt-fizz',
		name: 'Lieutenant Fizz — Episode One',
		publisher: 'Liminal HQ',
		version: 'from git-tag',
		default_theme: themesDemo.defaultTheme(),
		targets: targets(),
		components: componentsDemo.list().map((c) => ({
			id: c.id,
			name: c.name,
			required: c.required,
			default: c.default,
			targets: authoring.componentTargets(c.id),
			files: c.files.length,
			system_folders: (['windows', 'system'] as const).filter((name) =>
				c.files.some((f) => f.to.startsWith(`{${name}}`)),
			),
		})),
		themes: themesDemo.infos(),
		flows: [...flows.values()].map((f) => ({
			id: f.id,
			steps: f.steps.length,
			errors: demoFlowProblems(f, componentIds()).length,
		})),
		layouts: [...layouts.keys()],
		scripts: [...scripts.keys()],
	});
	themesDemo = demoThemes({
		themes: exampleThemes(),
		targets,
		layoutIds: () => [...layouts.keys()],
		defaultTheme: 'fizz-win95',
	});
	componentsDemo = demoAuthoring({
		fresh: options.fresh,
		componentsToml: components,
		targets,
		references: (id) =>
			[...flows.values()].flatMap((f) =>
				f.steps
					.filter((s) => s.when?.includes(`'${id}' in components`))
					.map((s) => ({
						kind: 'condition',
						flow: f.id,
						step: s.id,
						text: s.when ?? '',
					})),
			),
		mediaWithExclude: (id) =>
			media
				.list()
				.filter((m) => m.exclude.includes(id))
				.map((m) => m.id),
	});
	componentsDemo.onFiles = (label) => emit('files', undefined, label, 'ui');
	componentsDemo.onEdit = (label, before) =>
		edit({ type: 'components' }, componentsDemo.snapshot(), label, before);
	/** Runs a change to the themes as one undoable entry. */
	const themeChange = async <T>(doc: Doc, label: string, action: () => Promise<T>): Promise<T> => {
		const before = themesDemo.snapshot();
		const result = await action();
		edit(doc, themesDemo.snapshot(), label, before);
		return result;
	};
	const report = (path: string, source: string, target?: string): ScriptReport => {
		const hooks = [
			['detect', 'A page opens'],
			['validate', 'Before Next'],
			['on_commit', 'Plan is built'],
			['on_uninstall', 'Uninstall plan is built'],
		].map(([name, when]) => ({
			name: name!,
			when: when!,
			present: source.includes(`function ${name}(`),
		}));
		const header = source
			.split('\n')
			.filter((l) => /^\s*--/.test(l))
			.flatMap((l) => (/capabilities:(.*)$/.exec(l)?.[1] ?? '').split(/[,\s]+/).filter(Boolean));
		const capabilities = [...new Set(header.map((c) => `li.${c.split('.')[0]}`))].sort();
		const diagnostics: Problem[] = hooks.some((h) => h.present)
			? []
			: [{ severity: 'error', scope: `script:${path}`, message: 'the script defines no hook' }];
		const present = hooks.filter((h) => h.present);
		return {
			ok: diagnostics.length === 0,
			hooks,
			capabilities,
			diagnostics,
			output: present.map((h) => `${h.name}: ok (demo run)`),
			target: target ?? null,
			tests: present.map((h) => ({
				hook: h.name,
				ok: true,
				summary: 'ok (demo run)',
				lines: target ? [`sample: ${target}`] : [],
				// The demo reads plain `page.fields.name = 'text'` or number assignments; Rust runs the script.
				...(h.name === 'detect' ? { fields: demoDetectFields(source) } : {}),
			})),
		};
	};

	/** The authoring calls without the demo's own bookkeeping methods. */
	const componentsCalls = (): AuthoringApi => {
		const {
			list: _list,
			snapshot: _snapshot,
			restore: _restore,
			onEdit: _onEdit,
			...calls
		} = componentsDemo;
		return calls;
	};

	const api: Api = {
		openProject: async () => summary(),
		projectSummary: async () => summary(),
		listTargets: async () => targets(),
		listLayouts: async (flow) => demoListLayouts(layouts, flows, flow),
		listBinds: async (kind) => demoListBinds(layouts, kind),
		// The demo reads the flows it holds, as the backend reads the project's.
		getScriptStep: async (script) => {
			for (const [flowId, flow] of flows) {
				for (const step of flow.steps) {
					const [file = '', hook = ''] = (step.on_enter ?? '').split('#');
					if (file === script) return { flow: flowId, step: step.id, hook };
				}
			}
			return null;
		},
		// The demo has no backend, so it serves the schema the bindings test generates from Rust.
		getNodeSchema: async () => NODE_SCHEMA,
		listPickableFiles: async (kind) => demoPickableFiles(kind),
		listArtPresets: async () => demoArtPresets(),
		listSwatches: async (renderer) => demoSwatches(renderer),
		listPlaceholders: async () => demoPlaceholders(),
		checkProp: async (kind, name, value, renderer) => demoCheckProp(kind, name, value, renderer),
		getFlow: async (id) => {
			const flow = flows.get(id);
			if (!flow) throw new Error(`flow "${id}" not found`);
			return flowView(flow);
		},
		setFlow: async (id, flow, label) => {
			edit({ type: 'flow', id }, JSON.stringify(flow), label);
			return flowView(flow);
		},
		moveStep: async (id, step, anchor, after, label) => {
			const flow = flows.get(id);
			if (!flow) throw new Error(`flow "${id}" not found`);
			const moved = demoMoveStep(flow, step, anchor, after);
			edit({ type: 'flow', id }, JSON.stringify(moved), label);
			return flowView(moved);
		},
		checkCondition: async (text) => demoCheckCondition(text, componentIds(), completions()),
		walkFlow: async (flow, scenario) => demoWalkFlow(flow, scenario),
		compareFlowTargets: async (flow) => demoCompareFlowTargets(flow),
		listPageTemplates: async () => demoPageTemplates(),
		planPage: async (request) => {
			const flow = flows.get(request.flow ?? 'install');
			if (!flow) throw new Error('flow not found');
			return demoApplyPage(flow, request, (id) => layouts.has(id)).plan;
		},
		addPage: async (request, label) => {
			const id = request.flow ?? 'install';
			const flow = flows.get(id);
			if (!flow) throw new Error('flow not found');
			const done = demoApplyPage(flow, request, (x) => layouts.has(x));
			const name = label ?? `Add page ${request.id}`;
			for (const l of done.layouts) edit({ type: 'layout', id: l.id }, JSON.stringify(l), name);
			edit({ type: 'flow', id }, JSON.stringify(done.flow), name);
			return done.plan;
		},
		getLayout: async (id, renderer) => {
			const l = layouts.get(id);
			if (!l) throw new Error(`layout "${id}" not found`);
			return renderer ? { ...l, root: resolveForRenderer(l.root, renderer) } : l;
		},
		setLayout: async (id, layout, label) => {
			edit({ type: 'layout', id }, JSON.stringify(layout), label);
			return layout;
		},
		moveNode: async (id, path, target, placement, label) => {
			const layout = layouts.get(id);
			if (!layout) throw new Error(`layout "${id}" not found`);
			const done = demoMoveNode(NODE_SCHEMA, layout, path, target, placement);
			edit({ type: 'layout', id }, JSON.stringify(done.layout), label);
			return done;
		},
		insertNode: async (id, target, placement, nodes, label) => {
			const layout = layouts.get(id);
			if (!layout) throw new Error(`layout "${id}" not found`);
			const done = demoInsertNode(NODE_SCHEMA, layout, target, placement, nodes);
			edit({ type: 'layout', id }, JSON.stringify(done.layout), label);
			return done;
		},
		readScript: async (path) => {
			const s = scripts.get(path);
			if (s === undefined) throw new Error(`script "${path}" not found`);
			return s;
		},
		writeScript: async (path, source, label) => edit({ type: 'script', id: path }, source, label),
		testScript: async (path, source, target) => {
			await new Promise((resolve) => setTimeout(resolve, 150));
			return report(path, source ?? scripts.get(path) ?? '', target);
		},
		checkScriptSyntax: async (source) => demoCheck(source),
		runPreview: async (target) => {
			liveTarget = target;
			const flow = flows.get('install')!;
			const [targetId = '', renderer = 'canvas'] = target.split(':');
			const info = targets().find((t) => t.full_id === target);
			const theme = info?.theme ?? 'fizz-win95';
			const comps = summary().components.filter(
				(c) => !c.targets.length || c.targets.includes(targetId),
			);
			const slug = 'LT-FIZZ';
			const winish = targetId.startsWith('dos') || targetId.startsWith('win');
			const vars: Record<string, string> = {
				'product.id': 'hq.liminal.lt-fizz',
				'product.name': 'Lieutenant Fizz — Episode One',
				'product.publisher': 'Liminal HQ',
				'product.version': '1.0.0',
				'target.id': targetId,
				'target.renderer': renderer,
				'install.path': winish ? `C:\\${slug}` : `~/.local/share/${slug.toLowerCase()}`,
				'install.size': '48 MB',
				'system.free_space': '12.4 GB',
				'system.free_space_after': '12.3 GB',
				'progress.file': winish ? 'C:\\LT-FIZZ\\SOUND\\SB16.DRV' : 'sound/SB16.DRV',
				'progress.percent': '55',
				'plan.summary': `${comps.length} components · 41 files · 48 MB`,
				'sound.detected': 'Sound Blaster',
				'validate.problems': '',
			};
			const state = {
				'components.selected': comps.map((c) => c.id),
				'licence.accepted': 'yes',
				'install.scope': 'user',
				'finish.launch': ['launch'],
				'sound.card': 'sbpro',
				'sound.port': '220',
				'sound.irq': '5',
				'sound.dma': '1',
				'sound.cards': [
					{ id: 'none', name: 'No sound' },
					{ id: 'speaker', name: 'PC speaker' },
					{ id: 'adlib', name: 'AdLib music card' },
					{ id: 'sbpro', name: 'Sound Blaster / Pro / 16' },
					{ id: 'gus', name: 'Gravis UltraSound' },
				],
			};
			const stageLayout = layouts.get(`${theme}/stage`);
			const steps = flow.steps.map((s) => {
				const skipped = Boolean(s.when && !s.when.includes(`'${renderer}'`));
				const layout = s.layout
					? (layouts.get(`${theme}/${s.layout}`) ?? layouts.get(s.layout))
					: undefined;
				return {
					id: s.id,
					kind: s.type,
					layout: s.layout ?? null,
					skipped,
					screenshot: null,
					layout_tree:
						layout && !skipped
							? composeScreen(
									stageLayout ? resolveForRenderer(stageLayout.root, renderer) : null,
									resolveForRenderer(layout.root, renderer),
									{ id: s.id, kind: s.type },
								).root
							: undefined,
					state,
				};
			});
			const next: Preview = {
				target,
				renderer,
				theme,
				product: {
					id: vars['product.id']!,
					name: vars['product.name']!,
					version: '1.0.0',
					publisher: 'Liminal HQ',
				},
				vars,
				plan: {
					ops: [
						{ op: 'mkdir', path: '{install}' },
						{ op: 'copy', from: 'dist/FIZZ.EXE', to: '{install}/FIZZ.EXE', sha256: null },
						{ op: 'receipt.write', path: '{install}/.liminal/receipt.json' },
					],
				},
				problems: [],
				steps,
			};
			preview = next;
			return next;
		},
		getPreview: async () => preview,
		// The renderer is Rust, so the browser demo draws a stand-in screen.
		...demoTerminal(),
		// Building is Rust's: the demo steps a made-up job so the Build panel can be looked at.
		...demoBuilds(() => authoring.views(), 'examples/lt-fizz (demo)'),
		// Editing targets is Rust's too: the demo keeps the rows in memory. Components and staging come from the components demo.
		...noAuthoring,
		...componentsCalls(),
		// Choosing a runtime is Rust's too: the demo keeps the choice and its settings in memory, over the same targets.
		...fakeRuntime({
			targets,
			themes: () => themesDemo.infos(),
			defaultTheme: () => themesDemo.defaultTheme(),
			outputsFor: (id, renderer) => authoring.outputsFor(id, renderer),
			addTarget: (target, label) => authoring.addTarget(target, label),
			updateTarget: (target, patch, label) => authoring.updateTarget(target, patch, label),
		}),
		...authoring,
		...productCalls,
		// The compiled look and the real render are made by Rust and the real runtimes; the demo has samples.
		...demoLook({
			choose: (target, name) => {
				const theme = targets().find((x) => x.full_id === target)?.theme ?? null;
				const own = (n: string) => (theme && layouts.has(`${theme}/${n}`) ? `${theme}/${n}` : null);
				const id = own(name) ?? name;
				const stage = name === 'stage' ? null : own('stage');
				return {
					id,
					...(stage ? { stage } : {}),
					...(id.includes('/') ? { theme: id.split('/')[0]! } : {}),
				};
			},
			layout: (id) => layouts.get(id),
			steps: () => flows.get('install')?.steps.map((x) => x.id) ?? [],
			revision: () => String(entries.length * 1000 + cursor),
			rendererOf: (target) => target.split(':')[1] ?? '',
		}),
		checkProject: async () => [
			...[...flows.values()].flatMap((f) => demoFlowProblems(f, componentIds())),
			// The usual demo project has files not staged and reports flow problems only, as it always has; a fresh one reports what is missing too.
			...(options.fresh ? (await componentsDemo.getComponents()).flatMap((v) => v.problems) : []),
		],
		history: async () => view(),
		undo: async () => step(-1),
		redo: async () => step(1),
		getInstallTree: async (target, components, against) =>
			demoInstallTree(target, components, against, media),
		listMedia: async () => media.list(),
		getMediaPlan: async (id, overrides) => media.plan(id, overrides),
		addMedia: async (kind, label) => {
			const before = media.snapshot();
			const added = media.add(kind);
			edit(MEDIA_DOC, media.snapshot(), label, before);
			return added;
		},
		setMedia: async (id, change, label) => {
			const before = media.snapshot();
			const next = media.set(id, change);
			edit(MEDIA_DOC, media.snapshot(), label, before);
			return next;
		},
		removeMedia: async (id, label) => {
			const before = media.snapshot();
			media.remove(id);
			edit(MEDIA_DOC, media.snapshot(), label, before);
		},
		pickReadme: async () => 'media/README.TXT',
		listThemes: () => themesDemo.listThemes(),
		getTheme: (id) => themesDemo.getTheme(id),
		updateTheme: (id, change, label) =>
			themeChange({ type: 'themetoml', id }, label, () =>
				themesDemo.updateTheme(id, change, label),
			),
		importAsset: (theme, source, name, label) =>
			themeChange({ type: 'asset', id: `themes/${theme}/${name ?? source}` }, label, () =>
				themesDemo.importAsset(theme, source, name, label),
			),
		removeAsset: (theme, name, label) =>
			themeChange({ type: 'asset', id: `themes/${theme}/${name}` }, label, () =>
				themesDemo.removeAsset(theme, name, label),
			),
		pickAsset: () => themesDemo.pickAsset(),
		listThemeTemplates: () => themesDemo.listThemeTemplates(),
		newTheme: (request, label) =>
			themeChange({ type: 'theme', id: request.id }, label, () =>
				themesDemo.newTheme(request, label),
			),
		assetUrl: (path, version) => themesDemo.assetUrl(path, version),
		getTauri: async () => tauri.view(),
		importTauri: async (_config, label) => {
			const before = tauri.snapshot();
			const result = tauri.importConfig();
			edit({ type: 'tauri' }, tauri.snapshot(), label, before);
			return result;
		},
		setTauriSettings: async (change, label) => {
			const before = tauri.snapshot();
			const next = tauri.set(change);
			edit({ type: 'tauri' }, tauri.snapshot(), label, before);
			return next;
		},
		mcpInfo: async () => null,
		mcpError: async () => null,
		onChange: async (handler) => {
			listeners.add(handler);
			return () => listeners.delete(handler);
		},
		pickProject: async () => null,
		pickTauriConfig: async () => 'src-tauri/tauri.conf.json',
		onPreview: async (handler) => {
			previewListeners.add(handler);
			return () => previewListeners.delete(handler);
		},
	};
	return api;
}

/**
 * A stand-in for the backend's check, for the browser demo only: it balances blocks and warns about modules used without
 * their capability. The desktop shell compiles the source with Lua and reports far more.
 */
export function demoCheck(source: string): ScriptDiagnostic[] {
	const found: ScriptDiagnostic[] = [];
	const lines = lex(source);
	const stack: { word: string; line: number; col: number }[] = [];
	const pairs: Record<string, string> = { ')': '(', ']': '[', '}': '{' };
	for (const [index, line] of lines.entries()) {
		if (line.startsInside) continue;
		for (const t of line.tokens) {
			const at = { line: index + 1, column: t.from + 1, end_line: index + 1, end_column: t.to + 1 };
			if (['function', 'if', 'do', 'repeat', '(', '[', '{'].includes(t.text))
				stack.push({ word: t.text, line: index + 1, col: t.from + 1 });
			else if (['end', 'until', ')', ']', '}'].includes(t.text)) {
				const top = stack[stack.length - 1];
				const wants = pairs[t.text];
				const ok =
					top &&
					(wants
						? top.word === wants
						: t.text === 'until'
							? top.word === 'repeat'
							: ['function', 'if', 'do'].includes(top.word));
				if (ok) stack.pop();
				else
					found.push({
						severity: 'error',
						code: 'syntax',
						message: `unexpected symbol near '${t.text}'`,
						...at,
					});
			}
		}
	}
	for (const open of stack) {
		const last = Math.max(lines.length - 1, 1);
		const closers: Record<string, string> = {
			repeat: "'until'",
			'(': "')'",
			'[': "']'",
			'{': "'}'",
		};
		const closer = closers[open.word] ?? "'end'";
		found.push({
			severity: 'error',
			code: 'syntax',
			message: `${closer} expected (to close '${open.word}' at line ${open.line}) near <eof>`,
			line: last,
			column: 1,
			end_line: last,
			end_column: (lines[last - 1]?.text.length ?? 0) + 2,
		});
	}
	if (found.length > 0) return found;
	const declared = new Set(
		source
			.split('\n')
			.filter((l) => /^\s*--/.test(l))
			.flatMap((l) => (/capabilities:(.*)$/.exec(l)?.[1] ?? '').split(/[,\s]+/).filter(Boolean)),
	);
	const need: Record<string, string> = {
		env: 'env',
		fs: 'fs.read',
		ui: 'ui',
		plan: 'plan',
		net: 'net',
	};
	const warned = new Set<string>();
	for (const [index, line] of lines.entries()) {
		if (line.startsInside) continue;
		line.tokens.forEach((t, i) => {
			const m = line.tokens[i + 2];
			if (
				t.text !== 'li' ||
				line.tokens[i + 1]?.text !== '.' ||
				!m ||
				!(m.text in need) ||
				warned.has(m.text)
			)
				return;
			const cap = need[m.text]!;
			if (declared.has(cap) || (cap === 'fs.read' && declared.has('fs.write'))) return;
			warned.add(m.text);
			found.push({
				severity: 'warning',
				code: 'undeclared-capability',
				message: `\`li.${m.text}\` needs the \`${cap}\` capability; add \`-- capabilities: ${cap}\` at the top of the file`,
				line: index + 1,
				column: t.from + 1,
				end_line: index + 1,
				end_column: m.to + 1,
			});
		});
	}
	return found;
}
