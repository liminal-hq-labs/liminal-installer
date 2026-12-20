// The Overview's Targets table as the target editor: catalogue-driven selects, outputs, components, order and a Build button.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Every list and rule is the backend's (D159, D160). The table draws them and sends each edit as one undoable command.

import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { useBuild, useProject, useStudio, useTargets } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { targetStatus } from '../../lib/format';
import { formatBytes } from '../../lib/media';
import { runtimeName } from '../../lib/runtimeWording';
import type { BuildStatus, TargetLanding, TargetView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './TargetsEditor.module.css';

const STATUS_LABEL = {
	ok: 'project.status.ok',
	warning: 'project.status.warning',
	error: 'project.status.error',
} as const;
const PILL = { ok: ui.pillOk, warning: ui.pillWarning, error: ui.pillError } as const;

/** The id of a target's row, for the Build panel's links and for focus after a move. */
export const targetRowId = (fullId: string) =>
	`target-row-${fullId.replace(/[^A-Za-z0-9_-]/g, '_')}`;

/** What the newest build that reached `target` said, when it did not succeed. */
function lastFailure(recent: BuildStatus[], target: string) {
	for (const build of recent) {
		const result = build.results.find((r) => r.target === target);
		if (!result) continue;
		if (result.state === 'done') return null;
		if (result.state === 'failed' || result.state === 'refused') return result;
	}
	return null;
}

export function TargetsEditor() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const problems = useProject((s) => s.problems);
	const views = useTargets((s) => s.views);
	const loaded = useTargets((s) => s.loaded);
	const catalogue = useTargets((s) => s.catalogue);
	const outputs = useTargets((s) => s.outputs);
	const landing = useTargets((s) => s.landing);
	const runtimes = useTargets((s) => s.runtimes);
	const loadError = useTargets((s) => s.error);
	const recent = useBuild((s) => s.recent);
	const building = useBuild((s) => s.planning || s.status?.state === 'running');
	const [choosing, setChoosing] = useState<string | null>(null);
	const [toAdd, setToAdd] = useState('');
	const focusNext = useRef<string | null>(null);

	// The summary is read again after every change from any source, and so is the table.
	useEffect(() => {
		void studio.targets.load();
	}, [studio, summary]);

	useEffect(() => {
		if (focusNext.current) {
			const row = document.getElementById(targetRowId(focusNext.current));
			focusNext.current = null;
			row?.focus();
		}
	}, [views]);

	const pick = toAdd || catalogue[0]?.id || '';
	const edit = (work: () => Promise<unknown>) => void studio.run(work);

	const move = (view: TargetView, to: number) => {
		if (to < 0 || to >= views.length) return;
		focusNext.current = view.full_id;
		edit(() =>
			studio.targets.move(view.full_id, to, t('targets.history.move', { target: view.full_id })),
		);
	};

	const remove = async (view: TargetView) => {
		const answer = await studio.ask({
			kind: 'confirm',
			title: t('targets.remove.title'),
			message: t('targets.remove.message', { target: view.full_id }),
			detail: t('targets.remove.detail'),
			buttons: [
				{ id: 'remove', label: t('targets.remove'), danger: true },
				{ id: 'cancel', label: t('common.cancel') },
			],
		});
		if (answer !== 'remove') return;
		edit(() =>
			studio.targets.remove(view.full_id, t('targets.history.remove', { target: view.full_id })),
		);
	};

	const onRowKey = (view: TargetView, index: number) => (e: KeyboardEvent) => {
		if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
		e.preventDefault();
		move(view, index + (e.key === 'ArrowUp' ? -1 : 1));
	};

	const addTarget = () => {
		const kind = catalogue.find((c) => c.id === pick);
		if (!kind) return;
		const renderer = kind.renderers[0] ?? '';
		const theme = summary.themes.find((th) => th.renderers.includes(renderer))?.id;
		edit(() =>
			studio.targets.add(
				{ id: kind.id, renderer, outputs: [], ...(theme ? { theme } : {}) },
				t('targets.history.add', { target: `${kind.id}:${renderer}` }),
			),
		);
	};

	return (
		<section className={ui.card} aria-labelledby="targets-h">
			<div className={styles.head}>
				<h2 id="targets-h">{t('project.targets')}</h2>
				<div className={styles.headActions}>
					<button
						type="button"
						className={cx(ui.btn, ui.small)}
						disabled={views.length === 0 || building}
						onClick={() => void studio.builds.request(null, views[0]?.full_id)}
					>
						{t('targets.buildAll')}
					</button>
				</div>
			</div>
			<p className={cx(text.dim, text.small, styles.help)}>{t('targets.help')}</p>
			{loadError ? <p className={text.err}>{loadError}</p> : null}
			{!loaded ? (
				<p className={text.muted}>{t('targets.loading')}</p>
			) : views.length === 0 ? (
				<p className={text.muted}>{t('targets.empty')}</p>
			) : (
				<div className={styles.wrap}>
					<table className={styles.table}>
						<thead>
							<tr>
								{(
									[
										'project.col.target',
										'project.col.renderer',
										'runtime.col.runtime',
										'project.col.theme',
										'project.col.outputs',
										'project.col.components',
										'project.col.status',
										'targets.col.actions',
									] as const
								).map((c) => (
									<th key={c} scope="col">
										{t(c)}
									</th>
								))}
							</tr>
						</thead>
						<tbody>
							{views.map((view, index) => (
								<TargetRow
									key={view.full_id}
									view={view}
									index={index}
									last={index === views.length - 1}
									catalogueIds={catalogue.map((c) => c.id)}
									renderers={catalogue.find((c) => c.id === view.target.id)?.renderers ?? []}
									placeholder={catalogue.find((c) => c.id === view.target.id)?.verified === false}
									themes={summary.themes}
									components={summary.components}
									outputSpecs={outputs[view.full_id] ?? []}
									landing={landing[view.full_id]}
									runtime={runtimes[view.full_id]}
									status={targetStatus(problems, view.full_id)}
									failure={lastFailure(recent, view.full_id)}
									choosing={choosing === view.full_id}
									busy={building}
									onChoose={() => setChoosing(choosing === view.full_id ? null : view.full_id)}
									onKeyDown={onRowKey(view, index)}
									onMove={(to) => move(view, to)}
									onRemove={() => void remove(view)}
									onEdit={edit}
								/>
							))}
						</tbody>
					</table>
				</div>
			)}
			<datalist id="target-ids">
				{catalogue.map((c) => (
					<option key={c.id} value={c.id} />
				))}
			</datalist>
			<div className={styles.add}>
				<label htmlFor="target-add-pick" className={text.small}>
					{t('targets.add.title')}
				</label>
				<select
					id="target-add-pick"
					aria-label={t('targets.add.pick')}
					value={pick}
					onChange={(e) => setToAdd(e.target.value)}
				>
					{catalogue.map((c) => (
						<option key={c.id} value={c.id}>
							{c.verified ? c.id : t('targets.add.placeholder', { id: c.id })}
						</option>
					))}
				</select>
				<button type="button" className={ui.btn} disabled={!pick} onClick={addTarget}>
					{t('targets.add.button')}
				</button>
			</div>
		</section>
	);
}

