// @vitest-environment happy-dom
// Tests the real render view over a fake job: progress, cancel, the stale tag after an edit, the switch, and the compare keys.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { noLook, type LookApi } from '../lib/api';
import type { RealRenderImage, RealRenderJob, RealRenderKey, RealRenderTool } from '../lib/types';
import { CompiledPanel } from './CompiledPanel';
import { FidelityBadge, fidelityOf } from './FidelityBadge';
import { openPreferences } from '../preferences/openPreferences';
import { RealRender } from './RealRender';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

vi.mock('../preferences/openPreferences', () => ({ openPreferences: vi.fn(async () => true) }));

let root: Root | undefined;
let host: HTMLElement | undefined;
afterEach(() => {
	vi.mocked(openPreferences).mockClear();
	act(() => root?.unmount());
	host?.remove();
});
function mount(ui: React.ReactNode): HTMLElement {
	host = document.createElement('div');
	document.body.append(host);
	root = createRoot(host);
	act(() => root!.render(ui));
	return host;
}
const rerender = (ui: React.ReactNode) => act(() => root!.render(ui));
const tick = (ms = 12) => act(async () => void (await new Promise((r) => setTimeout(r, ms))));
// Updates made in a step wait for the end of an `act`, so a chain of them (key, start, polls) needs several.
const settle = async (times = 8) => {
	for (let i = 0; i < times; i++) await tick(10);
};
const click = (el: Element | null | undefined) => act(async () => (el as HTMLElement).click());
const button = (name: string) =>
	[...host!.querySelectorAll('button')].find((b) => b.textContent === name);

const image = (key: string, cached = false): RealRenderImage => ({
	key,
	runtime: 'win32',
	path: `/cache/${key}.png`,
	png_base64: '',
	elapsed_ms: 8200,
	stages: [],
	cached,
});

/** A fake backend: a job that runs for `runs` status calls and then makes the picture for the key it was started with. */
function fakeApi(options: { runs?: number; cached?: boolean; tools?: RealRenderTool[] } = {}) {
	const state = { key: 'k1', cached: options.cached ?? false, polls: 0, jobs: 0, cancelled: false };
	const tools = options.tools ?? [{ runtime: 'win32', ready: true, missing: [], hint: '' }];
	const job = (s: RealRenderJob['state'], extra: Partial<RealRenderJob> = {}): RealRenderJob => ({
		job: `job-${state.jobs}`,
		key: state.key,
		target: 'win95:win32-classic',
		step: 'components',
		state: s,
		elapsed_ms: state.polls * 1000,
		...extra,
	});
	const api: LookApi = {
		...noLook,
		realRenderTools: async () => tools,
		realRenderKey: async (): Promise<RealRenderKey> => ({
			key: state.key,
			runtime: 'win32',
			cached: state.cached,
		}),
		realRenderStart: async () => {
			state.jobs += 1;
			state.polls = 0;
			state.cancelled = false;
			if (state.cached) return job('done', { image: image(state.key, true) });
			return job('queued');
		},
		realRenderStatus: async () => {
			if (state.cancelled) return job('cancelled');
			state.polls += 1;
			return state.polls > (options.runs ?? 2)
				? job('done', { image: image(state.key) })
				: job('running');
		},
		realRenderCancel: async () => {
			state.cancelled = true;
			return job('cancelled');
		},
		realRenderImageSrc: (picture) => `asset://localhost${picture.path}`,
	};
	return { api, state };
}

const live = <div data-testid="live">live look</div>;
const view = (api: LookApi, over: Partial<Parameters<typeof RealRender>[0]> = {}) => (
	<RealRender
		api={api}
		target="win95:win32-classic"
		step="components"
		renderer="win32-classic"
		live={live}
		pollMs={5}
		{...over}
	/>
);

