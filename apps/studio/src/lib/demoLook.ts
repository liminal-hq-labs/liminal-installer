// A stand-in for the compiled look and the real render, for the browser demo: sample pages built from the
// layout and the pictures of real runs, which a browser tab cannot make.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { StudioError, type LookApi } from './api';
import dosPicture from './realshots/dos-components.png';
import win16Picture from './realshots/win16-components.png';
import win32Picture from './realshots/win32-components.png';
import type {
	CompiledDifference,
	CompiledPage,
	CompiledWidget,
	Layout,
	LayoutChoice,
	LayoutNode,
	RealRenderJob,
	Runtime,
} from './types';

/** The demo's stand-in pictures; it has no canvas runner, so a Lintel card draws its approximate look. */
const PICTURES: Partial<Record<Runtime, string>> = {
	win32: win32Picture,
	win16: win16Picture,
	dos: dosPicture,
};

/** The runtime that draws a renderer's pages, or null when the renderer is not a retro one. */
export function runtimeOf(renderer: string): Runtime | null {
	if (renderer === 'win32-classic') return 'win32';
	if (renderer === 'win16') return 'win16';
	if (renderer === 'tui-retro') return 'dos';
	return null;
}

const text = (node: LayoutNode, name: string): string => {
	const v = node.props?.[name];
	return typeof v === 'string' ? v : '';
};

