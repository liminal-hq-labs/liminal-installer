// Files: the rules that say what is installed and where, what each matches for the chosen target and how to point it at files.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents, useStudio } from '../../app/StudioContext';
import { t, tn } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import type { PickKind, SourceKind, SourceMatches } from '../../lib/types';
import { DropZone } from '../../staging/DropZone';
import { StagePicker } from '../../staging/StagePicker';
import { MessageText } from '../../ui/MessageText';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import media from '../MediaScreen.module.css';
import { FieldInput } from './Field';
import { InstallTo } from './InstallTo';
import { Problems } from './Problems';
import { moved, problemsAt, replaced, without, type SectionProps } from './editing';

/** The kind of pick a source needs, from what the backend says it is. */
const PICK: Record<SourceKind, PickKind> = { file: 'file', pattern: 'files', tree: 'folder' };

const SHOWN = 6;

function Matches({ found }: { found: SourceMatches }) {
	if (found.problem)
		return (
			<p className={cx(text.small, text.err)} role="alert">
				<MessageText message={found.problem} />
			</p>
		);
	if (found.matches.length === 0)
		return <p className={cx(text.small, text.err)}>{t('components.files.nothing')}</p>;
	return (
		<ul className={styles.matches}>
			{found.matches.slice(0, SHOWN).map((m) => (
				<li key={m.path} className={cx(text.small, text.muted)}>
					<span className={text.mono}>{m.relative}</span>{' '}
					<span className={text.dim}>{t('components.size', { size: formatBytes(m.bytes) })}</span>
				</li>
			))}
			{found.matches.length > SHOWN ? (
				<li className={cx(text.small, text.dim)}>
					{tn('components.files.more', found.matches.length - SHOWN)}
				</li>
			) : null}
			<li className={cx(text.small, text.dim)}>
				{tn('components.files.total', found.matches.length, { size: formatBytes(found.bytes) })}
			</li>
		</ul>
	);
}

/** What a rule with `{target}` matches on each target the component applies to. */
function PerTarget({ rows }: { rows: SourceMatches[] }) {
	return (
		<div className={media.scroll}>
			<table className={media.table}>
				<caption className={cx(text.small, text.dim)}>{t('components.files.perTarget')}</caption>
				<thead>
					<tr>
						<th scope="col">{t('components.files.perTarget.target')}</th>
						<th scope="col">{t('components.files.perTarget.source')}</th>
						<th scope="col" className={media.num}>
							{t('components.files.perTarget.size')}
						</th>
					</tr>
				</thead>
				<tbody>
					{rows.map((r) => (
						<tr key={r.target}>
							<th scope="row" className={text.mono}>
								{r.target}
							</th>
							<td className={text.mono}>{r.pattern}</td>
							<td className={cx(media.num, r.matches.length === 0 && text.err)}>
								{r.matches.length === 0
									? t('components.files.notStaged')
									: t('components.size', { size: formatBytes(r.bytes) })}
							</td>
						</tr>
					))}
				</tbody>
			</table>
		</div>
	);
}

