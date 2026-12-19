// @vitest-environment happy-dom
// Tests the Keyboard shortcuts, Connect an agent and New project dialogs over a fake host.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { defaultSettings } from '../lib/settings';
import { testHost } from '../preferences/testPort';
import { AgentBody, NewProjectBody, ShortcutsBody, clientConfig } from './DialogPages';
import { StudioError, type TemplatesApi } from '../lib/api';
import { demoTemplates } from '../lib/demoTemplates';
import type { TemplateRequest } from '../lib/types';
import { parseCreated } from './dialogWindow';
import { ACTIONS, shortcutTable } from './menuModel';

afterEach(cleanup);

describe('Keyboard shortcuts', () => {
	it('lists every command that has a key, from the one menu model', () => {
		const listed = shortcutTable().flatMap((g) => g.rows.map((r) => r.id));
		const keyed = (Object.keys(ACTIONS) as (keyof typeof ACTIONS)[]).filter(
			(id) => ACTIONS[id].keys?.length,
		);
		expect(listed.sort()).toEqual(keyed.sort());
		expect(listed).toContain('file.new');
		render(<ShortcutsBody />);
		expect(screen.getByText('New project…')).toBeTruthy();
		expect(screen.getAllByText('Ctrl+N').length).toBe(1);
	});
});

describe('Connect an agent', () => {
	it('shows the endpoint and a sample configuration without the token', async () => {
		render(<AgentBody host={testHost()} />);
		expect(await screen.findByDisplayValue('http://127.0.0.1:5000/mcp')).toBeTruthy();
		const snippet = document.querySelector('.snippet')!.textContent!;
		expect(snippet).toContain('"url": "http://127.0.0.1:5000/mcp"');
		expect(snippet).toContain('Bearer YOUR_TOKEN');
		expect(snippet).not.toContain('secret-token');
	});

	it('copies the URL, the token and a configuration holding the real token', async () => {
		const copy = vi.fn(async () => undefined);
		render(<AgentBody host={testHost({ copy })} />);
		await screen.findByDisplayValue('http://127.0.0.1:5000/mcp');
		fireEvent.click(screen.getByRole('button', { name: 'Copy URL' }));
		await waitFor(() => expect(copy).toHaveBeenLastCalledWith('http://127.0.0.1:5000/mcp'));
		fireEvent.click(screen.getByRole('button', { name: 'Copy token' }));
		await waitFor(() => expect(copy).toHaveBeenLastCalledWith('secret-token'));
		fireEvent.click(screen.getByRole('button', { name: 'Copy configuration' }));
		await waitFor(() =>
			expect(copy).toHaveBeenLastCalledWith(
				clientConfig('http://127.0.0.1:5000/mcp', 'secret-token'),
			),
		);
	});

	it('says why the server is not running', async () => {
		render(
			<AgentBody
				host={testHost({ agent: async () => null, agentError: async () => 'port 4000 is in use' })}
			/>,
		);
		expect(await screen.findByText(/port 4000 is in use/)).toBeTruthy();
	});
});

