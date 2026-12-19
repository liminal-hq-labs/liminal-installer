// The browser demo's flow helpers, standing in for the Rust `walk_rows`, `move_step`,
// `check_condition` and the page templates. Only `demoApi.ts` imports this: the desktop Studio
// asks the backend, and none of these rules are used there.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { validateFlow } from './flowEdit';
import type {
	ConditionCheck,
	ConditionCompletion,
	Flow,
	FlowRow,
	Layout,
	Problem,
	Step,
	TemplateInfo,
	TemplatePlan,
	TemplateRequest,
} from './types';

const find = (flow: Flow, id: string) => flow.steps.find((s) => s.id === id);
const hasBranches = (s: Step) => s.type === 'branch' || (s.branches?.length ?? 0) > 0;
const startOf = (flow: Flow) => flow.start ?? flow.steps[0]?.id;

/** The steps in walk order, a branch's steps nested below it, steps nothing reaches last. */
export function demoRows(flow: Flow): FlowRow[] {
	const rows: FlowRow[] = [];
	const seen = new Set<string>();
	const chain = (id: string) => {
		const out = new Set<string>();
		for (let s = find(flow, id); s && !out.has(s.id); s = s.next ? find(flow, s.next) : undefined)
			out.add(s.id);
		return out;
	};
	const visit = (id: string, depth: number, via: string | undefined, stop: Set<string>) => {
		let cursor: [string, string | undefined] | undefined = [id, via];
		while (cursor) {
			const [current, label] = cursor;
			const s = find(flow, current);
			if (!s || stop.has(current) || seen.has(current)) return;
			seen.add(current);
			rows.push({ id: current, depth, reachable: true, ...(label ? { via: label } : {}) });
			if ((s.branches?.length ?? 0) > 0) {
				const armStop = new Set([...stop, ...(s.next ? chain(s.next) : [])]);
				for (const b of s.branches ?? []) visit(b.next, depth + 1, b.when, armStop);
			}
			cursor = s.next ? [s.next, undefined] : undefined;
		}
	};
	const start = startOf(flow);
	if (start) visit(start, 0, undefined, new Set());
	for (const s of flow.steps)
		if (!seen.has(s.id)) rows.push({ id: s.id, depth: 0, reachable: false });
	return rows;
}

const incoming = (flow: Flow, id: string): [string, boolean][] => [
	...(startOf(flow) === id ? ([['', false]] as [string, boolean][]) : []),
	...flow.steps.flatMap((s) => [
		...(s.next === id ? ([[s.id, false]] as [string, boolean][]) : []),
		...(s.branches ?? []).filter((b) => b.next === id).map((): [string, boolean] => [s.id, true]),
	]),
];

function sameRun(flow: Flow, from: string, to: string): boolean {
	const seen = new Set<string>();
	for (let at = from; ;) {
		if (at === to) return true;
		const s = find(flow, at);
		if (!s || hasBranches(s) || seen.has(at) || !s.next) return false;
		seen.add(at);
		if (incoming(flow, s.next).length !== 1) return false;
		at = s.next;
	}
}

function beforeCommit(flow: Flow, id: string): boolean {
	const seen = new Set<string>();
	for (let s = find(flow, id); s && !seen.has(s.id); s = s.next ? find(flow, s.next) : undefined) {
		if (s.type === 'commit') return true;
		seen.add(s.id);
	}
	return false;
}

