// Tests that Reload reads the open project from disk again and keeps the screen, the selections and the loaded documents.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { describe, expect, it, vi } from 'vitest';
import { createChromeStore } from '../chrome/chromeStore';
import type { Api } from '../lib/api';
import { browserSettings } from '../lib/settings';
import type { ProjectSummary } from '../lib/types';
import { createStudio, type Navigator } from './studio';

const memory = () => {
	const data = new Map<string, string>();
	return {
		getItem: (k: string) => data.get(k) ?? null,
		setItem: (k: string, v: string) => void data.set(k, v),
	};
};

describe('File > Reload', () => {
	it('keeps the selections and the page, and reads the project again', async () => {
		const summary = {
			root: '/p',
			targets: [],
			scripts: [],
			flows: [{ id: 'main' }],
			layouts: ['wide'],
		} as unknown as ProjectSummary;
		const openProject = vi.fn(async () => summary);
		const api = new Proxy(
			{ openProject, projectSummary: async () => summary },
			{
				get: (target, name: string) =>
					name in target
						? (target as Record<string, unknown>)[name]
						: async () => (name === 'mcpError' ? null : []),
			},
		) as unknown as Api;
		const goes = vi.fn(async () => undefined);
		const nav: Navigator = { go: goes, current: () => 'flow', subscribe: () => () => undefined };
		const s = createStudio({ api, chrome: createChromeStore(browserSettings(memory())), nav });
		s.project.setState({ summary, flowId: 'main', selectedStep: 'welcome', layoutId: 'wide' });
		await s.app().dispatch('file.reload');
		expect(openProject).toHaveBeenCalledWith('/p');
		expect(s.project.getState().flowId).toBe('main');
		expect(s.project.getState().selectedStep).toBe('welcome');
		expect(s.project.getState().layoutId).toBe('wide');
		expect(goes).not.toHaveBeenCalled();
	});
});
