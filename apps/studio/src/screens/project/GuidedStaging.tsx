// The Overview's guided step: the files a project needs and cannot find yet, each with the way to point at it, and a place
// to drop several at once. The rows, and what each one accepts, come from the backend's `list_unstaged`; nothing about a rule is
// decided here.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useCallback, useEffect, useRef, useState } from 'react';
import { useProject, usePreview, useStudio } from '../../app/StudioContext';
import { t, tn } from '../../i18n/messages';
import { errorMessage, type Api } from '../../lib/api';
import type { GitNote, UnstagedRow } from '../../lib/types';
import { DropZone } from '../../staging/DropZone';
import { StagePicker } from '../../staging/StagePicker';
import { MessageText } from '../../ui/MessageText';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import { baseName, matchDrop } from './guidedMatch';
import styles from './GuidedStaging.module.css';

const POLL_MS = 100;
const rowKey = (row: UnstagedRow) => `${row.component}|${row.rule}|${row.target}`;

/** Copies the files for one row and waits for the copy; the notes it left (a rule that followed a file name, warnings). */
async function stageRow(
	api: Api,
	row: UnstagedRow,
	paths: string[],
	progress: (item: string) => void,
): Promise<string[]> {
	const label = t('history.componentStage', { name: row.component_name });
	const started = await api.stageFiles(row.component, row.rule, row.target, paths, label);
	const notes = [...started.warnings];
	if (started.rule_change)
		notes.push(
			t('guided.ruleChanged', {
				before: started.rule_change.from_before,
				after: started.rule_change.from_after,
			}),
		);
	for (;;) {
		const status = await api.stageStatus(started.job);
		if (status.state === 'running') {
			progress(status.item || row.source);
			await new Promise((resolve) => setTimeout(resolve, POLL_MS));
			continue;
		}
		if (status.state !== 'done') throw new Error(status.error ?? t('guided.drop.failed'));
		return notes;
	}
}

/** Marks where the source goes in a row's sentence, so the source can be drawn as code whatever the word order. */
const SOURCE_AT = '\u0001';
const list = (items: string[]) => items.join(', ');