/** Moves a step next to another; throws the reason when the move is refused. */
export function demoMoveStep(flow: Flow, id: string, anchor: string, after: boolean): Flow {
	const moving = find(flow, id);
	const target = find(flow, anchor);
	if (!moving || !target) throw new Error(`step \`${moving ? anchor : id}\` was not found`);
	if (id === anchor) throw new Error('a step cannot move next to itself');
	if (moving.type === 'commit' || moving.type === 'finish')
		throw new Error(`the ${moving.type} step \`${id}\` keeps its place`);
	if (hasBranches(moving))
		throw new Error(`\`${id}\` is a branch step; move the steps around it instead`);
	if (after && hasBranches(target))
		throw new Error(`\`${anchor}\` is a branch step, so nothing can follow it in one line`);
	if (after && target.type === 'finish')
		throw new Error(`nothing can follow the finish step \`${anchor}\``);
	const refs = incoming(flow, id);
	if (refs.length !== 1 || refs[0]![1])
		throw new Error(
			`\`${id}\` is reached from more than one place or through a branch, so moving it would change another path`,
		);
	if (!moving.next) throw new Error(`\`${id}\` has no next step to join its neighbours`);
	if (!sameRun(flow, id, anchor) && !sameRun(flow, anchor, id))
		throw new Error(
			`\`${id}\` and \`${anchor}\` are not in one line of steps; a move cannot cross a branch`,
		);
	const wasBefore = beforeCommit(flow, id);
	const out = structuredClone(flow);
	const get = (sid: string) => find(out, sid)!;
	const pred = refs[0]![0];
	if (pred === '') out.start = moving.next;
	else get(pred).next = moving.next;
	if (after) {
		get(id).next = get(anchor).next;
		get(anchor).next = id;
	} else {
		const anchorRefs = incoming(out, anchor);
		if (anchorRefs.length !== 1 || anchorRefs[0]![1])
			throw new Error(
				`\`${anchor}\` is reached from more than one place or through a branch, so nothing can go in front of it in one line`,
			);
		get(id).next = anchor;
		if (anchorRefs[0]![0] === '') out.start = id;
		else get(anchorRefs[0]![0]).next = id;
	}
	if (beforeCommit(out, id) !== wasBefore)
		throw new Error(`\`${id}\` cannot move across the commit step`);
	if (!flow.start && out.start === out.steps[0]?.id) delete out.start;
	return out;
}

