// Entry point: picks the window this page is (the app, or one of its child windows), then wires menus, keys and dialogs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import './theme/tokens.css';
import './theme/base.css';
import '@fontsource/vt323/latin-400.css';
import { startApp, type App } from './app/startApp';
import { mountShell } from './chrome/Chrome';
import { createChromeStore, type ChromeStore } from './chrome/chromeStore';
import {
	parseCreated,
	createDialogs,
	inPageDialogBackend,
	openChildWindow,
	openPreviewWindow,
	tauriDialogBackend,
	type DialogBackend,
} from './chrome/dialogWindow';
import { mountInfoWindow } from './chrome/InfoWindow';
import { mountPreviewWindow } from './preview/PreviewWindow';
import { actionForEvent, isActionId, isNativeReloadKey, recentPath } from './chrome/menuModel';
import { createWindowControls, inTauri } from './chrome/windowControls';
import { applyAppearance, defaultSystem, followSystem } from './lib/appearance';
import { setPreferencesOpener } from './preferences/openPreferences';
import { loadLocale } from './i18n/loadCatalogue';
import { t } from './i18n/messages';
import { createHost } from './lib/host';
import { browserSettings, tauriSettings, type SettingsPort } from './lib/settings';
import { initLogger } from './services/logger';

const storage = () => {
	try {
		return window.localStorage;
	} catch {
		return undefined;
	}
};

/** The window's session storage, which a page reload keeps; where the screen on show is remembered. */
const sessionStore = () => {
	try {
		return window.sessionStorage;
	} catch {
		return undefined;
	}
};

/** Every window follows the appearance settings: theme (or the system's), density, text size and motion. */
async function followAppearance(store: ChromeStore): Promise<void> {
	let system = defaultSystem;
	const apply = () => applyAppearance(document.documentElement, store.get().settings, system);
	store.subscribe(apply);
	apply();
	await followSystem((next) => {
		system = next;
		apply();
	}, inTauri());
}

/**
 * The desktop window draws the shared chrome. A browser tab keeps the page's own header, and
 * `?chrome` in a development server draws the chrome there too, for looking at it.
 */
const wantsChrome = () =>
	inTauri() || (import.meta.env.DEV && new URLSearchParams(location.search).has('chrome'));

