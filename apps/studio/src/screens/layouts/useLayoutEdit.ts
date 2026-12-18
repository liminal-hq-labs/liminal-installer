// The edits the Layouts screen makes by hand: drops, keyboard moves, clipboard and the insert palette.
// Which moves are legal comes from the node schema and from the backend's `move_node` and `insert_node`, never from here.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useMemo } from 'react';
import {
	createEditLayer,
	type DragPayload,
	type DropPlace,
} from '@liminal-hq/installer-renderer/edit';
import { parseRef, type Ref, type Scope } from '@liminal-hq/installer-renderer';
import { t } from '../../i18n/messages';
import { useProject, useStudio } from '../../app/StudioContext';
import { getNode, removeNode } from '../../lib/layoutEdit';
import { acceptsChild, isContainer, kindSpec, paletteItem } from '../../lib/palette';
import type { Layout, LayoutNode, Placement } from '../../lib/types';
import { setDropHint } from './dropHint';
import { useScreenParts } from './useScreenParts';

/** A node as a message names it: its kind and, when it has one, its label in quotes. */
export function nodeName(node: LayoutNode): string {
	const p = node.props ?? {};
	const text = [p.title, p.label, p.text].find((v) => typeof v === 'string' && v.length > 0);
	return typeof text === 'string' ? `${node.kind} '${text}'` : node.kind;
}

/** The clipboard's text for nodes: JSON the Studio can read back. */
const MARK = 'liminal-installer-nodes';
export const nodesToClipboard = (nodes: LayoutNode[]): string =>
	JSON.stringify({ [MARK]: 1, nodes });
export function nodesFromClipboard(text: string): LayoutNode[] | null {
	try {
		const value = JSON.parse(text) as { [MARK]?: number; nodes?: unknown };
		if (value[MARK] !== 1 || !Array.isArray(value.nodes)) return null;
		return value.nodes.every((n) => n && typeof (n as LayoutNode).kind === 'string')
			? (value.nodes as LayoutNode[])
			: null;
	} catch {
		return null;
	}
}

// What the last copy or cut held, for a paste where the system clipboard cannot be read.
let held: LayoutNode[] | null = null;

export type MoveStep = 'up' | 'down' | 'indent' | 'outdent';

