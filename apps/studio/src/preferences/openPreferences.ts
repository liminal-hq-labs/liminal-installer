// Opens Preferences at a page, from anywhere in the app: a missing-runtime message can send a person straight to Runtimes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { SECTION_IDS, type SectionId } from './sections';

/** Opens the Preferences window (or dialog, in the browser demo) at a page. The shell installs it once at start. */
export type PreferencesOpener = (page: SectionId) => void | Promise<void>;

/** Sent to every window when Preferences is asked to move to a page, so an open Preferences window follows. */
export const PREFERENCES_PAGE_EVENT = 'studio://preferences-page';

let opener: PreferencesOpener | null = null;

/** Installs the opener; null removes it. Returns a function that removes it again. */
export function setPreferencesOpener(next: PreferencesOpener | null): () => void {
	opener = next;
	return () => {
		if (opener === next) opener = null;
	};
}

/**
 * Opens Preferences at `page`, or on General when none is given. For a missing-runtime message: `openPreferences('runtimes')`.
 * Resolves false when no shell has installed an opener (a test, or a page with no window to open).
 */
export async function openPreferences(page: SectionId = 'general'): Promise<boolean> {
	if (!opener) return false;
	await opener(page);
	return true;
}

/** The page a query value names, or undefined when it names none. */
export function pageFrom(value: string | null | undefined): SectionId | undefined {
	return SECTION_IDS.find((id) => id === value);
}