/** What the runtime draws for a layout, as far as a sample can tell: text, controls and what it leaves out. */
function compile(
	layout: Layout,
	runtime: Runtime,
): { widgets: CompiledWidget[]; title: string; differences: CompiledDifference[] } {
	const widgets: CompiledWidget[] = [];
	const differences: CompiledDifference[] = [];
	const title = text(layout.root, 'title');
	const walk = (node: LayoutNode, trail: string) => {
		const here = trail ? `${trail} > ${node.kind}` : node.kind;
		switch (node.kind) {
			case 'text':
				widgets.push({ kind: 'text', text: text(node, 'text'), items: [], enabled: true });
				break;
			case 'button':
				widgets.push({
					kind: 'button',
					text: text(node, 'label') || text(node, 'text'),
					items: [],
					enabled: true,
				});
				break;
			case 'checklist':
			case 'radio':
				widgets.push({
					kind: node.kind === 'radio' ? 'radio' : 'check',
					text: text(node, 'label'),
					items: [
						{ label: 'Game files', on: true },
						{ label: 'Sound drivers', on: node.kind === 'checklist' },
					],
					enabled: true,
				});
				break;
			case 'field':
			case 'path':
				widgets.push({
					kind: 'field',
					text: text(node, 'label'),
					value: 'C:\\LT-FIZZ',
					items: [],
					enabled: true,
				});
				break;
			case 'meter':
			case 'progress':
				widgets.push({ kind: 'meter', text: text(node, 'label'), items: [], enabled: true });
				break;
			case 'image':
			case 'custom':
			case 'hints':
				differences.push({
					node: here,
					kind: node.kind,
					reason:
						node.kind === 'image'
							? runtime === 'win16'
								? 'Inline art is not drawn on Windows 3.1.'
								: 'The runtime draws its own banner, not this picture.'
							: node.kind === 'custom'
								? 'A custom node is drawn by the canvas and web renderers only.'
								: 'The runtime has no place for a hints region.',
				});
				break;
			default:
		}
		for (const child of node.children ?? []) walk(child, here);
	};
	walk(layout.root, '');
	return { widgets, title, differences };
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** What the demo needs to know about the project to answer. */
export interface DemoLookDeps {
	/** The layout a target draws for a page name, and its stage. */
	choose(target: string, name: string): LayoutChoice;
	layout(id: string): Layout | undefined;
	/** The step ids of the install flow, in order. */
	steps(): string[];
	/** A text that changes whenever the layouts do. */
	revision(): string;
	/** The renderer of a target by its `os-arch:renderer` id. */
	rendererOf(target: string): string;
}

/** Seconds a sample render takes in the demo; the real ones take 8 to 13 s. */
const DEMO_RENDER_MS = 2400;

export function demoLook(deps: DemoLookDeps): LookApi {
	const cache = new Set<string>();
	const jobs = new Map<string, { job: RealRenderJob; startedAt: number; cancelled: boolean }>();
	let counter = 0;
	const keyOf = (target: string, step: string) =>
		`demo-${deps.revision()}-${target}-${step}`.replace(/[^\w.-]/g, '_');
	const runtimeFor = (target: string): Runtime => {
		const runtime = runtimeOf(deps.rendererOf(target));
		if (!runtime)
			throw new StudioError(
				'invalid_input',
				`\`${target}\` is not a retro target: it has no runtime to run.`,
			);
		return runtime;
	};
	const image = (key: string, runtime: Runtime, cached: boolean) => ({
		key,
		runtime,
		path: PICTURES[runtime] ?? '',
		png_base64: '',
		elapsed_ms: DEMO_RENDER_MS,
		stages: ['demo sample picture'],
		cached,
	});
	const read = (id: string): RealRenderJob => {
		const rec = jobs.get(id);
		if (!rec) throw new StudioError('not_found', `job \`${id}\``);
		if (rec.job.state === 'done') return rec.job;
		const elapsed = Math.round(performance.now() - rec.startedAt);
		if (rec.cancelled) return { ...rec.job, state: 'cancelled', elapsed_ms: elapsed };
		if (elapsed >= DEMO_RENDER_MS) {
			cache.add(rec.job.key);
			const runtime = runtimeFor(rec.job.target);
			return {
				...rec.job,
				state: 'done',
				elapsed_ms: DEMO_RENDER_MS,
				image: image(rec.job.key, runtime, false),
			};
		}
		return { ...rec.job, state: 'running', elapsed_ms: elapsed };
	};
	return {
		getLayoutChoice: async (target, name) => deps.choose(target, name),
		getCompiledPage: async (target, step): Promise<CompiledPage> => {
			await wait(30);
			const runtime = runtimeFor(target);
			const choice = deps.choose(target, step);
			const layout = deps.layout(choice.id);
			if (!layout) throw new StudioError('not_found', `layout for \`${step}\``);
			const { widgets, title, differences } = compile(layout, runtime);
			const steps = deps.steps();
			const index = Math.max(0, steps.indexOf(step));
			return {
				target,
				step,
				kind: 'page',
				title,
				number: index + 1,
				total: steps.length,
				widgets,
				text: [title, ...widgets.map((w) => `[${w.kind}] ${w.text}`)].join('\n'),
				cells:
					runtime === 'dos'
						? [
								'╔' + '═'.repeat(78) + '╗',
								'║ ' + title.padEnd(76) + ' ║',
								'╚' + '═'.repeat(78) + '╝',
							]
						: undefined,
				differences,
				warnings: [],
				compile_ms: 4,
				run_ms: 2,
			};
		},
		realRenderTools: async () => [
			{ runtime: 'win32', ready: true, missing: [], hint: '' },
			{ runtime: 'win16', ready: true, missing: [], hint: '' },
			{ runtime: 'dos', ready: true, missing: [], hint: '' },
		],
		realRenderKey: async (target, step) => {
			const key = keyOf(target, step);
			return { key, runtime: runtimeFor(target), cached: cache.has(key) };
		},
		realRenderStart: async (target, step) => {
			const runtime = runtimeFor(target);
			const key = keyOf(target, step);
			const id = `demo-job-${++counter}`;
			const base = { job: id, key, target, step };
			if (cache.has(key)) {
				const done: RealRenderJob = {
					...base,
					state: 'done',
					elapsed_ms: 0,
					image: image(key, runtime, true),
				};
				jobs.set(id, { job: done, startedAt: 0, cancelled: false });
				return done;
			}
			const queued: RealRenderJob = { ...base, state: 'queued', elapsed_ms: 0 };
			jobs.set(id, { job: queued, startedAt: performance.now(), cancelled: false });
			return queued;
		},
		realRenderStatus: async (job) => read(job),
		realRenderCancel: async (job) => {
			const rec = jobs.get(job);
			if (rec) rec.cancelled = true;
			return read(job);
		},
		// The demo's `path` is already an address.
		realRenderImageSrc: (picture) => picture.path,
	};
}
