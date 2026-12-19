// @vitest-environment happy-dom
// Tests the Build panel through the app: what a build needs, its stages and log, cancel, the files it wrote,
// and a refusal, a missing runtime, a version prompt and Build all.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { mountOverview, result, runtime, status } from '../app/buildTestKit';
import { openPreferences } from '../preferences/openPreferences';

vi.mock('../preferences/openPreferences', () => ({ openPreferences: vi.fn(async () => true) }));

afterEach(() => {
	vi.mocked(openPreferences).mockClear();
	vi.useRealTimers();
	document.body.replaceChildren();
});

const DOS = 'dos-x86:tui-retro';
const report = (target: string) => ({
	target,
	version: '1.0.0',
	out_dir: `/p/build/${target.split(':')[0]}`,
	artefacts: [
		{
			kind: 'floppy-1440',
			path: '/p/build/dos-x86/FIZZ.IMG',
			bytes: 1_338_000n,
			sha256: 'ab'.repeat(32),
		},
		{ kind: 'msix', note: 'wrote the MSIX inputs; run `makeappx pack` to finish' },
	],
	warnings: ['the web runner is a placeholder'],
	diagnostics: [],
});

describe('starting a build', () => {
	it('asks for the plan, starts the job and shows the stages, progress and a throttled log', async () => {
		const m = await mountOverview();
		await m.settle();
		vi.useFakeTimers();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		expect(m.calls).toContain(`getBuildPlan(${DOS})`);
		expect(m.calls).toContain(`buildTarget(${DOS}, {})`);
		expect(m.panel()?.querySelector('h2')?.textContent).toBe(`Build ${DOS}`);
		expect(document.activeElement).toBe(m.panel());

		await m.emit(
			status({ phase: 'pack', item: 'FIZZ.IMG', done: 500, total: 1000, log: ['packing'] }),
		);
		const phases = [...m.panel()!.querySelectorAll('ol li')];
		expect(phases.map((p) => p.textContent)).toEqual([
			'Check',
			'Compile',
			'Pack',
			'Runtime',
			'Write',
			'Package',
		]);
		expect(phases[2]!.getAttribute('aria-current')).toBe('step');
		const bar = m.panel()!.querySelector('progress')!;
		expect(bar.max).toBe(1000);
		expect(bar.value).toBe(500);
		expect(m.panel()!.textContent).toContain('500 of 1,000 bytes');
		expect(m.panel()!.textContent).toContain('Working on FIZZ.IMG');

		// The log is a polite live region that changes at most once a second.
		// There is no log box until there is something in it.
		expect(m.panel()!.querySelector('[role="log"]')).toBeNull();
		await act(async () => {
			vi.advanceTimersByTime(1000);
		});
		const log = m.panel()!.querySelector('[role="log"]')!;
		expect(log.getAttribute('aria-live')).toBe('polite');
		expect(log.textContent).toBe('packing');

		await m.emit(
			status({
				state: 'done',
				phase: undefined as never,
				message: 'Built.',
				results: [result(DOS)],
			}),
		);
		vi.useRealTimers();
	});

	it('cancels a running build', async () => {
		const m = await mountOverview();
		await m.settle();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		await m.click(m.button('Cancel build'));
		await m.settle();
		expect(m.calls).toContain('buildCancel(job-1)');
		expect(m.panel()!.textContent).toContain('Cancelled');
		expect(m.button('Cancel build')).toBeUndefined();
	});

	it('follows the job by polling when no event arrives', async () => {
		const m = await mountOverview();
		await m.settle();
		vi.useFakeTimers();
		await m.click(m.button(`Build ${DOS}`));
		await act(async () => {
			vi.advanceTimersByTime(1000);
		});
		expect(m.calls).toContain('buildStatus(job-1)');
		await m.emit(status({ state: 'done', results: [result(DOS)] }));
		const polls = m.calls.filter((c) => c === 'buildStatus(job-1)').length;
		await act(async () => {
			vi.advanceTimersByTime(5000);
		});
		// A finished build is not asked about again.
		expect(m.calls.filter((c) => c === 'buildStatus(job-1)').length).toBe(polls);
		vi.useRealTimers();
	});

	it('is shown by the status bar while a build runs and again once it has finished', async () => {
		const m = await mountOverview();
		await m.settle();
		expect(m.root.querySelector('#status-jobs')).toBeNull();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		expect(m.root.querySelector('#status-jobs')?.textContent).toBe(`Building ${DOS}`);
		await m.emit(status({ state: 'failed', results: [result(DOS, { state: 'failed' })] }));
		expect(m.root.querySelector('#status-jobs')?.textContent).toBe('Build failed');
		await m.click(m.button('Close'));
		expect(m.panel()).toBeNull();
		await m.click(m.root.querySelector('#status-jobs'));
		expect(m.panel()).not.toBeNull();
	});
});

