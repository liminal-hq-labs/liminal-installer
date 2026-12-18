// A field's text while it is being edited, put back when the saved value changes underneath it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';

/** Text for a value in a plain field: text as it is, a number or other value as JSON, nothing as empty. */
export const textOf = (value: unknown): string =>
	value === undefined || value === null
		? ''
		: typeof value === 'string'
			? value
			: (JSON.stringify(value) ?? '');

export function useDraft(value: unknown, show: (v: unknown) => string = textOf) {
	const shown = show(value);
	const [draft, setDraft] = useState(shown);
	useEffect(() => setDraft(shown), [shown]);
	return [draft, setDraft, shown] as const;
}

/** Enter leaves a one-line field, which saves it; Escape puts the saved text back first, so nothing is saved. */
export function lineKeys(shown: string, setDraft: (text: string) => void) {
	return (e: React.KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) => {
		if (e.key === 'Enter' && e.currentTarget.tagName === 'INPUT') e.currentTarget.blur();
		if (e.key === 'Escape') {
			e.currentTarget.value = shown;
			setDraft(shown);
			e.currentTarget.blur();
		}
	};
}
