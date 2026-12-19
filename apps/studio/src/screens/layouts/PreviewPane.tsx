// The Layouts screen's live preview: the composed screen in the chosen renderer's look, or its real terminal.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useMemo, useState } from 'react';
import { t } from '../../i18n/messages';
import {
	isStageId,
	stageIdFor,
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
import { CompiledPanel } from '../../preview/CompiledPanel';
import { FidelityBadge } from '../../preview/FidelityBadge';
import { RealRender } from '../../preview/RealRender';
import {
	previewRenderer,
	productVars,
	rendererOptions,
	useTargetLayout,
} from '../../preview/previewTarget';
import { runtimeFor } from '../../preview/useRealRender';
import { stepsOf, useSidePicture, wizardFor } from '../../preview/useWizard';
import { usePreview, useProject, useStudio } from '../../app/StudioContext';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../LayoutsScreen.module.css';
import { useLayoutEdit } from './useLayoutEdit';
import { useScreenParts } from './useScreenParts';

/** The preview of the open layout, composed with its theme's stage. */
export function PreviewPane({ layout }: { layout: Layout }) {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const layoutId = useProject((s) => s.layoutId);
	const layoutRenderer = useProject((s) => s.layoutRenderer);
	const { stage, step } = useScreenParts();
	const { editLayer } = useLayoutEdit();
	const selected = useProject((s) => s.layoutPath);
	const scope = useProject((s) => s.layoutScope);
	// A theme's own layout is previewed by a renderer that theme supports. With no choice made, or one the
	// project's targets do not offer, the first target's renderer is used.
	const themeId = layoutId.includes('/') ? layoutId.split('/')[0]! : null;
	const theme = summary.themes.find((x) => x.id === themeId) ?? null;
	const renderer = previewRenderer(summary, layoutRenderer, theme?.renderers ?? null);
	const options = rendererOptions(summary);
	if (!options.includes(renderer)) options.push(renderer);
	useEffect(() => {
		if (renderer !== layoutRenderer) studio.project.setState({ layoutRenderer: renderer });
	}, [renderer, layoutRenderer, studio]);
	const [view, setView] = useState<TerminalView>('rich');
	const scheme = usePreview((s) => s.previewScheme);
	const setScheme = (next: Scheme) => studio.preview.setState({ previewScheme: next });
	// The real terminal runs on a target that uses this renderer, and reopens after an edit to the
	// layout or its stage.
	const target = summary.targets.find((x) => x.renderer === renderer)?.full_id;
	const real = renderer.startsWith('tui') && view === 'terminal' && target;
	const editKey = useMemo(() => JSON.stringify([layout, stage]), [layout, stage]);
	// The layout the target would draw: its theme's own, then the fallback chain, then the shared one.
	const flow = useProject((s) => s.flow);
	const name = layoutId.includes('/') ? layoutId.split('/')[1]! : layoutId;
	const stageId = isStageId(layoutId) ? null : stageIdFor(layoutId);
	const drawn = useTargetLayout(
		studio.api,
		target ?? null,
		{ id: layoutId, layout, stage: isStageId(layoutId) ? null : stage, stageId },
		editKey,
	);
	// The flow step this layout is a page of, for the compiled content and the real render.
	const stepId = flow?.flow.steps.find((x) => (x.layout ?? x.id) === name)?.id ?? null;
	const retro = runtimeFor(renderer) !== null && target !== undefined;
	const [compiledOpen, setCompiledOpen] = useState(false);
	const side = useSidePicture(studio.api, themeId, renderer);
	const wizard = wizardFor(side, stepsOf(flow?.flow.steps ?? []), stepId ?? '');
	const drawnStyle = drawn.layout.root.props?.style as string | undefined;
	const live = (
		<LayoutPreview
			layout={drawn.layout}
			stage={isStageId(drawn.layout.id) ? null : drawn.stage}
			step={step}
			renderer={renderer}
			options={{
				theme: themeId,
				scheme,
				wizard,
				components: summary.components,
				vars: productVars(summary),
				// Only the open layout can be edited by a click; another layout is opened first.
				...(drawn.elsewhere
					? {}
					: {
							interact: {
								mode: 'edit' as const,
								edit: editLayer,
								selected: refKey({
									scope: isStageId(layoutId) ? 'stage' : scope,
									path: selected,
								}),
								onSelect: (key: string) => {
									const ref = parseRef(key);
									if (ref)
										studio.project.setState({ layoutScope: ref.scope, layoutPath: ref.path });
								},
							},
						}),
			}}
		/>
	);
	return (
		<>
			<div className={ui.toolbar}>
				<label className={cx(ui.field, ui.inline)}>
					<span className={ui.fieldLabel}>{t('layouts.previewAs')}</span>
					<select
						value={renderer}
						onChange={(e) => studio.project.setState({ layoutRenderer: e.target.value })}
					>
						{options.map((r) => (
							<option key={r} value={r}>
								{r}
							</option>
						))}
					</select>
				</label>
				{renderer.startsWith('tui') && target ? (
					<TerminalViewSwitch value={view} onChange={setView} />
				) : null}
				{hasSchemes(lookFor(renderer, themeId, drawnStyle)) ? (
					<SchemeSwitch value={scheme} onChange={setScheme} />
				) : null}
				<span className={ui.chip}>
					{t('layouts.look', { look: lookFor(renderer, themeId, drawnStyle) })}
				</span>
				<FidelityBadge
					renderer={renderer}
					terminal={Boolean(real)}
					onOpen={retro ? () => setCompiledOpen(true) : undefined}
				/>
			</div>
			{drawn.elsewhere ? (
				<p className={cx(text.muted, text.small)} data-testid="drawn-elsewhere">
					{t('layouts.usingLayout', { layout: drawn.id, target: target ?? '' })}{' '}
					<button
						type="button"
						className={ui.linklike}
						onClick={() => void studio.run(() => studio.loadLayout(drawn.id))}
					>
						{t('layouts.openIt')}
					</button>
				</p>
			) : null}
			<div className={styles.host}>
				{real ? (
					<TerminalPreview
						api={studio.api}
						target={real}
						page={layoutId}
						refreshKey={editKey}
						label={t('terminal.label', { id: layoutId })}
					/>
				) : retro ? (
					<RealRender
						api={studio.api}
						target={target}
						step={stepId}
						renderer={renderer}
						refreshKey={editKey}
						live={live}
					/>
				) : (
					live
				)}
			</div>
			{retro && stepId ? (
				<details
					className={styles.compiled}
					open={compiledOpen}
					onToggle={(e) => setCompiledOpen((e.currentTarget as HTMLDetailsElement).open)}
				>
					<summary>{t('compiled.title')}</summary>
					{compiledOpen ? (
						<CompiledPanel
							api={studio.api}
							target={target}
							step={stepId}
							renderer={renderer}
							refreshKey={editKey}
						/>
					) : null}
				</details>
			) : null}
		</>
	);
}
