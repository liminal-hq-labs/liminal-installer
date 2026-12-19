// @vitest-environment happy-dom
// Tests what a newcomer meets first: the empty page's two buttons, each screen starting at its top, a reload returning to
// its screen, and Preferences opening at a page.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import { demoApi } from '../lib/demoApi';
import { browserSettings } from '../lib/settings';
import { openPreferences, setPreferencesOpener } from '../preferences/openPreferences';
import { PreferencesScreen } from '../preferences/PreferencesScreen';
import { testHost, testPort } from '../preferences/testPort';
import { startApp, type App, type StartOptions } from './startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
	cleanup();
	document.body.replaceChildren();
});

async function boot(options: Partial<StartOptions> = {}, empty = false) {
	const api = demoApi({ fresh: true });
	if (empty)
		api.projectSummary = async () => {
			throw new Error('no project is open');
		};
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api, ...options });
	});
	return { app, root };
}

const memory = () => {
	const data = new Map<string, string>();
	return {
		getItem: (k: string) => data.get(k) ?? null,
		setItem: (k: string, v: string) => void data.set(k, v),
	};
};

describe('the empty page', () => {
	it('offers New project beside Open project, and the button runs the same command as the menu', async () => {
		const newProject = vi.fn();
		const { root } = await boot({ newProject }, true);
		const buttons = [...root.querySelectorAll('main section button')].map((b) => b.textContent);
		expect(buttons).toEqual(['Open project…', 'New project…']);
		await act(async () => {
			(root.querySelectorAll('main section button')[1] as HTMLButtonElement).click();
		});
		expect(newProject).toHaveBeenCalledTimes(1);
	});

	it('shows only Open project when the page has no way to make a project', async () => {
		const { root } = await boot({}, true);
		expect([...root.querySelectorAll('main section button')].map((b) => b.textContent)).toEqual([
			'Open project…',
		]);
	});
});

describe('moving between screens', () => {
	it('starts each screen at its top', async () => {
		const { app, root } = await boot();
		const main = root.querySelector('main')!;
		await act(async () => {
			await app.dispatch('view.flow');
		});
		main.scrollTop = 690;
		await act(async () => {
			await app.dispatch('view.layouts');
		});
		expect(main.scrollTop).toBe(0);
	});

	it('comes back to the screen it was on after a reload', async () => {
		const screenStorage = memory();
		const first = await boot({ screenStorage });
		await act(async () => {
			await first.app.dispatch('view.components');
		});
		expect(first.root.querySelector('nav a[aria-current="page"]')?.textContent).toBe('Components');
		first.root.remove();
		const second = await boot({ screenStorage });
		expect(second.root.querySelector('nav a[aria-current="page"]')?.textContent).toBe('Components');
	});

	it('starts on the Overview with nothing kept, or a kept path that is no screen', async () => {
		const storage = memory();
		storage.setItem('liminal-installer-studio.screen', '/nowhere');
		const { root } = await boot({ screenStorage: storage });
		expect(root.querySelector('nav a[aria-current="page"]')?.textContent).toBe('Overview');
	});
});

describe('opening Preferences at a page', () => {
	it('hands the page to the shell, and says so when no shell can open it', async () => {
		expect(await openPreferences('runtimes')).toBe(false);
		const opener = vi.fn();
		const remove = setPreferencesOpener(opener);
		expect(await openPreferences('runtimes')).toBe(true);
		expect(opener).toHaveBeenCalledWith('runtimes');
		await openPreferences();
		expect(opener).toHaveBeenLastCalledWith('general');
		remove();
		expect(await openPreferences('runtimes')).toBe(false);
	});

	it('shows the Runtimes page, saying what a runtime is, when it is opened there', async () => {
		render(<PreferencesScreen port={testPort()} host={testHost()} initialId="runtimes" />);
		expect(await screen.findByRole('heading', { level: 2, name: 'Runtimes' })).toBeTruthy();
		expect(document.body.textContent).toContain('A runtime is the setup program');
		expect(screen.getByRole('textbox', { name: 'DOS runtime' })).toBeTruthy();
		expect(screen.getByRole('textbox', { name: 'Docker (optional)' })).toBeTruthy();
	});
});