describe('the real render view', () => {
	it('shows only the live look and a Render button until a picture exists', async () => {
		const { api } = fakeApi();
		const el = mount(view(api));
		await tick();
		expect(el.querySelector('[data-testid="live"]')).not.toBeNull();
		expect(el.querySelector('[data-testid="real-image"]')).toBeNull();
		expect(button('Render')).toBeDefined();
		expect(el.querySelector('[role="radiogroup"]')).toBeNull();
	});

	it('shows progress while the job runs and then the picture from its file address, beside the live look', async () => {
		const { api } = fakeApi({ runs: 2 });
		const el = mount(view(api));
		await tick();
		await click(button('Render'));
		expect(el.textContent).toContain('Waiting for a turn');
		await tick(8);
		expect(el.querySelector('[data-testid="real-progress"]')).not.toBeNull();
		expect(el.textContent).toContain('Running the Windows 95 setup program');
		expect(button('Cancel')).toBeDefined();
		await tick(80);
		const img = el.querySelector<HTMLImageElement>('[data-testid="real-image"] img')!;
		expect(img.getAttribute('src')).toBe('asset://localhost/cache/k1.png');
		expect(img.alt).toContain('Windows 95');
		expect(el.querySelector('[data-testid="real-progress"]')).toBeNull();
		// Both are on show side by side, and the button now offers another go.
		expect(el.querySelector('[data-testid="live"]')).not.toBeNull();
		expect(button('Render again')).toBeDefined();
		expect(el.textContent).toContain('Made in 8.2 s');
		expect(el.querySelector('[data-testid="real-stale"]')).toBeNull();
	});

	it('cancels a running job and offers the render again', async () => {
		const { api, state } = fakeApi({ runs: 1000 });
		const el = mount(view(api));
		await tick();
		await click(button('Render'));
		await tick(20);
		await click(button('Cancel'));
		await tick();
		expect(state.cancelled).toBe(true);
		expect(el.textContent).toContain('Cancelled.');
		expect(el.querySelector('[data-testid="real-progress"]')).toBeNull();
		expect(button('Render')?.disabled).toBe(false);
		expect(el.querySelector('[data-testid="real-image"]')).toBeNull();
	});

	it('marks the picture stale after an edit, and never shows it as current', async () => {
		const { api, state } = fakeApi({ runs: 0 });
		const el = mount(view(api, { refreshKey: 1 }));
		await tick();
		await click(button('Render'));
		await tick(40);
		expect(el.querySelector('[data-testid="real-image"]')).not.toBeNull();
		expect(el.querySelector('[data-testid="real-stale"]')).toBeNull();
		// An edit: the page now has another key.
		state.key = 'k2';
		rerender(view(api, { refreshKey: 2 }));
		await tick();
		expect(el.querySelector('[data-testid="real-stale"]')?.textContent).toBe(
			'Stale — render again',
		);
		// The old picture is still there, marked, and the button remakes it.
		expect(el.querySelector('[data-testid="real-image"] img')?.getAttribute('src')).toBe(
			'asset://localhost/cache/k1.png',
		);
		await click(button('Render again'));
		await tick(40);
		expect(el.querySelector('[data-testid="real-stale"]')).toBeNull();
		expect(el.querySelector('[data-testid="real-image"] img')?.getAttribute('src')).toBe(
			'asset://localhost/cache/k2.png',
		);
	});

	it('renders again by itself after an edit only when the switch is on, which it is not at first', async () => {
		const { api, state } = fakeApi({ runs: 0 });
		const el = mount(view(api, { refreshKey: 1 }));
		await tick();
		const auto = el.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
		expect(auto.checked).toBe(false);
		await click(button('Render'));
		await tick(40);
		await click(auto);
		const jobsBefore = state.jobs;
		state.key = 'k2';
		rerender(view(api, { refreshKey: 2 }));
		await settle();
		expect(state.jobs).toBe(jobsBefore + 1);
		expect(el.querySelector('[data-testid="real-stale"]')).toBeNull();
		expect(el.querySelector('[data-testid="real-image"] img')?.getAttribute('src')).toBe(
			'asset://localhost/cache/k2.png',
		);
	});

	it('does not render again by itself with the switch off', async () => {
		const { api, state } = fakeApi({ runs: 0 });
		mount(view(api, { refreshKey: 1 }));
		await tick();
		await click(button('Render'));
		await tick(40);
		const jobs = state.jobs;
		state.key = 'k2';
		rerender(view(api, { refreshKey: 2 }));
		await tick(60);
		expect(state.jobs).toBe(jobs);
	});

	it('takes a cached picture at once, without a click', async () => {
		const { api } = fakeApi({ cached: true });
		const el = mount(view(api));
		await tick(30);
		expect(el.querySelector('[data-testid="real-image"]')).not.toBeNull();
		expect(el.textContent).toContain('From the cache; first made in 8.2 s');
	});

	it('puts the approximate picture first and the Real render section after it, before any render', async () => {
		const { api } = fakeApi();
		const el = mount(view(api));
		await tick();
		const heading = el.querySelector('h3')!;
		expect(heading.textContent).toBe('Real render');
		const liveAt = el.querySelector('[data-testid="live"]')!;
		// The approximate picture comes first, labelled as one; the heading follows it.
		expect(el.querySelector('[data-testid="real-approx-caption"]')?.textContent).toBe(
			'Approximate look',
		);
		expect(liveAt.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
		// What Render does is said beside the button, and no real picture is on show.
		const section = heading.closest('section')!;
		expect(section.textContent).toContain('Draws this page with the real Windows 95 setup program');
		expect([...section.querySelectorAll('button')].some((b) => b.textContent === 'Render')).toBe(
			true,
		);
		expect(el.querySelector('[data-testid="real-image"]')).toBeNull();
	});

	it('shows the real picture beside the approximate one after Render, the heading still after both', async () => {
		const { api } = fakeApi({ runs: 1 });
		const el = mount(view(api));
		await tick();
		await click(button('Render'));
		await settle();
		const picture = el.querySelector('[data-testid="real-image"]')!;
		expect(picture).not.toBeNull();
		expect(picture.querySelector('figcaption')?.textContent).toBe('Real render');
		const heading = el.querySelector('h3')!;
		expect(
			picture.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING,
		).toBeTruthy();
		expect(button('Render again')).toBeDefined();
	});

	it('moves the compare view with the arrow keys and shows one or both', async () => {
		const { api } = fakeApi({ cached: true });
		const el = mount(view(api));
		await tick(30);
		const choice = () =>
			[...el.querySelectorAll('[role="radio"]')].find(
				(r) => r.getAttribute('aria-checked') === 'true',
			)?.textContent;
		// Side by side first: both on show.
		expect(choice()).toBe('Side by side');
		expect(el.querySelector('[data-testid="live"]')).not.toBeNull();
		expect(el.querySelector('[data-testid="real-image"]')).not.toBeNull();
		const key = (name: string) =>
			act(async () => {
				el.querySelector('[role="radio"][aria-checked="true"]')!.dispatchEvent(
					new KeyboardEvent('keydown', { key: name, bubbles: true }),
				);
			});
		await key('ArrowRight');
		expect(choice()).toBe('Real render');
		expect(el.querySelector('[data-testid="live"]')).toBeNull();
		expect(el.querySelector('[data-testid="real-image"]')).not.toBeNull();
		await key('ArrowRight');
		expect(choice()).toBe('Live look');
		expect(el.querySelector('[data-testid="real-image"]')).toBeNull();
		await key('ArrowLeft');
		expect(choice()).toBe('Real render');
		// Only the chosen one is in the tab order.
		expect(
			[...el.querySelectorAll('[role="radio"]')].filter((r) => (r as HTMLElement).tabIndex === 0),
		).toHaveLength(1);
	});

	it('says what to install when a runtime cannot run here, and keeps the live look', async () => {
		const { api } = fakeApi({
			tools: [
				{ runtime: 'win32', ready: false, missing: ['wine', 'xvfb-run'], hint: 'Install wine.' },
			],
		});
		const el = mount(view(api));
		await tick();
		expect(el.querySelector('[data-testid="real-missing"]')?.textContent).toBe(
			'Cannot render here: wine, xvfb-run not found. Install wine.',
		);
		expect(button('Render')?.disabled).toBe(true);
		expect(el.querySelector('[data-testid="live"]')).not.toBeNull();
	});

	it('links a missing runtime, and only a runtime, to the Runtimes page', async () => {
		const { api } = fakeApi({
			tools: [{ runtime: 'win32', ready: false, missing: ['the win32 runtime'], hint: 'Set it.' }],
		});
		mount(view(api));
		await tick();
		act(() => button('Open Runtime settings')!.click());
		expect(openPreferences).toHaveBeenCalledWith('runtimes');
	});

	it('offers no Runtime settings link when only a tool is missing', async () => {
		const { api } = fakeApi({
			tools: [{ runtime: 'win32', ready: false, missing: ['wine'], hint: 'Install wine.' }],
		});
		mount(view(api));
		await tick();
		expect(button('Open Runtime settings')).toBeUndefined();
	});

	it('says a missing runtime once, even when the key lookup fails for the same reason', async () => {
		const reason = 'the win32 runtime (SETUP.EXE) was not found: Set it in Preferences.';
		const { api } = fakeApi({
			tools: [{ runtime: 'win32', ready: false, missing: ['the win32 runtime'], hint: reason }],
		});
		api.realRenderKey = async () => {
			throw Object.assign(new Error(reason), { kind: 'not_found' });
		};
		const el = mount(view(api));
		await tick();
		expect(el.querySelectorAll('[role="alert"]')).toHaveLength(1);
		expect(el.textContent?.split('Set it in Preferences').length).toBe(2);
	});

	it('shows the backend’s reason when a job fails', async () => {
		const { api } = fakeApi();
		api.realRenderStart = async () => {
			throw Object.assign(new Error('the runtime did not start'), { kind: 'io' });
		};
		const el = mount(view(api));
		await tick();
		await click(button('Render'));
		await tick();
		expect(el.textContent).toContain('The render failed: the runtime did not start');
	});

	it('says a layout that is not a step has no page to run, and a modern renderer has no real render at all', async () => {
		const { api } = fakeApi();
		const el = mount(view(api, { step: null }));
		await tick();
		expect(el.querySelector('[data-testid="real-no-step"]')).not.toBeNull();
		expect(el.querySelector('[data-testid="live"]')).not.toBeNull();
		const tools = vi.spyOn(api, 'realRenderTools');
		rerender(view(api, { renderer: 'web', target: 'linux:web' }));
		await tick();
		expect(el.querySelector('[data-testid="real-render"]')).toBeNull();
		expect(el.querySelector('[data-testid="live"]')).not.toBeNull();
		expect(tools).not.toHaveBeenCalledWith('linux:web');
	});
});

describe('the fidelity badge', () => {
	it('names the tier: real terminal, same renderer, or approximate with the setup program', () => {
		expect(fidelityOf('tui', true)).toBe('real');
		expect(fidelityOf('tui', false)).toBe('approximate');
		expect(fidelityOf('web')).toBe('same');
		expect(fidelityOf('canvas')).toBe('same');
		expect(fidelityOf('win16')).toBe('approximate');
		const el = mount(
			<>
				<FidelityBadge renderer="web" />
				<FidelityBadge renderer="win16" />
				<FidelityBadge renderer="tui-retro" />
				<FidelityBadge renderer="tui" terminal />
			</>,
		);
		const words = [...el.querySelectorAll('[data-fidelity]')].map((b) => b.textContent);
		expect(words).toEqual([
			'Same renderer as the installer',
			'Approximate — the Windows 3.1 setup program lays this out itself',
			'Approximate — the DOS setup program lays this out itself',
			'Real: the installer’s own terminal',
		]);
	});

	it('links an approximate one to the checks, and leaves the others as plain words', async () => {
		const open = vi.fn();
		const el = mount(
			<>
				<FidelityBadge renderer="win32-classic" onOpen={open} />
				<FidelityBadge renderer="web" onOpen={open} />
			</>,
		);
		expect(el.querySelectorAll('button')).toHaveLength(1);
		await click(el.querySelector('button'));
		expect(open).toHaveBeenCalledTimes(1);
	});
});

describe('the compiled content panel', () => {
	it('lists what the runtime puts on the page and what the layout has that it does not draw', async () => {
		const api: LookApi = {
			...noLook,
			getCompiledPage: async () => ({
				target: 'win16:win16',
				step: 'folder',
				kind: 'page',
				title: 'Choose a folder',
				number: 3,
				total: 7,
				widgets: [
					{ kind: 'text', text: 'Install into:', items: [], enabled: true },
					{ kind: 'field', text: 'Folder', value: 'C:\\LT-FIZZ', items: [], enabled: true },
					{ kind: 'button', text: 'Next', items: [], enabled: false },
				],
				text: '',
				differences: [
					{
						node: 'window > image',
						kind: 'image',
						reason: 'Inline art is not drawn on Windows 3.1.',
					},
				],
				warnings: [],
				compile_ms: 4,
				run_ms: 2,
			}),
		};
		const el = mount(
			<CompiledPanel api={api} target="win16:win16" step="folder" renderer="win16" />,
		);
		await tick();
		expect(el.textContent).toContain('Choose a folder');
		expect(el.textContent).toContain('Step 3 of 7');
		expect(el.textContent).toContain('C:\\LT-FIZZ');
		expect(el.textContent).toContain('(disabled)');
		expect(el.querySelector('[data-testid="compiled-differences"]')?.textContent).toContain(
			'window > image Inline art is not drawn on Windows 3.1.',
		);
		expect(el.textContent).toContain('Compiled in 4 ms and run in 2 ms');
	});

	it('shows the backend’s reason when the page cannot be compiled', async () => {
		const api: LookApi = {
			...noLook,
			getCompiledPage: async () => {
				throw Object.assign(new Error('step `nope` is not in the flow'), { kind: 'not_found' });
			},
		};
		const el = mount(<CompiledPanel api={api} target="a:win16" step="nope" renderer="win16" />);
		await tick();
		expect(el.querySelector('[role="alert"]')?.textContent).toContain(
			'step `nope` is not in the flow',
		);
	});
});
