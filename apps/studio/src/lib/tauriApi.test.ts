// Tests that the Tauri commands are called by the names and arguments the shell registers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createApi } from './api';

const invoke = vi.fn();
const open = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({
	invoke: (...args: unknown[]) => invoke(...args),
	convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: async () => () => undefined }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: (...args: unknown[]) => open(...args) }));

describe('the Tauri commands', () => {
	beforeEach(() => {
		invoke.mockReset().mockResolvedValue({});
		open.mockReset();
		vi.stubGlobal('window', { __TAURI_INTERNALS__: {} });
	});

	it('reads the view with no arguments', async () => {
		const api = await createApi();
		await api.getTauri();
		expect(invoke).toHaveBeenCalledWith('get_tauri', undefined);
	});

	it('imports with config and label, and null for the project’s own config', async () => {
		const api = await createApi();
		await api.importTauri('/p/tauri.conf.json', 'Import');
		expect(invoke).toHaveBeenLastCalledWith('import_tauri', {
			config: '/p/tauri.conf.json',
			label: 'Import',
		});
		await api.importTauri(null, 'Again');
		expect(invoke).toHaveBeenLastCalledWith('import_tauri', { config: null, label: 'Again' });
	});

	it('changes settings with change and label', async () => {
		const api = await createApi();
		await api.setTauriSettings({ webview2: {} }, 'Reset');
		expect(invoke).toHaveBeenCalledWith('set_tauri_settings', {
			change: { webview2: {} },
			label: 'Reset',
		});
	});

	it('picks a file with a JSON filter and starts in the folder it is given', async () => {
		open.mockResolvedValueOnce('/p/tauri.conf.json').mockResolvedValueOnce(null);
		const api = await createApi();
		expect(await api.pickTauriConfig('/p')).toBe('/p/tauri.conf.json');
		expect(open).toHaveBeenCalledWith(
			expect.objectContaining({
				directory: false,
				defaultPath: '/p',
				filters: [expect.objectContaining({ extensions: expect.arrayContaining(['json']) })],
			}),
		);
		expect(await api.pickTauriConfig()).toBeNull();
	});

	it('asks for the install tree by the name the shell registers', async () => {
		const api = await createApi();
		await api.getInstallTree('win16-x86');
		expect(invoke).toHaveBeenLastCalledWith('get_install_tree', {
			target: 'win16-x86',
			components: null,
			against: null,
		});
		await api.getInstallTree('win16-x86', ['bonus'], ['sound']);
		expect(invoke).toHaveBeenLastCalledWith('get_install_tree', {
			target: 'win16-x86',
			components: ['bonus'],
			against: ['sound'],
		});
	});

	it('lists, plans, adds, changes and removes media by the names the shell registers', async () => {
		const api = await createApi();
		await api.listMedia();
		expect(invoke).toHaveBeenLastCalledWith('list_media', undefined);
		await api.getMediaPlan('floppy');
		expect(invoke).toHaveBeenLastCalledWith('get_media_plan', { id: 'floppy', overrides: null });
		await api.getMediaPlan('floppy', { exclude: ['dicts'] });
		expect(invoke).toHaveBeenLastCalledWith('get_media_plan', {
			id: 'floppy',
			overrides: { exclude: ['dicts'] },
		});
		await api.addMedia('cdrom', 'Add CD');
		expect(invoke).toHaveBeenLastCalledWith('add_media', { kind: 'cdrom', label: 'Add CD' });
		await api.setMedia('cd', { label: 'QUILL' }, 'Rename');
		expect(invoke).toHaveBeenLastCalledWith('set_media', {
			id: 'cd',
			edit: { label: 'QUILL' },
			label: 'Rename',
		});
		await api.removeMedia('cd', 'Remove cd');
		expect(invoke).toHaveBeenLastCalledWith('remove_media', { id: 'cd', label: 'Remove cd' });
	});

	it('picks a README with a text filter', async () => {
		open.mockResolvedValueOnce('/p/media/README.TXT').mockResolvedValueOnce(null);
		const api = await createApi();
		expect(await api.pickReadme('/p')).toBe('/p/media/README.TXT');
		expect(open).toHaveBeenCalledWith(
			expect.objectContaining({
				directory: false,
				defaultPath: '/p',
				filters: [expect.objectContaining({ extensions: ['txt'] })],
			}),
		);
		expect(await api.pickReadme()).toBeNull();
	});

	it('asks for the compiled look and a real render by the names the shell registers', async () => {
		const api = await createApi();
		await api.getLayoutChoice('dos:tui-retro', 'welcome');
		expect(invoke).toHaveBeenLastCalledWith('get_layout_choice', {
			target: 'dos:tui-retro',
			name: 'welcome',
		});
		await api.getCompiledPage('win16:win16', 'folder');
		expect(invoke).toHaveBeenLastCalledWith('get_compiled_page', {
			target: 'win16:win16',
			stepId: 'folder',
			pageState: null,
		});
		await api.realRenderTools();
		expect(invoke).toHaveBeenLastCalledWith('real_render_tools', undefined);
		await api.realRenderKey('win16:win16', 'folder', { 'licence.accepted': 'yes' });
		expect(invoke).toHaveBeenLastCalledWith('real_render_key', {
			target: 'win16:win16',
			stepId: 'folder',
			pageState: { 'licence.accepted': 'yes' },
			options: null,
		});
		await api.realRenderStart('win16:win16', 'folder');
		expect(invoke).toHaveBeenLastCalledWith('real_render_start', {
			target: 'win16:win16',
			stepId: 'folder',
			pageState: null,
			options: null,
		});
		await api.realRenderStart(
			'windows-x86_64:web',
			'welcome',
			{},
			{ lintel: true, scheme: 'dark' },
		);
		expect(invoke).toHaveBeenLastCalledWith('real_render_start', {
			target: 'windows-x86_64:web',
			stepId: 'welcome',
			pageState: {},
			options: { lintel: true, scheme: 'dark' },
		});
		await api.realRenderStatus('job-1');
		expect(invoke).toHaveBeenLastCalledWith('real_render_status', { job: 'job-1' });
		await api.realRenderCancel('job-1');
		expect(invoke).toHaveBeenLastCalledWith('real_render_cancel', { job: 'job-1' });
	});

	it('plans, starts, polls and cancels a build by the names the shell registers', async () => {
		const api = await createApi();
		await api.getBuildPlan('dos-x86');
		expect(invoke).toHaveBeenLastCalledWith('get_build_plan', { target: 'dos-x86' });
		await api.buildTarget('dos-x86');
		expect(invoke).toHaveBeenLastCalledWith('build_target', {
			target: 'dos-x86',
			version: null,
			saveVersion: null,
			outputs: null,
		});
		await api.buildTarget('dos-x86', { version: '1.2.3', saveVersion: true });
		expect(invoke).toHaveBeenLastCalledWith('build_target', {
			target: 'dos-x86',
			version: '1.2.3',
			saveVersion: true,
			outputs: null,
		});
		await api.buildAll({ version: '1.2.3' });
		expect(invoke).toHaveBeenLastCalledWith('build_all', { version: '1.2.3', saveVersion: null });
		await api.buildStatus('job-1');
		expect(invoke).toHaveBeenLastCalledWith('build_status', { job: 'job-1' });
		await api.buildCancel('job-1');
		expect(invoke).toHaveBeenLastCalledWith('build_cancel', { job: 'job-1' });
		await api.listBuilds();
		expect(invoke).toHaveBeenLastCalledWith('list_builds', undefined);
		await api.getBuildRuntimes();
		expect(invoke).toHaveBeenLastCalledWith('get_build_runtimes', undefined);
		await api.setBuildRuntime('dos', '/x/SETUP.EXE');
		expect(invoke).toHaveBeenLastCalledWith('set_build_runtime', {
			runtime: 'dos',
			path: '/x/SETUP.EXE',
		});
	});

	it('shows a build output in the file manager through the backend, and picks a runtime in a file window', async () => {
		open.mockResolvedValueOnce('/x/SETUP.EXE').mockResolvedValueOnce(null);
		const api = await createApi();
		await api.revealBuildOutput('/p/build/dos-x86');
		expect(invoke).toHaveBeenLastCalledWith('reveal_build_output', { path: '/p/build/dos-x86' });
		expect(await api.pickRuntime('dos', '/rt')).toBe('/x/SETUP.EXE');
		expect(open).toHaveBeenLastCalledWith(
			expect.objectContaining({ directory: false, defaultPath: '/rt' }),
		);
		expect(await api.pickRuntime('win16')).toBeNull();
	});

	it('edits a target by the names the shell registers', async () => {
		const api = await createApi();
		await api.updateTarget('dos-x86:tui-retro', { theme: '' }, 'Change the theme');
		expect(invoke).toHaveBeenLastCalledWith('update_target', {
			target: 'dos-x86:tui-retro',
			patch: { theme: '' },
			label: 'Change the theme',
		});
		await api.setTargetComponents('dos-x86:tui-retro', ['game'], 'Components');
		expect(invoke).toHaveBeenLastCalledWith('set_target_components', {
			target: 'dos-x86:tui-retro',
			components: ['game'],
			label: 'Components',
		});
	});

	it('chooses a runtime option by the names the shell registers', async () => {
		const api = await createApi();
		await api.setTargetRuntime('windows-x86_64:web', 'winui3', 'Choose', 'modern', ['msix']);
		expect(invoke).toHaveBeenLastCalledWith('set_target_runtime', {
			target: 'windows-x86_64:web',
			option: 'winui3',
			label: 'Choose',
			theme: 'modern',
			outputs: ['msix'],
		});
		await api.setTargetRuntimeField('windows-x86_64:web', 'window.backdrop', 'none', 'Backdrop');
		expect(invoke).toHaveBeenLastCalledWith('set_target_runtime_field', {
			target: 'windows-x86_64:web',
			key: 'window.backdrop',
			value: 'none',
			label: 'Backdrop',
		});
		await api.setTargetFallback('windows-x86_64:web', null, 'Fallback');
		expect(invoke).toHaveBeenLastCalledWith('set_target_fallback', {
			target: 'windows-x86_64:web',
			fallback: null,
			label: 'Fallback',
		});
	});

	it('shows a finished picture from its file through the asset protocol, not from bytes in the reply', async () => {
		const api = await createApi();
		const src = api.realRenderImageSrc({
			key: 'k',
			runtime: 'win32',
			path: '/home/me/.cache/liminal-installer/realshots/k.png',
			png_base64: '',
			elapsed_ms: 1,
			stages: [],
			cached: false,
		});
		expect(src).toBe(
			'asset://localhost/' +
				encodeURIComponent('/home/me/.cache/liminal-installer/realshots/k.png'),
		);
	});
});
