// Helpers for the Targets table and Build panel tests: the app over a fake backend whose builds the test moves by hand.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';
import { act } from 'react';
import { vi } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import type { DialogResult, DialogSpec } from '../chrome/dialogWindow';
import { noFlowEdit, noLook, noMedia, noTerminal, type Api } from '../lib/api';
import { noAuthoring } from '../lib/authoringApi';
import { demoTargets } from '../lib/demoBuild';
import { browserSettings } from '../lib/settings';
import { tauriViewFixture } from '../lib/tauriFixture';
import type {
	BuildPlan,
	BuildStatus,
	ChangeEvent,
	HistoryView,
	Problem,
	ProjectSummary,
	RuntimeKind,
	RuntimeStatus,
	TargetBuild,
} from '../lib/types';
import { startApp, type App } from './startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

export const THEMES = [
	{ id: 'fizz-dos', name: 'Fizz DOS', renderers: ['tui-retro'] },
	{ id: 'fizz-win95', name: 'Fizz Windows 95', renderers: ['win16', 'win32-classic'] },
	{ id: 'fizz-modern', name: 'Fizz modern', renderers: ['web'] },
];
const COMPONENTS = [
	{ id: 'game', name: 'The game', required: true },
	{ id: 'sound', name: 'Sound drivers', required: false },
	{ id: 'bonus', name: 'Bonus levels', required: false },
];

/** A build as the backend reports it; the fields a test does not name are those of a build that just started. */
export function status(over: Partial<BuildStatus> = {}): BuildStatus {
	return {
		job: 'job-1',
		kind: 'build',
		version: '1.0.0',
		state: 'running',
		current: 'dos-x86:tui-retro',
		phase: 'check',
		item: '',
		done: 0,
		log: [],
		results: [],
		...over,
	};
}

export const runtime = (kind: RuntimeKind, found: boolean): RuntimeStatus => ({
	kind,
	label: kind === 'dos' ? 'DOS runtime' : `${kind} runtime`,
	required: true,
	found,
	...(found ? { path: `/rt/${kind}/SETUP.EXE` } : { message: `No ${kind} SETUP.EXE was found.` }),
});

export const plan = (target: string, over: Partial<BuildPlan> = {}): BuildPlan => ({
	target,
	version: '1.0.0',
	version_source: 'literal',
	needs_version: false,
	out_dir: `/p/build/${target.split(':')[0]}`,
	outputs: [],
	runtimes: [],
	blocking: [],
	...over,
});

export const result = (target: string, over: Partial<TargetBuild> = {}): TargetBuild => ({
	target,
	state: 'done',
	causes: [],
	...over,
});

export interface MountOptions {
	/** What the confirmation window answers; a button id. */
	answer?: string | null;
	/** Plans by target; a target without one gets an empty plan. */
	plans?: Record<string, Partial<BuildPlan>>;
	problems?: Problem[];
}

