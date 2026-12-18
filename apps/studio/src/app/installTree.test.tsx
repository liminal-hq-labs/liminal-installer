// @vitest-environment happy-dom
// Tests the Dry run's "What lands where" tab through the app: the tree, the toggles, the struck-through rows
// and the links to and from the Media screen's disk map.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { afterEach, describe, expect, it } from 'vitest';
import { quillFloppy } from '../lib/mediaFixture';
import type { TargetInfo } from '../lib/types';
import { mountMedia } from './mediaTestKit';

afterEach(() => {
	document.body.replaceChildren();
});

const target = (id: string, renderer: string): TargetInfo => ({
	full_id: `${id}:${renderer}`,
	id,
	renderer,
	theme: null,
	outputs: [],
	components: [],
});
const TARGETS = [
	target('dos-x86', 'tui-retro'),
	target('win16-x86', 'win16'),
	target('windows-x86', 'win32-classic'),
	target('linux-x86_64', 'tui'),
];

/** The Dry run screen on its install tree tab, for the target the preview store names. */
async function mountTree(want = 'win16-x86:win16') {
	const m = await mountMedia([quillFloppy()], { targets: TARGETS });
	await m.act(async () => {
		await m.app.dispatch('view.preview');
	});
	const pick = m.root.querySelector<HTMLSelectElement>('select[aria-label="Target"]')!;
	await m.act(async () => {
		pick.value = want;
		pick.dispatchEvent(new Event('change', { bubbles: true }));
	});
	await m.click(m.root.querySelector('#dryrun-tab-tree'));
	await m.settle();
	return m;
}

const rowOf = (root: HTMLElement, name: string) =>
	[...root.querySelectorAll<HTMLElement>('li')].find((li) => li.textContent?.includes(name));

describe('the Dry run install tree', () => {
	it('is a tab beside the steps, with the arrow keys moving along the tabs', async () => {
		const m = await mountTree();
		const tabs = [...m.root.querySelectorAll('[role="tab"]')].map((x) => x.textContent);
		expect(tabs).toEqual(['Steps and plan', 'What lands where']);
		expect(m.root.querySelector('#dryrun-tab-tree')?.getAttribute('aria-selected')).toBe('true');
		await m.key(m.root.querySelector('[role="tablist"]'), 'Home');
		await m.settle();
		expect(m.root.querySelector('#dryrun-tab-run')?.getAttribute('aria-selected')).toBe('true');
	});

	it('draws the roots, the files with their sizes and components, and the registrations', async () => {
		const m = await mountTree();
		expect(m.media.calls).toContain('getInstallTree(win16-x86:win16)');
		expect(m.root.textContent).toContain('{install}');
		expect(m.root.textContent).toContain('C:\\QUILL');
		const exe = rowOf(m.root, 'QUILL.EXE')!;
		expect(exe.textContent).toContain('326,528');
		expect(exe.textContent).toContain('program');
		expect(m.root.textContent).toContain('Program Manager · Quill');
		expect(m.root.textContent).toContain('real installer built for this target');
		expect(m.root.querySelector('[data-testid="tree-totals"]')?.textContent).toContain(
			'bytes known',
		);
	});

	it('strikes through an operation the retro build leaves out and names the check that said so', async () => {
		const m = await mountTree();
		const login = rowOf(m.root, 'Quill at login')!;
		expect(login.querySelector('del')?.textContent).toBe('Quill at login');
		expect(login.textContent).toContain('Left out of this build (startup-unsupported)');
		const args = rowOf(m.root, 'Quill, new document')!;
		expect(args.textContent).toContain('Arguments left out (shortcut-args-unsupported)');
		// The Windows 95 build keeps the same shortcut kinds, so nothing is struck through there.
	});

	it('says "not staged" for a file with no source, and counts it as unknown', async () => {
		const m = await mountTree('windows-x86:win32-classic');
		expect(m.root.textContent).not.toContain('EN_GB.DIC');
		const box = m.root.querySelector<HTMLInputElement>('input[type="checkbox"]:not(:checked)');
		expect(box).not.toBeNull();
		const more = [...m.root.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')].find(
			(i) => i.closest('label')?.textContent?.includes('More dictionaries'),
		)!;
		await m.click(more);
		await m.settle();
		const row = rowOf(m.root, 'En_us.dic')!;
		expect(row.textContent).toContain('Not staged');
		expect(m.root.textContent).toContain('2 files are not staged, so their size is not counted');
		expect(m.root.querySelector('[data-testid="tree-totals"]')?.textContent).not.toContain('NaN');
	});

	it('marks the rows a component came with, and comes back to the default choice', async () => {
		const m = await mountTree('windows-x86:win32-classic');
		const more = [...m.root.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')].find(
			(i) => i.closest('label')?.textContent?.includes('More dictionaries'),
		)!;
		await m.click(more);
		await m.settle();
		expect(rowOf(m.root, 'En_gb.dic')?.className).toContain('added');
		expect(rowOf(m.root, 'En_gb.dic')?.textContent).toContain('Added:');
		await m.click(m.button('Back to the default choice'));
		await m.settle();
		expect(rowOf(m.root, 'En_gb.dic')).toBeUndefined();
	});

	it('links a file to its disk and the disk map row back to where it lands', async () => {
		const m = await mountTree();
		const link = [...m.root.querySelectorAll('button')].find((b) =>
			b.getAttribute('aria-label')?.startsWith('Show QUILL.EXE on the disk map'),
		)!;
		expect(link.textContent).toBe('floppy · disk 1 · SETUP.LPK');
		await m.click(link);
		await m.settle();
		expect(m.root.querySelector('main h1')?.textContent).toBe('Media');
		const picked = m.root.querySelector('[role="treeitem"][aria-selected="true"]');
		expect(picked?.textContent).toContain('PROGRAM');
		expect(m.root.querySelector('[data-testid="details-title"]')?.textContent).toBe('QUILL.EXE');
		// And back: the details pane links to the tree, with the file marked.
		await m.click(m.button('Show where it lands'));
		await m.settle();
		expect(m.root.querySelector('main h1')?.textContent).toBe('Dry run');
		const marked = m.root.querySelector('[aria-current="true"]');
		expect(marked?.textContent).toContain('QUILL.EXE');
	});

	it('says why when the backend cannot make a tree', async () => {
		const m = await mountMedia([], { unavailable: true, targets: TARGETS });
		await m.act(async () => {
			await m.app.dispatch('view.preview');
		});
		await m.click(m.root.querySelector('#dryrun-tab-tree'));
		await m.settle();
		expect(m.root.querySelector('[role="alert"]')?.textContent).toBe(
			'The install tree needs the desktop Studio.',
		);
	});
});
