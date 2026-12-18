// @vitest-environment happy-dom
// Tests that New theme draws each field once: the template's own `theme.id` and `theme.name` stand in for the built-in ones.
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
import type { NewTheme, ProjectSummary, TemplateInfo } from '../../lib/types';
import { createStudio, type Navigator } from '../../stores/studio';
import { NewThemeCard } from './NewThemeCard';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const text = (id: string, label: string) => ({
	id,
	label,
	kind: 'text' as const,
	multi: false,
	choices: [],
});
const withParams: TemplateInfo = {
	kind: 'theme',
	id: 'modern',
	version: 1,
	name: 'Modern',
	description: 'A Fluent window',
	renderers: ['web'],
	params: [
		text('theme.id', 'Theme id'),
		text('theme.name', 'Theme name'),
		text('accent', 'Accent'),
	],
} as unknown as TemplateInfo;
const bare = { ...withParams, id: 'bare', name: 'Bare', params: [] } as TemplateInfo;

let root: Root | undefined;
afterEach(() => {
	act(() => root?.unmount());
	root = undefined;
	document.body.replaceChildren();
});

async function draw(templates: TemplateInfo[], newTheme = vi.fn()) {
	const memory = new Map<string, string>();
	const chrome = createChromeStore(
		browserSettings({
			getItem: (k) => memory.get(k) ?? null,
			setItem: (k, v) => void memory.set(k, v),
		}),
	);
	const api = {
		...noTerminal,
		...noFlowEdit,
		...noLook,
		newTheme,
		listThemes: async () => [],
		mcpError: async () => null,
	} as unknown as Api;
	const nav: Navigator = {
		go: async () => undefined,
		current: () => 'themes',
		subscribe: () => () => undefined,
	};
	const studio = createStudio({ api, chrome, nav });
	studio.project.setState({ summary: { targets: [] } as unknown as ProjectSummary });
	studio.themes.store.setState({ templates, creating: true });
	const host = document.createElement('div');
	document.body.append(host);
	root = createRoot(host);
	await act(async () => {
		root!.render(
			<StudioProvider value={studio}>
				<NewThemeCard />
			</StudioProvider>,
		);
	});
	return host;
}

const labels = (host: HTMLElement) => [...host.querySelectorAll('label')].map((l) => l.textContent);

describe('New theme', () => {
	it('draws the template’s id and name once, and its other parameters after them', async () => {
		const host = await draw([withParams]);
		const all = labels(host);
		expect(all.filter((x) => /\bid$/i.test(x ?? '')).length).toBe(1);
		expect(all.filter((x) => /\bname$/i.test(x ?? '') && x !== 'Template').length).toBe(1);
		expect(all).toContain('Accent');
	});

	it('draws the built-in id and name where the template has none', async () => {
		const host = await draw([bare]);
		expect(host.querySelector('#new-theme-id')).not.toBeNull();
		expect(host.querySelector('#new-theme-name')).not.toBeNull();
	});

	it('sends the typed id and name and leaves them out of the params', async () => {
		const newTheme = vi.fn(async (_: NewTheme) => ({}));
		const host = await draw([withParams], newTheme);
		const set = async (selector: string, value: string) => {
			const input = host.querySelector<HTMLInputElement>(selector)!;
			await act(async () => {
				const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
				setter.call(input, value);
				input.dispatchEvent(new Event('input', { bubbles: true }));
			});
		};
		await set('#new-theme-param-theme\\.id', 'mine');
		await set('#new-theme-param-accent', 'red');
		await act(async () => {
			host
				.querySelector('form')!
				.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
		});
		await vi.waitFor(() => expect(newTheme).toHaveBeenCalled());
		const sent = newTheme.mock.calls[0]![0];
		expect(sent.id).toBe('mine');
		expect(sent.name).toBeUndefined();
		expect(sent.params).toEqual({ accent: 'red' });
	});
});