/** Mounts the app on the Overview over a fake backend. `emit` sends a job event as the shell would. */
export async function mountOverview(options: MountOptions = {}) {
	const calls: string[] = [];
	const changeListeners = new Set<(e: ChangeEvent) => void>();
	const jobListeners = new Set<(s: BuildStatus) => void>();
	let revisions = 0;
	const authoring = demoTargets(
		{
			targets: [
				{ id: 'dos-x86', renderer: 'tui-retro', theme: 'fizz-dos', outputs: ['floppy-1440'] },
				{ id: 'win16-x86', renderer: 'win16', theme: 'fizz-win95', outputs: [] },
				{ id: 'linux-x86_64', renderer: 'tui', outputs: ['run'] },
			],
			components: COMPONENTS.map((c) => ({ id: c.id, targets: [] })),
		},
		(label) => {
			revisions++;
			calls.push(`edit(${label})`);
			changeListeners.forEach((l) =>
				l({
					kind: 'edit',
					doc: { type: 'installer' },
					label,
					source: 'ui',
					can_undo: true,
					can_redo: false,
				}),
			);
		},
	);
	const summary = (): ProjectSummary => ({
		root: '/p',
		id: 'p',
		name: 'Plume',
		publisher: 'Plume Labs',
		version: '1.0.0',
		default_theme: null,
		targets: authoring.views().map((v) => ({
			full_id: v.full_id,
			id: v.target.id,
			renderer: v.target.renderer,
			theme: v.target.theme ?? null,
			outputs: v.target.outputs,
			components: v.components,
		})),
		components: COMPONENTS.map((c) => ({
			id: c.id,
			name: c.name,
			required: c.required,
			default: true,
			targets: [],
			files: 1,
			system_folders: [],
		})),
		themes: THEMES,
		flows: [],
		layouts: [],
		scripts: [],
	});
	const history = (): HistoryView => ({ entries: [], can_undo: revisions > 0, can_redo: false });

	const builds: BuildStatus[] = [];
	const runtimes = new Map<RuntimeKind, boolean>();
	const log = (name: string, ...args: unknown[]) => calls.push(`${name}(${args.join(', ')})`);
	const picks: (string | null)[] = [];
	const revealed: string[] = [];
	const startWith: { next: BuildStatus | null } = { next: null };
	const api = {
		openProject: async () => summary(),
		projectSummary: async () => summary(),
		listTargets: async () => summary().targets,
		getFlow: async () => ({ flow: { id: 'x', steps: [] }, errors: [], rows: [] }),
		getLayout: async () => ({ id: 'x' }),
		getPreview: async () => null,
		runPreview: async () => ({ steps: [], problems: [] }),
		getNodeSchema: async () => NODE_SCHEMA,
		...noTerminal,
		...noFlowEdit,
		...noLook,
		...noMedia,
		...noAuthoring,
		...authoring,
		checkProject: async () => options.problems ?? [],
		mcpInfo: async () => null,
		mcpError: async () => null,
		pickProject: async () => null,
		getTauri: async () => tauriViewFixture(),
		history: async () => history(),
		onChange: async (handler: (e: ChangeEvent) => void) => {
			changeListeners.add(handler);
			return () => changeListeners.delete(handler);
		},
		getBuildPlan: async (target: string) => {
			log('getBuildPlan', target);
			const made = plan(target, options.plans?.[target] ?? {});
			// A runtime the person named is found from then on.
			return {
				...made,
				runtimes: made.runtimes.map((r) =>
					runtimes.get(r.kind) ? { ...r, found: true, path: `/chosen/${r.kind}` } : r,
				),
			};
		},
		buildTarget: async (target: string, opts?: unknown) => {
			log('buildTarget', target, JSON.stringify(opts ?? {}));
			const next = startWith.next ?? status({ current: target });
			builds.unshift(next);
			return next;
		},
		buildAll: async (opts?: unknown) => {
			log('buildAll', JSON.stringify(opts ?? {}));
			const next = startWith.next ?? status({ kind: 'build_all' });
			builds.unshift(next);
			return next;
		},
		buildStatus: async (job: string) => {
			log('buildStatus', job);
			return builds.find((b) => b.job === job)!;
		},
		buildCancel: async (job: string) => {
			log('buildCancel', job);
			const stopped = { ...builds.find((b) => b.job === job)!, state: 'cancelled' as const };
			builds[0] = stopped;
			return stopped;
		},
		listBuilds: async () => builds,
		getBuildRuntimes: async () => [...runtimes].map(([k, f]) => runtime(k, f)),
		setBuildRuntime: async (kind: RuntimeKind, path: string | null) => {
			log('setBuildRuntime', kind, path);
			runtimes.set(kind, path !== null);
			return [];
		},
		onJob: async (handler: (s: BuildStatus) => void) => {
			jobListeners.add(handler);
			return () => jobListeners.delete(handler);
		},
		pickRuntime: async (kind: RuntimeKind) => {
			log('pickRuntime', kind);
			return picks.length > 0 ? picks.shift()! : `/chosen/${kind}/SETUP.EXE`;
		},
		revealBuildOutput: async (path: string) => {
			revealed.push(path);
		},
	} as unknown as Api;

	const asked: DialogSpec[] = [];
	const confirm = vi.fn(async (spec: DialogSpec): Promise<DialogResult> => {
		asked.push(spec);
		return options.answer === undefined ? 'remove' : options.answer;
	});
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api, confirm });
	});
	const settle = () => act(async () => undefined);
	const click = (el: Element | null | undefined) => act(async () => (el as HTMLElement).click());
	const button = (name: string) =>
		[...root.querySelectorAll('button')].find(
			(b) => b.textContent === name || b.getAttribute('aria-label') === name,
		);
	const key = (el: Element | null, k: string, init: KeyboardEventInit = {}) =>
		act(async () => {
			el?.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, ...init }));
		});
	const change = (el: Element | null, value: string) =>
		act(async () => {
			const field = el as HTMLSelectElement | HTMLInputElement;
			const proto = field instanceof HTMLSelectElement ? HTMLSelectElement : HTMLInputElement;
			Object.getOwnPropertyDescriptor(proto.prototype, 'value')!.set!.call(field, value);
			field.dispatchEvent(
				new Event(field instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }),
			);
		});
	const blur = (el: Element | null) =>
		act(async () => {
			(el as HTMLElement).dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
		});
	/** Sends a job event, as the shell does while a build runs. */
	const emit = (next: BuildStatus) =>
		act(async () => {
			const at = builds.findIndex((b) => b.job === next.job);
			if (at >= 0) builds[at] = next;
			jobListeners.forEach((l) => l(next));
		});
	const rows = () => [...root.querySelectorAll<HTMLElement>('tr[data-target]')];
	const labels = () => rows().map((r) => r.dataset.target);
	const panel = () => root.querySelector<HTMLElement>('[data-testid="build-panel"]');
	return {
		app,
		root,
		calls,
		revealed,
		asked,
		confirm,
		picks,
		startWith,
		runtimes,
		authoring,
		settle,
		click,
		button,
		key,
		change,
		blur,
		emit,
		rows,
		labels,
		panel,
	};
}

export type Overview = Awaited<ReturnType<typeof mountOverview>>;