/** Everything the tree, the preview and the insert panel do to the open screen's layouts. */
export function useLayoutEdit() {
	const studio = useStudio();
	const schema = useProject((s) => s.nodeSchema)!;
	const layoutPath = useProject((s) => s.layoutPath);
	const { stage, page, active, activeScope, openIsStage } = useScreenParts();
	const layoutFor = (scope: Scope): Layout | null => (scope === 'stage' ? stage : (page ?? stage));
	const nodeAt = (ref: Ref): LayoutNode | undefined => {
		const layout = layoutFor(ref.scope);
		return layout ? getNode(layout.root, ref.path) : undefined;
	};
	const select = (ref: Ref) =>
		studio.project.setState({ layoutScope: ref.scope, layoutPath: ref.path });

	/** The kinds a node, by its key, accepts as children (from the schema). */
	const accepts = (key: string): string[] => {
		const ref = parseRef(key);
		const node = ref ? nodeAt(ref) : undefined;
		return node ? (kindSpec(schema, node.kind)?.accepts ?? []) : [];
	};

	/** Where a drop at `place` of `target` would put its node: the parent it joins. */
	const parentOf = (target: Ref, place: DropPlace): Ref | null =>
		place === 'inside'
			? target
			: target.path.length === 0
				? null
				: { scope: target.scope, path: target.path.slice(0, -1) };

	const kindsOf = (payload: DragPayload): { kinds: string[]; node?: LayoutNode; ref?: Ref } => {
		if (payload.type === 'palette')
			return {
				kinds:
					paletteItem(payload.id)
						?.build()
						.map((n) => n.kind) ?? [],
			};
		const ref = parseRef(payload.key) ?? undefined;
		const node = ref ? nodeAt(ref) : undefined;
		return { kinds: node ? [node.kind] : [], node, ref };
	};

	/** Why a drop is refused, in the person's words, read from the node schema; null when it may go. */
	const refusal = (payload: DragPayload, key: string, place: DropPlace): string | null => {
		const target = parseRef(key);
		const targetNode = target ? nodeAt(target) : undefined;
		if (!target || !targetNode) return t('dnd.refused.unknown');
		const { kinds, node, ref } = kindsOf(payload);
		if (payload.type === 'node') {
			if (!ref || !node) return t('dnd.refused.unknown');
			if (ref.scope !== target.scope) return t('dnd.refused.scope');
			if (target.path.length >= ref.path.length && ref.path.every((v, i) => target.path[i] === v))
				return t('dnd.refused.itself', { node: nodeName(node) });
		}
		const parent = parentOf(target, place);
		if (!parent) return t('dnd.refused.root', { kind: targetNode.kind });
		const parentNode = nodeAt(parent);
		if (!parentNode) return t('dnd.refused.unknown');
		const bad = kinds.find((k) => !acceptsChild(schema, parentNode.kind, k));
		if (!bad) return null;
		return isContainer(schema, parentNode.kind)
			? t('dnd.refused.notAccepted', { parent: parentNode.kind, kind: bad })
			: t('dnd.refused.leaf', { parent: parentNode.kind, kind: bad });
	};

	const placeWord = (place: DropPlace) =>
		place === 'before'
			? t('dnd.place.before')
			: place === 'after'
				? t('dnd.place.after')
				: t('dnd.place.inside');

	const moveTo = async (source: Ref, target: Ref, place: Placement) => {
		const layout = layoutFor(source.scope);
		const node = nodeAt(source);
		const into = nodeAt(target);
		if (!layout || !node || !into || source.scope !== target.scope) return;
		const label = t('history.dragMove', {
			node: nodeName(node),
			place: placeWord(place === 'auto' ? 'inside' : (place as DropPlace)),
			target: nodeName(into),
		});
		await studio.run(async () => {
			const path = await studio.moveNode(layout.id, source.path, target.path, place, label);
			select({ scope: source.scope, path });
		});
	};

	const insertAt = async (
		scope: Scope,
		targetPath: number[],
		place: Placement,
		nodes: LayoutNode[],
		label: string,
	) => {
		const layout = layoutFor(scope);
		if (!layout) return;
		await studio.run(async () => {
			const path = await studio.insertNodes(layout.id, targetPath, place, nodes, label);
			select({ scope, path });
		});
	};

	/** A drop on the preview or the tree, already allowed by `refusal`. */
	const drop = async (payload: DragPayload, key: string, place: DropPlace) => {
		const target = parseRef(key);
		if (!target) return;
		if (payload.type === 'node') {
			const source = parseRef(payload.key);
			if (source) await moveTo(source, target, place);
			return;
		}
		const item = paletteItem(payload.id);
		if (!item) return;
		await insertAt(
			target.scope,
			target.path,
			place,
			item.build(),
			t('history.addNode', {
				kind: item.label().toLowerCase(),
				id: layoutFor(target.scope)?.id ?? '',
			}),
		);
	};

	/** The selected node's place, when there is one to act on. */
	const selected: Ref = { scope: activeScope, path: layoutPath };
	const selectedNode = active ? getNode(active.root, layoutPath) : undefined;

	/** Alt+arrow moves of the selected node: among siblings, into the previous sibling, out to the parent. */
	const step = async (how: MoveStep) => {
		const path = selected.path;
		if (!selectedNode || path.length === 0) return;
		const index = path[path.length - 1]!;
		const parentPath = path.slice(0, -1);
		const sibling = (i: number): Ref => ({ scope: selected.scope, path: [...parentPath, i] });
		const siblings = getNode(active!.root, parentPath)?.children?.length ?? 0;
		if (how === 'up' && index > 0) await moveTo(selected, sibling(index - 1), 'before');
		else if (how === 'down' && index < siblings - 1)
			await moveTo(selected, sibling(index + 1), 'after');
		else if (how === 'indent' && index > 0) await moveTo(selected, sibling(index - 1), 'inside');
		else if (how === 'outdent' && parentPath.length > 0)
			await moveTo(selected, { scope: selected.scope, path: parentPath }, 'after');
	};

	const copyNode = (): LayoutNode[] | null => {
		if (!selectedNode || selected.path.length === 0) return null;
		held = [structuredClone(selectedNode)];
		// The system clipboard is best effort: it may be refused, and the copy above still pastes here.
		void navigator.clipboard?.writeText(nodesToClipboard(held)).catch(() => undefined);
		return held;
	};

	const cut = async () => {
		if (!active || !selectedNode || selected.path.length === 0 || selectedNode.kind === 'slot')
			return;
		copyNode();
		await remove(t('history.cut', { node: nodeName(selectedNode), id: active.id }));
	};

	const paste = async () => {
		let nodes = held;
		try {
			const text = await navigator.clipboard?.readText();
			nodes = (text ? nodesFromClipboard(text) : null) ?? held;
		} catch {
			// Reading was refused: the last copy made here stands.
		}
		if (!nodes || !active) return;
		await insertAt(
			selected.scope,
			selected.path,
			'auto',
			structuredClone(nodes),
			t('history.paste', { kind: nodes[0]!.kind, id: active.id }),
		);
	};

	const duplicate = async () => {
		if (!selectedNode || selected.path.length === 0 || selectedNode.kind === 'slot') return;
		await insertAt(
			selected.scope,
			selected.path,
			'after',
			[structuredClone(selectedNode)],
			t('history.duplicate', { node: nodeName(selectedNode) }),
		);
	};

	const remove = async (label?: string) => {
		if (!active || !selectedNode || selected.path.length === 0 || selectedNode.kind === 'slot')
			return;
		const path = selected.path;
		const name = nodeName(selectedNode);
		select({ scope: selected.scope, path: path.slice(0, -1) });
		await studio.run(() =>
			studio.saveLayout(
				removeNode(active, path),
				label ?? t('history.removeNamed', { node: name, id: active.id }),
			),
		);
	};

	const editLayer = useMemo(
		() =>
			createEditLayer({
				accepts,
				refusal,
				onDrop: (payload, key, place) => void drop(payload, key, place),
				onHint: setDropHint,
				onSelect: (key) => {
					const ref = parseRef(key);
					if (ref) select(ref);
				},
			}),
		// The rules read the screen's layouts and the schema; a new edit layer for each change of them.
		[schema, stage, page, layoutPath, activeScope, openIsStage],
	);

	return {
		schema,
		stage,
		page,
		active,
		selected,
		selectedNode,
		layoutFor,
		nodeAt,
		select,
		accepts,
		refusal,
		drop,
		step,
		copyNode,
		cut,
		paste,
		duplicate,
		remove,
		insertAt,
		editLayer,
	};
}
