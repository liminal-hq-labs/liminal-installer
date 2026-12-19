// @vitest-environment happy-dom
// Tests the Overview's guided step over the browser demo opened as a new project: two programs are not staged, the card asks for
// them, a pick or a drop fills each row, and the checks go from two errors to none.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { startApp, type App } from '../../app/startApp';
import { createChromeStore } from '../../chrome/chromeStore';
import { demoApi } from '../../lib/demoApi';
import { browserSettings } from '../../lib/settings';
import type { UnstagedRow } from '../../lib/types';
import { matchDrop } from './guidedMatch';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
	document.body.replaceChildren();
});

type Drop = (paths: string[], at: { x: number; y: number }) => void;

async function mountOverview() {
	const api = demoApi({ fresh: true });
	// The Product card's icon wells listen for drops too, so every listener is kept.
	const heard = new Set<Drop>();
	api.onFilesDropped = async (handler) => {
		heard.add(handler);
		return () => void heard.delete(handler);
	};
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api });
	});
	const card = () => root.querySelector<HTMLElement>('[data-testid="guided-staging"]');
	const rowNames = () =>
		[...root.querySelectorAll('[data-testid^="guided-row-"] code')].map((c) => c.textContent);
	const button = (name: string) =>
		[...root.querySelectorAll('button')].find((b) => b.textContent === name) ??
		[...root.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === name);
	const click = (el: Element | null | undefined) =>
		act(async () => {
			(el as HTMLElement).click();
		});
	const drop = (paths: string[]) =>
		act(async () => heard.forEach((handler) => handler(paths, { x: 0, y: 0 })));
	const checks = () => root.querySelector('[class*="stat"]:last-of-type')?.textContent ?? '';
	return { app, api, root, card, rowNames, button, click, drop, checks };
}

const DOS = 'dist/dos-x86/FIZZ*';
const WIN16 = 'dist/win16-x86/FIZZ*';

describe('the guided step on the Overview', () => {
	it('asks for the two missing programs and goes from two errors to none as each is picked', async () => {
		const m = await mountOverview();
		expect(m.card()!.textContent).toContain('Point these at your files');
		expect(m.rowNames()).toEqual([DOS, WIN16]);
		expect(m.root.textContent).toContain('2 errors');
		expect(m.card()!.textContent).toContain('is in a git checkout and is not ignored');

		await m.click(m.button(`Choose files for ${DOS}`));
		expect(m.rowNames()).toEqual([WIN16]);
		expect(m.root.textContent).toContain('1 error');
		expect(m.card()!.textContent).not.toContain('All files are in');

		await m.click(m.button(`Choose files for ${WIN16}`));
		expect(m.card()!.textContent).toContain('All files are in');
		expect(m.root.textContent).not.toContain('error');
		expect(m.root.textContent).toContain('Pass');
		expect(m.button('Build')).toBeTruthy();
		expect(m.button('Dry run')).toBeTruthy();
		const staged = (await m.api.listStaged()).files.map((f) => f.path);
		expect(staged).toContain('dist/dos-x86/FIZZ.EXE');
		expect(staged).toContain('dist/win16-x86/FIZZ.EXE');
	});

	it('matches a drop of both programs to their rows by the folder each came from', async () => {
		const m = await mountOverview();
		await m.drop(['/build/dos/FIZZ.EXE', '/build/win16/FIZZ.EXE']);
		expect(m.card()!.textContent).toContain('All files are in');
		expect(m.root.textContent).not.toContain('error');
	});

	it('stages the row a drop matches and says what it still needs', async () => {
		const m = await mountOverview();
		await m.drop(['/build/dos/FIZZ.EXE']);
		expect(m.rowNames()).toEqual([WIN16]);
		const text = m.card()!.textContent!;
		expect(text).toContain('Staged 1 file for dist/dos-x86/FIZZ*.');
		expect(text).toContain('Still needs dist/win16-x86/FIZZ*. Choose it on its line.');
		expect(text).not.toContain('All files are in');
		expect(m.root.textContent).toContain('1 error');
	});

	it('does not guess where a file with no clue goes, and says when no line asks for a file', async () => {
		const m = await mountOverview();
		await m.drop(['/somewhere/FIZZ.EXE', '/somewhere/NOTES.TXT']);
		expect(m.rowNames()).toEqual([DOS, WIN16]);
		const text = m.card()!.textContent!;
		expect(text).toContain('FIZZ.EXE could go to more than one line.');
		expect(text).toContain('No line asks for NOTES.TXT.');
		expect((await m.api.listUnstaged()).length).toBe(2);
	});

	it('leaves on the next visit once the files are in', async () => {
		const m = await mountOverview();
		await m.drop(['/build/dos/FIZZ.EXE', '/build/win16/FIZZ.EXE']);
		expect(m.card()).not.toBeNull();
		await act(async () => {
			await m.app.dispatch('view.components');
		});
		await act(async () => {
			await m.app.dispatch('view.project');
		});
		expect(m.card()).toBeNull();
	});
});

