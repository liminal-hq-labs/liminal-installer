// The themes store: the project's themes, the one picked as the backend reports it, and the actions that change it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createStore, type StoreApi } from 'zustand/vanilla';
import { t } from '../i18n/messages';
import { errorMessage, type Api } from '../lib/api';
import type {
	AssetResult,
	NewTheme,
	TemplateInfo,
	ThemeEdit,
	ThemeSummary,
	ThemeView,
} from '../lib/types';

/** The tabs of a theme's detail pane. */
export type ThemeTab = 'form' | 'assets' | 'side' | 'toml';

export interface ThemesState {
	/** The project's themes, by id. */
	items: ThemeSummary[];
	/** The id of the theme shown, or null with none. */
	selected: string | null;
	/** The picked theme as the backend reports it: the file's text, pages, assets and findings. */
	view: ThemeView | null;
	/** The theme templates New theme offers. */
	templates: TemplateInfo[];
	tab: ThemeTab;
	/** New theme's form is open. */
	creating: boolean;
	/** The themes have been read at least once for this project. */
	loaded: boolean;
	loading: boolean;
	/** A change is in flight. */
	busy: boolean;
	/** Why the last load or change failed. */
	error: string | null;
	/** Counts changes, so a picture replaced under the same name is loaded again. */
	revision: number;
}

export const initialThemesState: ThemesState = {
	items: [],
	selected: null,
	view: null,
	templates: [],
	tab: 'form',
	creating: false,
	loaded: false,
	loading: false,
	busy: false,
	error: null,
	revision: 0,
};

export type ThemesStore = StoreApi<ThemesState>;

export interface Themes {
	readonly store: ThemesStore;
	/** Reads the themes and the picked one. A newer read wins over an older one still in flight. */
	load(): Promise<void>;
	/** Reads them again when they were read before, as a change from elsewhere (an undo) needs. */
	refresh(): Promise<void>;
	select(id: string): Promise<void>;
	setTab(tab: ThemeTab): void;
	setCreating(creating: boolean): void;
	/** Changes the picked theme's `theme.toml`; `label` names the history entry. True when it worked. */
	edit(edit: ThemeEdit, label: string): Promise<boolean>;
	/** Imports the file at `source` into the picked theme as `name`. The result says whether Undo can take it back. */
	importAsset(source: string, name: string | null): Promise<AssetResult | null>;
	/** Removes an asset of the picked theme; the caller has asked the person. */
	removeAsset(name: string): Promise<AssetResult | null>;
	/** Makes a theme from a template and picks it. True when it worked. */
	create(request: NewTheme): Promise<boolean>;
	/** Forgets everything, as closing the project or opening another does. */
	clear(): void;
}

export function createThemes(api: Api): Themes {
	const store = createStore<ThemesState>(() => ({ ...initialThemesState }));
	let generation = 0;

	/** The id to show after a change: the one that was, else the project's default theme, else the first. */
	const keep = (items: ThemeSummary[], wanted: string | null): string | null =>
		items.some((x) => x.id === wanted)
			? wanted
			: ((items.find((x) => x.is_default) ?? items[0])?.id ?? null);

	async function read(wanted: string | null) {
		const items = await api.listThemes();
		const selected = keep(items, wanted);
		const view = selected ? await api.getTheme(selected) : null;
		return { items, selected, view };
	}

	async function load(): Promise<void> {
		const mine = ++generation;
		store.setState({ loading: true });
		try {
			const [found, templates] = await Promise.all([
				read(store.getState().selected),
				api.listThemeTemplates().catch(() => [] as TemplateInfo[]),
			]);
			if (mine !== generation) return;
			store.setState((s) => ({
				...found,
				templates,
				loaded: true,
				loading: false,
				error: null,
				revision: s.revision + 1,
			}));
		} catch (e) {
			if (mine === generation) store.setState({ loading: false, error: errorMessage(e) });
		}
	}

	/** Runs a change, then reads the themes again so the screen shows what the backend now has. */
	async function change<T>(
		action: () => Promise<T>,
		then: (result: T) => Partial<ThemesState> = () => ({}),
	): Promise<T | null> {
		store.setState({ busy: true, error: null });
		try {
			const result = await action();
			const next = then(result);
			const found = await read(
				next.selected === undefined ? store.getState().selected : next.selected,
			);
			generation++;
			store.setState((s) => ({
				...found,
				...next,
				loaded: true,
				busy: false,
				error: null,
				revision: s.revision + 1,
			}));
			return result;
		} catch (e) {
			store.setState({ busy: false, error: errorMessage(e) });
			return null;
		}
	}

	return {
		store,
		load,
		refresh: async () => {
			if (store.getState().loaded) await load();
		},
		select: async (id) => {
			const mine = ++generation;
			store.setState({ selected: id, error: null });
			try {
				const view = await api.getTheme(id);
				if (mine === generation) store.setState({ view });
			} catch (e) {
				if (mine === generation) store.setState({ error: errorMessage(e) });
			}
		},
		setTab: (tab) => store.setState({ tab }),
		setCreating: (creating) => store.setState({ creating }),
		edit: async (edit, label) => {
			const id = store.getState().selected;
			if (!id) return false;
			return (await change(() => api.updateTheme(id, edit, label))) !== null;
		},
		importAsset: async (source, name) => {
			const id = store.getState().selected;
			if (!id) return null;
			const label = t('history.themeImport', { theme: id, name: name ?? source });
			return change(() => api.importAsset(id, source, name, label));
		},
		removeAsset: async (name) => {
			const id = store.getState().selected;
			if (!id) return null;
			return change(() =>
				api.removeAsset(id, name, t('history.themeRemoveAsset', { theme: id, name })),
			);
		},
		create: async (request) =>
			(await change(
				() => api.newTheme(request, t('history.themeNew', { theme: request.id })),
				() => ({ selected: request.id, creating: false, tab: 'form' as ThemeTab }),
			)) !== null,
		clear() {
			generation++;
			store.setState({ ...initialThemesState });
		},
	};
}
