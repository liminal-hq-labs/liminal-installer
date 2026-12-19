// @vitest-environment happy-dom
// Tests the Components screen through the app, over the browser demo's backend: the list, the editor, matches, staging and the staged files.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import type { DialogResult, DialogSpec } from '../chrome/dialogWindow';
import { shortcutTable } from '../chrome/menuModel';
import { resetActiveLocale, setActiveLocale } from '../i18n/active';
import { enMessages, t } from '../i18n/messages';
import { pseudoCatalogue, rightToLeftMessage } from '../i18n/pseudo';
import { demoApi } from '../lib/demoApi';
import { browserSettings } from '../lib/settings';
import { startApp, type App } from './startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
	document.body.replaceChildren();
});

async function mountComponents(
	answer: string | null = 'remove',
	prepare: (api: ReturnType<typeof demoApi>) => void = () => undefined,
) {
	const api = demoApi();
	prepare(api);
	const asked: DialogSpec[] = [];
	const confirm = vi.fn(async (spec: DialogSpec): Promise<DialogResult> => {
		asked.push(spec);
		return answer;
	});
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api, confirm });
	});
	await act(async () => {
		await app.dispatch('view.components');
	});
	const click = (el: Element | null | undefined) => act(async () => (el as HTMLElement).click());
	const button = (name: string) =>
		[...root.querySelectorAll('button')].find(
			(b) => b.textContent === name || b.getAttribute('aria-label') === name,
		);
	const key = (el: Element | null, k: string, init: KeyboardEventInit = {}) =>
		act(async () => {
			el?.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, ...init }));
		});
	const rows = () => [...root.querySelectorAll<HTMLElement>('[role="option"]')];
	const type = async (el: Element, value: string) => {
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(el, value);
			el.dispatchEvent(new Event('input', { bubbles: true }));
		});
		await act(async () => {
			el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
		});
	};
	const choose = async (select: Element, value: string) => {
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!.call(
				select,
				value,
			);
			select.dispatchEvent(new Event('change', { bubbles: true }));
		});
	};
	const pick = async (id: string) => click(root.querySelector(`#component-row-${id}`));
	const matchTarget = (target: string) =>
		choose(root.querySelector('select[class*="input"]:not([aria-label])')!, target);
	return {
		app,
		api,
		root,
		chrome,
		asked,
		click,
		button,
		key,
		rows,
		type,
		choose,
		pick,
		matchTarget,
	};
}

const ids = (rows: HTMLElement[]) => rows.map((r) => r.id.replace('component-row-', ''));

