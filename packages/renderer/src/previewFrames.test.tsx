// Tests the preview looks and frames: the modern Win32 wizard, the WinUI approximation, window frames and the placeholder card.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { FRAMES, FRAME_METRICS, STAGE, lookFor, stageSize, type RenderOptions } from './model';
import { PreviewTree } from './PreviewTree';
import { quillOptions, quillPage } from './quillPages.fixture';

const here = dirname(fileURLToPath(import.meta.url));
const draw = (name: string, extra: Partial<RenderOptions> = {}): string =>
	renderToStaticMarkup(
		<PreviewTree root={quillPage(name).root} options={quillOptions(name, extra)} />,
	);
/** A page in the Windows 11 look (the `fizz-modern` theme), drawn by the web or WinUI renderer. */
const drawFluent = (renderer: string, extra: Partial<RenderOptions> = {}): string =>
	renderToStaticMarkup(
		<PreviewTree
			root={quillPage('4-components').root}
			options={{
				...quillOptions('4-components'),
				renderer,
				theme: 'fizz-modern',
				win32Look: undefined,
				...extra,
			}}
		/>,
	);

describe('lookFor with the new options', () => {
	const table: [string, string | undefined, string][] = [
		['win32-classic', undefined, 'win95'],
		['win32-classic', 'classic', 'win95'],
		['win32-classic', 'modern', 'win32-modern'],
		['win32-classic', 'auto', 'win32-modern'],
		['win16', 'modern', 'win31'],
		['tui-retro', 'modern', 'dos'],
		['winui3', undefined, 'winui3'],
		['web', undefined, 'afterglow'],
	];
	it.each(table)('%s with look %s draws %s', (renderer, look, expected) => {
		expect(lookFor(renderer, null, undefined, look as never)).toBe(expected);
	});
	it('gives the new looks a stage size', () => {
		expect(STAGE['win32-modern']).toEqual({ w: 514, h: 502 });
		expect(STAGE.winui3).toEqual(STAGE.win11);
	});
});

describe('the modern Win32 look draws what SETUP.EXE draws with look = modern (D228)', () => {
	const html = draw('1-welcome');
	it("is the wizard's client area alone: no title bar, frame or caption", () => {
		expect(html).toContain('data-look="win32-modern"');
		expect(html).toContain('pvW32m');
		expect(html).not.toContain('pvWin95');
		for (const drawn of ['pvWTitle', 'pvWzDesk', 'pvFrame', 'data-frame', 'Drawn by']) {
			expect(html).not.toContain(drawn);
		}
	});
	it("keeps the classic wizard's geometry, which the real window measures (D211)", () => {
		// Real window, runtime-options/WP-RTO-2: client 514 x 502 at 100 percent, the banner 150 wide
		// (x 21 to 170 in the capture), the page's text 14 px beyond it, the button bar 450 down.
		expect(html).toContain('data-wizard-client="514x502"');
		expect(html).toContain('style="width:150px;height:450px"');
		expect(html).toContain('left:164px;width:336px;height:436px');
		expect(html).toContain('class="pvWzBar" style="top:450px"');
	});
	it("underlines the accelerators, writes the percentage beside a bar and keeps the banner's step caption", () => {
		expect(html).toContain('<u>N</u>ext');
		expect(html).toContain('<span class="pvWzStep">Step 1 of 6</span>');
		const copying = draw('5-installing');
		expect(copying).toContain('<span class="pvPct">18%</span>');
		expect(copying.match(/class="pvBarFill"/g)).toHaveLength(3);
	});
	it('draws the choices with their caption, as the real page does', () => {
		const out = draw('4-components');
		expect(out).toContain('<div class="pvCaption">Components</div>');
		expect(out.match(/pvBox on/g)).toHaveLength(7);
		expect(draw('2-licence')).toContain('pvDot on');
	});
	it('takes the system accent unless the theme keeps its own', () => {
		expect(draw('1-welcome')).toContain('data-accent="system"');
		expect(draw('1-welcome', { accent: 'theme' })).toContain('data-accent="theme"');
	});
	it('has a light and a dark scheme', () => {
		expect(draw('1-welcome', { scheme: 'dark' })).toContain('data-scheme="dark"');
	});
	it('matches its golden markup, framed in Windows 11', () => {
		expect(draw('1-welcome', { frame: 'win11' })).toMatchSnapshot();
	});
	it('matches its golden markup without a frame', () => {
		expect(html).toMatchSnapshot();
	});
});

