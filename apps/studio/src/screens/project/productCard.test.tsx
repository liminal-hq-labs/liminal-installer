// @vitest-environment happy-dom
// Tests the Overview's Product card and "What SETUP.EXE will show" panel over the browser demo: each field saves through the
// backend's command as one undoable edit, the icon picker and a drop choose a file, the checks the backend reports show against the
// field, and the panel draws the identity the backend returns for the target picked.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { startApp, type App } from '../../app/startApp';
import { createChromeStore } from '../../chrome/chromeStore';
import { demoApi } from '../../lib/demoApi';
import { browserSettings } from '../../lib/settings';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
	document.body.replaceChildren();
});

type Drop = (paths: string[], at: { x: number; y: number }) => void;

async function mountOverview() {
	const api = demoApi();
	const calls: string[] = [];
	const wrap = <K extends 'setProductField' | 'setProductIcon' | 'installerIdentity'>(name: K) => {
		const original = api[name] as (...args: never[]) => Promise<unknown>;
		(api as unknown as Record<string, unknown>)[name] = (...args: unknown[]) => {
			calls.push(`${name}(${args.map((a) => JSON.stringify(a)).join(', ')})`);
			return original(...(args as never[]));
		};
	};
	wrap('setProductField');
	wrap('setProductIcon');
	wrap('installerIdentity');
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
	const settle = () => act(async () => new Promise((resolve) => setTimeout(resolve, 0)));
	await settle();
	const input = (field: string) => root.querySelector<HTMLInputElement>(`#product-${field}`)!;
	const type = (el: HTMLInputElement, value: string) =>
		act(async () => {
			Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(el, value);
			el.dispatchEvent(new Event('input', { bubbles: true }));
		});
	const blur = (el: Element) =>
		act(async () => {
			el.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
		});
	const click = (el: Element | null | undefined) =>
		act(async () => {
			(el as HTMLElement).click();
		});
	const button = (label: string) =>
		[...root.querySelectorAll('button')].find(
			(b) => b.getAttribute('aria-label') === label || b.textContent === label,
		);
	// The page has no layout here, so each drop zone is given a box: the setup icon's at x 0 to 10, the uninstall icon's at 20 to 30.
	for (const [which, left] of [
		['setup icon', 0],
		['uninstall icon', 20],
	] as const) {
		const zone = root.querySelector(`[aria-label="Drop zone for the ${which}"]`)!;
		zone.getBoundingClientRect = () => ({ left, right: left + 10, top: 0, bottom: 10 }) as DOMRect;
	}
	const drop = (paths: string[], x = 5) =>
		act(async () => heard.forEach((handler) => handler(paths, { x, y: 5 })));
	const card = () => root.querySelector<HTMLElement>('[aria-labelledby="product-h"]')!;
	const panel = () => root.querySelector<HTMLElement>('[aria-labelledby="identity-h"]')!;
	return { app, api, root, calls, settle, input, type, blur, click, button, drop, card, panel };
}

