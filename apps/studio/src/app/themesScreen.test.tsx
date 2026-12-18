// @vitest-environment happy-dom
// Tests the Themes screen through the app, over the browser demo's backend: the list, the form, assets, the side picture and New theme.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import type { DialogResult, DialogSpec } from '../chrome/dialogWindow';
import { shortcutTable } from '../chrome/menuModel';
import { demoApi } from '../lib/demoApi';
import { browserSettings } from '../lib/settings';
import { startApp, type App } from './startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
	document.body.replaceChildren();
});

async function mountThemes(answer: string | null = 'remove') {
	const api = demoApi();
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
		await app.dispatch('view.themes');
	});
	const click = (el: Element | null | undefined) => act(async () => (el as HTMLElement).click());
	const button = (name: string) =>
		[...root.querySelectorAll('button')].find((b) => b.textContent === name);
	const key = (el: Element | null, k: string) =>
		act(async () => {
			el?.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }));
		});
	const tab = (id: string) => click(root.querySelector(`#themes-tab-${id}`));
	const rows = () => [...root.querySelectorAll<HTMLElement>('[role="option"]')];
	return { app, api, root, chrome, asked, click, button, key, tab, rows };
}

describe('the Themes screen', () => {
	it('is the eighth screen, with Ctrl+8 in the shortcuts table and its name in the title', async () => {
		const { root, chrome } = await mountThemes();
		expect(root.querySelector('main h1')?.textContent).toBe('Themes');
		expect(chrome.get().title).toContain('Themes');
		expect(root.querySelector('nav a[aria-current="page"]')?.textContent).toBe('Themes');
		const view = shortcutTable().find((g) => g.menu === 'View')!;
		expect(view.rows.find((r) => r.id === 'view.themes')?.keys).toEqual(['Ctrl+8']);
	});

	it('lists the themes with who uses each, and moves with the arrow keys', async () => {
		const { rows, key, root } = await mountThemes();
		const names = rows().map((r) => r.id);
		expect(names).toEqual(['theme-row-fizz-dos', 'theme-row-fizz-modern', 'theme-row-fizz-win95']);
		const win95 = rows()[2]!;
		expect(win95.textContent).toContain('Default');
		expect(win95.textContent).toMatch(/Used by \d+ targets?/);
		// The project's default theme is the one shown first, so Down from the last row stays put.
		expect(rows()[2]!.getAttribute('aria-selected')).toBe('true');
		await key(root.querySelector('[role="listbox"]'), 'ArrowUp');
		expect(root.querySelector('#theme-detail-h')?.textContent).toBe('Fizz Windows 11');
		await key(root.querySelector('[role="listbox"]'), 'Home');
		expect(root.querySelector('#theme-detail-h')?.textContent).toBe('Fizz DOS');
	});

	it('edits the name, one undoable change each, and undo puts it back', async () => {
		const { root, app, api } = await mountThemes();
		const input = root.querySelector<HTMLInputElement>('#theme-name')!;
		expect(input.value).toBe('Fizz Windows 95');
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
				input,
				'Fizz 95',
			);
			input.dispatchEvent(new Event('input', { bubbles: true }));
		});
		await act(async () => {
			input.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
		});
		expect((await api.getTheme('fizz-win95')).summary.name).toBe('Fizz 95');
		expect(root.querySelector('#theme-detail-h')?.textContent).toBe('Fizz 95');
		await act(async () => void (await app.dispatch('edit.undo')));
		expect(root.querySelector('#theme-detail-h')?.textContent).toBe('Fizz Windows 95');
	});

	it('shows the side picture at its true size with the backend’s numbers and no findings for a dark foot', async () => {
		const { root, tab } = await mountThemes();
		await tab('side');
		const wizard = root.querySelector<HTMLElement>('[data-testid="side-wizard"]')!;
		expect(wizard.getAttribute('aria-label')).toBe('The Windows 95 wizard at 500 by 380 pixels');
		const picture = root.querySelector<HTMLImageElement>('[data-testid="side-picture"]')!;
		expect(picture.getAttribute('width')).toBe('164');
		expect(picture.getAttribute('height')).toBe('328');
		expect(root.textContent).toContain('Step 2 of 6');
		expect(root.textContent).toContain('The picture passes the check');
		expect(root.querySelector('[role="alert"]')).toBeNull();
	});

	it('warns about a light foot and a picture that breaks the limits, from the backend’s findings', async () => {
		const { root, tab, click, button } = await mountThemes();
		await tab('assets');
		// The demo's file picker hands out a light-footed picture first, then one that is too big.
		await click(button('Import a file…'));
		const light = root.querySelector('tr[data-asset="assets/light-foot.bmp"]');
		expect(light).not.toBeNull();
		await click(
			[...light!.querySelectorAll('button')].find((b) => b.textContent === 'Use as side picture'),
		);
		await tab('side');
		const alert = root.querySelector('[role="alert"]')!;
		expect(alert.textContent).toContain('light-foot');
		expect(alert.textContent).toContain('light');
		await tab('assets');
		await click(button('Import a file…'));
		const big = root.querySelector('tr[data-asset="assets/broken-too-big.bmp"]')!;
		await click(
			[...big.querySelectorAll('button')].find((b) => b.textContent === 'Use as side picture'),
		);
		await tab('side');
		expect(root.querySelector('[role="alert"]')!.textContent).toContain('bad-side-image');
		// No usable size, so no window size is claimed.
		expect(root.querySelector('[data-testid="side-wizard"]')!.getAttribute('aria-label')).toContain(
			'400 by 700',
		);
	});

	it('lists assets with what uses them, and asks before removing one', async () => {
		const { root, tab, click, asked, api } = await mountThemes();
		await tab('assets');
		const side = root.querySelector('tr[data-asset="side.bmp"]')!;
		expect(side.textContent).toContain('the side picture');
		expect(root.querySelector('tr[data-asset="assets/theme.mod"]')!.textContent).toContain(
			'the music',
		);
		await click([...side.querySelectorAll('button')].find((b) => b.textContent === 'Remove…'));
		expect(asked).toHaveLength(1);
		expect(asked[0]!.detail).toContain('win32.side_image');
		expect((await api.getTheme('fizz-win95')).assets.some((a) => a.name === 'side.bmp')).toBe(
			false,
		);
		// The theme now names a picture that is not there, and says so.
		expect((await api.getTheme('fizz-win95')).problems[0]!.code).toBe('bad-side-image');
		await act(async () => void (await api.undo()));
		expect((await api.getTheme('fizz-win95')).assets.some((a) => a.name === 'side.bmp')).toBe(true);
	});

	it('removes nothing when the person cancels', async () => {
		const { root, tab, click, api } = await mountThemes('cancel');
		await tab('assets');
		const row = root.querySelector('tr[data-asset="assets/theme.mod"]')!;
		await click([...row.querySelectorAll('button')].find((b) => b.textContent === 'Remove…'));
		expect(
			(await api.getTheme('fizz-win95')).assets.some((a) => a.name === 'assets/theme.mod'),
		).toBe(true);
	});

	it('edits theme.toml as text and saves it as one change', async () => {
		const { root, tab, click, button, api } = await mountThemes();
		await tab('toml');
		const area = root.querySelector<HTMLTextAreaElement>('#theme-toml')!;
		expect(area.value).toContain('id        = "fizz-win95"');
		expect(button('Save')?.disabled).toBe(true);
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(
				area,
				`${area.value}\n# added by hand\n`,
			);
			area.dispatchEvent(new Event('input', { bubbles: true }));
		});
		expect(button('Save')?.disabled).toBe(false);
		await click(button('Save'));
		expect((await api.getTheme('fizz-win95')).toml).toContain('# added by hand');
		expect(button('Save')?.disabled).toBe(true);
	});

	it('makes a theme from a template and picks it', async () => {
		const { root, click, button, api } = await mountThemes();
		await click(button('New theme'));
		const id = root.querySelector<HTMLInputElement>('#new-theme-param-theme\\.id')!;
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(id, 'mine');
			id.dispatchEvent(new Event('input', { bubbles: true }));
		});
		await click(button('Create theme'));
		expect((await api.listThemes()).map((x) => x.id)).toContain('mine');
		expect(root.querySelector('#theme-detail-h')?.textContent).toBe('mine');
		expect(root.querySelector('#new-theme-h')).toBeNull();
		await act(async () => void (await api.undo()));
		expect((await api.listThemes()).map((x) => x.id)).not.toContain('mine');
	});
});
