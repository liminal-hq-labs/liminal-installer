// Guards the rules that keep the window surface from scrolling: see "Overflow and scrolling" in docs/studio.md.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const src = fileURLToPath(new URL('..', import.meta.url));
const read = (path: string) => readFileSync(join(src, path), 'utf8');

/** The body of the first rule whose selector is exactly `selector`. */
function rule(css: string, selector: string): string {
	const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
	return new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{([^}]*)\\}`, 'm').exec(css)?.[1] ?? '';
}

function stylesheets(dir: string): string[] {
	return readdirSync(dir).flatMap((name) => {
		const path = join(dir, name);
		return statSync(path).isDirectory() ? stylesheets(path) : name.endsWith('.css') ? [path] : [];
	});
}

describe('overflow guard', () => {
	it('defines the screen-reader-only class once, in the shared module', () => {
		const owners = stylesheets(src).filter((path) =>
			/^\.srOnly\s*\{/m.test(readFileSync(path, 'utf8')),
		);
		expect(owners.map((path) => path.slice(src.length))).toEqual(['ui/ui.module.css']);
	});

	it('gives every scroll container a containing block for it', () => {
		expect(rule(read('app/Shell.module.css'), '.main')).toMatch(/position:\s*relative/);
		expect(rule(read('chrome/Chrome.module.css'), '.dlgBody')).toMatch(/position:\s*relative/);
		expect(rule(read('chrome/Chrome.module.css'), '.dlgScroll')).toMatch(/position:\s*relative/);
	});

	it('keeps the window surface clipped, not merely hidden', () => {
		const css = read('chrome/Chrome.module.css');
		expect(rule(css, '.chromeSurface.chromeSurface')).toMatch(/overflow:\s*clip/);
		expect(rule(css, '.appHost')).toMatch(/overflow:\s*clip/);
	});
});