export function GuidedStaging() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary);
	const problems = useProject((s) => s.problems);
	const previewTarget = usePreview((s) => s.previewTarget);
	const [rows, setRows] = useState<UnstagedRow[] | null>(null);
	const [git, setGit] = useState<GitNote | null>(null);
	const [copying, setCopying] = useState<string | null>(null);
	const [notes, setNotes] = useState<string[]>([]);
	/** Set once something was staged on this visit, so the card can say it is done and then leave on the next one. */
	const [stagedHere, setStagedHere] = useState(false);
	const live = useRef(true);
	const reads = useRef(0);

	useEffect(() => {
		live.current = true;
		return () => {
			live.current = false;
		};
	}, []);

	const reload = useCallback(async () => {
		const mine = ++reads.current;
		try {
			const [unstaged, staged] = await Promise.all([
				studio.api.listUnstaged(),
				studio.api.listStaged().catch(() => null),
			]);
			if (!live.current || mine !== reads.current) return;
			setRows(unstaged);
			setGit(staged?.git_note ?? null);
		} catch {
			if (live.current && mine === reads.current) setRows([]);
		}
	}, [studio]);

	// Read on arrival and again after any change to the checks, an undo or an edit from elsewhere included.
	useEffect(() => {
		void reload();
	}, [reload, problems]);

	const stage = async (drops: { row: UnstagedRow; paths: string[] }[]) => {
		const lines: string[] = [];
		try {
			for (const { row, paths } of drops)
				lines.push(
					...(await stageRow(studio.api, row, paths, (item) => live.current && setCopying(item))),
				);
		} finally {
			if (live.current) setCopying(null);
			// The checks follow the files, so the Overview's count falls as the rows are filled.
			studio.project.setState({ problems: await studio.api.checkProject() });
			await reload();
			if (live.current) setStagedHere(true);
		}
		return lines;
	};

	const picked = (row: UnstagedRow, paths: string[]) =>
		void studio.run(async () => {
			try {
				setNotes(await stage([{ row, paths }]));
			} catch (e) {
				setNotes([errorMessage(e)]);
				throw e;
			}
		});

	const split = (row: UnstagedRow) =>
		void studio.run(async () => {
			await studio.components.splitForTarget(row.component, row.target);
			studio.project.setState({ problems: await studio.api.checkProject() });
			await reload();
		});

	const dropped = (paths: string[]) =>
		void studio.run(async () => {
			if (rows === null) return;
			const found = matchDrop(rows, paths);
			const lines: string[] = [];
			try {
				const filled = new Set(found.matched.map((m) => rowKey(m.row)));
				const count = found.matched.reduce((n, m) => n + m.paths.length, 0);
				const wrote = await stage(found.matched);
				if (count > 0)
					lines.push(
						tn('guided.drop.staged', count, {
							sources: list(found.matched.map((m) => m.row.source)),
						}),
					);
				lines.push(...wrote);
				const left = rows.filter((row) => !filled.has(rowKey(row)));
				if (left.length > 0 && count > 0)
					lines.push(t('guided.drop.asks', { sources: list(left.map((row) => row.source)) }));
				if (found.ambiguous.length > 0)
					lines.push(t('guided.drop.ambiguous', { names: list(found.ambiguous.map(baseName)) }));
				if (found.unmatched.length > 0)
					lines.push(t('guided.drop.unmatched', { names: list(found.unmatched.map(baseName)) }));
				if (count === 0 && lines.length === 0)
					lines.push(t('guided.drop.unmatched', { names: list(paths.map(baseName)) }));
				setNotes(lines);
			} catch (e) {
				setNotes([...lines, errorMessage(e)]);
				throw e;
			}
		});

	const dryRun = () =>
		void studio.run(async () => {
			await studio.runPreview(previewTarget);
			studio.go('preview');
		});

	if (rows === null) return null;
	const finished = rows.length === 0 && stagedHere;
	if (rows.length === 0 && !finished) return null;
	const busy = copying !== null;

	const gitNote = git ? (
		<p className={cx(text.small, styles.warn)} role="note">
			<MessageText message={git.message} />
		</p>
	) : null;
	const status =
		copying !== null || notes.length > 0 ? (
			<div className={cx(text.small, text.muted, styles.status)} aria-live="polite">
				{copying !== null ? <span>{t('guided.copying', { path: copying })}</span> : null}
				{notes.map((line, i) => (
					<span key={i}>{line}</span>
				))}
			</div>
		) : null;

	if (finished)
		return (
			<section className={ui.card} aria-labelledby="guided-h" data-testid="guided-staging">
				<div className={styles.body}>
					<h2 id="guided-h">{t('guided.done.title')}</h2>
					<p className={text.muted}>{t('guided.done.help')}</p>
					{status}
					{gitNote}
					<div className={styles.actions}>
						<button
							type="button"
							className={cx(ui.btn, ui.primary)}
							onClick={() => void studio.builds.request(null, summary?.targets[0]?.full_id)}
						>
							{t('guided.build')}
						</button>
						<button type="button" className={ui.btn} onClick={dryRun}>
							{t('guided.dryRun')}
						</button>
					</div>
				</div>
			</section>
		);

	return (
		<section className={ui.card} aria-labelledby="guided-h" data-testid="guided-staging">
			<DropZone disabled={busy} label={t('guided.dropLabel')} onDropped={dropped}>
				<div className={styles.body}>
					<h2 id="guided-h">{t('guided.title')}</h2>
					<p className={cx(text.small, text.muted)}>{t('guided.help')}</p>
					<p className={cx(text.small, text.muted)}>{t('guided.pickAny')}</p>
					<ul className={styles.rows}>
						{rows.map((row) => {
							const [before, after = ''] = t('guided.needs', {
								component: row.component_name,
								target: row.target,
								source: SOURCE_AT,
							}).split(SOURCE_AT);
							return (
								<li
									key={rowKey(row)}
									className={styles.row}
									data-testid={`guided-row-${row.target}-${row.rule}`}
								>
									<span className={styles.need}>
										{before}
										<code className={text.mono}>{row.source}</code>
										{after}
										{row.shared_with.length > 0 ? (
											<span
												className={cx(text.small, text.dim, styles.shared)}
												data-testid={`guided-shared-${row.target}-${row.rule}`}
											>
												{t('guided.shared', { targets: list(row.shared_with) })}
											</span>
										) : null}
									</span>
									<span className={styles.actions}>
										{row.shared_with.length > 0 ? (
											<button
												type="button"
												className={cx(ui.btn, ui.small)}
												disabled={busy}
												aria-label={t('guided.splitFor', {
													component: row.component_name,
													target: row.target,
												})}
												onClick={() => split(row)}
											>
												{t('guided.split')}
											</button>
										) : null}
										<StagePicker
											kind={row.pick}
											rule={row.source}
											disabled={busy}
											onPicked={(paths) => picked(row, paths)}
										/>
									</span>
								</li>
							);
						})}
					</ul>
					<p className={cx(text.small, text.dim)}>{t('guided.dropHint')}</p>
					{status}
					{gitNote}
				</div>
			</DropZone>
		</section>
	);
}
