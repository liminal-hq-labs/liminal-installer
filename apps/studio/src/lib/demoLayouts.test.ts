// Tests the browser demo's layout ordering and bind suggestions.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { describe, expect, it } from 'vitest';
import { demoListBinds, demoListLayouts } from './demoLayouts';
import type { Flow, Layout } from './types';

const layout = (id: string, children: Layout['root']['children'] = []): Layout => ({
	version: 1,
	id,
	root: { kind: 'dialog', children },
});
const flow: Flow = {
	version: 1,
	id: 'install',
	steps: [
		{ id: 'welcome', type: 'page', next: 'folder' },
		{ id: 'folder', type: 'page', layout: 'where', next: 'done' },
		{ id: 'done', type: 'finish' },
	],
};
const layouts = new Map<string, Layout>(
	['zebra', 'done', 'where', 'welcome', 'fizz/stage', 'fizz/done'].map((id) => [
		id,
		layout(id, id === 'zebra' ? [{ kind: 'checklist', bind: 'my.extras' }] : []),
	]),
);

describe('the demo layout listing', () => {
	it('orders groups by the flow, then the stage, then unused layouts', () => {
		const ids = demoListLayouts(layouts, new Map([['install', flow]])).map((e) => e.id);
		expect(ids).toEqual(['welcome', 'where', 'done', 'zebra', 'fizz/done', 'fizz/stage']);
	});

	it('names the file and the same-named layouts of other groups', () => {
		const list = demoListLayouts(layouts, new Map([['install', flow]]));
		const done = list.find((e) => e.id === 'done')!;
		expect(done.path).toBe('layouts/done.layout.json');
		expect(done.also_in).toEqual(['fizz/done']);
		expect(list.find((e) => e.id === 'fizz/done')!.path).toBe(
			'themes/fizz/layouts/done.layout.json',
		);
	});
});

describe('the demo bind suggestions', () => {
	it('offers the meter sources, and the project binds for a checklist', () => {
		expect(demoListBinds(layouts, 'meter').map((s) => s.bind)).toEqual([
			'engine.meter.file',
			'engine.meter.total',
			'engine.meter.free_space',
		]);
		const checklist = demoListBinds(layouts, 'checklist');
		expect(checklist[0]!.bind).toBe('components.selected');
		expect(checklist.at(-1)).toMatchObject({ bind: 'my.extras', origin: 'project' });
	});
});
