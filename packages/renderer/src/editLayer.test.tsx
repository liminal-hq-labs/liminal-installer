// @vitest-environment happy-dom
// Tests the edit layer: where a drop lands, the drop marks and hints, which nodes drag, Alt+click, and that the web runner never loads it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import type { DragEvent, MouseEvent } from 'react';
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { LayoutPreview } from './PreviewTree';
import {
	beginDrag,
	createEditLayer,
	draggingNow,
	endDrag,
	placeAt,
	type EditOptions,
} from './editLayer';

afterEach(() => endDrag());

describe('where a drop lands', () => {
	it('splits a container in quarters and a leaf in halves', () => {
		const box = { top: 100, height: 40 };
		expect(placeAt(box, 102, true)).toBe('before');
		expect(placeAt(box, 120, true)).toBe('inside');
		expect(placeAt(box, 138, true)).toBe('after');
		expect(placeAt(box, 110, false)).toBe('before');
		expect(placeAt(box, 130, false)).toBe('after');
		// A box with no height (not laid out) still gives an answer.
		expect(placeAt({ top: 0, height: 0 }, 0, false)).toBe('after');
	});
});

/** A stage holding two nodes, with the handlers wired to recorded options. */
function setup(over: Partial<EditOptions> = {}) {
	const calls = {
		drops: [] as unknown[],
		hints: [] as (string | null)[],
		selected: [] as string[],
	};
	const options: EditOptions = {
		accepts: (key) => (key === 'p:' ? ['text', 'button'] : []),
		refusal: (_payload, key) => (key === 'p:1' ? 'No children here.' : null),
		onDrop: (...args) => calls.drops.push(args),
		onHint: (reason) => calls.hints.push(reason),
		onSelect: (key) => calls.selected.push(key),
		...over,
	};
	const hooks = createEditLayer(options);
	const root = document.createElement('div');
	root.innerHTML =
		'<div data-node-path="p:"><span data-node-path="p:0">a</span><span data-node-path="p:1">b</span></div>';
	document.body.append(root);
	const node = (key: string) => root.querySelector<HTMLElement>(`[data-node-path="${key}"]`)!;
	const event = (target: Element, extra: Record<string, unknown> = {}) =>
		({
			target,
			currentTarget: root,
			clientY: 0,
			preventDefault: vi.fn(),
			stopPropagation: vi.fn(),
			dataTransfer: { setData: vi.fn(), dropEffect: '', effectAllowed: '' },
			...extra,
		}) as unknown as DragEvent<HTMLDivElement> & MouseEvent<HTMLDivElement>;
	return { hooks, calls, root, node, event };
}

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe('the edit layer in a drawn preview', () => {
	it('puts draggable, accepting nodes in the page and takes a drop on one', async () => {
		const drops: unknown[] = [];
		const edit = createEditLayer({
			accepts: (key) => (key === 'p:' ? ['stack', 'button'] : []),
			refusal: () => null,
			onDrop: (...args) => drops.push(args),
		});
		const host = document.createElement('div');
		document.body.append(host);
		await act(async () => {
			createRoot(host).render(
				<LayoutPreview
					layout={{
						version: 1,
						id: 'x',
						root: {
							kind: 'dialog',
							children: [
								{ kind: 'button', props: { label: 'One' } },
								{ kind: 'button', props: { label: 'Two' } },
							],
						},
					}}
					renderer="web"
					options={{ interact: { mode: 'edit', edit } }}
				/>,
			);
		});
		const one = host.querySelector<HTMLElement>('[data-node-path="p:0"]')!;
		const two = host.querySelector<HTMLElement>('[data-node-path="p:1"]')!;
		expect(one.getAttribute('draggable')).toBe('true');
		expect(host.querySelector('[data-node-path="p:"]')!.getAttribute('data-accepts')).toBe(
			'stack button',
		);
		expect(host.querySelector('[data-node-path="p:"]')!.hasAttribute('draggable')).toBe(false);
		const fire = (el: Element, type: string) =>
			act(async () => {
				el.dispatchEvent(new Event(type, { bubbles: true, cancelable: true }));
			});
		await fire(one, 'dragstart');
		await fire(two, 'dragover');
		expect(two.dataset.drop).toBe('after');
		await fire(two, 'drop');
		expect(drops).toEqual([[{ type: 'node', key: 'p:0' }, 'p:1', 'after']]);
	});
});

