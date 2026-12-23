// @vitest-environment happy-dom
// Tests the Runtime screen through the app, over the browser demo's backend: the cards, a choice and its refusal, the settings, the fallback, the matrix and the side-by-side pair.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import { shortcutTable } from '../chrome/menuModel';
import { resetActiveLocale, setActiveLocale } from '../i18n/active';
import { enMessages, t } from '../i18n/messages';
import { accentMessage, pseudoCatalogue, rightToLeftMessage } from '../i18n/pseudo';
import type { Api } from '../lib/api';
import { demoApi } from '../lib/demoApi';
import { FAKE_OPTIONS } from '../lib/fakeRuntime';
import { previewForOption, previewForOutcome } from '../lib/runtimeWording';
import { browserSettings } from '../lib/settings';
import { startApp, type App } from './startApp';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
	document.body.replaceChildren();
	resetActiveLocale();
});

const WEB = 'windows-x86_64:web';
const CLASSIC = 'windows-x86_64:win32-classic';

async function mountRuntime(
	target: string = WEB,
	locale?: 'en-XA' | 'ar-XB',
	adjust?: (api: Api) => void,
) {
	if (locale)
		setActiveLocale(
			locale,
			pseudoCatalogue(enMessages, locale === 'en-XA' ? accentMessage : rightToLeftMessage),
		);
	const api = demoApi();
	adjust?.(api);
	const chrome = createChromeStore(browserSettings(undefined));
	await chrome.init();
	const root = document.createElement('div');
	document.body.append(root);
	let app!: App;
	await act(async () => {
		app = await startApp(root, chrome, { header: false, api });
	});
	await act(async () => {
		await app.dispatch('view.runtime');
	});
	const choose = async (select: Element, value: string) => {
		await act(async () => {
			Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!.call(
				select,
				value,
			);
			select.dispatchEvent(new Event('change', { bubbles: true }));
		});
	};
	const click = (el: Element | null | undefined) => act(async () => (el as HTMLElement).click());
	const key = (el: Element | null, k: string) =>
		act(async () => {
			el?.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }));
		});
	const flush = () => act(async () => new Promise((resolve) => setTimeout(resolve, 20)));
	const card = (option: string) => root.querySelector<HTMLElement>(`#runtime-card-${option}`)!;
	const cards = () => [...root.querySelectorAll<HTMLElement>('[role="radio"]')];
	const pickTarget = async (id: string) => {
		await choose(root.querySelector('main select')!, id);
		await flush();
	};
	await pickTarget(target);
	return { app, api, root, chrome, choose, click, key, flush, card, cards, pickTarget };
}

const useTheme = (wrap: HTMLElement) =>
	[...wrap.querySelectorAll('button')].find((b) => b.textContent === 'Choose with this theme');

