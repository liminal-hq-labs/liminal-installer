// The reason the drop under the pointer is refused, shared by the tree, the preview and the line that shows it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useSyncExternalStore } from 'react';

let hint: string | null = null;
const listeners = new Set<() => void>();

export function setDropHint(message: string | null): void {
	if (hint === message) return;
	hint = message;
	for (const listener of [...listeners]) listener();
}

const subscribe = (listener: () => void) => {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
};

export const useDropHint = (): string | null => useSyncExternalStore(subscribe, () => hint);
