// The window's backdrop: Mica or Acrylic behind a transparent page, only where the system has it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { Backdrop } from '@liminal-hq/installer-protocol/generated/Backdrop';
import type { RunWindow } from '@liminal-hq/installer-protocol/generated/RunWindow';
import { useEffect } from 'react';
import type { Effects, EffectsStatus } from './api';

/** The material to ask for: what the project wants, if the system has it, else none (a solid page). */
export function chooseBackdrop(asked: Backdrop, status: EffectsStatus): 'mica' | 'acrylic' | null {
	if (asked === 'mica') return status.mica ? 'mica' : null;
	if (asked === 'acrylic') return status.acrylic ? 'acrylic' : null;
	return null;
}

/**
 * Applies the backdrop and marks the document (`data-backdrop`) so the page's surfaces let it show.
 * The material is asked for again when the system's light or dark setting changes, and, with
 * `solid_when_unfocused`, the page goes solid while the window is not the active one, which is
 * when Windows flattens the material itself.
 */
export function useBackdrop(
	effects: Effects | undefined,
	settings: RunWindow | undefined,
	on: boolean,
) {
	const asked = settings?.backdrop;
	const solidWhenUnfocused = settings?.solid_when_unfocused ?? true;
	useEffect(() => {
		if (!effects || !asked || !on) return;
		const root = document.documentElement;
		const media = matchMedia('(prefers-color-scheme: dark)');
		let kind: 'mica' | 'acrylic' | null = null;
		let focused = true;
		let stopped = false;
		let stopFocus: (() => void) | undefined;
		const show = () => {
			if (kind && (focused || !solidWhenUnfocused)) root.dataset.backdrop = kind;
			else delete root.dataset.backdrop;
		};
		const apply = async () => {
			if (kind) await effects.apply(kind, media.matches);
			if (!stopped) show();
		};
		const onScheme = () => void apply().catch(() => undefined);
		void (async () => {
			try {
				kind = chooseBackdrop(asked, await effects.status());
				if (kind) await apply();
				else await effects.clear();
			} catch {
				// A system that cannot say gets a solid page.
				kind = null;
			}
			if (stopped) return;
			show();
			if (kind && solidWhenUnfocused) {
				stopFocus = await effects.onFocus((now) => {
					focused = now;
					show();
				});
				if (stopped) stopFocus();
			}
		})();
		media.addEventListener('change', onScheme);
		return () => {
			stopped = true;
			media.removeEventListener('change', onScheme);
			stopFocus?.();
			delete root.dataset.backdrop;
		};
	}, [effects, asked, on, solidWhenUnfocused]);
}