describe('what a finished build wrote', () => {
	it('lists the files with their size, hash, copy and reveal, and shows the folder', async () => {
		const m = await mountOverview();
		const clipboard = { writeText: vi.fn(async () => undefined) };
		Object.defineProperty(navigator, 'clipboard', { value: clipboard, configurable: true });
		await m.settle();
		m.startWith.next = status({
			state: 'done',
			phase: undefined as never,
			message: `Built ${DOS}.`,
			results: [result(DOS, { report: report(DOS) })],
		});
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		const rowText = [...m.panel()!.querySelectorAll('tbody tr')].map((r) => r.textContent);
		expect(rowText[0]).toContain('floppy-1440');
		expect(rowText[0]).toContain('FIZZ.IMG');
		expect(rowText[0]).toContain('1,338,000');
		expect(rowText[0]).toContain('abababababab…');
		expect(rowText[1]).toContain('Not written');
		expect(rowText[1]).toContain('makeappx');
		expect(m.panel()!.textContent).toContain('the web runner is a placeholder');
		// The output folder is shown when the build ends.
		expect(m.revealed).toEqual(['/p/build/dos-x86']);

		await m.click(m.button('Copy the SHA-256 of FIZZ.IMG'));
		expect(clipboard.writeText).toHaveBeenCalledWith('ab'.repeat(32));
		expect(m.button('Copy the SHA-256 of FIZZ.IMG')!.textContent).toBe('Copied');

		await m.click(m.button('Show FIZZ.IMG in the file manager'));
		expect(m.revealed).toContain('/p/build/dos-x86/FIZZ.IMG');
		await m.click(m.button('Show the output folder'));
		expect(m.revealed.filter((p) => p === '/p/build/dos-x86').length).toBe(2);
	});

	it('offers a real render of the first page for a retro target and not for another', async () => {
		const m = await mountOverview();
		await m.settle();
		m.startWith.next = status({
			kind: 'build_all',
			state: 'done',
			results: [
				result(DOS, { report: report(DOS) }),
				result('linux-x86_64:tui', { report: report('linux-x86_64:tui') }),
			],
		});
		await m.click(m.button('Build all'));
		await m.settle();
		const buttons = [...m.panel()!.querySelectorAll('button')].filter(
			(b) => b.textContent === 'Real render of the first page',
		);
		expect(buttons).toHaveLength(1);
		expect(buttons[0]!.closest('section')?.getAttribute('aria-label')).toBe(DOS);
	});
});

describe('a build that cannot start', () => {
	it('lists the errors with links to their rows and does not start', async () => {
		const m = await mountOverview({
			plans: {
				'win16-x86:win16': {
					blocking: [
						{
							kind: 'missing_source',
							message: 'Component `game`: `dist/FIZZ16.EXE` matches no file.',
							at: { component: 'game', rule: 'dist/FIZZ16.EXE', target: 'win16-x86:win16' },
						},
						{ kind: 'check_error', message: 'Flow `install` has no end.', at: { flow: 'install' } },
					],
				},
			},
		});
		await m.settle();
		await m.click(m.button('Build win16-x86:win16'));
		await m.settle();
		expect(m.calls.some((c) => c.startsWith('buildTarget'))).toBe(false);
		const text = m.panel()!.textContent!;
		expect(text).toContain('This build cannot start');
		expect(text).toContain('2 things to fix first');
		expect(text).toContain('matches no file');
		// A link to a row at fault takes focus to that row.
		const links = [...m.panel()!.querySelectorAll('button')].filter(
			(b) => b.textContent === 'Show row',
		);
		expect(links).toHaveLength(2);
		await m.click(links[0]);
		expect(document.activeElement?.getAttribute('data-target')).toBe('win16-x86:win16');
	});

	it('links a missing runtime to the Runtimes page in Preferences', async () => {
		const m = await mountOverview({
			plans: { [DOS]: { runtimes: [runtime('dos', false)] } },
		});
		await m.settle();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		await m.click(m.button('Open Runtime settings'));
		expect(openPreferences).toHaveBeenCalledWith('runtimes');
	});

	it('names the missing runtime, takes a chosen file and then builds', async () => {
		const m = await mountOverview({
			plans: { [DOS]: { runtimes: [runtime('dos', false)] } },
		});
		await m.settle();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		expect(m.calls.some((c) => c.startsWith('buildTarget'))).toBe(false);
		expect(m.panel()!.textContent).toContain('A runtime is missing');
		expect(m.panel()!.textContent).toContain('No dos SETUP.EXE was found.');
		expect(m.panel()!.textContent).toContain('never builds a runtime');
		await m.click(m.button('Choose file…'));
		await m.settle();
		expect(m.calls).toContain('pickRuntime(dos)');
		expect(m.calls).toContain('setBuildRuntime(dos, /chosen/dos/SETUP.EXE)');
		expect(m.calls).toContain(`buildTarget(${DOS}, {})`);
		await m.emit(status({ state: 'done', results: [result(DOS)] }));
	});

	it('keeps asking when the file picker is cancelled', async () => {
		const m = await mountOverview({
			plans: { [DOS]: { runtimes: [runtime('dos', false)] } },
		});
		await m.settle();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		m.picks.push(null);
		await m.click(m.button('Choose file…'));
		await m.settle();
		expect(m.calls.some((c) => c.startsWith('setBuildRuntime'))).toBe(false);
		expect(m.panel()!.textContent).toContain('A runtime is missing');
	});

	it('asks for a version when the project reads a git tag with none, and can keep it', async () => {
		const m = await mountOverview({
			plans: { [DOS]: { needs_version: true, version: undefined } },
		});
		await m.settle();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		expect(m.calls.some((c) => c.startsWith('buildTarget'))).toBe(false);
		expect(m.panel()!.textContent).toContain('git tag, and there is none');
		const go = m.button('Build with this version')!;
		expect(go.disabled).toBe(true);
		const input = m.panel()!.querySelector<HTMLInputElement>('input[type="text"]')!;
		await m.change(input, '2.0.0');
		await m.click(m.panel()!.querySelector('input[type="checkbox"]'));
		await m.click(m.button('Build with this version'));
		await m.settle();
		expect(m.calls).toContain(`buildTarget(${DOS}, {"version":"2.0.0","saveVersion":true})`);
		await m.emit(status({ state: 'done', version: '2.0.0', results: [result(DOS)] }));
	});

	it('sends the version without keeping it when the box is not ticked', async () => {
		const m = await mountOverview({ plans: { [DOS]: { needs_version: true } } });
		await m.settle();
		await m.click(m.button(`Build ${DOS}`));
		await m.settle();
		const input = m.panel()!.querySelector<HTMLInputElement>('input[type="text"]')!;
		await m.change(input, '3.1.4');
		await m.key(input, 'Enter');
		await m.settle();
		expect(m.calls).toContain(`buildTarget(${DOS}, {"version":"3.1.4"})`);
		await m.emit(status({ state: 'done', results: [result(DOS)] }));
	});
});

