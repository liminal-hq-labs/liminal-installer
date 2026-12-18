// The Overview's live view: a card per target (its first page in its look, how true that look is, its install size, how it stands on its medium and its problems), and what the chosen target installs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { useMedia, useProject, usePreview, useStudio } from '../../app/StudioContext';
import { t, tn, type MessageId } from '../../i18n/messages';
import { problemsFor } from '../../lib/format';
import { formatBytes } from '../../lib/media';
import type { MediaFit, ProjectSummary, TargetInfo } from '../../lib/types';
import { FidelityBadge } from '../../preview/FidelityBadge';
import { cx } from '../../ui/cx';
import { RailNote } from '../../ui/LiveRail';
import text from '../../ui/text.module.css';
import { useRailPage, useRailTree } from '../../ui/useRailData';
import ui from '../../ui/ui.module.css';
import { firstStep, mainFlow } from './pages';
import { PagePicture } from './PagePicture';
import styles from './Rails.module.css';

const FIT_LABEL: Record<MediaFit, MessageId> = {
	fits: 'media.fit.fits',
	tight: 'media.fit.tight',
	does_not_fit: 'media.fit.does_not_fit',
	cannot_plan: 'media.fit.cannot_plan.files',
};
const FIT_PILL = {
	fits: ui.pillOk,
	tight: ui.pillWarning,
	does_not_fit: ui.pillError,
	cannot_plan: ui.pillWarning,
} as const satisfies Record<MediaFit, string | undefined>;

function TargetCard({
	target,
	summary,
	selected,
	refreshKey,
	onSelect,
}: {
	target: TargetInfo;
	summary: ProjectSummary;
	selected: boolean;
	refreshKey: unknown;
	onSelect: () => void;
}) {
	const studio = useStudio();
	const problems = useProject((s) => s.problems);
	const plans = useMedia((s) => s.plans);
	const page = useRailPage(
		studio.api,
		mainFlow(summary.flows),
		target.full_id,
		firstStep,
		'first',
		refreshKey,
	);
	const tree = useRailTree(studio.api, target.full_id, refreshKey);
	const mine = problemsFor(problems, `target:${target.full_id}`);
	// The fit of the first medium this target is on, as the planner worked it out.
	const fit = Object.values(plans).find((plan) =>
		plan.targets.some(
			(x) => x.on_medium && (x.target === target.id || x.target === target.full_id),
		),
	)?.fit;
	return (
		// The page drawn inside is not a control, but its own buttons keep the card from being one.
		<div
			className={styles.card}
			data-selected={selected || undefined}
			data-testid={`rail-target-${target.full_id}`}
			onClick={onSelect}
		>
			<span className={styles.cardHead}>
				<button
					type="button"
					className={styles.cardName}
					aria-pressed={selected}
					aria-label={t('rail.target.show', { target: target.full_id })}
					onClick={onSelect}
				>
					{target.id}
				</button>
				<FidelityBadge renderer={target.renderer} />
			</span>
			<PagePicture
				page={page}
				target={target}
				summary={summary}
				label={t('rail.target.page', { target: target.full_id })}
			/>
			<span className={styles.facts}>
				<span className={text.dim}>
					{tree.data
						? t('rail.target.size', { size: formatBytes(tree.data.totals.bytes) })
						: tree.error
							? t('rail.target.sizeUnknown')
							: t('rail.loading')}
				</span>
				{fit ? (
					<span className={cx(ui.pill, FIT_PILL[fit])}>{t(FIT_LABEL[fit])}</span>
				) : (
					<span className={text.dim}>{t('rail.target.noMedium')}</span>
				)}
				<span className={mine.some((p) => p.severity === 'error') ? text.err : text.dim}>
					{mine.length === 0
						? t('rail.target.noProblems')
						: tn('rail.target.problems', mine.length)}
				</span>
			</span>
		</div>
	);
}

function Landing({ target, refreshKey }: { target: string; refreshKey: unknown }) {
	const studio = useStudio();
	const tree = useRailTree(studio.api, target, refreshKey);
	if (tree.error) return <RailNote error>{tree.error}</RailNote>;
	if (!tree.data) return <RailNote>{t('rail.loading')}</RailNote>;
	return (
		<>
			<section className={styles.section} aria-label={t('rail.components.title')}>
				<h3>{t('rail.components.title')}</h3>
				<ul className={styles.list}>
					{tree.data.components.map((c) => (
						<li key={c.id} className={styles.row}>
							<span>
								{c.name}
								{c.on ? '' : ` · ${t('rail.components.off')}`}
							</span>
							<span className={styles.rowEnd}>{formatBytes(c.bytes)}</span>
						</li>
					))}
				</ul>
			</section>
			<section className={styles.section} aria-label={t('rail.roots.title')}>
				<h3>{t('rail.roots.title')}</h3>
				<ul className={styles.list}>
					{tree.data.roots.map((r) => (
						<li key={r.placeholder} className={styles.row}>
							<span>
								<code>{r.placeholder === '(other)' ? t('tree.root.other') : r.placeholder}</code>{' '}
								<span className={text.dim}>{r.sample}</span>
							</span>
							<span className={styles.rowEnd}>{formatBytes(r.bytes)}</span>
						</li>
					))}
				</ul>
			</section>
		</>
	);
}

export function OverviewRail() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const history = useProject((s) => s.history);
	const previewTarget = usePreview((s) => s.previewTarget);
	const loaded = useMedia((s) => s.loaded);
	const [chosen, setChosen] = useState('');
	// The media plans give each card its fit pill; they are read once if no screen has read them.
	useEffect(() => {
		if (!loaded) void studio.media.load();
	}, [loaded, studio]);
	if (summary.targets.length === 0) return <RailNote>{t('rail.noTargets')}</RailNote>;
	const current = summary.targets.some((x) => x.full_id === chosen)
		? chosen
		: summary.targets.some((x) => x.full_id === previewTarget)
			? previewTarget
			: summary.targets[0]!.full_id;
	// An edit, an undo or a change from an agent writes a new history; each rail section reads again then.
	const refreshKey = history;
	return (
		<>
			{summary.targets.map((target) => (
				<TargetCard
					key={target.full_id}
					target={target}
					summary={summary}
					selected={target.full_id === current}
					refreshKey={refreshKey}
					onSelect={() => setChosen(target.full_id)}
				/>
			))}
			<Landing target={current} refreshKey={refreshKey} />
		</>
	);
}
