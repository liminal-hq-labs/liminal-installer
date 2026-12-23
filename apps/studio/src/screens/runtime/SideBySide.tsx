// Windows 11 against an older Windows: the same page twice, as the matrix says each would show it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId, useState } from 'react';
import { t } from '../../i18n/messages';
import {
	certaintyText,
	osText,
	outcomeText,
	previewForOutcome,
	previewForRenderer,
	type PreviewSpec,
} from '../../lib/runtimeWording';
import type { OsRow, OsRowId, ProjectSummary, TargetInfo } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import type { Loaded, RailPage } from '../../ui/useRailData';
import ui from '../../ui/ui.module.css';
import { RuntimePreview } from './RuntimePreview';
import styles from './Runtime.module.css';

/** The row the lower picture starts on: the oldest a target runs on, which is the fallback's when it has one. */
export function defaultAgainst(rows: OsRow[]): OsRowId | null {
	const lower = rows.filter((r) => r.id !== 'windows11');
	return (lower.find((r) => r.runs !== null) ?? lower[0])?.id ?? null;
}

/** The theme that draws `renderer`: the target's when it lists it, else the one the fallback uses, else any that does. */
function themeFor(
	renderer: string,
	target: TargetInfo,
	summary: ProjectSummary,
	runs: string | null,
): string | null {
	const lists = (id: string | null) =>
		id !== null && (summary.themes.find((x) => x.id === id)?.renderers.includes(renderer) ?? false);
	const ran = summary.targets.find((x) => x.full_id === runs)?.theme ?? null;
	if (lists(target.theme)) return target.theme;
	if (lists(ran)) return ran;
	return summary.themes.find((x) => x.renderers.includes(renderer))?.id ?? target.theme;
}

function Figure({
	row,
	target,
	summary,
	page,
}: {
	row: OsRow;
	target: TargetInfo;
	summary: ProjectSummary;
	page: Loaded<RailPage | null>;
}) {
	const ran = summary.targets.find((x) => x.full_id === row.runs);
	const fallbackRenderer = ran?.renderer ?? row.runs?.split(':')[1] ?? null;
	const spec: PreviewSpec | null =
		row.outcome === 'runs-fallback' && fallbackRenderer
			? previewForRenderer(fallbackRenderer)
			: previewForOutcome(row.outcome, row.id, fallbackRenderer);
	const label = t('runtime.compare.preview', {
		os: osText(row.id),
		outcome: outcomeText(row.outcome),
	});
	return (
		<figure className={styles.figure} data-os={row.id}>
			{spec ? (
				<RuntimePreview
					spec={spec}
					page={page}
					summary={summary}
					theme={themeFor(spec.renderer, target, summary, row.runs)}
					targetTheme={target.theme}
					target={target.full_id}
					label={label}
				/>
			) : (
				<div className={styles.thumb} role="img" aria-label={label}>
					<span className={styles.noWindow}>
						{t('runtime.compare.noPreview', { outcome: outcomeText(row.outcome) })}
					</span>
				</div>
			)}
			<figcaption>
				<strong>{osText(row.id)}</strong>
				<span>{outcomeText(row.outcome)}</span>
				<span className={text.dim}>
					{row.runs ? `${row.runs} · ` : ''}
					{certaintyText(row.certainty)}
				</span>
			</figcaption>
		</figure>
	);
}

export function SideBySide({
	rows,
	target,
	summary,
	page,
}: {
	rows: OsRow[];
	target: TargetInfo;
	summary: ProjectSummary;
	page: Loaded<RailPage | null>;
}) {
	const headingId = useId();
	const selectId = useId();
	const [chosen, setChosen] = useState<OsRowId | null>(null);
	const left = rows.find((r) => r.id === 'windows11');
	const lower = rows.filter((r) => r.id !== 'windows11');
	const againstId = chosen && lower.some((r) => r.id === chosen) ? chosen : defaultAgainst(rows);
	const right = rows.find((r) => r.id === againstId);
	if (!left || !right) return null;
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby={headingId}>
			<h2 id={headingId}>{t('runtime.compare.title')}</h2>
			<p className={text.muted}>{t('runtime.compare.help')}</p>
			<div className={styles.compareHead}>
				<label className={styles.fieldLabel} htmlFor={selectId}>
					{t('runtime.compare.against')}
				</label>
				<select
					id={selectId}
					value={againstId ?? ''}
					onChange={(e) => setChosen(e.target.value as OsRowId)}
				>
					{lower.map((r) => (
						<option key={r.id} value={r.id}>
							{osText(r.id)}
						</option>
					))}
				</select>
			</div>
			<div className={styles.pair} data-testid="runtime-compare">
				<Figure row={left} target={target} summary={summary} page={page} />
				<Figure row={right} target={target} summary={summary} page={page} />
			</div>
		</section>
	);
}