describe('the Product card', () => {
	it('shows the fields the backend returns, and the two icons as the Liminal default', async () => {
		const m = await mountOverview();
		expect(m.input('name').value).toBe('Lieutenant Fizz — Episode One');
		expect(m.input('publisher').value).toBe('Liminal HQ');
		expect(m.input('licence').value).toBe('LICENCE.TXT');
		expect(m.input('homepage').value).toBe('');
		// An empty box says what the build uses instead, as the backend's identity says it.
		expect(m.input('copyright').placeholder).toBe('Default: © Liminal HQ');
		expect(m.input('description').placeholder).toContain('Default: ');
		const wells = m.card().textContent!;
		expect(wells).toContain('Setup icon');
		expect(wells).toContain('Uninstall icon');
		expect(wells.match(/The Liminal default/g)).toHaveLength(2);
		// Each icon at 16, 32 and 48 pixels and in 16 colours, on a light and a dark ground.
		const alt = (re: RegExp) =>
			[...m.card().querySelectorAll('img')].filter((i) => re.test(i.alt)).length;
		expect(alt(/^Setup icon at 16 pixels on a light/)).toBe(1);
		expect(alt(/^Setup icon at 32 pixels on a dark/)).toBe(1);
		expect(alt(/^Setup icon at 48 pixels/)).toBe(2);
		expect(alt(/^Setup icon in 16 colours/)).toBe(2);
		expect(alt(/^Uninstall icon at 48 pixels/)).toBe(2);
		expect(m.button('Use the default for the setup icon')!.hasAttribute('disabled')).toBe(true);
	});

	it('saves a field through the backend on leaving it and records one undo entry', async () => {
		const m = await mountOverview();
		await m.type(m.input('description'), 'A very fizzy game');
		expect(m.calls.filter((c) => c.startsWith('setProductField'))).toEqual([]);
		await m.blur(m.input('description'));
		await m.settle();
		expect(m.calls).toContain(
			'setProductField("description", "A very fizzy game", "Change the product’s Description")',
		);
		expect((await m.api.getProduct()).product.description).toBe('A very fizzy game');
		const history = await m.api.history();
		expect(history.entries.at(-1)!.label).toBe('Change the product’s Description');
		expect(history.entries.filter((e) => e.label.includes('Description'))).toHaveLength(1);
		// The box no longer shows a default, and the panel's Version tab keeps its text.
		expect(m.input('description').placeholder).toBe('');
	});

	it('does not save a field that did not change', async () => {
		const m = await mountOverview();
		await m.blur(m.input('name'));
		await m.settle();
		expect(m.calls.filter((c) => c.startsWith('setProductField'))).toEqual([]);
	});

	it('puts the field back when an undo comes from elsewhere', async () => {
		const m = await mountOverview();
		await m.type(m.input('publisher'), 'Fizz Co');
		await m.blur(m.input('publisher'));
		await m.settle();
		expect(m.input('publisher').value).toBe('Fizz Co');
		await act(async () => {
			await m.app.dispatch('edit.undo');
		});
		await m.settle();
		expect(m.input('publisher').value).toBe('Liminal HQ');
	});

	it('shows the backend’s refusal and the check it reports against the field', async () => {
		const m = await mountOverview();
		await m.type(m.input('homepage'), 'fizz.example');
		await m.blur(m.input('homepage'));
		await m.settle();
		expect(m.card().textContent).toContain('product.homepage');
		expect(m.card().textContent).toContain('must start with http:// or https://');
		await m.type(m.input('name'), '');
		await m.blur(m.input('name'));
		await m.settle();
		expect(m.root.textContent).toContain('a product needs one');
		expect(m.input('name').value).toBe('');
	});

	it('chooses an icon with the picker, and goes back to the default', async () => {
		const m = await mountOverview();
		await m.click(m.button('Choose an .ico for the setup icon'));
		await m.settle();
		expect(m.calls).toContain(
			'setProductIcon("icon", "/home/you/art/fizz.ico", "Choose the setup icon")',
		);
		expect(m.card().textContent).toContain('Your own: fizz.ico');
		expect((await m.api.getProduct()).setup_icon.is_default).toBe(false);
		expect(m.panel().textContent).toContain('Setup icon');
		await m.click(m.button('Use the default for the setup icon'));
		await m.settle();
		expect(m.calls).toContain('setProductIcon("icon", null, "Use the default setup icon")');
		expect(m.card().textContent!.match(/The Liminal default/g)).toHaveLength(2);
	});

	it('takes an .ico dropped on the window and refuses another file', async () => {
		const m = await mountOverview();
		await m.drop(['/home/you/Downloads/notes.txt']);
		await m.settle();
		expect(m.calls.filter((c) => c.startsWith('setProductIcon'))).toEqual([]);
		expect(m.root.textContent).toContain('Only an .ico file can be an icon.');
		await m.drop(['/home/you/art/Fizz.ICO']);
		await m.settle();
		let product = (await m.api.getProduct()).product;
		expect([product.icon, product.uninstall_icon]).toEqual(['Fizz.ICO', '']);
		await m.drop(['/home/you/art/Gone.ico'], 25);
		await m.settle();
		product = (await m.api.getProduct()).product;
		expect([product.icon, product.uninstall_icon]).toEqual(['Fizz.ICO', 'Gone.ico']);
	});

	it('shows the icon problems the backend reports under the icon', async () => {
		const m = await mountOverview();
		await act(async () => {
			await m.api.setProductIcon('icon', '/art/modern.ico', 'x');
			await m.api.setProductIcon('uninstall_icon', '/art/broken.ico', 'x');
		});
		await m.settle();
		const text = m.card().textContent!;
		expect(text).toContain('has no 32 by 32 image at 8 bits or fewer, which Windows 95 needs');
		expect(text).toContain('not an icon file');
		expect(text).toContain('This file could not be read as an icon.');
	});
});