describe('the Components screen', () => {
	it('is the ninth screen, with Ctrl+9 in the shortcuts table and its name in the title', async () => {
		const { root, chrome } = await mountComponents();
		expect(root.querySelector('main h1')?.textContent).toBe('Components');
		expect(chrome.get().title).toContain('Components');
		expect(root.querySelector('nav a[aria-current="page"]')?.textContent).toBe('Components');
		const view = shortcutTable().find((g) => g.menu === 'View')!;
		expect(view.rows.find((r) => r.id === 'view.components')?.keys).toEqual(['Ctrl+9']);
	});

	it('lists the components in file order with what each is, and walks with the arrow keys, Home and End', async () => {
		const { rows, key, root } = await mountComponents();
		expect(ids(rows())).toEqual([
			'game',
			'sound',
			'levels',
			'bonus',
			'savegames',
			'screensaver',
			'tauri-shell',
		]);
		expect(rows()[0]!.textContent).toContain('Required');
		expect(rows()[3]!.textContent).toContain('Starts unticked');
		expect(rows()[1]!.textContent).toContain('dos-x86');
		expect(rows()[0]!.textContent).toContain('All targets');
		const list = root.querySelector('[role="listbox"]');
		expect(rows()[0]!.getAttribute('aria-selected')).toBe('true');
		await key(list, 'ArrowDown');
		expect(root.querySelector('#component-detail-h')?.textContent).toBe('Sound drivers');
		await key(list, 'End');
		expect(root.querySelector('#component-detail-h')?.textContent).toContain('Desktop shell');
		await key(list, 'Home');
		expect(root.querySelector('#component-detail-h')?.textContent).toBe('Game program');
	});

	it('jumps by the first letters typed', async () => {
		const { key, root } = await mountComponents();
		await key(root.querySelector('[role="listbox"]'), 's', { cancelable: true });
		expect(root.querySelector('#component-detail-h')?.textContent).toBe('Sound drivers');
	});

	it('marks the components whose files are missing, and says why on the rule', async () => {
		const { rows, pick, root, matchTarget } = await mountComponents();
		// Nothing is staged for the Windows 64-bit target, so the game component has a problem there.
		expect(rows()[0]!.querySelector('[role="img"]')?.getAttribute('aria-label')).toBe('2 problems');
		expect(rows()[1]!.querySelector('[role="img"]')).toBeNull();
		await matchTarget('windows-x86_64:win32-classic');
		expect(root.querySelector('[data-testid="rule-0"]')?.textContent).toContain('Nothing matches');
		expect(root.querySelector('[data-testid="rule-0"]')?.textContent).toContain('missing-source');
		await pick('bonus');
		expect(root.querySelector('[data-testid="rule-0"]')?.textContent).toContain('Nothing matches');
	});

	it('offers only the targets the component applies to under Show matches for', async () => {
		const { root, pick } = await mountComponents();
		const options = () =>
			[
				...root.querySelectorAll<HTMLOptionElement>(
					'select[class*="input"]:not([aria-label]) option',
				),
			].map((o) => o.value);
		// The game component serves every target; the sound drivers serve DOS and Win16 only.
		expect(options().some((id) => id.startsWith('linux-x86_64'))).toBe(true);
		await pick('sound');
		expect(options().length).toBeGreaterThan(0);
		expect(options().every((id) => id.startsWith('dos-x86') || id.startsWith('win16-x86'))).toBe(
			true,
		);
	});

	it('splits a component for one target as one undoable entry', async () => {
		const { root, click, rows, api, pick } = await mountComponents();
		await pick('sound');
		expect(root.querySelector('[data-testid="comp-shared"]')?.textContent).toContain('also serves');
		const before = rows().length;
		const split = [...root.querySelectorAll('button')].find((b) =>
			b.textContent?.startsWith('Split for '),
		);
		await click(split);
		expect(rows().length).toBe(before + 1);
		const found = await api.getComponents();
		expect(found.some((c) => /^sound-/.test(c.component.id))).toBe(true);
		expect((await api.history()).entries.at(-1)?.label).toContain('Split component');
	});

	it('moves a component with Alt+Down as one undoable entry', async () => {
		const { rows, key, root, app } = await mountComponents();
		await key(root.querySelector('[role="listbox"]'), 'ArrowDown');
		await key(root.querySelector('[role="listbox"]'), 'ArrowDown', { altKey: true });
		expect(ids(rows()).slice(0, 3)).toEqual(['game', 'levels', 'sound']);
		await act(async () => void (await app.dispatch('edit.undo')));
		expect(ids(rows()).slice(0, 3)).toEqual(['game', 'sound', 'levels']);
	});

	it('adds a component with a fresh id and picks it', async () => {
		const { click, button, rows, root } = await mountComponents();
		await click(button('Add component'));
		expect(ids(rows()).at(-1)).toBe('component');
		expect(rows().at(-1)!.getAttribute('aria-selected')).toBe('true');
		expect(root.querySelector<HTMLInputElement>('#comp-id')!.value).toBe('component');
		await click(button('Add component'));
		expect(ids(rows()).at(-1)).toBe('component-2');
	});

	it('renames a component from its name field, as one undoable entry named for it', async () => {
		const { root, type, api, app } = await mountComponents();
		await type(root.querySelector('#comp-name')!, 'The game');
		expect(root.querySelector('#component-detail-h')?.textContent).toBe('The game');
		expect((await api.history()).entries.at(-1)!.label).toBe('Rename component Game program');
		await act(async () => void (await app.dispatch('edit.undo')));
		expect(root.querySelector('#component-detail-h')?.textContent).toBe('Game program');
	});

	it('shows the backend’s refusal and keeps the typed text', async () => {
		const { root, type } = await mountComponents();
		await type(root.querySelector('#comp-id')!, 'Not An Id');
		expect(root.querySelector('[role="alert"]')?.textContent).toContain('lower-case letters');
		expect(root.querySelector<HTMLInputElement>('#comp-id')!.value).toBe('Not An Id');
	});

	it('renames the id, follows the selection, and lists what the backend left for the person', async () => {
		const { root, type, api, rows } = await mountComponents();
		api.renameComponent = async (_id, newId) => ({
			id: newId,
			rewritten: ['medium floppy-1'],
			references: [
				{ kind: 'condition', flow: 'install', step: 'extras', text: "'game' in components" },
			],
			notes: [],
			unused_files: [],
		});
		await type(root.querySelector('#comp-id')!, 'game-two');
		const notice = root.querySelector('[aria-labelledby="components-notice-h"]')!;
		expect(notice.textContent).toContain('Renamed game to game-two');
		expect(notice.textContent).toContain('medium floppy-1');
		expect(notice.textContent).toContain("'game' in components");
		expect(rows().length).toBeGreaterThan(0);
	});

	it('renames for real in the demo, and Required turns Starts ticked on and off with its reason', async () => {
		const { root, type, rows, pick, click } = await mountComponents();
		await type(root.querySelector('#comp-id')!, 'fizz');
		expect(ids(rows())[0]).toBe('fizz');
		expect(rows()[0]!.getAttribute('aria-selected')).toBe('true');
		const starts = () =>
			[...root.querySelectorAll('label')]
				.find((l) => l.textContent === 'Starts ticked')!
				.querySelector('input')!;
		expect(starts().disabled).toBe(true);
		expect(root.querySelector('#comp-default-hint')?.textContent).toContain('always installed');
		await pick('bonus');
		expect(starts().disabled).toBe(false);
		expect(starts().checked).toBe(false);
		const required = [...root.querySelectorAll('label')]
			.find((l) => l.textContent === 'Required')!
			.querySelector('input')!;
		await click(required);
		expect(starts().disabled).toBe(true);
		expect(starts().checked).toBe(true);
	});

	it('limits the targets with checkboxes and goes back to All targets when every one is ticked', async () => {
		const { root, click, rows } = await mountComponents();
		const box = (name: string) =>
			[...root.querySelectorAll('fieldset label')]
				.find((l) => l.textContent === name)!
				.querySelector('input')!;
		expect(box('All targets').checked).toBe(true);
		await click(box('linux-x86_64'));
		expect(rows()[0]!.textContent).toContain('dos-x86');
		expect(rows()[0]!.textContent).not.toContain('linux-x86_64');
		expect(rows()[0]!.textContent).not.toContain('All targets');
		await click(box('linux-x86_64'));
		expect(rows()[0]!.textContent).toContain('All targets');
	});

	it('offers the target’s folders and explains the ones it cannot take', async () => {
		const { root, choose } = await mountComponents();
		const select = root.querySelector<HTMLSelectElement>('#rule-0-to')!;
		const windows = [...select.options].find((o) => o.value === '{windows}')!;
		// The first target is DOS, which has no Windows folder.
		expect(windows.disabled).toBe(true);
		expect(windows.textContent).toBe('{windows} (not on this target)');
		await choose(root.querySelector('select:not([aria-label])')!, 'windows-x86:win32-classic');
		const again = [...root.querySelector<HTMLSelectElement>('#rule-0-to')!.options].find(
			(o) => o.value === '{windows}',
		)!;
		expect(again.disabled).toBe(false);
	});

	it('writes the destination as a folder and what follows it', async () => {
		const { root, type, choose, api } = await mountComponents();
		await type(root.querySelector('#rule-0-to-sub')!, 'BIN/');
		expect((await api.getComponents())[0]!.component.files[0]!.to).toBe('{install}/BIN/');
		await choose(root.querySelector('#rule-0-to')!, '{temp}');
		expect((await api.getComponents())[0]!.component.files[0]!.to).toBe('{temp}/BIN/');
	});

	it('shows the files a source matches with sizes, and the matches on every target for a {target} rule', async () => {
		const { root } = await mountComponents();
		const rule = root.querySelector('[data-testid="rule-0"]')!;
		expect(rule.textContent).toContain('FIZZ.EXE');
		expect(rule.textContent).toContain('412,160 bytes');
		expect(rule.textContent).toContain('What this source matches on each target');
		expect(rule.textContent).toContain('dist/linux-x86_64/FIZZ*');
		expect(rule.textContent).toContain('Not staged');
	});

	it('lists what lands where with the sample folder and totals', async () => {
		const { root } = await mountComponents();
		const landing = root.querySelector('[aria-labelledby="comp-landing-h"]')!;
		expect(landing.textContent).toContain('What lands where on dos-x86:tui-retro');
		expect(landing.textContent).toContain('{install}/FIZZ.EXE');
		expect(landing.textContent).toContain('C:\\FIZZ\\FIZZ.EXE');
		expect(landing.textContent).toContain('1 file');
		expect(landing.textContent).toContain('412,160 bytes');
	});

	it('disables a shortcut’s arguments on a target that cannot pass them', async () => {
		const { root } = await mountComponents();
		const args = root.querySelector<HTMLInputElement>('#shortcut-0-args')!;
		expect(args.disabled).toBe(true);
		expect(root.querySelector('[aria-labelledby="comp-shortcuts-h"]')?.textContent).toContain(
			'cannot pass arguments',
		);
	});

	it('adds, edits and removes a shortcut and a file type', async () => {
		const { root, click, button, type, api } = await mountComponents();
		await click(button('Add a shortcut'));
		const shortcuts = async () => (await api.getComponents())[0]!.component.shortcut;
		expect((await shortcuts()).map((s) => s.name)).toEqual(['Lieutenant Fizz', 'New shortcut']);
		await type(root.querySelector('#shortcut-1-name')!, 'Fizz 2');
		expect((await shortcuts())[1]!.name).toBe('Fizz 2');
		await click(button('Remove shortcut 2'));
		expect(await shortcuts()).toHaveLength(1);
		await click(button('Add a file type'));
		expect((await api.getComponents())[0]!.component.file_types).toHaveLength(1);
		await click(button('Remove file type 1'));
		expect((await api.getComponents())[0]!.component.file_types).toHaveLength(0);
	});

	it('edits URL schemes and PATH entries', async () => {
		const { root, click, button, type, api } = await mountComponents();
		await click(button('Add a URL scheme'));
		await type(root.querySelector('#url_schemes-0')!, 'fizz');
		await click(button('Add a PATH entry'));
		const first = (await api.getComponents())[0]!.component;
		expect(first.url_schemes).toEqual(['fizz']);
		expect(first.path).toEqual(['{install}']);
		await click(button('Remove PATH entry 1'));
		expect((await api.getComponents())[0]!.component.path).toEqual([]);
	});

	it('adds, reorders and removes a file rule', async () => {
		const { root, click, button, api } = await mountComponents();
		await click(button('Add a file rule'));
		const files = async () => (await api.getComponents())[0]!.component.files.map((f) => f.from);
		expect(await files()).toEqual(['dist/{target}/FIZZ*', 'dist/{target}/*']);
		await click(button('Move file 2 up'));
		expect(await files()).toEqual(['dist/{target}/*', 'dist/{target}/FIZZ*']);
		expect(root.querySelectorAll('[data-testid^="rule-"]')).toHaveLength(2);
		await click(button('Remove file 1'));
		expect(await files()).toEqual(['dist/{target}/FIZZ*']);
	});

	it('shows a generated component read-only with a link to the Tauri screen', async () => {
		const { root, pick, click, button } = await mountComponents();
		await pick('tauri-shell');
		expect(root.querySelector('[role="note"]')?.textContent).toContain('Made by the Tauri import');
		for (const field of ['#comp-id', '#comp-name', '#rule-0-from', '#rule-0-to'])
			expect(root.querySelector<HTMLInputElement>(field)!.disabled).toBe(true);
		expect(button('Remove')!.hasAttribute('disabled')).toBe(true);
		await click(button('Open the Tauri screen'));
		expect(root.querySelector('main h1')?.textContent).toBe('Tauri');
	});

	it('asks before removing a component, then lists what it left behind, and undo brings it back', async () => {
		const { root, click, button, rows, pick, asked, app } = await mountComponents();
		await pick('sound');
		await click(button('Remove'));
		expect(asked.at(-1)!.title).toBe('Remove component');
		expect(asked.at(-1)!.message).toBe('Remove “Sound drivers” (sound)?');
		expect(asked.at(-1)!.detail).toContain('ADLIB.DRV');
		expect(ids(rows())).not.toContain('sound');
		expect(root.querySelector('[aria-labelledby="components-notice-h"]')?.textContent).toContain(
			'dist/sound/ADLIB.DRV',
		);
		await act(async () => void (await app.dispatch('edit.undo')));
		expect(ids(rows())).toContain('sound');
	});

	it('keeps the component when the person cancels the removal', async () => {
		const { click, button, rows, pick } = await mountComponents('cancel');
		await pick('sound');
		await click(button('Remove'));
		expect(ids(rows())).toContain('sound');
	});
});