/** Components named as `'id' in components`, which is all the engine counts. */
const mentionedComponents = (text: string): string[] =>
	[...text.matchAll(/(['"])([^'"]+)\1\s+(?:not\s+)?in\s+components\b/g)].map((m) => m[2]!);

const WORD = /[A-Za-z0-9_-]/;

/** A small reader for the condition grammar: enough to show the box's error span in the demo. */
export function demoCheckCondition(
	text: string,
	componentIds: string[],
	completions: ConditionCompletion[],
): ConditionCheck {
	const fail = (message: string, start: number, end: number): ConditionCheck => ({
		ok: false,
		message,
		span: { start, end },
		unknown_components: [],
		completions,
	});
	if (!text.trim()) return { ok: true, unknown_components: [], completions };
	let depth = 0;
	let last = '';
	let open = -1;
	for (let i = 0; i < text.length; i++) {
		const c = text[i]!;
		if (open >= 0) {
			if (c === text[open]) {
				open = -1;
			}
			continue;
		}
		if (c === "'" || c === '"') open = i;
		else if (c === '(') depth++;
		else if (c === ')' && --depth < 0) return fail('unexpected `RParen`', i, i + 1);
		else if (!/[\s\[\],.=!]/.test(c) && !WORD.test(c) && c !== ')')
			return fail(`unexpected character \`${c}\``, i, i + 1);
		if (!/\s/.test(c)) last = c;
	}
	if (open >= 0) return fail('unterminated string', open, text.length);
	if (depth > 0) return fail('unexpected end of expression', text.length - 1, text.length);
	if (/(==|!=|\band|\bor|\bnot|\bin)\s*$/.test(text))
		return fail(
			'unexpected end of expression',
			text.trimEnd().search(/\S+$/),
			text.trimEnd().length,
		);
	if (last === '.') return fail('unexpected end of expression', text.length - 1, text.length);
	const root = /^\s*(?:not\s+)?([A-Za-z_][\w-]*)/.exec(text)?.[1];
	if (
		root &&
		!['target', 'components', 'state', 'system', 'true', 'false', 'null'].includes(root)
	) {
		const at = text.indexOf(root);
		return fail(
			`unknown name \`${root}\`; expected target, components, state or system`,
			at,
			at + root.length,
		);
	}
	return {
		ok: true,
		unknown_components: mentionedComponents(text).filter((m) => !componentIds.includes(m)),
		completions,
	};
}

/** Problems a step's conditions raise, the part of the engine's check the demo can mirror. */
export function demoFlowProblems(flow: Flow, componentIds: string[]): Problem[] {
	const out = validateFlow(flow);
	for (const s of flow.steps) {
		if (s.type === 'page' && !s.layout)
			out.push({
				severity: 'error',
				scope: `flow:${flow.id}`,
				step: s.id,
				code: 'page-without-layout',
				message: `page step \`${s.id}\` names no layout`,
			});
		const texts = [s.when, ...(s.branches ?? []).map((b) => b.when)].filter(
			(t): t is string => !!t,
		);
		for (const text of texts) {
			const check = demoCheckCondition(text, componentIds, []);
			const scope = `flow:${flow.id}`;
			if (!check.ok)
				out.push({
					severity: 'error',
					scope,
					step: s.id,
					message: `\`${text}\`: ${check.message ?? ''}`,
				});
			for (const id of check.unknown_components)
				out.push({
					severity: 'error',
					scope,
					step: s.id,
					message: `condition names component \`${id}\`, which is not in components.toml`,
				});
		}
	}
	return out;
}

const pageFiles = import.meta.glob(
	'../../../../templates/page/*/{template.toml,step.json,layouts/*.layout.json}',
	{ query: '?raw', import: 'default', eager: true },
) as Record<string, string>;

const pageIds = [
	...new Set(Object.keys(pageFiles).map((k) => /templates\/page\/([^/]+)\//.exec(k)![1]!)),
].sort();

const field = (toml: string, key: string) =>
	new RegExp(`^${key}\\s*=\\s*"([^"]*)"`, 'm').exec(toml)?.[1] ?? '';

/** The bundled page templates, read from the files the backend embeds. */
export function demoPageTemplates(): TemplateInfo[] {
	return pageIds.map((id) => {
		const toml = pageFiles[`../../../../templates/page/${id}/template.toml`] ?? '';
		return {
			kind: 'page',
			id,
			version: Number(/^version\s*=\s*(\d+)/m.exec(toml)?.[1] ?? 1),
			name: field(toml, 'name') || id,
			description: field(toml, 'description'),
			renderers: [],
			params: [],
		};
	});
}

/** Inserts a page template's step after `at` (default: before the commit step), numbering a taken id. */
export function demoApplyPage(
	flow: Flow,
	request: TemplateRequest,
	haveLayout: (id: string) => boolean,
): { flow: Flow; plan: TemplatePlan; layouts: Layout[] } {
	const raw = pageFiles[`../../../../templates/page/${request.id}/step.json`];
	if (!raw) throw new Error(`no page template \`${request.id}\``);
	const step = JSON.parse(raw) as Step;
	const commit = flow.steps.find((s) => s.type === 'commit');
	if (step.type === 'commit' && commit) throw new Error('the flow already has a commit step');
	const after =
		request.at ?? flow.steps.find((s) => s.next === commit?.id)?.id ?? flow.steps.at(-1)?.id;
	const prev = after ? find(flow, after) : undefined;
	if (after && !prev) throw new Error(`step \`${after}\` was not found`);
	const free = (base: string, used: (id: string) => boolean) => {
		if (!used(base)) return base;
		for (let n = 2; ; n++) if (!used(`${base}-${n}`)) return `${base}-${n}`;
	};
	const id = free(step.id, (x) => !!find(flow, x));
	const layoutId = step.layout ? free(step.layout, haveLayout) : undefined;
	const placed: Step = { ...step, id, ...(layoutId ? { layout: layoutId } : {}) };
	const out = structuredClone(flow);
	if (prev && prev.type !== 'finish') {
		if (placed.type !== 'finish') placed.next = prev.next;
		find(out, prev.id)!.next = id;
		out.steps.splice(out.steps.findIndex((s) => s.id === prev.id) + 1, 0, placed);
	} else out.steps.push(placed);
	const layouts: Layout[] = [];
	const writes: TemplatePlan['writes'] = [];
	const renamed: TemplatePlan['renamed'] = [];
	if (id !== step.id) renamed.push({ what: 'step', from: step.id, to: id });
	if (layoutId && step.layout && layoutId !== step.layout)
		renamed.push({ what: 'layout', from: step.layout, to: layoutId });
	const layoutRaw = step.layout
		? pageFiles[`../../../../templates/page/${request.id}/layouts/${step.layout}.layout.json`]
		: undefined;
	if (layoutRaw && layoutId) {
		layouts.push({ ...(JSON.parse(layoutRaw) as Layout), id: layoutId });
		writes.push({
			path: `layouts/${layoutId}.layout.json`,
			text: layoutRaw,
			bytes: layoutRaw.length,
			replaces: false,
		});
	}
	writes.unshift({
		path: `flows/${flow.id}.flow.json`,
		bytes: JSON.stringify(out).length,
		replaces: true,
	});
	return {
		flow: out,
		layouts,
		plan: { kind: 'page', id: request.id, writes, renamed, made: id, flow: flow.id },
	};
}
