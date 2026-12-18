// What Preferences needs from the desktop shell beyond the settings: file locations, the agent token, pickers and confirmations.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../i18n/messages';
import { invokeCommand, tauriTemplates, StudioError, type TemplatesApi } from './api';
import {
	createDialogs,
	tauriDialogBackend,
	type DialogResult,
	type DialogSpec,
} from '../chrome/dialogWindow';
import { inTauri } from '../chrome/windowControls';

export interface AppInfo {
	version: string;
	settingsFile: string;
	logDir: string;
}

export interface AgentInfo {
	url: string;
	port: number;
}

export interface Host {
	appInfo(): Promise<AppInfo>;
	/** Shows the settings file or the log folder in the file manager. */
	reveal(what: 'settings' | 'logs'): Promise<void>;
	agent(): Promise<AgentInfo | null>;
	/** Why the agent server is not running although it is switched on, or null. */
	agentError(): Promise<string | null>;
	/** The token, fetched only when a person asks to see or copy it. */
	agentToken(): Promise<string | null>;
	regenerateToken(): Promise<string>;
	/** Asks for a folder or a file. Null when cancelled. */
	browse(kind: 'folder' | 'file', title: string, start?: string): Promise<string | null>;
	copy(text: string): Promise<void>;
	/** The project templates the New project window offers; the backend owns them. */
	templates: TemplatesApi;
	/** Asks a question in a window of its own, and resolves with the id of the button chosen, or null. */
	confirm(spec: DialogSpec): Promise<DialogResult>;
}

const copyText = async (text: string) => {
	await navigator.clipboard.writeText(text);
};

export async function tauriHost(): Promise<Host> {
	const dialogs = createDialogs(await tauriDialogBackend());
	const call = invokeCommand;
	return {
		appInfo: () => call('app_info'),
		reveal: (what) => call('reveal', { what }),
		agent: () => call('mcp_info'),
		agentError: () => call('mcp_error'),
		agentToken: () => call('mcp_token'),
		templates: tauriTemplates(),
		regenerateToken: () => call('mcp_regenerate_token'),
		async browse(kind, title, start) {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: kind === 'folder',
				multiple: false,
				title,
				...(start ? { defaultPath: start } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
		copy: copyText,
		confirm: (spec) => dialogs.open(spec).result,
	};
}

/**
 * The browser demo's templates: the bundled ones read from the repository's `templates/` folder at build time, drawn with the
 * renderer. Creating a project needs the desktop app, because a browser has no folder to write to.
 */
function browserTemplates(): TemplatesApi {
	const demo = async (): Promise<TemplatesApi> => {
		if (!import.meta.env.DEV) throw new StudioError('backend', t('api.needsShell'));
		return (await import('./demoTemplates')).demoTemplates();
	};
	return {
		listTemplates: async () => (await demo()).listTemplates(),
		checkTemplate: async (request) => (await demo()).checkTemplate(request),
		previewTemplate: async (request) => (await demo()).previewTemplate(request),
		planTemplate: async (request) => (await demo()).planTemplate(request),
		applyTemplate: async () => {
			throw new StudioError('backend', t('host.newNeedsDesktop'));
		},
	};
}

/** The browser demo has no files, no agent server and no windows: it answers plainly and asks with `window.confirm`. */
export function browserHost(): Host {
	return {
		appInfo: async () => ({
			version: t('host.browserDemo'),
			settingsFile: t('host.browserStorage'),
			logDir: t('host.noLogs'),
		}),
		reveal: async () => {
			throw new Error(t('host.noFileManager'));
		},
		agent: async () => null,
		agentError: async () => null,
		templates: browserTemplates(),
		agentToken: async () => null,
		regenerateToken: async () => {
			throw new Error(t('host.agentDesktopOnly'));
		},
		browse: async () => null,
		copy: copyText,
		confirm: async (spec) => {
			const ok = window.confirm(
				[spec.message ?? spec.title, spec.detail].filter(Boolean).join('\n\n'),
			);
			const buttons = spec.buttons ?? [];
			return ok ? (buttons[0]?.id ?? 'ok') : null;
		},
	};
}

export async function createHost(): Promise<Host> {
	return inTauri() ? tauriHost() : browserHost();
}
