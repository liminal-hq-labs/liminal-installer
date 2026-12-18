// @vitest-environment happy-dom
// Tests that the Scripts rail asks the backend which step a script serves and draws that page with the fields `detect` set.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { StudioProvider } from '../../app/StudioContext';
import { createChromeStore } from '../../chrome/chromeStore';
import { noFlowEdit, noLook, noTerminal, type Api } from '../../lib/api';
import { browserSettings } from '../../lib/settings';
import type { Flow, Layout, ProjectSummary, ScriptReport } from '../../lib/types';
import { createStudio, type Navigator } from '../../stores/studio';
import { ScriptRail } from './ScriptRail';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const flow: Flow = {
	version: 1,
	id: 'install',
	start: 'welcome',
	steps: [
		{ id: 'welcome', type: 'page', next: 'sound' },
		// The format of `on_enter` is the backend's to read; the page must not match this itself.
		{ id: 'sound', type: 'page', layout: 'sound', on_enter: 'scripts/other.lua#detect' },
	],
} as unknown as Flow;
const layout: Layout = {
	version: 1,
	id: 'sound',
	root: { kind: 'window', props: { title: 'Sound' }, children: [{ kind: 'path', bind: 'card' }] },
};
const summary = {
	root: '/p',
	targets: [
		{ full_id: 'windows-x86_64:canvas', id: 'windows-x86_64', renderer: 'canvas', theme: null },
	],
	flows: [{ id: 'install', steps: 2, errors: 0 }],
	components: [],
	scripts: ['scripts/sound.lua'],
	layouts: ['sound'],
} as unknown as ProjectSummary;

let root: Root | undefined;
afterEach(() => {
	act(() => root?.unmount());
	root = undefined;
	document.body.replaceChildren();
});

describe('the Scripts rail', () => {
	it('draws the page the backend says the script serves, with the fields detect set', async () => {
		const asked: string[] = [];
		const api = {
			...noTerminal,
			...noFlowEdit,
			...noLook,
			getScriptStep: async (script: string) => {
				asked.push(script);
				return { flow: 'install', step: 'sound', hook: 'detect' };
			},
			getFlow: async () => ({ flow, errors: [], rows: [] }),
			getLayoutChoice: async () => ({ id: 'sound', stage: null }),
			getLayout: async () => layout,
			getInstallTree: async () => ({ roots: [], registrations: [] }),
			mcpError: async () => null,
		} as unknown as Api;
		const memory = new Map<string, string>();
		const chrome = createChromeStore(
			browserSettings({
				getItem: (k) => memory.get(k) ?? null,
				setItem: (k, v) => void memory.set(k, v),
			}),
		);
		const nav: Navigator = {
			go: async () => undefined,
			current: () => 'script',
			subscribe: () => () => undefined,
		};
		const studio = createStudio({ api, chrome, nav });
		studio.project.setState({ summary });
		const report = {
			ok: true,
			hooks: [],
			capabilities: [],
			diagnostics: [],
			output: [],
			target: null,
			tests: [
				{
					hook: 'detect',
					ok: true,
					summary: 'ok, set card',
					lines: ['card'],
					fields: { card: 'sb16' },
				},
			],
		} as unknown as ScriptReport;
		studio.script.setState({
			scriptPath: 'scripts/sound.lua',
			scriptSource: 'x',
			scriptDraft: 'x',
			testRun: { status: 'done', target: '', text: 'x', unsaved: false, report },
		});
		const host = document.createElement('div');
		document.body.append(host);
		root = createRoot(host);
		await act(async () => {
			root!.render(
				<StudioProvider value={studio}>
					<ScriptRail />
				</StudioProvider>,
			);
		});
		await vi.waitFor(() => expect(asked).toEqual(['scripts/sound.lua']));
		await vi.waitFor(() => expect(host.querySelector('.pvInput')?.textContent).toBe('sb16'));
		expect(host.textContent).toContain('sound');
	});
});
