// The filmstrip: a small drawing of each page the install flow shows on the chosen target, in the order they run.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { PreviewTree } from '@liminal-hq/installer-renderer';
import { t } from '../../i18n/messages';
import { errorMessage } from '../../lib/api';
import { useChromeState, usePreview, useProject, useStudio } from '../../app/StudioContext';
import type { Flow } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './Filmstrip.module.css';

/** The dry run only walks the install flow, so that is the flow the strip can draw. */
const DRAWN_FLOW = 'install';

export function Filmstrip({ flow }: { flow: Flow }) {
	const studio = useStudio();
	const { settings } = useChromeState();
	const summary = useProject((s) => s.summary)!;
	const pv = usePreview((s) => s.preview);
	const walk = usePreview((s) => s.walk);
	const target = usePreview((s) => s.previewTarget);
	const [failure, setFailure] = useState<string | null>(null);
	const ids = summary.targets.map((x) => x.full_id);
	const wanted = ids.includes(target)
		? target
		: ids.includes(settings.previewTarget)
			? settings.previewTarget
			: (ids[0] ?? '');

	// Draw again when the flow changes, and for the target the person picks.
	useEffect(() => {
		if (flow.id !== DRAWN_FLOW || !wanted) return;
		let current = true;
		const timer = setTimeout(() => {
			studio.runPreview(wanted).then(
				() => current && setFailure(null),
				(e) => current && setFailure(errorMessage(e)),
			);
		}, 200);
		return () => {
			current = false;
			clearTimeout(timer);
		};
	}, [studio, flow, wanted]);

	if (flow.id !== DRAWN_FLOW)
		return <p className={cx(text.dim, text.small)}>{t('flow.filmstripOnlyInstall')}</p>;

	const shown = pv && pv.target === wanted ? pv : null;
	// The pages the walk-through takes, when it has walked this flow for this target.
	const taken =
		walk && walk.flow === flow.id && walk.scenario.target === wanted
			? new Set(walk.steps.filter((w) => w.taken).map((w) => w.id))
			: null;
	const steps = (shown?.steps ?? []).filter(
		(s) => s.kind === 'page' && s.layout_tree && (!taken || taken.has(s.id)),
	);
	const chosenTarget = summary.targets.find((x) => x.full_id === wanted);
	return (
		<section className={cx(ui.card, styles.strip)} aria-label={t('flow.filmstrip')}>
			<div className={styles.head}>
				<h3>{t('flow.filmstrip')}</h3>
				<label className={cx(ui.field, ui.inline)}>
					<span className={ui.fieldLabel}>{t('flow.filmstripTarget')}</span>
					<select
						value={wanted}
						onChange={(e) => void studio.run(() => studio.runPreview(e.target.value))}
					>
						{summary.targets.map((x) => (
							<option key={x.full_id} value={x.full_id}>
								{x.full_id}
							</option>
						))}
					</select>
				</label>
			</div>
			{taken ? (
				<p className={cx(text.dim, text.small)}>
					{t('walk.filmstripFiltered', { target: wanted })}
				</p>
			) : null}
			{failure ? <p className={text.err}>{failure}</p> : null}
			{!shown && !failure ? <p className={text.dim}>{t('flow.filmstripLoading')}</p> : null}
			{shown && steps.length === 0 ? <p className={text.dim}>{t('flow.filmstripEmpty')}</p> : null}
			<ol className={styles.reel} aria-label={t('flow.filmstripLabel', { target: wanted })}>
				{steps.map((step) => (
					<li key={step.id} className={cx(styles.frame, step.skipped && styles.skipped)}>
						<div
							role="button"
							tabIndex={0}
							className={styles.open}
							onKeyDown={(e) => {
								if (e.key === 'Enter' || e.key === ' ') {
									e.preventDefault();
									e.currentTarget.click();
								}
							}}
							aria-label={t('flow.filmstripOpen', { id: step.id, layout: step.layout ?? step.id })}
							onClick={() =>
								void studio.run(async () => {
									await studio.loadLayout(step.layout ?? step.id);
									studio.go('layouts');
								})
							}
						>
							<span className={styles.picture} aria-hidden="true" inert>
								<PreviewTree
									root={step.layout_tree!}
									options={{
										renderer: shown!.renderer ?? chosenTarget?.renderer ?? 'tui',
										theme: shown!.theme,
										vars: shown!.vars,
										state: step.state,
										components: summary.components,
									}}
								/>
							</span>
							<span className={styles.caption}>
								{step.id}
								{step.skipped ? ` · ${t('flow.filmstripSkipped')}` : ''}
							</span>
						</div>
					</li>
				))}
			</ol>
		</section>
	);
}
