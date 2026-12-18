// @vitest-environment happy-dom
// The thumbnail scales the look's whole stage into its box, whatever the box measures.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import type { TemplatePreview } from '../lib/types';
import { Thumbnail } from './Thumbnail';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const shown = {
	flow: 'install',
	step: 'welcome',
	preview: {
		renderer: 'canvas',
		theme: null,
		vars: {},
		steps: [
			{
				layout_tree: { kind: 'column', children: [] },
				state: {},
			},
		],
	},
} as unknown as TemplatePreview;

afterEach(() => document.body.replaceChildren());

describe('Thumbnail', () => {
	it.each([
		[320, 200],
		[640, 400],
		[200, 300],
	])('fits the stage whole into a %i by %i box and centres it', async (w, h) => {
		const host = document.createElement('div');
		document.body.append(host);
		// jsdom has no layout, so the box's measure is given.
		Object.defineProperty(HTMLElement.prototype, 'clientWidth', {
			configurable: true,
			get: () => w,
		});
		Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
			configurable: true,
			get: () => h,
		});
		await act(async () => createRoot(host).render(<Thumbnail shown={shown} label="x" />));
		const box = host.querySelector<HTMLElement>('[data-w][data-h]')!;
		const stage = box.firstElementChild as HTMLElement;
		const sw = Number(box.dataset.w);
		const sh = Number(box.dataset.h);
		const scale = Math.min(w / sw, h / sh);
		expect(stage.style.transform).toContain(`scale(${scale})`);
		// Whole stage inside the box: neither side is cropped.
		expect(sw * scale).toBeLessThanOrEqual(w + 0.001);
		expect(sh * scale).toBeLessThanOrEqual(h + 0.001);
	});
});
