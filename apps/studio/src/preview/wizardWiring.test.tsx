// @vitest-environment happy-dom
// Tests that the Studio gives the Windows 95 look the theme's side picture and the runtime's step caption.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ThemesApi } from '../lib/api';
import type { LayoutNode, Preview, PreviewStep } from '../lib/types';
import { RunStage } from './RunStage';
import type { Run } from './useRun';
import { useSidePicture } from './useWizard';
import type { Wizard } from '@liminal-hq/installer-renderer';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | undefined;
let host: HTMLElement | undefined;
afterEach(() => {
	act(() => root?.unmount());
	host?.remove();
});
function mount(ui: React.ReactNode): HTMLElement {
	host = document.createElement('div');
	document.body.append(host);
	root = createRoot(host);
	act(() => root!.render(ui));
	return host;
}
const settle = () => act(async () => void (await new Promise((r) => setTimeout(r, 10))));

const tree: LayoutNode = {
	kind: 'dialog',
	props: { title: 'Welcome' },
	children: [{ kind: 'text', props: { text: 'Hello', role: 'body' } }],
};
const step = (id: string, kind: string, layout: string | null): PreviewStep => ({
	id,
	kind,
	layout,
	skipped: false,
	screenshot: null,
	layout_tree: tree,
});
const steps: PreviewStep[] = [
	step('welcome', 'page', 'welcome'),
	step('folder', 'page', 'folder'),
	step('copying', 'commit', 'copying'),
	step('done', 'finish', 'done'),
];
const pv = { target: 'win95:win32-classic', theme: 'classic', steps } as unknown as Preview;
const run = {
	vars: {},
	state: {},
	live: undefined,
	onChange() {},
	onAction() {},
} as unknown as Run;
const side: Wizard['side'] = { src: 'asset://side.bmp', width: 164, height: 328 };

const stage = (stepIndex: number, picture: Wizard['side']) => (
	<RunStage
		pv={pv}
		step={steps[stepIndex]!}
		run={run}
		components={[]}
		renderer="win32-classic"
		theme="classic"
		side={picture}
	/>
);

describe('the Dry run draws the setup program’s wizard', () => {
	it('passes the theme’s side picture and "Step N of M" as the runtime counts them', () => {
		const el = mount(stage(1, side));
		expect(el.querySelector('img.pvWzPicture')?.getAttribute('src')).toBe('asset://side.bmp');
		expect(el.querySelector('.pvWzStep')?.textContent).toBe('Step 2 of 3');
		expect(el.querySelector('.pvWzPlain')).toBeNull();
	});

	it('numbers the finish step last and leaves the caption off the copying page', () => {
		expect(mount(stage(3, side)).querySelector('.pvWzStep')?.textContent).toBe('Step 3 of 3');
		act(() => root?.unmount());
		host?.remove();
		expect(mount(stage(2, side)).querySelector('.pvWzStep')).toBeNull();
	});

	it('draws the plain banner when the theme has no side picture', () => {
		const el = mount(stage(0, null));
		expect(el.querySelector('.pvWzPlain')).not.toBeNull();
		expect(el.querySelector('img.pvWzPicture')).toBeNull();
	});
});

describe('useSidePicture', () => {
	const view = (over: object = {}) => ({
		side: {
			path: '/themes/classic/side.bmp',
			name: 'side.bmp',
			bytes: 4096,
			width: 164,
			height: 328,
			...over,
		},
	});
	function Probe({
		api,
		renderer,
	}: {
		api: Pick<ThemesApi, 'getTheme' | 'assetUrl'>;
		renderer: string;
	}) {
		const found = useSidePicture(api, 'classic', renderer);
		return <output>{found ? `${found.src} ${found.width}x${found.height}` : 'none'}</output>;
	}
	const api = (themeView: unknown) => ({
		getTheme: vi.fn(async () => themeView as never),
		assetUrl: (path: string, version?: string) => `asset://${path}?v=${version}`,
	});

	it('loads the picture through assetUrl, as the Side picture tab does', async () => {
		const fake = api(view());
		const el = mount(<Probe api={fake} renderer="win32-classic" />);
		await settle();
		expect(el.textContent).toBe('asset:///themes/classic/side.bmp?v=4096 164x328');
		expect(fake.getTheme).toHaveBeenCalledWith('classic');
	});

	it('asks for nothing for another renderer, and gives none for a theme without a picture', async () => {
		const other = api(view());
		const el = mount(<Probe api={other} renderer="win31" />);
		await settle();
		expect(el.textContent).toBe('none');
		expect(other.getTheme).not.toHaveBeenCalled();
		act(() => root?.unmount());
		host?.remove();
		const bare = mount(<Probe api={api({})} renderer="win32-classic" />);
		await settle();
		expect(bare.textContent).toBe('none');
	});
});
