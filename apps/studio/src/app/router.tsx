// The router for the main window's ten screens, over an in-memory history.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import {
	createMemoryHistory,
	createRootRoute,
	createRoute,
	createRouter,
} from '@tanstack/react-router';
import { ComponentsScreen } from '../screens/ComponentsScreen';
import { FlowScreen } from '../screens/FlowScreen';
import { LayoutsScreen } from '../screens/LayoutsScreen';
import { MediaScreen } from '../screens/MediaScreen';
import { PreviewScreen } from '../screens/PreviewScreen';
import { ProjectScreen } from '../screens/ProjectScreen';
import { RuntimeScreen } from '../screens/RuntimeScreen';
import { ScriptScreen } from '../screens/ScriptScreen';
import { TauriScreen } from '../screens/TauriScreen';
import { ThemesScreen } from '../screens/ThemesScreen';
import type { Navigator } from '../stores/studio';
import { Shell } from './Shell';
import { SCREEN_PATHS, screenAt } from './screens';

const rootRoute = createRootRoute({ component: Shell });

const routeTree = rootRoute.addChildren([
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.project,
		component: ProjectScreen,
	}),
	createRoute({ getParentRoute: () => rootRoute, path: SCREEN_PATHS.flow, component: FlowScreen }),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.layouts,
		component: LayoutsScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.script,
		component: ScriptScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.preview,
		component: PreviewScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.tauri,
		component: TauriScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.media,
		component: MediaScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.themes,
		component: ThemesScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.runtime,
		component: RuntimeScreen,
	}),
	createRoute({
		getParentRoute: () => rootRoute,
		path: SCREEN_PATHS.components,
		component: ComponentsScreen,
	}),
]);

/** The narrow part of `Storage` that remembers the screen. */
export interface ScreenStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

const SCREEN_KEY = 'liminal-installer-studio.screen';

/** The screen last on show, or the Overview when none is kept or the kept path is not a screen. */
function savedPath(storage: ScreenStorage | undefined): string {
	try {
		const kept = storage?.getItem(SCREEN_KEY);
		if (kept && Object.values(SCREEN_PATHS).includes(kept)) return kept;
	} catch {
		// Blocked storage means the Overview.
	}
	return SCREEN_PATHS.project;
}

/**
 * The router over an in-memory history. With a `storage`, the screen on show is kept there and the next router starts on
 * it, so a reload (F5, or a hot reload while developing) comes back to the screen it left.
 */
export function createStudioRouter(storage?: ScreenStorage) {
	const router = createRouter({
		routeTree,
		history: createMemoryHistory({ initialEntries: [savedPath(storage)] }),
	});
	if (storage)
		router.subscribe('onResolved', () => {
			try {
				storage.setItem(SCREEN_KEY, router.state.location.pathname);
			} catch {
				// Storage can be blocked; the screen is then not kept.
			}
		});
	return router;
}

export type StudioRouter = ReturnType<typeof createStudioRouter>;

/** The studio's view of the router: go to a screen, ask which one is showing, and hear of changes. */
export function routerNavigator(router: StudioRouter): Navigator {
	return {
		go: async (screen) => {
			await router.navigate({ to: SCREEN_PATHS[screen] });
		},
		current: () => screenAt(router.state.location.pathname),
		subscribe: (listener) => router.subscribe('onResolved', listener),
	};
}