describe('Build all', () => {
	it('carries on after a failure and ends with a summary, marking the failed row', async () => {
		const m = await mountOverview();
		await m.settle();
		m.startWith.next = status({
			kind: 'build_all',
			state: 'done',
			message: 'Built 1 of 3 targets: 1 not started, 1 failed.',
			results: [
				result(DOS, { report: report(DOS) }),
				result('win16-x86:win16', {
					state: 'refused',
					message: 'Not building win16-x86:win16: 2 errors to fix first',
					causes: [
						{
							kind: 'missing_source',
							message: 'FIZZ16.EXE is missing.',
							at: { target: 'win16-x86:win16' },
						},
					],
				}),
				result('linux-x86_64:tui', {
					state: 'failed',
					message: 'linux-x86_64:tui failed: makeself is not installed',
					causes: [
						{
							kind: 'tool_missing',
							message: '`makeself` is not on PATH.',
							at: { target: 'linux-x86_64:tui' },
						},
					],
				}),
			],
		});
		await m.click(m.button('Build all'));
		await m.settle();
		expect(m.calls).toContain(`getBuildPlan(${DOS})`);
		expect(m.calls).toContain('buildAll({})');
		const text = m.panel()!.textContent!;
		expect(text).toContain('Build all targets');
		expect(text).toContain('Built 1 of 3 targets: 1 not started, 1 failed.');
		const states = [...m.panel()!.querySelectorAll('section[aria-label] > h3')].map(
			(h) => h.textContent,
		);
		expect(states).toEqual([`${DOS}Built`, 'win16-x86:win16Not started', 'linux-x86_64:tuiFailed']);
		// The rows say what the last build said until it is replaced by a good one.
		expect(m.rows()[2]!.textContent).toContain(
			'Last build: linux-x86_64:tui failed: makeself is not installed',
		);
		expect(m.rows()[1]!.textContent).toContain('Last build was refused');
		expect(m.rows()[0]!.textContent).not.toContain('Last build');
	});

	it('asks for the version once for every target', async () => {
		const m = await mountOverview({ plans: { [DOS]: { needs_version: true } } });
		await m.settle();
		await m.click(m.button('Build all'));
		await m.settle();
		expect(m.panel()!.textContent).toContain('git tag, and there is none');
		expect(m.calls.some((c) => c.startsWith('buildAll'))).toBe(false);
		await m.change(m.panel()!.querySelector('input[type="text"]'), '1.2.3');
		await m.click(m.button('Build with this version'));
		await m.settle();
		expect(m.calls).toContain('buildAll({"version":"1.2.3"})');
		await m.emit(status({ kind: 'build_all', state: 'done' }));
	});

	it('does not offer a second build while one runs', async () => {
		const m = await mountOverview();
		await m.settle();
		await m.click(m.button('Build all'));
		await m.settle();
		expect(m.button('Build all')!.disabled).toBe(true);
		expect(m.button(`Build ${DOS}`)!.disabled).toBe(true);
		await m.emit(status({ kind: 'build_all', state: 'done' }));
		expect(m.button('Build all')!.disabled).toBe(false);
	});
});