interface RowProps {
	view: TargetView;
	index: number;
	last: boolean;
	catalogueIds: string[];
	renderers: string[];
	placeholder: boolean;
	themes: { id: string; name: string; renderers: string[] }[];
	components: { id: string; name: string; required: boolean }[];
	outputSpecs: {
		name: string;
		description: string;
		built: boolean;
		tools: { name: string; present: boolean }[];
	}[];
	landing: TargetLanding | undefined;
	/** The option the target has chosen; null for a renderer with none, undefined while unread. */
	runtime: string | null | undefined;
	status: 'ok' | 'warning' | 'error';
	failure: ReturnType<typeof lastFailure>;
	choosing: boolean;
	busy: boolean;
	onChoose(): void;
	onKeyDown(e: KeyboardEvent): void;
	onMove(to: number): void;
	onRemove(): void;
	onEdit(work: () => Promise<unknown>): void;
}

function TargetRow(p: RowProps) {
	const studio = useStudio();
	const { view } = p;
	const id = view.full_id;
	const target = view.target;
	const renderers = p.renderers.includes(target.renderer)
		? p.renderers
		: [target.renderer, ...p.renderers];
	const themes = p.themes.filter((th) => th.renderers.includes(target.renderer));
	const theme = target.theme ?? '';
	const themeKnown = theme === '' || themes.some((th) => th.id === theme);

	const update = (
		patch: Parameters<typeof studio.targets.update>[1],
		part: 'renderer' | 'theme' | 'outputs',
	) => {
		const label = {
			renderer: t('targets.history.renderer', { target: id }),
			theme: t('targets.history.theme', { target: id }),
			outputs: t('targets.history.outputs', { target: id }),
		}[part];
		p.onEdit(() => studio.targets.update(id, patch, label));
	};

	const commitId = (value: string) => {
		const next = value.trim();
		if (next === '' || next === target.id) return;
		p.onEdit(() =>
			studio.targets.rename(id, next, t('targets.history.rename', { target: id, to: next })),
		);
	};

	const toggleComponent = (component: string, on: boolean) => {
		const next = p.components
			.map((c) => c.id)
			.filter((c) => (c === component ? on : view.components.includes(c)));
		p.onEdit(() =>
			studio.targets.setComponents(id, next, t('targets.history.components', { target: id })),
		);
	};

	const toggleOutput = (name: string, on: boolean) => {
		const ticked = new Set(target.outputs);
		if (on) ticked.add(name);
		else ticked.delete(name);
		update({ outputs: p.outputSpecs.map((o) => o.name).filter((o) => ticked.has(o)) }, 'outputs');
	};

	return (
		<>
			<tr
				id={targetRowId(id)}
				className={styles.row}
				tabIndex={-1}
				data-target={id}
				onKeyDown={p.onKeyDown}
			>
				<td className={styles.idCell}>
					<input
						type="text"
						list="target-ids"
						key={`${id}-id`}
						defaultValue={target.id}
						aria-label={t('targets.id.label', { target: id })}
						onBlur={(e) => commitId(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === 'Enter') commitId((e.target as HTMLInputElement).value);
						}}
					/>
					{!view.known ? (
						<span className={cx(text.err, text.small, styles.unknown)}>
							{t('targets.id.unknown')}
						</span>
					) : p.placeholder ? (
						<span className={cx(text.dim, text.small, styles.unknown)}>
							{t('targets.id.placeholder')}
						</span>
					) : null}
				</td>
				<td>
					<select
						aria-label={t('targets.renderer.label', { target: id })}
						value={target.renderer}
						onChange={(e) => update({ renderer: e.target.value }, 'renderer')}
					>
						{renderers.map((r) => (
							<option key={r} value={r}>
								{r}
							</option>
						))}
					</select>
				</td>
				<td>
					{p.runtime === undefined ? null : (
						<button
							type="button"
							className={ui.linklike}
							aria-label={t('runtime.link.label', {
								target: id,
								name: runtimeName(p.runtime, target.renderer),
							})}
							onClick={() => {
								studio.runtime.show(id);
								studio.go('runtime');
							}}
						>
							{runtimeName(p.runtime, target.renderer)}
						</button>
					)}
				</td>
				<td>
					<select
						aria-label={t('targets.theme.label', { target: id })}
						value={theme}
						onChange={(e) => update({ theme: e.target.value }, 'theme')}
					>
						<option value="">{t('targets.theme.default')}</option>
						{!themeKnown ? <option value={theme}>{theme}</option> : null}
						{themes.map((th) => (
							<option key={th.id} value={th.id}>
								{th.name}
							</option>
						))}
					</select>
				</td>
				<td>
					<fieldset className={styles.outputs}>
						<legend>{t('targets.outputs.label', { target: id })}</legend>
						{p.outputSpecs.map((o) => {
							return (
								<label key={o.name} className={styles.output}>
									<input
										type="checkbox"
										checked={target.outputs.includes(o.name)}
										onChange={(e) => toggleOutput(o.name, e.target.checked)}
									/>
									<span>
										<span className={text.mono}>{o.name}</span>
										<small>
											{o.description}
											{o.tools.length > 0
												? ` · ${o.tools
														.map((tool) =>
															tool.present
																? t('targets.outputs.needs', { tool: tool.name })
																: t('targets.outputs.missing', { tool: tool.name }),
														)
														.join(', ')}`
												: ''}
											{!o.built ? ` · ${t('targets.outputs.inputsOnly')}` : ''}
										</small>
									</span>
								</label>
							);
						})}
						{target.outputs.length === 0 ? (
							<small className={text.dim}>{t('targets.outputs.default')}</small>
						) : null}
					</fieldset>
				</td>
				<td>
					<div>
						{t('targets.components.summary', {
							count: view.components.length,
							total: p.components.length,
						})}{' '}
						<button
							type="button"
							className={cx(ui.btn, ui.small, ui.ghost)}
							aria-expanded={p.choosing}
							aria-controls={`${targetRowId(id)}-components`}
							onClick={p.onChoose}
						>
							{p.choosing ? t('targets.components.done') : t('targets.components.choose')}
						</button>
					</div>
					{p.landing ? (
						<small className={text.dim}>
							{t('targets.landing', {
								files: p.landing.rows.length,
								bytes: formatBytes(p.landing.bytes),
								missing: p.landing.missing,
							})}
						</small>
					) : null}
				</td>
				<td>
					<span className={cx(ui.pill, PILL[p.status])}>{t(STATUS_LABEL[p.status])}</span>
					{p.failure ? (
						<small className={cx(text.err, styles.lastBuild)}>
							{t(
								p.failure.state === 'refused'
									? 'targets.lastBuild.refused'
									: 'targets.lastBuild.failed',
								{
									message:
										p.failure.message ?? p.failure.causes[0]?.message ?? t('build.state.failed'),
								},
							)}
						</small>
					) : null}
				</td>
				<td>
					<div className={styles.actions}>
						<button
							type="button"
							className={cx(ui.btn, ui.small, ui.primary)}
							aria-label={t('targets.build.label', { target: id })}
							disabled={p.busy}
							onClick={() => void studio.builds.request(id)}
						>
							{t('targets.build')}
						</button>
						<button
							type="button"
							className={cx(ui.btn, ui.small)}
							aria-label={t('targets.moveUp.label', { target: id })}
							disabled={p.index === 0}
							onClick={() => p.onMove(p.index - 1)}
						>
							{t('targets.moveUp')}
						</button>
						<button
							type="button"
							className={cx(ui.btn, ui.small)}
							aria-label={t('targets.moveDown.label', { target: id })}
							disabled={p.last}
							onClick={() => p.onMove(p.index + 1)}
						>
							{t('targets.moveDown')}
						</button>
						<button
							type="button"
							className={cx(ui.btn, ui.small, ui.danger)}
							aria-label={t('targets.remove.label', { target: id })}
							onClick={p.onRemove}
						>
							{t('targets.remove')}
						</button>
					</div>
				</td>
			</tr>
			{p.choosing ? (
				<tr className={styles.listRow} id={`${targetRowId(id)}-components`}>
					<td colSpan={8}>
						<ul
							className={styles.checklist}
							aria-label={t('targets.components.list', { target: id })}
						>
							{p.components.map((c) => (
								<li key={c.id}>
									<label>
										<input
											type="checkbox"
											checked={view.components.includes(c.id)}
											onChange={(e) => toggleComponent(c.id, e.target.checked)}
										/>
										<span>
											{c.name} <span className={cx(text.dim, text.mono)}>{c.id}</span>
											{c.required ? (
												<span className={text.dim}>{` · ${t('targets.components.required')}`}</span>
											) : null}
										</span>
									</label>
								</li>
							))}
						</ul>
					</td>
				</tr>
			) : null}
		</>
	);
}
