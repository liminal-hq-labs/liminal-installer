// The edit layer: drag handles, drop indicators and Alt+click on the preview. Used only while a layout is being edited.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { DragEvent, HTMLAttributes, MouseEvent } from 'react';
import type { EditHooks } from './model';
import { parseRef, refKey } from './stage';

/** What is being dragged: a node of the screen (by its `data-node-path` key) or an item of the insert palette. */
export type DragPayload = { type: 'node'; key: string } | { type: 'palette'; id: string };

/** Where a drop lands relative to the node under the pointer. */
export type DropPlace = 'before' | 'inside' | 'after';

// The payload of the drag in flight. A drop target cannot read `dataTransfer` until the drop, so
// every surface that starts a drag (preview, tree, insert panel) leaves it here.
let current: DragPayload | null = null;

export const draggingNow = (): DragPayload | null => current;

/** Starts a drag of `payload` from a `dragstart` event. */
export function beginDrag(event: Pick<DragEvent, 'dataTransfer'>, payload: DragPayload): void {
	current = payload;
	const transfer = event.dataTransfer;
	if (!transfer) return;
	transfer.effectAllowed = payload.type === 'palette' ? 'copy' : 'move';
	// Some webviews refuse to start a drag that carries no data.
	transfer.setData('text/plain', JSON.stringify(payload));
}

export function endDrag(): void {
	current = null;
}

/**
 * Where on a target the pointer is: the top quarter drops before it, the bottom quarter after it,
 * the middle inside it. A node that holds no children has only the upper and lower halves.
 */
export function placeAt(
	box: { top: number; height: number },
	clientY: number,
	container: boolean,
): DropPlace {
	const at = box.height > 0 ? (clientY - box.top) / box.height : 0.5;
	if (container) return at < 0.25 ? 'before' : at > 0.75 ? 'after' : 'inside';
	return at < 0.5 ? 'before' : 'after';
}

/** What the screen says about drops: the rules come from the node schema, held by the caller. */
export interface EditOptions {
	/** The kinds a node (by key) accepts as children, written to `data-accepts`. */
	accepts: (key: string) => string[];
	/** Why `payload` may not be dropped at `place` of the node `key`, or null when it may. */
	refusal: (payload: DragPayload, key: string, place: DropPlace) => string | null;
	onDrop: (payload: DragPayload, key: string, place: DropPlace) => void;
	/** The reason a drop is refused while the pointer is over a node that refuses it, or null. */
	onHint?: (reason: string | null) => void;
	/** Alt+click: the parent of the node that was hit. */
	onSelect?: (key: string) => void;
}

const nodeAt = (target: EventTarget | null): HTMLElement | null =>
	target instanceof Element ? target.closest<HTMLElement>('[data-node-path]') : null;

const clearMarks = (root: Element | null) => {
	root?.querySelectorAll('[data-drop]').forEach((el) => el.removeAttribute('data-drop'));
	root?.querySelectorAll('[data-dragging]').forEach((el) => el.removeAttribute('data-dragging'));
};

/** The handlers and per-node attributes that make a drawn screen draggable and droppable. */
export function createEditLayer(options: EditOptions): EditHooks {
	const rootProps: HTMLAttributes<HTMLDivElement> = {
		onDragStart: (e: DragEvent<HTMLDivElement>) => {
			const el = nodeAt(e.target);
			const key = el?.dataset.nodePath;
			const ref = parseRef(key);
			if (!el || !key || !ref || ref.path.length === 0) return e.preventDefault();
			beginDrag(e, { type: 'node', key });
			el.setAttribute('data-dragging', 'true');
		},
		onDragOver: (e: DragEvent<HTMLDivElement>) => {
			const payload = current;
			if (!payload) return;
			clearMarks(e.currentTarget);
			const el = nodeAt(e.target);
			const key = el?.dataset.nodePath;
			if (!el || !key) return options.onHint?.(null);
			const place = placeAt(el.getBoundingClientRect(), e.clientY, options.accepts(key).length > 0);
			const why = options.refusal(payload, key, place);
			if (why) {
				el.setAttribute('data-drop', 'refused');
				return options.onHint?.(why);
			}
			e.preventDefault();
			if (e.dataTransfer) e.dataTransfer.dropEffect = payload.type === 'palette' ? 'copy' : 'move';
			el.setAttribute('data-drop', place);
			options.onHint?.(null);
		},
		onDragLeave: (e: DragEvent<HTMLDivElement>) => {
			if (e.relatedTarget instanceof Node && e.currentTarget.contains(e.relatedTarget)) return;
			clearMarks(e.currentTarget);
			options.onHint?.(null);
		},
		onDrop: (e: DragEvent<HTMLDivElement>) => {
			const payload = current;
			const el = nodeAt(e.target);
			const key = el?.dataset.nodePath;
			clearMarks(e.currentTarget);
			options.onHint?.(null);
			if (!payload || !el || !key) return;
			const place = placeAt(el.getBoundingClientRect(), e.clientY, options.accepts(key).length > 0);
			if (options.refusal(payload, key, place)) return;
			e.preventDefault();
			endDrag();
			options.onDrop(payload, key, place);
		},
		onDragEnd: (e: DragEvent<HTMLDivElement>) => {
			endDrag();
			clearMarks(e.currentTarget);
			options.onHint?.(null);
		},
		// Alt+click selects the parent of the node that was hit.
		onClickCapture: (e: MouseEvent<HTMLDivElement>) => {
			if (!e.altKey) return;
			const ref = parseRef(nodeAt(e.target)?.dataset.nodePath);
			if (!ref || ref.path.length === 0) return;
			e.preventDefault();
			e.stopPropagation();
			options.onSelect?.(refKey({ scope: ref.scope, path: ref.path.slice(0, -1) }));
		},
	};
	return {
		rootProps,
		nodeProps: (key) => {
			const ref = parseRef(key);
			const accepts = options.accepts(key);
			return {
				...(ref && ref.path.length > 0 ? { draggable: 'true' } : {}),
				...(accepts.length > 0 ? { 'data-accepts': accepts.join(' ') } : {}),
			};
		},
	};
}
