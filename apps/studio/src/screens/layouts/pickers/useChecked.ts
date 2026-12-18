// A property field's link to the backend's `check_prop`: the live notes for a draft and a checked save.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useCallback, useEffect, useState } from 'react';
import { useStudio } from '../../../app/StudioContext';
import type { PropCheck } from '../../../lib/types';

export interface FieldContext {
	/** The node kind the property belongs to. */
	kind: string;
	name: string;
	/** The renderer whose look the value is drawn in, which decides palette, snapping and contrast. */
	look: string;
	/** The renderer whose override is being edited, or null for the base node. */
	editR: string | null;
	/** The value in the node, or undefined when the property is not set. */
	value: unknown;
	/** Saves a value as one history entry; undefined removes the property. */
	commit: (value: unknown) => void;
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/**
 * Checks `draft` with the backend as it changes, and returns `save`, which checks a value once more and
 * commits it only when the backend accepts it. A backend that cannot answer accepts the value.
 */
export function useChecked(ctx: FieldContext, draft: unknown) {
	const studio = useStudio();
	const { kind, name, look, editR, value, commit } = ctx;
	const [check, setCheck] = useState<PropCheck | null>(null);
	const ask = useCallback(
		(v: unknown): Promise<PropCheck | null> =>
			Promise.resolve()
				.then(() => studio.api.checkProp(kind, name, v, look))
				.catch(() => null),
		[studio, kind, name, look],
	);
	const key = JSON.stringify(draft) ?? '';
	useEffect(() => {
		if (draft === undefined) {
			setCheck(null);
			return;
		}
		let current = true;
		void ask(draft).then((c) => current && setCheck(c));
		return () => {
			current = false;
		};
		// `key` stands for `draft`, so a new object with the same content does not ask again.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [ask, key]);
	const save = useCallback(
		async (next: unknown): Promise<boolean> => {
			if (next === undefined) {
				if (value !== undefined) commit(undefined);
				return true;
			}
			const result = await ask(next);
			if (result && !result.ok) {
				setCheck(result);
				return false;
			}
			let normal = result?.value !== undefined ? result.value : next;
			// The check was made for the edited renderer, so a snap here is that renderer's own.
			if (editR && result?.snapped) normal = result.snapped;
			if (!same(normal, value)) commit(normal);
			return true;
		},
		[ask, commit, editR, value],
	);
	return { check, save };
}
