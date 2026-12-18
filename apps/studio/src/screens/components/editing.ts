// What each section of the component editor is given: the component, whether it may change, and how to write a change.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { MessageId } from '../../i18n/messages';
import type { ComponentPatch, ComponentView, Problem } from '../../lib/types';

export interface SectionProps {
	view: ComponentView;
	/** The component is generated, or a change is in flight. */
	disabled: boolean;
	/** Writes a change as one history entry named by the label message. */
	commit(patch: ComponentPatch, label: MessageId): void;
}

/** The problems that point at a place in the component, picked by what each names. */
export function problemsAt(
	problems: Problem[],
	where: { rule?: string; shortcut?: string; fileType?: string },
): Problem[] {
	return problems.filter((p) => {
		const at = p.at;
		if (!at) return false;
		if (where.rule !== undefined) return at.rule === where.rule;
		if (where.shortcut !== undefined) return at.shortcut === where.shortcut;
		if (where.fileType !== undefined) return at.file_type === where.fileType;
		return at.rule === undefined && at.shortcut === undefined && at.file_type === undefined;
	});
}

/** Moves the item at `from` to `to` in a copy of the list. */
export function moved<T>(items: readonly T[], from: number, to: number): T[] {
	const next = [...items];
	const [item] = next.splice(from, 1);
	if (item !== undefined) next.splice(to, 0, item);
	return next;
}

/** A copy of the list with the item at `index` replaced. */
export function replaced<T>(items: readonly T[], index: number, item: T): T[] {
	return items.map((x, i) => (i === index ? item : x));
}

/** A copy of the list without the item at `index`. */
export function without<T>(items: readonly T[], index: number): T[] {
	return items.filter((_, i) => i !== index);
}