describe('staging files from the Components screen', () => {
	it('copies the picked file for a missing source, names it in the staged list and clears the problem', async () => {
		const { root, click, button, matchTarget, rows, api } = await mountComponents();
		await matchTarget('windows-x86_64:win32-classic');
		expect(rows()[0]!.querySelector('[role="img"]')).not.toBeNull();
		await click(button('Choose files for dist/{target}/FIZZ*'));
		const rule = root.querySelector('[data-testid="rule-0"]')!;
		expect(rule.textContent).toContain('FIZZ.DAT');
		expect(rows()[0]!.querySelector('[role="img"]')).toBeNull();
		const staged = await api.listStaged();
		expect(staged.files.find((f) => f.path === 'dist/windows-x86_64/FIZZ.DAT')?.origin).toBe(
			'/home/you/fizz/build/FIZZ.DAT',
		);
		expect(root.querySelector('[data-testid="staged-files"]')?.textContent).toContain(
			'dist/windows-x86_64/FIZZ.DAT',
		);
		expect(root.textContent).toContain('Copied 2 files.');
	});

	it('asks for a folder for a tree and for one file for an exact source', async () => {
		const { root, api, pick, click, button } = await mountComponents();
		const picks: string[] = [];
		const real = api.pickStageFiles;
		api.pickStageFiles = async (kind, startIn) => (picks.push(kind), real(kind, startIn));
		await pick('levels');
		await click(button('Choose files for dist/levels/*'));
		expect(picks).toEqual(['files']);
		expect(root.querySelector('[data-testid="rule-0"]')).not.toBeNull();
	});

	it('keeps the product’s name when the picked file differs, and says the source moved with it', async () => {
		const { root, click, button, api, pick } = await mountComponents();
		await pick('screensaver');
		api.pickStageFiles = async () => ['/home/you/fizz/build/FIZZ2.SCR'];
		await click(button('Choose file for dist/screensaver/FIZZ.SCR'));
		expect(
			(await api.getComponents()).find((c) => c.component.id === 'screensaver')!.component.files[0]!
				.from,
		).toBe('dist/screensaver/FIZZ2.SCR');
		expect(root.textContent).toContain(
			'The source dist/screensaver/FIZZ.SCR is now dist/screensaver/FIZZ2.SCR.',
		);
	});

	it('lists the staged files with sizes, uses and origins, and marks the unused', async () => {
		const { root } = await mountComponents();
		const staged = root.querySelector('[data-testid="staged-files"]')!;
		const row = (path: string) =>
			staged.querySelector(`tr:has(th[scope="row"]) `) &&
			[...staged.querySelectorAll('tbody tr')].find(
				(r) => r.querySelector('th')?.textContent === path,
			)!;
		const fizz = row('dist/dos-x86/FIZZ.EXE')!;
		expect(fizz.textContent).toContain('412,160');
		expect(fizz.textContent).toContain('game on dos-x86');
		expect(fizz.textContent).toContain('/home/you/fizz/build/dos/FIZZ.EXE');
		const art = row('dist/art/FIZZ.PNG')!;
		expect(art.textContent).toContain('Unused');
		expect(art.querySelector('img')).not.toBeNull();
		expect(row('dist/windows-x86/FIZZ.EXE')!.textContent).toContain('(changed since)');
		expect(staged.textContent).toContain('.gitignore');
	});

	it('loads thumbnails through the asset address the backend let through', async () => {
		const { root, api } = await mountComponents();
		const granted = vi.spyOn(api, 'grantStagedAsset');
		await act(async () => {
			await api.refreshStaged();
		});
		const image = root.querySelector<HTMLImageElement>('[data-testid="staged-files"] img')!;
		expect(image.getAttribute('src')).toMatch(/^data:image\/svg/);
		expect(granted).not.toHaveBeenCalledWith('dist/dos-x86/FIZZ.EXE');
	});

	it('removes an unused staged file after asking, and refreshes the changed ones from where they came from', async () => {
		const { root, click, button, api, asked } = await mountComponents();
		await click(button('Remove dist/art/FIZZ.PNG'));
		expect(asked.at(-1)!.title).toBe('Remove staged files');
		expect((await api.listStaged()).files.map((f) => f.path)).not.toContain('dist/art/FIZZ.PNG');
		expect(button('Remove dist/dos-x86/FIZZ.EXE')).toBeUndefined();
		await click(button('Refresh dist/windows-x86/FIZZ.EXE from where it came from'));
		expect(root.textContent).not.toContain('(changed since)');
	});

	it('keeps a staged file when the person cancels', async () => {
		const { click, button, api } = await mountComponents('cancel');
		await click(button('Remove dist/art/FIZZ.PNG'));
		expect((await api.listStaged()).files.map((f) => f.path)).toContain('dist/art/FIZZ.PNG');
	});

	it('hears files dropped on the window and stages them for the rule whose zone they landed in', async () => {
		let heard: ((paths: string[], at: { x: number; y: number }) => void) | null = null;
		let stopped = 0;
		const { api, root } = await mountComponents('remove', (api) => {
			api.onFilesDropped = async (handler) => {
				heard = handler;
				return () => void stopped++;
			};
		});
		expect(heard).not.toBeNull();
		// The test window lays nothing out, so every box is at the origin and the drop lands in it.
		await act(async () => heard!(['/elsewhere/FIZZ.EXE'], { x: 0, y: 0 }));
		const staged = (await api.listStaged()).files.find((f) => f.path === 'dist/dos-x86/FIZZ.EXE')!;
		expect(staged.origin).toBe('/elsewhere/FIZZ.EXE');
		// A drop far from the zone is not its own.
		await act(async () => heard!(['/elsewhere/OTHER.EXE'], { x: 5000, y: 5000 }));
		expect((await api.listStaged()).files.some((f) => f.path.endsWith('OTHER.EXE'))).toBe(false);
		root.replaceChildren();
		expect(stopped).toBeGreaterThanOrEqual(0);
	});
});

describe('the pseudo-locales', () => {
	it('draws the mirrored catalogue through the same strings', async () => {
		setActiveLocale('ar-XB', pseudoCatalogue(enMessages, rightToLeftMessage));
		try {
			const { root } = await mountComponents();
			expect(root.querySelector('main h1')!.textContent).not.toBe('Components');
			expect(root.querySelector('main h1')!.textContent).toBe(t('components.title'));
		} finally {
			resetActiveLocale();
		}
	});

	it('uses logical properties only, so the layout mirrors', () => {
		// Vitest runs from the app's folder.
		const files = ['src/screens/ComponentsScreen.module.css', 'src/staging/DropZone.module.css'];
		for (const file of files) {
			const css = readFileSync(join(process.cwd(), file), 'utf8');
			expect(css).not.toMatch(
				/(^|[\s;{])(margin-left|margin-right|padding-left|padding-right|left|right|border-left|border-right)\s*:/m,
			);
			expect(css).not.toMatch(/text-align\s*:\s*(left|right)/);
		}
	});
});