describe('New project', () => {
	const settings = { ...defaultSettings, projectsFolder: '/home/me/projects' };
	const fill = (label: string, value: string) =>
		fireEvent.change(screen.getByLabelText(label), { target: { value } });
	const createButton = () =>
		screen.getByRole('button', { name: 'Create project' }) as HTMLButtonElement;
	const cards = () => screen.getAllByRole('option');

	/** The demo's templates, which read the real template folders, with the calls that need a disk recorded. */
	const fakeTemplates = (overrides: Partial<TemplatesApi> = {}) => {
		const real = demoTemplates();
		const applied: TemplateRequest[] = [];
		const api: TemplatesApi = {
			...real,
			applyTemplate: async (request) => {
				applied.push(request);
				return { ...(await real.planTemplate(request)), made: request.dest ?? '' };
			},
			...overrides,
		};
		return { api, applied };
	};
	const open = async (api: TemplatesApi, onAnswer = vi.fn()) => {
		render(
			<NewProjectBody
				host={testHost({ templates: api })}
				settings={settings}
				onAnswer={onAnswer}
			/>,
		);
		await screen.findAllByRole('option');
		return onAnswer;
	};
	const ready = () => waitFor(() => expect(createButton().disabled).toBe(false));

	it('says why Create project is off, names the fields the backend wants, and marks them required', async () => {
		await open(fakeTemplates().api);
		fill('Name', 'Fizz Level');
		const why = await screen.findByTestId('why-off');
		await waitFor(() => expect(why.textContent).toBe('To create the project, fill in: Publisher.'));
		expect(createButton().disabled).toBe(true);
		expect(createButton().getAttribute('aria-describedby')).toBe(why.id);
		expect(screen.getByLabelText('Publisher').getAttribute('aria-required')).toBe('true');
		expect(screen.getByLabelText('Name').getAttribute('aria-required')).toBe('true');
		fill('Publisher', 'Liminal HQ');
		await ready();
		expect(screen.queryByTestId('why-off')).toBeNull();
		expect(createButton().getAttribute('aria-describedby')).toBeNull();
	});

	it('names the folder it will create on its own line, and gives the examples as examples', async () => {
		await open(fakeTemplates().api);
		expect(screen.getByLabelText('Name').getAttribute('placeholder')).toBe(
			'For example, Fizz Level',
		);
		expect(screen.getByLabelText('Publisher').getAttribute('placeholder')).toBe(
			'For example, Liminal HQ',
		);
		fill('Name', 'Fizz Level');
		const folder = await screen.findByText('/home/me/projects/fizz-level');
		expect(folder.tagName).toBe('CODE');
		expect(folder.parentElement!.tagName).toBe('P');
		expect(document.body.textContent).toContain(
			'The project’s files go in its installer folder, /home/me/projects/fizz-level/installer.',
		);
	});

	it('starts the publisher from Preferences, and the person can still clear it', async () => {
		const { api, applied } = fakeTemplates();
		render(
			<NewProjectBody
				host={testHost({ templates: api })}
				settings={{ ...settings, publisher: 'Liminal HQ' }}
				onAnswer={vi.fn()}
			/>,
		);
		await screen.findAllByRole('option');
		expect((screen.getByLabelText('Publisher') as HTMLInputElement).value).toBe('Liminal HQ');
		fill('Name', 'Fizz Level');
		await ready();
		fill('Publisher', '');
		await waitFor(() => expect(createButton().disabled).toBe(true));
		expect(applied).toHaveLength(0);
	});

	it('lists the project templates in the gallery order, each as a card with its name, renderers and targets', async () => {
		await open(fakeTemplates().api);
		expect(cards().map((c) => c.getAttribute('data-template'))).toEqual([
			'neutral',
			'windows-wizard',
			'dos',
			'game',
			'tauri-app',
		]);
		const wizard = cards()[1]!;
		expect(wizard.textContent).toContain('Windows wizard');
		expect(wizard.textContent).toContain('win32-classic');
		expect(wizard.textContent).toContain('windows-x86');
		expect(cards()[0]!.getAttribute('aria-selected')).toBe('true');
	});

	it('moves with the arrow keys, goes to the ends with Home and End, and picks with Enter', async () => {
		await open(fakeTemplates().api);
		cards()[0]!.focus();
		fireEvent.keyDown(cards()[0]!, { key: 'ArrowRight' });
		expect(document.activeElement).toBe(cards()[1]);
		// Moving does not pick.
		expect(cards()[0]!.getAttribute('aria-selected')).toBe('true');
		fireEvent.keyDown(cards()[1]!, { key: 'Enter' });
		expect(cards()[1]!.getAttribute('aria-selected')).toBe('true');
		expect(cards()[0]!.getAttribute('aria-selected')).toBe('false');
		expect(await screen.findByRole('heading', { name: 'Windows wizard' })).toBeTruthy();
		fireEvent.keyDown(cards()[1]!, { key: 'End' });
		expect(document.activeElement).toBe(cards()[4]);
		fireEvent.keyDown(cards()[4]!, { key: 'ArrowRight' });
		expect(document.activeElement).toBe(cards()[0]);
		fireEvent.keyDown(cards()[0]!, { key: 'ArrowLeft' });
		expect(document.activeElement).toBe(cards()[4]);
		fireEvent.keyDown(cards()[4]!, { key: 'Home' });
		expect(document.activeElement).toBe(cards()[0]);
	});

	it('suggests an id from the name and makes a project from every template, answering with the folder', async () => {
		const names = (await demoTemplates().listTemplates()).map((tpl) => tpl.name);
		expect(names.length).toBe(5);
		for (const [index, name] of names.entries()) {
			const { api, applied } = fakeTemplates();
			const onAnswer = await open(api);
			fireEvent.click(cards()[index]!);
			fill('Name', 'Fizz Level');
			expect((screen.getByLabelText('Id') as HTMLInputElement).value).toBe('example.fizzlevel');
			fill('Publisher', 'Liminal HQ');
			await ready();
			fireEvent.click(createButton());
			await waitFor(() => expect(onAnswer).toHaveBeenCalled());
			expect(onAnswer).toHaveBeenCalledWith('created:/home/me/projects/fizz-level');
			expect(applied).toHaveLength(1);
			expect(applied[0]).toMatchObject({
				kind: 'project',
				id: (await demoTemplates().listTemplates())[index]!.id,
				dest: '/home/me/projects/fizz-level',
				params: {
					'product.name': 'Fizz Level',
					'product.id': 'example.fizzlevel',
					'product.publisher': 'Liminal HQ',
				},
			});
			expect(name).toBeTruthy();
			cleanup();
		}
	});

	it('builds the form from the template: choices as checkboxes, a path with Browse, and the answers go as typed', async () => {
		const { api, applied } = fakeTemplates();
		await open(api);
		fireEvent.click(cards()[1]!);
		const group = await screen.findByRole('group', { name: 'Targets' });
		const win16 = within(group).getByRole('checkbox', { name: 'win16-x86' }) as HTMLInputElement;
		expect(win16.checked).toBe(false);
		fireEvent.click(win16);
		fill('Name', 'Wizard');
		fill('Publisher', 'Test');
		await ready();
		fireEvent.click(createButton());
		await waitFor(() => expect(applied).toHaveLength(1));
		expect(applied[0]!.params.targets).toEqual(['windows-x86', 'win16-x86']);

		cleanup();
		const tauri = fakeTemplates();
		const browse = vi.fn(async () => '/src/tauri.conf.json');
		render(
			<NewProjectBody
				host={testHost({ templates: tauri.api, browse })}
				settings={settings}
				onAnswer={vi.fn()}
			/>,
		);
		await screen.findAllByRole('option');
		fireEvent.click(cards()[4]!);
		const path = (await screen.findByRole('textbox', {
			name: 'tauri.conf.json',
		})) as HTMLInputElement;
		expect(path.value).toBe('../src-tauri/tauri.conf.json');
		fireEvent.click(within(path.parentElement!).getByRole('button', { name: 'Browse…' }));
		await waitFor(() => expect(path.value).toBe('/src/tauri.conf.json'));
	});

	it('shows what the backend says is wrong beside the field once it has been left, and holds Create back', async () => {
		await open(fakeTemplates().api);
		fill('Name', 'Demo');
		fill('Id', 'nodots');
		fireEvent.blur(screen.getByLabelText('Id'));
		await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('reverse-DNS'));
		expect(createButton().disabled).toBe(true);
		fill('Id', 'hq.test.demo');
		fill('Publisher', 'Test');
		await ready();
		expect(screen.queryByRole('alert')).toBeNull();
	});

	it('asks the backend for the first page again as the answers change, and lists the files to be written', async () => {
		const real = demoTemplates();
		const previews: string[] = [];
		const { api } = fakeTemplates({
			previewTemplate: async (request) => {
				previews.push(String(request.params['product.name'] ?? ''));
				return real.previewTemplate(request);
			},
		});
		await open(api);
		fill('Name', 'Gallery Test');
		fill('Publisher', 'Test');
		await waitFor(() => expect(previews).toContain('Gallery Test'));
		await ready();
		const list = await screen.findByRole('list', { name: 'Files to be written' });
		expect(within(list).getByText('installer.toml')).toBeTruthy();
		expect(screen.getByRole('heading', { name: /files to be written/ })).toBeTruthy();
	});

	it('keeps the form open and shows the reason when the project cannot be made', async () => {
		const { api } = fakeTemplates({
			applyTemplate: async () => {
				throw new StudioError('io', 'exists: the folder already holds a project');
			},
		});
		const onAnswer = await open(api);
		fill('Name', 'Demo');
		fill('Publisher', 'Test');
		await ready();
		fireEvent.click(createButton());
		expect((await screen.findByText(/already holds a project/)).textContent).toContain('exists');
		expect(onAnswer).not.toHaveBeenCalled();
		expect(createButton().disabled).toBe(false);
	});

	it('carries the config to import when the backend names one', async () => {
		const real = demoTemplates();
		const { api } = fakeTemplates({
			applyTemplate: async (request) => ({
				...(await real.planTemplate(request)),
				then_import: '../src-tauri/tauri.conf.json',
			}),
		});
		const onAnswer = await open(api);
		fireEvent.click(cards()[4]!);
		fill('Name', 'Notes');
		fill('Publisher', 'Test');
		await ready();
		fireEvent.click(createButton());
		await waitFor(() => expect(onAnswer).toHaveBeenCalled());
		expect(parseCreated(onAnswer.mock.calls[0]![0] as string)).toEqual({
			folder: '/home/me/projects/notes',
			thenImport: '../src-tauri/tauri.conf.json',
		});
	});

	it('says so when the templates cannot be loaded, and cancel answers none', async () => {
		const onAnswer = vi.fn();
		render(<NewProjectBody host={testHost()} settings={defaultSettings} onAnswer={onAnswer} />);
		expect((await screen.findByRole('alert')).textContent).toContain('no project templates');
		expect(createButton().disabled).toBe(true);
		fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
		expect(onAnswer).toHaveBeenCalledWith(null);
	});
});
