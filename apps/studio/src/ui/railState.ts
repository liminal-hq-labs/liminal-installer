// Which screens have their live view rail folded away, for the session.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createStore, useStore } from 'zustand';

export interface RailState {
	/** The screens whose rail is folded to a strip. A screen not listed has its rail open. */
	folded: Record<string, boolean>;
}

/** One store for the window: folding the rail on one screen leaves the others as they were. */
export const railStore = createStore<RailState>(() => ({ folded: {} }));

export const setRailFolded = (screen: string, folded: boolean): void =>
	railStore.setState((s) => ({ folded: { ...s.folded, [screen]: folded } }));

export const useRailFolded = (screen: string): boolean =>
	useStore(railStore, (s) => s.folded[screen] === true);
