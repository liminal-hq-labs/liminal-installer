// The Scripts screen's live view: the page the open script serves, what its last test run set and added, and what scripts add to the install tree.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState } from 'react';
import { usePreview, useProject, useScript, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { isStale } from '../../stores/script';
import { RailNote } from '../../ui/LiveRail';
import text from '../../ui/text.module.css';
import { useRailPage, useRailTree } from '../../ui/useRailData';
import { PagePicture } from './PagePicture';
import styles from './Rails.module.css';
import { pickTarget, TargetSelect } from './TargetSelect';

/** The lines the last test run printed for one hook. */
function HookLines({ hook, empty }: { hook: string; empty: string }) {
	const run = useScript((s) => s.testRun);
	const draft = useScript((s) => s.scriptDraft);
	const scriptTarget = useScript((s) => s.scriptTarget);
	const result = run?.report?.tests.find((x) => x.hook === hook);
	if (!result) return <RailNote>{empty}</RailNote>;
	return (
		<>
			<p className={text.small}>{result.summary}</p>
			{result.lines.length > 0 ? (
				<ul className={styles.list}>
					{result.lines.map((line, i) => (
						<li key={i} className={styles.added}>
							<code>{line}</code>
						</li>
					))}
				</ul>
			) : null}
			{isStale({ testRun: run, scriptDraft: draft, scriptTarget }) ? (
				<RailNote>{t('rail.script.stale')}</RailNote>
			) : null}
		</>
	);
}

export function ScriptRail() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const history = useProject((s) => s.history);
	const scriptPath = useScript((s) => s.scriptPath);
	const scriptTarget = useScript((s) => s.scriptTarget);
	const previewTarget = usePreview((s) => s.previewTarget);
	const [chosen, setChosen] = useState('');
	const target = pickTarget(summary.targets, chosen, scriptTarget, previewTarget);
	const info = summary.targets.find((x) => x.full_id === target);
	const page = useRailPage(
		studio.api,
		summary.flows,
		target,
		scriptPath
			? async () => {
					const served = await studio.api.getScriptStep(scriptPath);
					return served ? { flow: served.flow, step: served.step } : null;
				}
			: null,
		scriptPath,
		history,
	);
	const tree = useRailTree(studio.api, target, history);
	const run = useScript((s) => s.testRun);
	// What the last `detect` run set, so the page draws as it would with them.
	const detected = run?.report?.tests.find((x) => x.hook === 'detect')?.fields;
	if (!scriptPath) return <RailNote>{t('rail.script.none')}</RailNote>;
	if (!info) return <RailNote>{t('rail.noTargets')}</RailNote>;
	const added = (tree.data?.roots ?? []).flatMap((r) => r.entries.filter((e) => e.from_script));
	const registered = (tree.data?.registrations ?? []).filter((r) => r.from_script);
	return (
		<>
			<TargetSelect targets={summary.targets} value={target} onChange={setChosen} />
			<section className={styles.section} aria-label={t('rail.script.page')}>
				<h3>{t('rail.script.page')}</h3>
				{page.data ? (
					<>
						<PagePicture
							page={page}
							target={info}
							summary={summary}
							label={t('rail.script.pageLabel', { step: page.data.step.id })}
							state={detected}
						/>
						<RailNote>
							{t('rail.script.servedBy', { step: page.data.step.id, flow: page.data.flow })}
						</RailNote>
					</>
				) : page.error ? (
					<RailNote error>{page.error}</RailNote>
				) : (
					<RailNote>{page.loading ? t('rail.loading') : t('rail.script.noStep')}</RailNote>
				)}
			</section>
			<section className={styles.section} aria-label={t('rail.script.detect')}>
				<h3>{t('rail.script.detect')}</h3>
				<HookLines hook="detect" empty={t('rail.script.detectNone')} />
			</section>
			<section className={styles.section} aria-label={t('rail.script.commit')}>
				<h3>{t('rail.script.commit')}</h3>
				<HookLines hook="on_commit" empty={t('rail.script.commitNone')} />
			</section>
			<section className={styles.section} aria-label={t('rail.script.additions')}>
				<h3>{t('rail.script.additions')}</h3>
				{tree.error ? (
					<RailNote error>{tree.error}</RailNote>
				) : added.length + registered.length === 0 ? (
					<RailNote>{tree.loading ? t('rail.loading') : t('rail.script.additionsNone')}</RailNote>
				) : (
					<ul className={styles.list}>
						{added.map((e) => (
							<li key={e.path} className={styles.added}>
								<code>{e.path}</code>
							</li>
						))}
						{registered.map((r, i) => (
							<li key={`${r.kind}-${r.label}-${i}`} className={styles.added}>
								{r.label} <span className={text.dim}>{r.detail}</span>
							</li>
						))}
					</ul>
				)}
			</section>
		</>
	);
}
