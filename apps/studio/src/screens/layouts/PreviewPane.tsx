// The Layouts screen's live preview: the composed screen in the chosen renderer's look, or its real terminal.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useMemo, useState } from 'react';
import { t } from '../../i18n/messages';
import { RENDERERS } from '../../lib/layoutEdit';
import {
	isStageId,
	parseRef,
	refKey,
	LayoutPreview,
	hasSchemes,
	lookFor,
	type Scheme,
} from '@liminal-hq/installer-renderer';
import type { Layout } from '../../lib/types';
import {
	TerminalPreview,
	TerminalViewSwitch,
	type TerminalView,
} from '../../preview/TerminalPreview';
import { SchemeSwitch } from '../../preview/SchemeSwitch';
import { usePreview, useProject, useStudio } from '../../app/StudioContext';
import { cx } from '../../ui/cx';
import ui from '../../ui/ui.module.css';
import styles from '../LayoutsScreen.module.css';
import { useScreenParts } from './useScreenParts';

/** The preview of the open layout, composed with its theme's stage. */
export function PreviewPane({ layout }: { layout: Layout }) {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const layoutId = useProject((s) => s.layoutId);
	const layoutRenderer = useProject((s) => s.layoutRenderer);
	const { stage, step } = useScreenParts();
	const selected = useProject((s) => s.layoutPath);
	const scope = useProject((s) => s.layoutScope);
	// A theme's own layout is previewed by a renderer that theme supports.
	const themeId = layoutId.includes('/') ? layoutId.split('/')[0]! : null;
	const theme = summary.themes.find((x) => x.id === themeId) ?? null;
	const renderer =
		theme && !theme.renderers.includes(layoutRenderer)
			? (theme.renderers[0] ?? layoutRenderer)
			: layoutRenderer;
	useEffect(() => {
		if (renderer !== layoutRenderer) studio.project.setState({ layoutRenderer: renderer });
	}, [renderer, layoutRenderer, studio]);
	const [view, setView] = useState<TerminalView>('rich');
	const scheme = usePreview((s) => s.previewScheme);
	const setScheme = (next: Scheme) => studio.preview.setState({ previewScheme: next });
	// The real terminal runs on a target that uses this renderer, and reopens after an edit to the
	// layout or its stage.
	const tuiTarget = summary.targets.find((x) => x.renderer === renderer)?.full_id;
	const real = renderer.startsWith('tui') && view === 'terminal' && tuiTarget;
	const editKey = useMemo(() => JSON.stringify([layout, stage]), [layout, stage]);
	return (
		<>
			<div className={ui.toolbar}>
				<label className={cx(ui.field, ui.inline)}>
					<span className={ui.fieldLabel}>{t('layouts.previewAs')}</span>
					<select
						value={renderer}
						onChange={(e) => studio.project.setState({ layoutRenderer: e.target.value })}
					>
						{RENDERERS.map((r) => (
							<option key={r} value={r}>
								{r}
							</option>
						))}
					</select>
				</label>
				{renderer.startsWith('tui') && tuiTarget ? (
					<TerminalViewSwitch value={view} onChange={setView} />
				) : null}
				{hasSchemes(lookFor(renderer, themeId, layout.root.props?.style as string | undefined)) ? (
					<SchemeSwitch value={scheme} onChange={setScheme} />
				) : null}
				<span className={ui.chip}>
					{t('layouts.look', {
						look: lookFor(renderer, themeId, layout.root.props?.style as string | undefined),
					})}
				</span>
			</div>
			<div className={styles.host}>
				{real ? (
					<TerminalPreview
						api={studio.api}
						target={real}
						page={layoutId}
						refreshKey={editKey}
						label={t('terminal.label', { id: layoutId })}
					/>
				) : (
					<LayoutPreview
						layout={layout}
						stage={isStageId(layoutId) ? null : stage}
						step={step}
						renderer={renderer}
						options={{
							theme: themeId,
							scheme,
							components: summary.components,
							interact: {
								mode: 'edit',
								selected: refKey({
									scope: isStageId(layoutId) ? 'stage' : scope,
									path: selected,
								}),
								onSelect: (key) => {
									const ref = parseRef(key);
									if (ref)
										studio.project.setState({ layoutScope: ref.scope, layoutPath: ref.path });
								},
							},
						}}
					/>
				)}
			</div>
		</>
	);
}