describe('frames', () => {
	it('names the five frames', () => {
		expect(FRAMES).toEqual(['win11', 'win10', 'classic', 'chrome', 'none']);
	});
	it.each(FRAMES)(
		'draws the %s frame round the modern Win32 wizard, marked data-frame',
		(frame) => {
			const out = draw('1-welcome', { frame });
			expect(out.match(/data-frame="/g)).toHaveLength(1);
			expect(out).toContain(`data-frame="${frame}"`);
			if (frame === 'none') {
				expect(out).not.toContain('data-frame-part="title"');
				expect(out).not.toContain('data-frame-part="note"');
				return;
			}
			expect(out).toContain('data-frame-part="title"');
			expect(out).toContain('<span>Quill Setup</span>');
			expect(out).toContain('title="Minimise"');
			expect(out).toContain('title="Maximise"');
			expect(out).toContain('title="Close"');
		},
	);
	it('says who draws a frame, on hover: Windows, or the shared chrome', () => {
		for (const frame of ['win11', 'win10', 'classic'] as const) {
			expect(draw('1-welcome', { frame })).toContain('>Drawn by Windows</span>');
		}
		expect(draw('1-welcome', { frame: 'chrome' })).toContain('>Drawn by the window chrome</span>');
		expect(draw('1-welcome', { frame: 'none' })).not.toContain('Drawn by');
	});
	it('sizes the stage to the real window: 516 x 529 for Windows 11, measured from the capture', () => {
		expect(stageSize('win32-modern', { frame: 'win11' })).toEqual({ w: 516, h: 529 });
		expect(stageSize('win32-modern', {})).toEqual({ w: 514, h: 502 });
		expect(draw('1-welcome', { frame: 'win11' })).toContain('data-w="516" data-h="529"');
		const side = { src: 's.bmp', width: 164, height: 328 };
		expect(stageSize('win32-modern', { wizard: { side }, frame: 'none' })).toEqual({
			w: 500,
			h: 380,
		});
		for (const frame of FRAMES) {
			expect(FRAME_METRICS[frame].title).toBeGreaterThanOrEqual(0);
		}
	});
	it('draws no frame unless asked, in every look that is a client area', () => {
		expect(draw('1-welcome')).not.toContain('data-frame');
		expect(drawFluent('web', { fit: 'native' })).not.toContain('data-frame');
		expect(drawFluent('winui3')).not.toContain('data-frame');
	});
	it('draws a frame round a native-fit Windows 11 page and the WinUI approximation', () => {
		for (const out of [
			drawFluent('web', { fit: 'native', frame: 'win11' }),
			drawFluent('winui3', { frame: 'win11' }),
		]) {
			expect(out).toContain('data-frame="win11"');
			expect(out).toContain('>Drawn by Windows</span>');
		}
	});
	it('ignores a frame on a look that draws its own window', () => {
		expect(drawFluent('web', { frame: 'win11' })).not.toContain('data-frame');
		expect(draw('1-welcome', { renderer: 'win16', frame: 'win11' })).not.toContain('data-frame');
		expect(draw('1-welcome', { win32Look: 'classic', frame: 'win11' })).not.toContain('data-frame');
	});
	it('keeps the native page a client area: no wall, caption bar, credit or caption', () => {
		const out = drawFluent('web', { fit: 'native' });
		for (const drawn of ['pvKWall', 'pvKTitle', 'pvKCaption', 'pvKMark', 'pvKCredit', 'Drawn by']) {
			expect(out).not.toContain(drawn);
		}
		expect(out).toContain('data-native="true"');
	});
});

describe('the WinUI 3 approximation', () => {
	it("is the native-fit Windows 11 page at WinUI's metrics, badged as approximate", () => {
		const out = drawFluent('winui3');
		expect(out).toContain('data-look="winui3"');
		expect(out).toContain('data-native="true"');
		expect(out).toContain('pvWin11');
		expect(out).toContain('pvWinui3');
		expect(out).toContain('data-renderer-badge="winui3"');
		expect(out).toContain('Approximate: WinUI draws its own controls');
		expect(out).not.toContain('pvKWall');
	});
	it('leaves the badge off when the host turns badges off', () => {
		expect(drawFluent('winui3', { badge: false })).not.toContain('Approximate');
	});
});

describe('the Lintel placeholder', () => {
	it('draws a card that says it is not built, and no page', () => {
		const out = renderToStaticMarkup(
			<PreviewTree
				root={quillPage('1-welcome').root}
				options={{ renderer: 'canvas', placeholder: 'lintel', badge: false }}
			/>,
		);
		expect(out).toContain('data-placeholder="lintel"');
		expect(out).toContain('Lintel canvas');
		expect(out).toContain('Spike in progress; not built yet');
		expect(out).not.toContain('Welcome');
	});
});

describe('runners never draw a frame (D229)', () => {
	const sources = (dir: string): string[] =>
		readdirSync(dir).flatMap((name) => {
			const path = join(dir, name);
			if (statSync(path).isDirectory()) return sources(path);
			return /\.(ts|tsx)$/.test(name) && !/\.test\./.test(name) ? [path] : [];
		});
	const runner = sources(join(here, '..', '..', '..', 'apps', 'runner', 'src'));
	it('finds the runner and sees it draw a native-fit page', () => {
		expect(runner.length).toBeGreaterThan(0);
		expect(runner.some((p) => /fit:\s*'native'/.test(readFileSync(p, 'utf8')))).toBe(true);
	});
	it('does not pass `frame` to the renderer', () => {
		// Comments are left out: they may say "a window with no frame: ...".
		const code = (path: string): string =>
			readFileSync(path, 'utf8')
				.replace(/\/\*[\s\S]*?\*\//g, '')
				.replace(/\/\/.*$/gm, '');
		for (const path of runner) {
			expect(code(path), path).not.toMatch(/\bframe\s*[:=]/);
		}
	});
});

describe('the stylesheet budget', () => {
	it('grew by at most 12 KB for the new looks and frames', () => {
		const size = statSync(join(here, 'renderer.module.css')).size;
		expect(size).toBeLessThanOrEqual(44394 + 12 * 1024);
	});
});
