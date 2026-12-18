// The browser demo's layout listing and bind suggestions, standing in for the Rust `list_layouts` and `list_binds`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type {
	BindSuggestion,
	Flow,
	Layout,
	LayoutEntry,
	LayoutNode,
	NodeEdit,
	NodeSchema,
	Placement,
} from './types';

/** The layout names a flow shows, in the order a run first reaches them. */
function flowLayoutNames(flow: Flow): string[] {
	const seen = new Set<string>();
	const order: string[] = [];
	const stack: string[] = [flow.start ?? flow.steps[0]?.id ?? ''];
	while (stack.length) {
		const id = stack.pop()!;
		const step = flow.steps.find((s) => s.id === id);
		if (!step || seen.has(id)) continue;
		seen.add(id);
		order.push(id);
		const next = [...(step.branches ?? []).map((b) => b.next), ...(step.next ? [step.next] : [])];
		stack.push(...next.reverse());
	}
	for (const s of flow.steps) if (!seen.has(s.id)) order.push(s.id);
	const names: string[] = [];
	for (const id of order) {
		const step = flow.steps.find((s) => s.id === id)!;
		const name = step.layout ?? id;
		if (!names.includes(name)) names.push(name);
	}
	return names;
}

const fileOf = (id: string) => {
	const [theme, name] = id.includes('/') ? id.split('/') : ['', id];
	return theme ? `themes/${theme}/layouts/${name}.layout.json` : `layouts/${name}.layout.json`;
};

/** The demo's copy of the backend ordering: shared first, then themes; used, stage, unused. */
export function demoListLayouts(
	layouts: Map<string, Layout>,
	flows: Map<string, Flow>,
	flowId?: string,
): LayoutEntry[] {
	const flow =
		(flowId ? flows.get(flowId) : undefined) ?? flows.get('install') ?? [...flows.values()][0];
	const used = flow ? flowLayoutNames(flow) : [];
	const ids = [...layouts.keys()];
	const entries = ids.map((id): LayoutEntry => {
		const [group, name] = id.includes('/') ? (id.split('/') as [string, string]) : ['', id];
		const index = used.indexOf(name);
		return {
			id,
			group,
			name,
			path: fileOf(id),
			step: index >= 0 ? index : undefined,
			stage: name === 'stage',
			also_in: ids.filter((other) => other !== id && other.split('/').pop() === name),
		};
	});
	const rank = (e: LayoutEntry): [number, number] =>
		e.step !== undefined ? [0, e.step] : e.stage ? [1, 0] : [2, 0];
	return entries.sort((a, b) => {
		if (a.group !== b.group)
			return a.group === '' ? -1 : b.group === '' ? 1 : a.group.localeCompare(b.group);
		const [ra, rb] = [rank(a), rank(b)];
		return ra[0] - rb[0] || ra[1] - rb[1] || a.name.localeCompare(b.name);
	});
}

const METERS: [string, string][] = [
	['file', 'Progress of the file being copied right now.'],
	['total', 'Progress across the whole package.'],
	['free_space', 'Free space left on the target drive after the install.'],
];
const STATE: [string, string[], string][] = [
	['components.selected', ['checklist'], 'The ids of the components the person has ticked.'],
	['components', ['checklist'], 'The component list itself, with nothing chosen.'],
	[
		'finish.launch',
		['checklist'],
		'The finish-page options that are ticked, such as launching the app.',
	],
	[
		'uninstall.options',
		['checklist'],
		'The uninstall options that are ticked, such as keeping settings.',
	],
	['install.path', ['path', 'field'], 'The folder to install into.'],
	['install.scope', ['radio'], 'Whether to install for the current user or the whole machine.'],
	['licence.accepted', ['radio'], 'The answer to the licence page: `yes` or `no`.'],
];

function collect(node: LayoutNode, out: [string, string][]): void {
	if (node.bind) out.push([node.kind, node.bind]);
	for (const child of [...(node.children ?? []), ...Object.values(node.overrides ?? {})])
		collect(child, out);
}

