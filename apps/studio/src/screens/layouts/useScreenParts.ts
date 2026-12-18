// The layouts a screen is made of, shared by the tree, the inspector and the preview.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useMemo } from 'react';
import { isStageId, type Scope, type StepInfo } from '@liminal-hq/installer-renderer';
import { useProject } from '../../app/StudioContext';

export const same = (a: number[], b: number[]) =>
	a.length === b.length && a.every((v, i) => v === b[i]);

/** The layouts a screen is made of: the open layout, and the stage of its theme when it has one. */
export function useScreenParts() {
	const layout = useProject((s) => s.layout);
	const stageLayout = useProject((s) => s.stageLayout);
	const layoutId = useProject((s) => s.layoutId);
	const scope = useProject((s) => s.layoutScope);
	const flow = useProject((s) => s.flow);
	const openIsStage = isStageId(layoutId);
	const stage = openIsStage ? layout : stageLayout;
	const page = openIsStage ? null : layout;
	const name = layoutId.includes('/') ? layoutId.split('/')[1]! : layoutId;
	const step: StepInfo = useMemo(() => {
		const s = flow?.flow.steps.find((x) => x.layout === name);
		return { id: s?.id ?? name, kind: s?.type ?? 'page' };
	}, [flow, name]);
	// What an edit applies to: the stage when a stage node is selected, else the page.
	const active = scope === 'stage' && stage ? stage : (page ?? stage);
	const activeScope: Scope = active === stage && stage ? 'stage' : 'page';
	return { layout, stage, page, step, openIsStage, active, activeScope };
}