export function FilesSection({ view, disabled, commit }: SectionProps) {
	const studio = useStudio();
	const targets = useComponents((s) => s.targets);
	const matchTarget = useComponents((s) => s.matchTarget);
	const matches = useComponents((s) => s.matches);
	const perTarget = useComponents((s) => s.perTarget);
	const placeholders = useComponents((s) => s.placeholders);
	const stage = useComponents((s) => s.stage);
	const busy = useComponents((s) => s.busy);
	const staged = useComponents((s) => s.staged);
	const c = view.component;
	const files = c.files;
	const label = (i: number) => t('components.files.ruleN', { n: i + 1 });
	// The targets this component gets, as the backend lists them; the others have nothing of its files to show.
	const mine = targets.filter((x) => x.components.includes(c.id));
	const shown = mine.length > 0 ? mine : targets;
	const others = [
		...new Set(mine.filter((x) => x.full_id !== matchTarget).map((x) => x.target.id)),
	];
	const here = targets.find((x) => x.full_id === matchTarget)?.target.id ?? matchTarget;
	const sharing = others.filter((id) => id !== here);
	const origin = staged?.files.find((f) => f.origin)?.origin ?? '';
	const startIn = origin.includes('/') ? origin.slice(0, origin.lastIndexOf('/')) : undefined;
	const pointed = (rule: number, paths: string[]) =>
		void studio.run(() => studio.components.stageFiles(rule, paths));

	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby="comp-files-h">
			<div className={styles.sectionHead}>
				<h3 id="comp-files-h">{t('components.files.title')}</h3>
				<label className={styles.inlineField}>
					<span className={cx(text.small, text.muted)}>{t('components.files.showFor')}</span>
					<select
						className={media.input}
						value={matchTarget}
						onChange={(e) =>
							void studio.run(() => studio.components.setMatchTarget(e.target.value))
						}
					>
						{shown.map((x) => (
							<option key={x.full_id} value={x.full_id}>
								{x.full_id}
							</option>
						))}
					</select>
				</label>
			</div>
			<p className={cx(text.small, text.dim)}>{t('components.files.help')}</p>
			{sharing.length > 0 && matchTarget ? (
				<div className={ui.rowActions}>
					<p className={cx(text.small, text.muted)} data-testid="comp-shared">
						{t('components.files.shared', { targets: sharing.join(', ') })}
					</p>
					<button
						type="button"
						className={cx(ui.btn, ui.small)}
						disabled={disabled}
						onClick={() =>
							void studio.run(() => studio.components.splitForTarget(c.id, matchTarget))
						}
					>
						{t('components.files.split', { target: here })}
					</button>
				</div>
			) : null}
			{files.length === 0 ? <p className={text.muted}>{t('components.files.none')}</p> : null}
			<ol className={styles.rules}>
				{files.map((rule, i) => {
					const found = matches[rule.from];
					const rows = perTarget[rule.from];
					const rowProblems = problemsAt(view.problems, { rule: rule.from });
					const name = label(i);
					return (
						<li key={i} className={styles.rule} data-testid={`rule-${i}`}>
							<div className={styles.ruleHead}>
								<div className={styles.fieldBlock}>
									<span className={cx(text.small, text.muted)}>{t('components.files.source')}</span>
									<FieldInput
										id={`rule-${i}-from`}
										label={t('components.files.sourceOf', { what: name })}
										value={rule.from}
										mono
										disabled={disabled}
										onCommit={(from) =>
											commit(
												{ files: replaced(files, i, { ...rule, from }) },
												'history.componentSource',
											)
										}
									/>
								</div>
								<div className={styles.fieldBlock}>
									<span className={cx(text.small, text.muted)}>{t('components.files.to')}</span>
									<InstallTo
										id={`rule-${i}-to`}
										label={name}
										to={rule.to}
										placeholders={placeholders}
										disabled={disabled}
										onCommit={(to) =>
											commit(
												{ files: replaced(files, i, { ...rule, to }) },
												'history.componentDest',
											)
										}
									/>
								</div>
								<div className={styles.ruleActions}>
									<button
										type="button"
										className={cx(ui.btn, ui.small, ui.ghost)}
										disabled={disabled || i === 0}
										aria-label={t('components.files.moveUp', { what: name })}
										onClick={() =>
											commit({ files: moved(files, i, i - 1) }, 'history.componentRuleMove')
										}
									>
										{t('components.moveUp')}
									</button>
									<button
										type="button"
										className={cx(ui.btn, ui.small, ui.ghost)}
										disabled={disabled || i === files.length - 1}
										aria-label={t('components.files.moveDown', { what: name })}
										onClick={() =>
											commit({ files: moved(files, i, i + 1) }, 'history.componentRuleMove')
										}
									>
										{t('components.moveDown')}
									</button>
									<button
										type="button"
										className={cx(ui.btn, ui.small, ui.ghost)}
										disabled={disabled}
										aria-label={t('components.files.remove', { what: name })}
										onClick={() =>
											commit({ files: without(files, i) }, 'history.componentRuleRemove')
										}
									>
										{t('components.remove')}
									</button>
								</div>
							</div>
							{found ? <Matches found={found} /> : null}
							{rows && rows.length > 1 ? <PerTarget rows={rows} /> : null}
							<Problems problems={rowProblems} />
							{found ? (
								<DropZone
									disabled={disabled || busy}
									label={t('components.files.dropFor', { rule: rule.from })}
									onDropped={(paths) => pointed(i, paths)}
								>
									<StagePicker
										kind={PICK[found.kind]}
										rule={rule.from}
										startIn={startIn}
										disabled={disabled || busy}
										onPicked={(paths) => pointed(i, paths)}
									/>
									<span className={cx(text.small, text.dim)}>{t('components.files.drop')}</span>
									{stage && stage.running ? (
										<span className={cx(text.small, text.muted)} aria-live="polite">
											{t('components.stage.copying', { path: stage.item || rule.from })}
										</span>
									) : null}
								</DropZone>
							) : null}
						</li>
					);
				})}
			</ol>
			<div className={ui.rowActions}>
				<button
					type="button"
					className={ui.btn}
					disabled={disabled}
					onClick={() =>
						commit(
							{ files: [...files, { from: 'dist/{target}/*', to: '{install}/' }] },
							'history.componentRuleAdd',
						)
					}
				>
					{t('components.files.add')}
				</button>
			</div>
		</section>
	);
}