async function boot(): Promise<void> {
	const container = document.getElementById('root');
	if (!container) return;
	await loadLocale(location.search, import.meta.env.DEV, document.documentElement);
	initLogger(new URLSearchParams(location.search).get('window') ?? 'main');
	document.documentElement.dataset.shell = inTauri() ? 'tauri' : 'browser';
	const port: SettingsPort = inTauri() ? await tauriSettings() : browserSettings(storage());
	const store = createChromeStore(port);
	await store.init();
	await followAppearance(store);
	const controls = createWindowControls();
	const host = await createHost();

	// A child window is this same page with `?window=<kind>`.
	if (new URLSearchParams(location.search).has('window')) {
		if (
			new URLSearchParams(location.search).get('window') === 'preview' &&
			mountPreviewWindow(container, location.search, controls)
		)
			return;
		if (mountInfoWindow(container, location.search, store, host, controls)) return;
	}

	const chrome = wantsChrome();
	let app: App | undefined;
	const backend: DialogBackend = inTauri()
		? await tauriDialogBackend()
		: inPageDialogBackend((dialog) => store.setDialog(dialog));
	const dialogs = createDialogs(backend);

	/** Asks what to do with unsaved script edits. True when it is fine to go on. */
	const settleUnsaved = async (): Promise<boolean> => {
		if (!store.get().menu.scriptDirty) return true;
		// With the confirmation off, unsaved edits are discarded without asking.
		if (!store.get().settings.confirmDiscard) {
			app?.discard();
			return true;
		}
		const answer = await dialogs.open({
			kind: 'confirm',
			title: t('dialog.unsaved.title'),
			message: t('dialog.unsaved.message'),
			detail: t('dialog.unsaved.detail'),
			buttons: [
				{ id: 'save', label: t('dialog.unsaved.save'), primary: true },
				{ id: 'discard', label: t('dialog.unsaved.discard'), danger: true },
				{ id: 'cancel', label: t('dialog.unsaved.cancel') },
			],
		}).result;
		// Going on after a save that failed would lose the edits, so the save settles it.
		if (answer === 'save') return (await app?.dispatch('file.save')) === true;
		if (answer === 'discard') app?.discard();
		return answer === 'discard';
	};

	/** Its own window in the desktop shell, which does not hold up other dialogs; a dialog in the page elsewhere. */
	const openInfoWindow = async (
		kind: 'preferences' | 'shortcuts' | 'agent',
		title: string,
		page?: string,
	): Promise<void> => {
		if (inTauri()) await openChildWindow(kind, page);
		else await dialogs.open({ kind, title, ...(page ? { page } : {}) }).result;
	};
	// Any screen can send a person to a page of Preferences.
	setPreferencesOpener((page) => openInfoWindow('preferences', t('dialog.preferences'), page));

	/** The chrome owns the actions about itself; the app runs the rest. */
	const perform = (id: string): void => {
		void (async () => {
			const recent = recentPath(id, store.get().menu);
			if (recent !== undefined) {
				if (await settleUnsaved()) await app?.openPath(recent);
			} else if (!isActionId(id)) return;
			else if (id === 'view.menuBar') await store.toggleMenuBar();
			else if (id === 'file.clearRecent') await store.updateSettings({ recentProjects: [] });
			else if (id === 'help.about')
				await dialogs.open({
					kind: 'about',
					title: t('dialog.about'),
					buttons: [{ id: 'close', label: t('common.close'), primary: true }],
				}).result;
			else if (id === 'app.preferences')
				await openInfoWindow('preferences', t('dialog.preferences'));
			else if (id === 'help.shortcuts') await openInfoWindow('shortcuts', t('dialog.shortcuts'));
			else if (id === 'help.agent') await openInfoWindow('agent', t('dialog.agent'));
			else if (id === 'file.new') {
				if (!(await settleUnsaved())) return;
				const answer = await dialogs.open({ kind: 'new-project', title: t('dialog.newProject') })
					.result;
				const created = parseCreated(answer);
				if (
					created &&
					(await app?.openPath(created.folder, { overview: true })) &&
					created.thenImport
				)
					await app?.importTauri(created.thenImport);
			} else if (id === 'file.quit') {
				// In the desktop window the close request asks about unsaved edits; a tab has no such request.
				if (inTauri() || (await settleUnsaved())) await controls.close();
			} else if (id === 'file.open' || id === 'file.reload') {
				if (await settleUnsaved()) await app?.dispatch(id);
			} else await app?.dispatch(id);
		})().catch(() => undefined);
	};

	const appHost = await mountShell(container, {
		store,
		host,
		onAction: perform,
		...(chrome ? { controls } : {}),
	});
	app = await startApp(appHost, store, {
		header: !chrome,
		settleUnsaved,
		newProject: () => perform('file.new'),
		...(sessionStore() ? { screenStorage: sessionStore()! } : {}),
		confirm: (spec) => dialogs.open(spec).result,
		...(inTauri() ? { openPreviewWindow } : {}),
	});

	if (inTauri()) {
		const { getCurrentWindow } = await import('@tauri-apps/api/window');
		await getCurrentWindow().onCloseRequested(async (event) => {
			if (!store.get().menu.scriptDirty || !store.get().settings.confirmDiscard) return;
			event.preventDefault();
			if (await settleUnsaved()) await getCurrentWindow().destroy();
		});
	}

	window.addEventListener('keydown', (e) => {
		// A page reload would drop the open project's screen state, so the desktop window never takes one: F5 runs Reload.
		const handled = e.defaultPrevented;
		if (inTauri() && isNativeReloadKey(e)) e.preventDefault();
		if (handled || store.get().dialog) return;
		const target = e.target as HTMLElement | null;
		const inTextField =
			!!target &&
			(target.tagName === 'TEXTAREA' ||
				target.tagName === 'INPUT' ||
				target.tagName === 'SELECT' ||
				!!target.closest?.('.cm-editor'));
		const id = actionForEvent(e, store.get().menu, inTextField);
		if (!id) return;
		e.preventDefault();
		perform(id);
	});
}

void boot();
