// The Tauri screen's live view: what the settings produce as install-tree rows, and the first page in its look.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState } from 'react';
import { usePreview, useProject, useStudio, useTauri } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { RailNote } from '../../ui/LiveRail';
import text from '../../ui/text.module.css';
import { useRailPage, useRailTree } from '../../ui/useRailData';
import { KIND_MESSAGE } from '../dryrun/InstallTree';
import { firstStep, mainFlow } from './pages';
import { PagePicture } from './PagePicture';
import styles from './Rails.module.css';
import { pickTarget, TargetSelect } from './TargetSelect';

export function TauriRail() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const history = useProject((s) => s.history);
	const view = useTauri((s) => s.view);
	const previewTarget = usePreview((s) => s.previewTarget);
	const [chosen, setChosen] = useState('');
	const target = pickTarget(summary.targets, chosen, previewTarget);
	const info = summary.targets.find((x) => x.full_id === target);
	const page = useRailPage(
		studio.api,
		mainFlow(summary.flows),
		target,
		firstStep,
		'first',
		history,
	);
	const tree = useRailTree(studio.api, target, history);
	if (view && !view.configured) return <RailNote>{t('rail.tauri.notConfigured')}</RailNote>;
	if (!info) return <RailNote>{t('rail.noTargets')}</RailNote>;
	return (
		<>
			<TargetSelect targets={summary.targets} value={target} onChange={setChosen} />
			<section className={styles.section} aria-label={t('rail.tauri.registrations')}>
				<h3>{t('rail.tauri.registrations')}</h3>
				{tree.error ? (
					<RailNote error>{tree.error}</RailNote>
				) : !tree.data ? (
					<RailNote>{t('rail.loading')}</RailNote>
				) : tree.data.registrations.length === 0 ? (
					<RailNote>{t('rail.tauri.none')}</RailNote>
				) : (
					<ul className={styles.list}>
						{tree.data.registrations.map((r, i) => (
							<li key={`${r.kind}-${r.label}-${i}`} className={styles.row}>
								<span>
									<strong>{r.label}</strong> <span className={text.dim}>{r.place ?? r.detail}</span>
								</span>
								<span className={styles.rowEnd}>{t(KIND_MESSAGE[r.kind])}</span>
							</li>
						))}
					</ul>
				)}
			</section>
			<section className={styles.section} aria-label={t('rail.tauri.firstPage')}>
				<h3>{t('rail.tauri.firstPage')}</h3>
				<PagePicture
					page={page}
					target={info}
					summary={summary}
					label={t('rail.target.page', { target })}
				/>
			</section>
		</>
	);
}
