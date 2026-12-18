// Which renderer, target and layout the Layouts preview draws: the ones the project's own targets use.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import type { Api } from '../lib/api';
import { RENDERERS } from '../lib/layoutEdit';
import type { Layout, LayoutChoice, ProjectSummary } from '../lib/types';

/**
 * The renderers "Preview as" offers: those the project's targets use, in the targets' order, and
 * every renderer for a project with no targets.
 */
export function rendererOptions(summary: Pick<ProjectSummary, 'targets'>): string[] {
	const used = [...new Set(summary.targets.map((x) => x.renderer))];
	return used.length > 0 ? used : [...RENDERERS];
}

/**
 * The renderer to preview with. The one chosen counts only when the open project offers it, so a
 * choice made in another project never carries over, and the first target's renderer is the default.
 * A theme's own layout is previewed by a renderer that theme supports.
 */
export function previewRenderer(
	summary: Pick<ProjectSummary, 'targets'>,
	chosen: string,
	themeRenderers: string[] | null,
): string {
	const options = rendererOptions(summary);
	const wanted = options.includes(chosen) ? chosen : options[0]!;
	return themeRenderers && !themeRenderers.includes(wanted)
		? (themeRenderers[0] ?? wanted)
		: wanted;
}

/** The product's own name and publisher for the preview's `{placeholders}`, where the project says them. */
export function productVars(
	summary: Pick<ProjectSummary, 'name' | 'publisher'>,
): Record<string, string> {
	const vars: Record<string, string> = {};
	if (summary.name) vars['product.name'] = summary.name;
	if (summary.publisher) vars['product.publisher'] = summary.publisher;
	return vars;
}

export interface TargetLayout {
	/** The layout the target draws for the page and the stage around it, ready to preview. */
	layout: Layout;
	stage: Layout | null;
	/** The layout to open to edit what is drawn: the target's own layout (or its stage) when it is not the open one. */
	id: string;
	/** True when the target draws other layouts than the open ones, so a click in the preview must not select a node of the open one. */
	elsewhere: boolean;
}

/**
 * The layout the compiled `target` would use for the open layout's page: its theme's own, the
 * theme's fallback chain, then the shared one (the backend's `get_layout_choice`). The open layout
 * and its stage are used as they are while they are the ones chosen, so edits show at once.
 */
export function useTargetLayout(
	api: Pick<Api, 'getLayoutChoice' | 'getLayout'>,
	target: string | null,
	open: { id: string; layout: Layout; stage: Layout | null; stageId: string | null },
	refreshKey: unknown,
): TargetLayout {
	const name = open.id.includes('/') ? open.id.split('/')[1]! : open.id;
	const [choice, setChoice] = useState<{ key: string; choice: LayoutChoice | null } | null>(null);
	const [other, setOther] = useState<{ key: string; layout: Layout; stage: Layout | null } | null>(
		null,
	);
	const key = `${target}|${name}`;
	useEffect(() => {
		if (!target) return;
		let live = true;
		api
			.getLayoutChoice(target, name)
			.then((c) => live && setChoice({ key, choice: c }))
			.catch(() => live && setChoice({ key, choice: null }));
		return () => {
			live = false;
		};
	}, [api, target, name, key, refreshKey]);
	const chosen = choice?.key === key ? choice.choice : null;
	const sameLayout = !chosen || chosen.id === open.id;
	const sameStage = !chosen || (chosen.stage ?? null) === open.stageId;
	const wantId = chosen?.id ?? null;
	const wantStage = chosen?.stage ?? null;
	useEffect(() => {
		if (!wantId || (sameLayout && sameStage)) return;
		let live = true;
		void (async () => {
			try {
				const layout = sameLayout ? open.layout : await api.getLayout(wantId);
				const stage = sameStage ? open.stage : wantStage ? await api.getLayout(wantStage) : null;
				if (live) setOther({ key: `${key}|${wantId}|${wantStage}`, layout, stage });
			} catch {
				if (live) setOther(null);
			}
		})();
		return () => {
			live = false;
		};
		// `open.layout` and `open.stage` are read only for what is the open layout; the refresh key follows them.
	}, [api, key, wantId, wantStage, sameLayout, sameStage, refreshKey]);
	const fetched = other?.key === `${key}|${wantId}|${wantStage}` ? other : null;
	if (chosen && !(sameLayout && sameStage) && fetched) {
		return {
			layout: sameLayout ? open.layout : fetched.layout,
			stage: sameStage ? open.stage : fetched.stage,
			id: sameLayout ? (chosen.stage ?? chosen.id) : chosen.id,
			elsewhere: true,
		};
	}
	return { layout: open.layout, stage: open.stage, id: open.id, elsewhere: false };
}
