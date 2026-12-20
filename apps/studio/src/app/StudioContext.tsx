// Gives screens the Studio and hooks to read its stores.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createContext, useContext, useSyncExternalStore } from 'react';
import { useStore } from 'zustand';
import type { ChromeState } from '../chrome/chromeStore';
import type { BuildState } from '../stores/build';
import type { ComponentsState } from '../stores/components';
import type { InstallTreeState } from '../stores/installTree';
import type { MediaState } from '../stores/media';
import type { PreviewState } from '../stores/preview';
import type { ProjectState } from '../stores/project';
import type { ScriptState } from '../stores/script';
import type { Studio } from '../stores/studio';
import type { TauriState } from '../stores/tauri';
import type { TargetsState } from '../stores/targets';
import type { RuntimeState } from '../stores/runtime';
import type { ThemesState } from '../stores/themes';
import type { ToastState } from '../stores/toasts';

const StudioContext = createContext<Studio | null>(null);

export const StudioProvider = StudioContext.Provider;

export function useStudio(): Studio {
	const studio = useContext(StudioContext);
	if (!studio) throw new Error('useStudio needs a StudioProvider');
	return studio;
}

export function useProject<T>(select: (state: ProjectState) => T): T {
	return useStore(useStudio().project, select);
}

export function usePreview<T>(select: (state: PreviewState) => T): T {
	return useStore(useStudio().preview, select);
}

export function useScript<T>(select: (state: ScriptState) => T): T {
	return useStore(useStudio().script, select);
}

export function useTauri<T>(select: (state: TauriState) => T): T {
	return useStore(useStudio().tauri.store, select);
}

export function useMedia<T>(select: (state: MediaState) => T): T {
	return useStore(useStudio().media.store, select);
}

export function useInstallTree<T>(select: (state: InstallTreeState) => T): T {
	return useStore(useStudio().installTree.store, select);
}

export function useRuntime<T>(select: (state: RuntimeState) => T): T {
	return useStore(useStudio().runtime.store, select);
}

export function useThemes<T>(select: (state: ThemesState) => T): T {
	return useStore(useStudio().themes.store, select);
}

export function useBuild<T>(select: (state: BuildState) => T): T {
	return useStore(useStudio().builds.store, select);
}

export function useTargets<T>(select: (state: TargetsState) => T): T {
	return useStore(useStudio().targets.store, select);
}

export function useComponents<T>(select: (state: ComponentsState) => T): T {
	return useStore(useStudio().components.store, select);
}

export function useToast<T>(select: (state: ToastState) => T): T {
	return useStore(useStudio().toasts, select);
}

/** The window chrome's state: settings, menu and title. */
export function useChromeState(): ChromeState {
	const { chrome } = useStudio();
	return useSyncExternalStore(chrome.subscribe, chrome.get);
}