/** The demo's copy of the backend bind suggestions. */
export function demoListBinds(layouts: Map<string, Layout>, kind: string): BindSuggestion[] {
	const out: BindSuggestion[] = [];
	if (kind === 'meter' || kind === 'progress')
		for (const [source, description] of METERS)
			out.push({ bind: `engine.meter.${source}`, description, origin: 'engine' });
	else
		for (const [bind, kinds, description] of STATE)
			if (kinds.includes(kind)) out.push({ bind, description, origin: 'engine' });
	if (['checklist', 'radio', 'field', 'path'].includes(kind))
		for (const [id, layout] of layouts) {
			const found: [string, string][] = [];
			collect(layout.root, found);
			for (const [bindKind, bind] of found)
				if (
					bindKind === kind &&
					!bind.startsWith('engine.meter.') &&
					!out.some((s) => s.bind === bind)
				)
					out.push({
						bind,
						description: `Already bound by the \`${id}\` layout.`,
						origin: 'project',
					});
		}
	return out;
}

// The browser demo's stand-in for the Rust `move_node` and `insert_node`: the same rules, read from the node schema, with the
// same reasons. The desktop Studio never runs this; it calls the backend commands.

const refusal = (message: string) => Object.assign(new Error(message), { kind: 'invalid_input' });
const nodeAt = (root: LayoutNode, path: number[]): LayoutNode | undefined =>
	path.reduce<LayoutNode | undefined>((n, i) => n?.children?.[i], root);
const accepts = (schema: NodeSchema, parent: string, child: string) =>
	schema.kinds.find((k) => k.kind === parent)?.accepts.includes(child) ?? false;

function demoDestination(
	schema: NodeSchema,
	root: LayoutNode,
	target: number[],
	placement: Placement,
	kinds: string[],
): { parent: number[]; index: number } {
	const node = nodeAt(root, target);
	if (!node) throw refusal('node not found');
	let how = placement;
	if (how === 'auto')
		how =
			kinds.every((k) => accepts(schema, node.kind, k)) || target.length === 0 ? 'inside' : 'after';
	let parent = target;
	let index = node.children?.length ?? 0;
	if (how !== 'inside') {
		if (target.length === 0)
			throw refusal(`Nothing goes beside the root ${node.kind}: drop it inside instead.`);
		parent = target.slice(0, -1);
		index = target[target.length - 1]! + (how === 'before' ? 0 : 1);
	}
	const owner = nodeAt(root, parent)!;
	for (const kind of kinds) {
		if (accepts(schema, owner.kind, kind)) continue;
		const container = (schema.kinds.find((k) => k.kind === owner.kind)?.accepts.length ?? 0) > 0;
		throw refusal(
			container
				? `A ${owner.kind} does not take a ${kind} as a child.`
				: `A ${owner.kind} holds no children, so a ${kind} cannot go inside it.`,
		);
	}
	return { parent, index };
}

export function demoMoveNode(
	schema: NodeSchema,
	layout: Layout,
	path: number[],
	target: number[],
	placement: Placement,
): NodeEdit {
	if (path.length === 0) throw refusal('The root cannot be moved.');
	const node = nodeAt(layout.root, path);
	if (!node) throw refusal('node not found');
	if (target.length >= path.length && path.every((v, i) => target[i] === v))
		throw refusal(`A ${node.kind} cannot go into itself.`);
	let { parent, index } = demoDestination(schema, layout.root, target, placement, [node.kind]);
	const fromParent = path.slice(0, -1);
	const from = path[path.length - 1]!;
	if (parent.length === fromParent.length && parent.every((v, i) => v === fromParent[i])) {
		if (index > from) index -= 1;
	} else if (
		parent.length > fromParent.length &&
		fromParent.every((v, i) => parent[i] === v) &&
		parent[fromParent.length]! > from
	) {
		parent = parent.map((v, i) => (i === fromParent.length ? v - 1 : v));
	}
	const out = structuredClone(layout);
	const owner = nodeAt(out.root, fromParent)!;
	const [moved] = owner.children!.splice(from, 1);
	if (owner.children!.length === 0) delete owner.children;
	const into = nodeAt(out.root, parent)!;
	(into.children ??= []).splice(index, 0, moved!);
	return { layout: out, path: [...parent, index] };
}

export function demoInsertNode(
	schema: NodeSchema,
	layout: Layout,
	target: number[],
	placement: Placement,
	nodes: LayoutNode[],
): NodeEdit {
	if (nodes.length === 0) throw refusal('there is nothing to insert');
	const { parent, index } = demoDestination(
		schema,
		layout.root,
		target,
		placement,
		nodes.map((n) => n.kind),
	);
	const out = structuredClone(layout);
	(nodeAt(out.root, parent)!.children ??= []).splice(index, 0, ...structuredClone(nodes));
	return { layout: out, path: [...parent, index] };
}
