// What the page around the app decides: whether the app draws its own header.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createContext, useContext } from 'react';

export interface ShellOptions {
	/** A browser tab has no title bar, so the app draws a header of its own. */
	header: boolean;
	/** Opens the New project window: the same command as File > New project. Without it the empty page has no button. */
	newProject?: () => void;
}

export const ShellOptionsContext = createContext<ShellOptions>({ header: false });

export const useShellOptions = (): ShellOptions => useContext(ShellOptionsContext);
