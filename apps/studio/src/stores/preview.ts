// The preview store: the dry-run target, its result and the step on show.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createStore, type StoreApi } from 'zustand/vanilla';
import type { FlowWalk, Preview } from '../lib/types';
import type { Scheme } from '@liminal-hq/installer-renderer';
import type { TerminalView } from '../preview/TerminalPreview';

/** What the walk-through changes from the target's defaults; held for the session, never saved. */
export interface WalkScenario {
	/** The components ticked; `null` takes the target's defaults. */
	components: string[] | null;
	/** Values for `state.*`, as text. */
	state: Record<string, string>;
	/** Values for `system.*`, as text. */
	system: Record<string, string>;
}

export const EMPTY_WALK_SCENARIO: WalkScenario = { components: null, state: {}, system: {} };

export interface PreviewState {
	previewTarget: string;
	preview: Preview | null;
	/** The backend has been told of a change and is about to rerun the preview (the change event's `preview_rerun`). */
	previewUpdating: boolean;
	/** Why the last rerun failed; the preview above is the last good one. */
	previewError: string | null;
	previewStep: number;
	/** How a `tui` target is drawn: the Studio's own drawing or the renderer's real terminal. */
	previewView: TerminalView;
	/** Light, dark or the system's colours, for a look that has both (Windows 11). */
	previewScheme: Scheme;
	/** The in-page full-viewport preview, for a browser tab that has no windows to open. */
	fullscreen: boolean;
	/** The Flow screen's walk-through scenario; the target is `previewTarget`. */
	walkScenario: WalkScenario;
	/** The engine's walk of the open flow for that scenario. */
	walk: FlowWalk | null;
	/** The Dry run's tab: the steps and plan, or what lands where (the install tree). */
	dryRunTab: 'run' | 'tree';
}

export type PreviewStore = StoreApi<PreviewState>;

export const createPreviewStore = (): PreviewStore =>
	createStore<PreviewState>(() => ({
		previewTarget: '',
		preview: null,
		previewUpdating: false,
		previewError: null,
		previewStep: 0,
		previewView: 'rich',
		previewScheme: 'system',
		fullscreen: false,
		walkScenario: EMPTY_WALK_SCENARIO,
		walk: null,
		dryRunTab: 'run',
	}));