describe('what SETUP.EXE will show', () => {
	it('draws the identity of the first Windows target from the backend', async () => {
		const m = await mountOverview();
		const text = m.panel().textContent!;
		expect(
			m.calls.some((c) => c.startsWith('installerIdentity("windows-x86:win32-classic")')),
		).toBe(true);
		// The first target with a setup program is the Windows 95 one.
		expect(text).toContain('Lieutenant Fizz — Episode One Setup');
		expect(text).toContain('Lieutenant Fizz — Episode One Uninstall');
		expect(text).toContain('Properties, Version tab');
		expect(text).toContain('In Explorer');
		expect(text).toContain('Uninstall Lieutenant Fizz — Episode One');
		expect(text).toContain('SETUP.EXE');
	});

	it('shows the Version tab, the Add or Remove Programs row and the default marks for a Win32 target', async () => {
		const m = await mountOverview();
		const pick = m.panel().querySelector<HTMLSelectElement>('select')!;
		expect([...pick.options].map((o) => o.value)).toEqual([
			'windows-x86:win32-classic',
			'windows-x86_64:win32-classic',
			'win16-x86:win16',
			'dos-x86:tui-retro',
		]);
		const text = m.panel().textContent!;
		for (const row of ['CompanyName', 'FileDescription', 'LegalCopyright', 'OriginalFilename']) {
			expect(text).toContain(row);
		}
		expect(text).toContain('© Liminal HQ');
		expect(text).toContain('DisplayName');
		expect(text).toContain('File and product version 1.0.0.0');
		expect(text).toContain('Runs with: RequireAdministrator');
		// The two icons and the copyright come from no field.
		expect(text.match(/default/g)!.length).toBeGreaterThanOrEqual(3);
	});

	it('changes target: Windows 3.1 has no Version tab, and DOS has nothing to stamp', async () => {
		const m = await mountOverview();
		const select = m.panel().querySelector<HTMLSelectElement>('select')!;
		const choose = async (value: string) => {
			await act(async () => {
				Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!.call(
					select,
					value,
				);
				select.dispatchEvent(new Event('change', { bubbles: true }));
			});
			await m.settle();
		};
		await choose('win16-x86:win16');
		expect(m.panel().textContent).not.toContain('Properties, Version tab');
		expect(m.panel().textContent).toContain('In Explorer');
		await choose('dos-x86:tui-retro');
		expect(m.panel().textContent).toContain('has no icon or Version tab to stamp');
		expect(m.panel().textContent).not.toContain('In Explorer');
	});

	it('follows an edit: a new publisher and a chosen icon appear in the panel', async () => {
		const m = await mountOverview();
		await m.type(m.input('publisher'), 'Fizz Co');
		await m.blur(m.input('publisher'));
		await m.settle();
		expect(m.panel().textContent).toContain('Fizz Co');
		const before = m.panel().textContent!.match(/default/g)!.length;
		await m.click(m.button('Choose an .ico for the setup icon'));
		await m.settle();
		expect(m.panel().textContent!.match(/default/g)!.length).toBeLessThan(before);
	});
});