describe('the Runtime screen', () => {
	it('is a screen of its own, with Ctrl+0 in the shortcuts table and its name in the title', async () => {
		const { root, chrome } = await mountRuntime();
		expect(root.querySelector('main h1')?.textContent).toBe('Runtime');
		expect(chrome.get().title).toContain('Runtime');
		expect(root.querySelector('nav a[aria-current="page"]')?.textContent).toBe('Runtime');
		const view = shortcutTable().find((g) => g.menu === 'View')!;
		expect(view.rows.find((r) => r.id === 'view.runtime')?.keys).toEqual(['Ctrl+0']);
	});

	it('draws a card for each option the target may choose, with the four honest lines', async () => {
		const { cards, card } = await mountRuntime();
		expect(cards().map((c) => c.dataset.option)).toEqual([
			'win32-classic',
			'win32-modern',
			'web-native',
			'winui3',
			'lintel',
		]);
		const web = card('web-native');
		expect(web.getAttribute('aria-checked')).toBe('true');
		expect(web.getAttribute('aria-label')).toBe('Web window, native fit, Ready');
		const lines = [...web.querySelectorAll('dt, dd')].map((x) => x.textContent);
		expect(lines).toEqual([
			'Size',
			'About 14.1 MB, an estimate',
			'Needs',
			'Microsoft Edge WebView2: part of Windows 11, and may be missing on Windows 10',
			'Runs on',
			'Windows 10, build 17763 and later, 64-bit only',
			'On older Windows',
			'Runs the fallback target, or says it needs a newer Windows and stops',
		]);
		const classic = [...card('win32-classic').querySelectorAll('dd')].map((x) => x.textContent);
		expect(classic[0]).toBe('About 218 KB, an estimate, 82 KB compressed');
		expect(classic[1]).toBe('Nothing');
		expect(classic[2]).toBe('Windows 95 and later');
		const winui = card('winui3');
		expect(winui.textContent).toContain('About 68 MB, an estimate, in 240 files, 26 MB compressed');
		expect(winui.textContent).toContain(
			'Ships Microsoft’s Windows App SDK under its licence terms.',
		);
		expect(winui.textContent).toContain('Experimental');
	});

	it('offers Lintel as an experimental option with its lines, and chooses it with the Accent setting', async () => {
		const { root, card, click, flush, choose } = await mountRuntime();
		const lintel = card('lintel');
		expect(lintel.getAttribute('aria-disabled')).toBeNull();
		expect(lintel.getAttribute('aria-label')).toBe('Lintel canvas, Experimental');
		expect([...lintel.querySelectorAll('dd')].map((x) => x.textContent)).toEqual([
			'About 12.5 MB, an estimate',
			'Nothing',
			'Windows 10, build 17763 and later, 64-bit only',
			'Runs the fallback target, or says it needs a newer Windows and stops',
		]);
		expect(lintel.textContent).toContain('Lintel draws its own title bar.');
		expect(lintel.textContent).toContain('No Mica or Acrylic yet.');
		// The demo has no canvas runner, so the card is the approximate look, badged as such.
		const thumb = lintel.querySelector('[data-lintel="approximate"]')!;
		expect(thumb.textContent).toContain('Approximate: Lintel draws this page itself');
		expect(thumb.querySelector('[data-frame="win11"]')).not.toBeNull();
		// The web target names a fallback first: choosing Lintel keeps it and the window settings.
		const add = [...root.querySelectorAll('button')].find(
			(b) => b.textContent === 'Add a classic fallback',
		);
		await click(add);
		await flush();
		await choose(
			root.querySelector<HTMLSelectElement>('[data-field="window.accent"] select')!,
			'theme',
		);
		await flush();
		await click(card('lintel'));
		await flush();
		expect(card('lintel').getAttribute('aria-checked')).toBe('true');
		const fields = [...root.querySelectorAll<HTMLElement>('[data-field]')].map(
			(f) => f.dataset.field,
		);
		expect(fields).toEqual(['window.accent']);
		expect(
			root.querySelector<HTMLSelectElement>('[data-field="window.accent"] select')!.value,
		).toBe('theme');
		const fallback = [...root.querySelectorAll<HTMLSelectElement>('select')].find(
			(s) => s.labels?.[0]?.textContent === 'Fallback target',
		)!;
		expect(fallback.value).toBe('windows-x86:win32-classic');
		const rows = root.querySelector('[data-testid="runtime-matrix"]')!;
		expect(rows.querySelector('[data-os="windows11"]')!.textContent).toContain('The Lintel window');
	});

	it('shows the Lintel runner’s own frame inside the marked frame when the backend draws one', async () => {
		const asked: unknown[] = [];
		const { card, flush } = await mountRuntime(WEB, undefined, (api) => {
			api.realRenderTools = async () => [{ runtime: 'canvas', ready: true, missing: [], hint: '' }];
			api.realRenderStart = async (target, step, _state, options) => {
				asked.push({ target, step, options });
				return {
					job: 'render-1',
					key: 'k',
					target,
					step,
					state: 'done',
					elapsed_ms: 0,
					image: {
						key: 'k',
						runtime: 'canvas',
						path: '/cache/k.png',
						png_base64: '',
						elapsed_ms: 30,
						stages: [],
						cached: true,
					},
				};
			};
			api.realRenderImageSrc = (image) => image.path;
		});
		await flush();
		const thumb = card('lintel').querySelector('[data-lintel="frame"]')!;
		expect(thumb.querySelector('[data-frame="win11"] img')?.getAttribute('src')).toBe(
			'/cache/k.png',
		);
		expect(thumb.textContent).toContain('Drawn by the Lintel runner');
		expect(asked[0]).toMatchObject({ target: WEB, step: 'welcome', options: { lintel: true } });
	});

	it('moves between cards with the arrow keys and chooses the one in focus with Enter', async () => {
		const { root, card, key, flush } = await mountRuntime(CLASSIC);
		expect(card('win32-classic').getAttribute('aria-checked')).toBe('true');
		expect(card('win32-classic').tabIndex).toBe(0);
		expect(card('win32-modern').tabIndex).toBe(-1);
		card('win32-classic').focus();
		await key(card('win32-classic'), 'ArrowRight');
		await flush();
		expect(document.activeElement?.id).toBe('runtime-card-win32-modern');
		// Moving does not choose.
		expect(card('win32-classic').getAttribute('aria-checked')).toBe('true');
		await key(card('win32-modern'), 'Enter');
		await flush();
		expect(card('win32-modern').getAttribute('aria-checked')).toBe('true');
		expect(card('win32-classic').getAttribute('aria-checked')).toBe('false');
		expect(root.querySelector('[data-field="win32.look"] select')!).toHaveProperty('value', 'auto');
		await key(card('win32-modern'), 'End');
		await flush();
		expect(document.activeElement?.id).toBe('runtime-card-lintel');
		await key(card('lintel'), 'Home');
		await flush();
		expect(document.activeElement?.id).toBe('runtime-card-win32-classic');
	});

	it('mirrors the arrow keys in a right-to-left locale', async () => {
		const { card, key, flush } = await mountRuntime(CLASSIC, 'ar-XB');
		document.documentElement.dir = 'rtl';
		try {
			card('win32-classic').focus();
			await key(card('win32-classic'), 'ArrowLeft');
			await flush();
			expect(document.activeElement?.id).toBe('runtime-card-win32-modern');
		} finally {
			document.documentElement.dir = '';
		}
	});

	it('gives every card an accessible name and describes it by its lines', async () => {
		const { cards } = await mountRuntime();
		for (const c of cards()) {
			expect(c.getAttribute('aria-label')).toMatch(/\S, \S/);
			const described = document.getElementById(c.getAttribute('aria-describedby')!);
			expect(described?.textContent).toContain('Size');
		}
		const group = document.querySelector('[role="radiogroup"]')!;
		expect(group.getAttribute('aria-label')).toBe(`Runtime options for ${WEB}`);
	});

	it('does not refuse the WinUI 3 card for a theme that does not list it', async () => {
		const { card } = await mountRuntime();
		expect(card('winui3').textContent).not.toContain('does not list renderer');
	});

	it('offers the themes that can draw an option the target’s theme cannot, and shows the backend’s refusal', async () => {
		const { root, card, choose, click, flush } = await mountRuntime();
		const classic = card('win32-classic');
		expect(classic.textContent).toContain('theme fizz-modern does not list renderer');
		const wrap = classic.parentElement!;
		const theme = wrap.querySelector<HTMLSelectElement>('select')!;
		expect([...theme.options].map((o) => o.value)).toEqual(['fizz-win95']);
		await choose(theme, 'fizz-win95');
		await click(useTheme(wrap));
		await flush();
		// This project already has a Classic target, which the backend refuses, and the card says why.
		expect(root.querySelector('[role="alert"]')?.textContent).toContain(
			`the project already has a target ${CLASSIC}`,
		);
		expect(card('web-native').getAttribute('aria-checked')).toBe('true');
	});

	it('chooses an option with a theme that can draw it, and follows the target to its new name', async () => {
		const { api, root, card, click, flush, choose } = await mountRuntime(WEB);
		// With the project's own Classic target gone and an output both build, the swap is allowed.
		await act(async () => {
			await api.removeTarget(CLASSIC, 'Remove');
			await api.updateTarget(WEB, { outputs: ['setup-exe'] }, 'Outputs');
		});
		await flush();
		const wrap = card('win32-classic').parentElement!;
		await choose(wrap.querySelector('select')!, 'fizz-win95');
		await click(useTheme(wrap));
		await flush();
		expect(root.querySelector('[role="alert"]')).toBeNull();
		expect(root.querySelector<HTMLSelectElement>('main select')!.value).toBe(CLASSIC);
		expect(card('win32-classic').getAttribute('aria-checked')).toBe('true');
		expect(card('web-native').getAttribute('aria-checked')).toBe('false');
		expect(root.querySelector('[role="alert"]')).toBeNull();
	});

	it('writes a setting only after the backend accepts it, and says why when it does not', async () => {
		const { root, choose, flush } = await mountRuntime();
		const backdrop = () =>
			root.querySelector<HTMLSelectElement>('[data-field="window.backdrop"] select')!;
		expect(backdrop().value).toBe('mica');
		expect(root.querySelector('[data-field="window.backdrop"]')!.textContent).toContain(
			'Default: Mica',
		);
		await choose(backdrop(), 'acrylic');
		await flush();
		expect(backdrop().value).toBe('acrylic');
		const row = root.querySelector('[data-field="window.backdrop"]')!;
		expect(row.textContent).toContain('Written in installer.toml');
		await act(async () => {
			[...row.querySelectorAll('button')].find((b) => b.textContent === 'Use the default')!.click();
		});
		await flush();
		expect(backdrop().value).toBe('mica');
		// A value the backend refuses is not saved, and its sentence is shown.
		const bad = document.createElement('option');
		bad.value = 'glass';
		backdrop().append(bad);
		await choose(backdrop(), 'glass');
		await flush();
		expect(root.querySelector('[role="alert"]')?.textContent).toContain(
			'Not saved: glass is not a value of window.backdrop',
		);
		expect(backdrop().value).toBe('mica');
	});

	it('words a setting’s warning without refusing it', async () => {
		const { root, choose, flush } = await mountRuntime();
		const policy = () =>
			root.querySelector<HTMLSelectElement>('[data-field="window.webview2"] select')!;
		expect(policy().value).toBe('bootstrap');
		await choose(policy(), 'fallback');
		await flush();
		expect(policy().value).toBe('fallback');
		expect(root.querySelector('[role="status"]')?.textContent).toContain(
			'Saved, with a warning: this target runs its fallback when WebView2 is missing, but names no fallback',
		);
	});

	it('links a fallback in one step, then takes it out', async () => {
		const { root, click, flush, choose } = await mountRuntime();
		const add = () =>
			[...root.querySelectorAll('button')].find((b) => b.textContent === 'Add a classic fallback');
		expect(add()).toBeDefined();
		await click(add());
		await flush();
		const fallback = [...root.querySelectorAll<HTMLSelectElement>('select')].find(
			(s) => s.labels?.[0]?.textContent === 'Fallback target',
		)!;
		expect(fallback.value).toBe('windows-x86:win32-classic');
		expect(add()).toBeUndefined();
		// With a fallback, the older Windows rows run it.
		const older = root.querySelector('[data-os="windows9x"]')!;
		expect(older.textContent).toContain('The fallback target runs');
		expect(older.textContent).toContain('windows-x86:win32-classic');
		await choose(fallback, '');
		await flush();
		expect(root.querySelector('[data-os="windows9x"]')!.textContent).toContain(
			'A message says what is needed, and setup stops',
		);
	});

	it('shows every row of the matrix with how sure it is, the unverified ones too', async () => {
		const { root } = await mountRuntime();
		const rows = [...root.querySelectorAll<HTMLElement>('[data-testid="runtime-matrix"] tbody tr')];
		expect(rows.map((r) => r.dataset.os)).toEqual([
			'windows9x',
			'nt4-and2000',
			'xp',
			'vista-to81',
			'windows10-before1809',
			'windows10-from1809',
			'windows11',
			'windows10-and11-x86',
			'windows11-arm64',
		]);
		const certainty = (os: string) => rows.find((r) => r.dataset.os === os)!.dataset.certainty;
		expect(certainty('windows11')).toBe('verified');
		expect(certainty('windows9x')).toBe('not-verified');
		expect(rows.find((r) => r.dataset.os === 'windows11')!.textContent).toContain('Verified');
		expect(rows.find((r) => r.dataset.os === 'windows9x')!.textContent).toContain('Not verified');
		expect(rows.find((r) => r.dataset.os === 'windows9x')!.textContent).toContain(
			'Windows 95, 98 and Me',
		);
	});

	it('draws Windows 11 beside an older Windows, which the person can change', async () => {
		const { root, choose, flush } = await mountRuntime(CLASSIC);
		const pair = () => root.querySelector('[data-testid="runtime-compare"]')!;
		const order = () =>
			[...pair().querySelectorAll<HTMLElement>('figure')].map((f) => f.dataset.os);
		// Classic Windows reaches back to Windows 95, so that is where the lower picture starts.
		expect(order()).toEqual(['windows11', 'windows9x']);
		const against = root
			.querySelector<HTMLSelectElement>('[data-testid="runtime-compare"]')!
			.parentElement!.querySelector('select')!;
		await choose(against, 'xp');
		await flush();
		expect(order()).toEqual(['windows11', 'xp']);
		expect(pair().querySelectorAll('figure')[1]!.textContent).toContain('Windows XP');
	});

	it('starts the lower picture on the fallback when the web window has one, and on the oldest row it reaches', async () => {
		const { root, click, flush } = await mountRuntime();
		const lower = () =>
			root.querySelectorAll<HTMLElement>('[data-testid="runtime-compare"] figure')[1]!;
		// With no fallback, Windows 10 1809 is the oldest row the web window reaches.
		expect(lower().dataset.os).toBe('windows10-from1809');
		await click(
			[...root.querySelectorAll('button')].find((b) => b.textContent === 'Add a classic fallback'),
		);
		await flush();
		expect(lower().dataset.os).toBe('windows9x');
		expect(lower().textContent).toContain('The fallback target runs');
	});

	it('says there is no window to show when an older Windows stops with a message', async () => {
		const { root, choose, flush } = await mountRuntime();
		const against = root
			.querySelector('[data-testid="runtime-compare"]')!
			.parentElement!.querySelector('select')!;
		await choose(against, 'windows9x');
		await flush();
		const lower = root.querySelectorAll<HTMLElement>('[data-testid="runtime-compare"] figure')[1]!;
		expect(lower.textContent).toContain(
			'No window to show: A message says what is needed, and setup stops.',
		);
		expect(lower.querySelector('[data-frame]')).toBeNull();
	});
});