describe('the edit layer', () => {
	it('makes every node but the root draggable and lists what a container accepts', () => {
		const { hooks } = setup();
		expect(hooks.nodeProps!('p:')).toEqual({ 'data-accepts': 'text button' });
		expect(hooks.nodeProps!('p:0')).toEqual({ draggable: 'true' });
	});

	it('does not drag the root', () => {
		const { hooks, node, event } = setup();
		const e = event(node('p:'));
		hooks.rootProps!.onDragStart!(e);
		expect(e.preventDefault).toHaveBeenCalled();
		expect(draggingNow()).toBeNull();
	});

	it('marks where a drop would land and drops there', () => {
		const { hooks, node, event, calls } = setup();
		const start = event(node('p:0'));
		hooks.rootProps!.onDragStart!(start);
		expect(draggingNow()).toEqual({ type: 'node', key: 'p:0' });
		expect(node('p:0').dataset.dragging).toBe('true');
		const over = event(node('p:'));
		hooks.rootProps!.onDragOver!(over);
		expect(over.preventDefault).toHaveBeenCalled();
		expect(node('p:').dataset.drop).toBe('inside');
		hooks.rootProps!.onDrop!(event(node('p:')));
		expect(calls.drops).toEqual([[{ type: 'node', key: 'p:0' }, 'p:', 'inside']]);
		expect(node('p:').dataset.drop).toBeUndefined();
		expect(draggingNow()).toBeNull();
	});

	it('refuses a drop with the reason, marks the node and does not take the drop', () => {
		const { hooks, node, event, calls } = setup();
		beginDrag({ dataTransfer: null as unknown as DataTransfer }, { type: 'palette', id: 'dialog' });
		const over = event(node('p:1'));
		hooks.rootProps!.onDragOver!(over);
		expect(over.preventDefault).not.toHaveBeenCalled();
		expect(node('p:1').dataset.drop).toBe('refused');
		expect(calls.hints.at(-1)).toBe('No children here.');
		const drop = event(node('p:1'));
		hooks.rootProps!.onDrop!(drop);
		expect(drop.preventDefault).not.toHaveBeenCalled();
		expect(calls.drops).toEqual([]);
		hooks.rootProps!.onDragEnd!(event(node('p:1')));
		expect(node('p:1').dataset.drop).toBeUndefined();
		expect(calls.hints.at(-1)).toBeNull();
	});

	it('selects the parent on Alt+click and leaves a plain click alone', () => {
		const { hooks, node, event, calls } = setup();
		hooks.rootProps!.onClickCapture!(event(node('p:1'), { altKey: false }));
		expect(calls.selected).toEqual([]);
		const alt = event(node('p:1'), { altKey: true });
		hooks.rootProps!.onClickCapture!(alt);
		expect(calls.selected).toEqual(['p:']);
		expect(alt.stopPropagation).toHaveBeenCalled();
		// The root has no parent to select.
		hooks.rootProps!.onClickCapture!(event(node('p:'), { altKey: true }));
		expect(calls.selected).toEqual(['p:']);
	});
});

const sourceFiles = (dir: string): string[] =>
	readdirSync(dir).flatMap((name) => {
		const path = join(dir, name);
		return statSync(path).isDirectory()
			? name === 'node_modules'
				? []
				: sourceFiles(path)
			: /\.(ts|tsx|json)$/.test(name)
				? [path]
				: [];
	});

describe('the web runner', () => {
	it('never imports the edit layer', () => {
		const runner = join(__dirname, '../../../apps/runner');
		const offenders = sourceFiles(join(runner, 'src'))
			.concat(join(runner, 'package.json'))
			.filter((file) =>
				/installer-renderer\/edit|editLayer|createEditLayer/.test(readFileSync(file, 'utf8')),
			);
		expect(offenders).toEqual([]);
	});

	it('does not get the edit layer from the renderer package entry', () => {
		const entry = readFileSync(join(__dirname, 'index.ts'), 'utf8');
		expect(entry).not.toMatch(/editLayer/);
	});
});