describe('a change made by an agent', () => {
	it('refreshes the card, the checks and the status bar when the backend says files changed', async () => {
		const m = await mountOverview();
		expect(m.rowNames()).toEqual([DOS, WIN16]);
		expect(m.root.textContent).toContain('2 errors');
		// An agent stages through the backend, not through this window, so only the change event can say so.
		const [row] = await m.api.listUnstaged();
		await act(async () => {
			await m.api.stageFiles(
				row!.component,
				row!.rule,
				row!.target,
				['/build/dos/FIZZ.EXE'],
				'Agent',
			);
			await new Promise((resolve) => setTimeout(resolve, 50));
		});
		expect(m.rowNames()).toEqual([WIN16]);
		expect(m.root.textContent).toContain('1 error');
		expect(m.root.textContent).not.toContain('2 errors');
	});

	it('refreshes again when an agent removes what it staged', async () => {
		const m = await mountOverview();
		const [row] = await m.api.listUnstaged();
		await act(async () => {
			await m.api.stageFiles(
				row!.component,
				row!.rule,
				row!.target,
				['/build/dos/FIZZ.EXE'],
				'Agent',
			);
			await new Promise((resolve) => setTimeout(resolve, 50));
		});
		expect(m.rowNames()).toEqual([WIN16]);
		await act(async () => {
			await m.api.unstageFiles(['dist/dos-x86/FIZZ.EXE'], true);
			await new Promise((resolve) => setTimeout(resolve, 50));
		});
		expect(m.rowNames()).toEqual([DOS, WIN16]);
		expect(m.root.textContent).toContain('2 errors');
	});
});

describe('a rule several targets share', () => {
	it('says which targets a pick reaches and splits the component for one of them', async () => {
		const m = await mountOverview();
		await m.api.addComponent(
			{
				id: 'tool',
				name: 'Tool',
				required: false,
				default: true,
				targets: [],
				files: [{ from: 'dist/{target}/TOOL.EXE', to: '{install}/' }],
				shortcut: [],
				file_types: [],
				url_schemes: [],
				path: [],
			},
			'Add tool',
		);
		await act(async () => {
			await new Promise((resolve) => setTimeout(resolve, 50));
		});
		expect(m.card()!.textContent).toContain(
			'You can pick any file; the project’s rule is renamed to match.',
		);
		const shared = [...m.root.querySelectorAll('[data-testid^="guided-shared-"]')];
		expect(shared.length).toBeGreaterThan(0);
		expect(shared[0]!.textContent).toContain('also renames it for');
		const before = (await m.api.getComponents()).map((c) => c.component.id);
		expect(before).toContain('tool');
		const split = [...m.root.querySelectorAll('button')].find(
			(b) => b.textContent === 'Split for this target',
		);
		await m.click(split);
		const after = (await m.api.getComponents()).map((c) => c.component.id);
		const copy = after.filter((id) => id.startsWith('tool-'));
		expect(copy.length).toBe(1);
		expect(after.indexOf(copy[0]!)).toBe(after.indexOf('tool') + 1);
		const tool = (await m.api.getComponents()).find((c) => c.component.id === 'tool')!;
		expect(tool.component.targets.length).toBeGreaterThan(0);
	});
});

describe('matching a drop to rows by name', () => {
	const row = (
		source: string,
		target: string,
		pick: UnstagedRow['pick'] = 'files',
	): UnstagedRow => ({
		component: 'game',
		component_name: 'The game',
		rule: 0,
		from: source.replace(target.split(':')[0]!, '{target}'),
		source,
		target,
		pick,
		retro: false,
		shared_with: [],
	});
	const rows = [
		row('dist/dos-x86/FIZZ*', 'dos-x86:tui-retro'),
		row('dist/sound/*.DRV', 'dos-x86:tui-retro'),
		row('dist/levels/', 'dos-x86:tui-retro', 'folder'),
		row('dist/art/FIZZ.PNG', 'dos-x86:tui-retro', 'file'),
	];

	it('takes a file by its name or pattern and a folder by its name, ignoring case', () => {
		const found = matchDrop(rows, [
			'/a/fizz.dat',
			'/a/ADLIB.DRV',
			'/a/SBPRO.drv',
			'/a/Levels',
			'/a/FIZZ.PNG',
		]);
		expect(found.matched.map((m) => [m.row.source, m.paths.length])).toEqual([
			['dist/dos-x86/FIZZ*', 1],
			['dist/sound/*.DRV', 2],
			['dist/levels/', 1],
			['dist/art/FIZZ.PNG', 1],
		]);
		expect(found.ambiguous).toEqual([]);
		expect(found.unmatched).toEqual([]);
	});

	it('does not give a row for one file a second file', () => {
		const found = matchDrop(rows, ['/a/FIZZ.PNG', '/b/FIZZ.PNG']);
		expect(found.matched.length).toBe(1);
		expect(found.ambiguous).toEqual(['/b/FIZZ.PNG']);
	});
});