describe('the previews', () => {
	it('pass the frame for their option, and the real frame for Lintel', () => {
		const specs = Object.fromEntries(FAKE_OPTIONS.map((o) => [o.id, previewForOption(o)] as const));
		expect(specs['win32-modern']).toMatchObject({
			renderer: 'win32-classic',
			win32Look: 'modern',
			frame: 'win11',
		});
		expect(specs['web-native']).toMatchObject({ renderer: 'web', frame: 'win11' });
		expect(specs['winui3']).toMatchObject({ renderer: 'winui3', frame: 'win11', badge: true });
		expect(specs['lintel']).toMatchObject({ lintel: true, renderer: 'web', frame: 'win11' });
		expect(specs['lintel']!.placeholder).toBeUndefined();
		// On Linux the Lintel window has no Windows frame round it.
		const lintel = FAKE_OPTIONS.find((o) => o.id === 'lintel')!;
		expect(
			previewForOption({ ...lintel, reach: { name: 'linux', build: null, x64_only: true } }).frame,
		).toBe('none');
		expect(previewForOutcome('canvas-window', 'windows11', null)).toMatchObject({ lintel: true });
		// The Windows 95, Windows 3.1 and DOS looks are whole windows or screens of their own.
		for (const id of ['win32-classic', 'win16', 'dos-text'])
			expect(specs[id]!.frame).toBeUndefined();
	});

	it('draw the frame Windows would, by the Windows the row names', () => {
		expect(previewForOutcome('web-window', 'windows11', null)?.frame).toBe('win11');
		expect(previewForOutcome('web-window', 'windows10-from1809', null)?.frame).toBe('win10');
		expect(previewForOutcome('modern-look', 'windows11', null)).toMatchObject({
			win32Look: 'modern',
		});
		expect(previewForOutcome('runs-fallback', 'xp', 'win32-classic')).toMatchObject({
			renderer: 'win32-classic',
			win32Look: 'classic',
		});
		expect(previewForOutcome('message', 'xp', null)).toBeNull();
		expect(previewForOutcome('not-built', 'windows11', null)).toBeNull();
	});

	it('are drawn inside a marked frame on the cards that carry one', async () => {
		const { card } = await mountRuntime();
		expect(card('web-native').querySelector('[data-frame="win11"]')).not.toBeNull();
		expect(card('winui3').querySelector('[data-frame="win11"]')).not.toBeNull();
		expect(card('win32-modern').querySelector('[data-frame="win11"]')).not.toBeNull();
		expect(card('win32-classic').querySelector('[data-frame]')).toBeNull();
		expect(card('lintel').querySelector('[data-frame="win11"]')).not.toBeNull();
		expect(card('lintel').querySelector('[data-placeholder="lintel"]')).toBeNull();
	});
});

