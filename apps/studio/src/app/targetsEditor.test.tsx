// @vitest-environment happy-dom
// Tests the Overview's Targets table as the target editor: catalogue-driven selects, outputs, components, rename, order,
// add and remove, each an edit the backend records.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { afterEach, describe, expect, it } from 'vitest';
import { mountOverview, type Overview } from './buildTestKit';

afterEach(() => {
	document.body.replaceChildren();
});

const select = (m: Overview, label: string) =>
	m.root.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!;
const field = (m: Overview, label: string) =>
	m.root.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
const options = (el: HTMLSelectElement) => [...el.options].map((o) => o.value);

describe('the Targets table', () => {
	it('lists a row per target with selects limited to what the catalogue and the project allow', async () => {
		const m = await mountOverview();
		await m.settle();
		expect(m.labels()).toEqual(['dos-x86:tui-retro', 'win16-x86:win16', 'linux-x86_64:tui']);
		// The renderers are the catalogue's for the id; the themes are the ones that list the renderer.
		expect(options(select(m, 'Renderer of dos-x86:tui-retro'))).toEqual(['tui-retro']);
		expect(options(select(m, 'Renderer of linux-x86_64:tui'))).toEqual(['tui', 'web']);
		expect(options(select(m, 'Theme of dos-x86:tui-retro'))).toEqual(['', 'fizz-dos']);
		expect(options(select(m, 'Theme of win16-x86:win16'))).toEqual(['', 'fizz-win95']);
		expect(select(m, 'Theme of dos-x86:tui-retro').value).toBe('fizz-dos');
		expect(m.root.textContent).toContain('3 of 3 components');
		// A target's files add up from the backend's expansion.
		expect(m.root.textContent).toMatch(/\d+ files · [\d,]+ bytes · \d+ not staged/);
	});

	it('shows each output with its description and the tool it needs', async () => {
		const m = await mountOverview();
		await m.settle();
		const outputs = m.root.querySelector('tr[data-target="linux-x86_64:tui"] fieldset')!;
		expect(outputs.textContent).toContain('A Debian package.');
		expect(outputs.textContent).toContain('needs dpkg-deb');
		expect(outputs.textContent).toContain('needs rpmbuild, which is not installed');
		const ticked = [...outputs.querySelectorAll<HTMLInputElement>('input')].filter(
			(i) => i.checked,
		);
		expect(ticked.length).toBe(1);
	});

	it('changes the renderer, the theme and the outputs as one edit each', async () => {
		const m = await mountOverview();
		await m.settle();
		await m.change(select(m, 'Renderer of linux-x86_64:tui'), 'web');
		await m.settle();
		expect(m.labels()).toContain('linux-x86_64:web');
		expect(m.calls).toContain('edit(Change the renderer of linux-x86_64:tui)');

		await m.change(select(m, 'Theme of dos-x86:tui-retro'), '');
		await m.settle();
		expect(select(m, 'Theme of dos-x86:tui-retro').value).toBe('');
		expect(m.calls).toContain('edit(Change the theme of dos-x86:tui-retro)');

		const zip = [
			...m.root.querySelectorAll<HTMLInputElement>(
				'tr[data-target="dos-x86:tui-retro"] fieldset input',
			),
		].find((i) => i.closest('label')?.textContent?.startsWith('zip'))!;
		await m.click(zip);
		await m.settle();
		expect(m.authoring.views()[0]!.target.outputs).toEqual(['floppy-1440', 'zip']);
	});

	it('renames a target when its id is edited and says when an id is not in the catalogue', async () => {
		const m = await mountOverview();
		await m.settle();
		const id = field(m, 'Target id of dos-x86:tui-retro');
		await m.change(id, 'dos-x86-extra');
		await m.blur(id);
		await m.settle();
		expect(m.calls).toContain('edit(Rename target dos-x86:tui-retro to dos-x86-extra)');
		expect(m.labels()[0]).toBe('dos-x86-extra:tui-retro');
		expect(m.rows()[0]!.textContent).toContain('Not in the catalogue');
	});

	it('moves a row with Alt+Down and keeps focus on it', async () => {
		const m = await mountOverview();
		await m.settle();
		const first = m.rows()[0]!;
		await m.key(field(m, 'Target id of dos-x86:tui-retro'), 'ArrowDown', { altKey: true });
		await m.settle();
		expect(m.labels()).toEqual(['win16-x86:win16', 'dos-x86:tui-retro', 'linux-x86_64:tui']);
		expect(m.calls).toContain('edit(Move target dos-x86:tui-retro)');
		expect(document.activeElement?.getAttribute('data-target')).toBe(first.dataset.target);
		await m.key(field(m, 'Target id of dos-x86:tui-retro'), 'ArrowUp', { altKey: true });
		await m.settle();
		expect(m.labels()[0]).toBe('dos-x86:tui-retro');
	});

	it('has Up and Down buttons that stop at the ends', async () => {
		const m = await mountOverview();
		await m.settle();
		expect(m.button('Move dos-x86:tui-retro up')!.disabled).toBe(true);
		expect(m.button('Move linux-x86_64:tui down')!.disabled).toBe(true);
		await m.click(m.button('Move linux-x86_64:tui up'));
		await m.settle();
		expect(m.labels()).toEqual(['dos-x86:tui-retro', 'linux-x86_64:tui', 'win16-x86:win16']);
	});

	it('asks before removing a target, and removes it only on a yes', async () => {
		const no = await mountOverview({ answer: 'cancel' });
		await no.settle();
		await no.click(no.button('Remove win16-x86:win16'));
		await no.settle();
		expect(no.asked[0]!.message).toContain('win16-x86:win16');
		expect(no.labels()).toHaveLength(3);
		document.body.replaceChildren();

		const yes = await mountOverview();
		await yes.settle();
		await yes.click(yes.button('Remove win16-x86:win16'));
		await yes.settle();
		expect(yes.labels()).toEqual(['dos-x86:tui-retro', 'linux-x86_64:tui']);
		expect(yes.calls).toContain('edit(Remove target win16-x86:win16)');
	});

	it('adds a target from the catalogue with the first theme that lists its renderer', async () => {
		const m = await mountOverview();
		await m.settle();
		const pick = m.root.querySelector<HTMLSelectElement>('select[aria-label="Target to add"]')!;
		expect(options(pick)).toContain('windows-x86');
		expect(pick.textContent).toContain('macos-aarch64 (placeholder)');
		await m.change(pick, 'windows-x86');
		await m.click(m.button('Add target'));
		await m.settle();
		expect(m.labels()).toContain('windows-x86:win32-classic');
		expect(select(m, 'Theme of windows-x86:win32-classic').value).toBe('fizz-win95');
	});

	it('chooses which components a target gets with a checklist', async () => {
		const m = await mountOverview();
		await m.settle();
		const row = m.rows()[0]!;
		await m.click([...row.querySelectorAll('button')].find((b) => b.textContent === 'Choose…'));
		const list = m.root.querySelector('ul[aria-label="Components of dos-x86:tui-retro"]')!;
		expect(list.textContent).toContain('Sound drivers');
		expect(list.textContent).toContain('required');
		const sound = [...list.querySelectorAll<HTMLInputElement>('input')].find((i) =>
			i.closest('label')?.textContent?.includes('Sound drivers'),
		)!;
		await m.click(sound);
		await m.settle();
		expect(m.calls).toContain('edit(Change the components of dos-x86:tui-retro)');
		expect(m.root.querySelector('tr[data-target="dos-x86:tui-retro"]')!.textContent).toContain(
			'2 of 3 components',
		);
		expect(m.authoring.views()[0]!.components).toEqual(['game', 'bonus']);
	});
});