describe('the Overview', () => {
	it('names each target’s runtime in the Targets table and opens the screen at that target', async () => {
		const { app, root, flush, click } = await mountRuntime();
		await act(async () => {
			await app.dispatch('view.project');
		});
		await flush();
		const link = root.querySelector<HTMLElement>(
			`button[aria-label="Web window, native fit: choose the runtime of ${WEB}"]`,
		)!;
		expect(link.textContent).toBe('Web window, native fit');
		const classic = root.querySelector(
			`button[aria-label="Classic Windows: choose the runtime of ${CLASSIC}"]`,
		);
		expect(classic?.textContent).toBe('Classic Windows');
		await click(link);
		await flush();
		expect(root.querySelector('main h1')?.textContent).toBe('Runtime');
		expect(root.querySelector<HTMLSelectElement>('main select')!.value).toBe(WEB);
	});
});

describe('the pseudo-locales', () => {
	it('draw the screen through the same strings, accented and lengthened', async () => {
		const { root, card } = await mountRuntime(WEB, 'en-XA');
		expect(root.querySelector('main h1')!.textContent).toBe(t('runtime.title'));
		expect(root.querySelector('main h1')!.textContent).not.toBe('Runtime');
		expect(card('web-native').getAttribute('aria-label')).toBe(
			t('runtime.card.label', {
				name: t('runtime.option.web-native'),
				status: t('runtime.status.ready'),
			}),
		);
		expect(card('lintel').textContent).toContain(t('runtime.card.lintelApproximate'));
	});

	it('draw it mirrored for a right-to-left locale', async () => {
		const { root } = await mountRuntime(WEB, 'ar-XB');
		expect(root.querySelector('main h1')!.textContent).toBe(t('runtime.title'));
	});

	it('uses logical properties only, so the layout mirrors', () => {
		const css = readFileSync(join('src/screens/runtime/Runtime.module.css'), 'utf8');
		expect(css).not.toMatch(/\b(margin|padding|border)-(left|right)\b/);
		expect(css).not.toMatch(/(^|[\s;{])(left|right)\s*:/m);
		expect(css).not.toMatch(/text-align:\s*(left|right)/);
	});
});

describe('the screen holds no rule', () => {
	it('has no check that reads a Windows build, a size limit or an option id beyond words and keys', () => {
		const files = (dir: string): string[] =>
			readdirSync(dir).flatMap((name) => {
				const path = join(dir, name);
				return statSync(path).isDirectory() ? files(path) : [path];
			});
		const source = files('src/screens/runtime')
			.concat('src/screens/RuntimeScreen.tsx', 'src/stores/runtime.ts')
			.filter((f) => f.endsWith('.tsx') || f.endsWith('.ts'))
			.map((f) => readFileSync(f, 'utf8'))
			.join('\n');
		expect(source).not.toMatch(/17763|\.build\s*[<>=]/);
		expect(source).not.toMatch(/option\.id\s*===|\.id\s*===\s*'(web|winui3|lintel|win32)/);
	});
});
