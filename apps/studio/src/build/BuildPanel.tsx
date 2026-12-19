// The Build panel: what a build needs, how it is going, and what it wrote.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The window is a view over the backend's build job (D157, D170): the plan names the errors, the missing runtimes
// and the version rule, the job reports its stages, and the result lists the files. Nothing here decides any of it.

import { useEffect, useRef, useState } from 'react';
import { useBuild, useStudio } from '../app/StudioContext';
import { t, tn } from '../i18n/messages';
import { openPreferences } from '../preferences/openPreferences';
import { formatBytes } from '../lib/media';
import type { BuildCause, BuildState, Phase, TargetBuild } from '../lib/types';
import { runtimeFor } from '../preview/useRealRender';
import { targetRowId } from '../screens/project/TargetsEditor';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './BuildPanel.module.css';

const PHASES: readonly Phase[] = ['check', 'compile', 'pack', 'runtime', 'write', 'package'];
const PHASE_LABEL = {
	check: 'build.phase.check',
	compile: 'build.phase.compile',
	pack: 'build.phase.pack',
	runtime: 'build.phase.runtime',
	write: 'build.phase.write',
	package: 'build.phase.package',
} as const;
const STATE_LABEL = {
	pending: 'build.state.pending',
	running: 'build.state.running',
	done: 'build.state.done',
	failed: 'build.state.failed',
	cancelled: 'build.state.cancelled',
	refused: 'build.state.refused',
} as const;
const STATE_PILL: Record<BuildState, string | undefined> = {
	pending: ui.pill,
	running: ui.pill,
	done: ui.pillOk,
	failed: ui.pillError,
	cancelled: ui.pillWarning,
	refused: ui.pillWarning,
};

/** How often the log region is allowed to change, so a screen reader is not read every line. */
export const LOG_THROTTLE_MS = 1000;

/** `value`, but changing at most once in `ms`; the last value always arrives. */
function useThrottled<T>(value: T, ms: number): T {
	const [shown, setShown] = useState(value);
	const latest = useRef(value);
	const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
	latest.current = value;
	useEffect(() => {
		// Nothing to wait for when what is shown is already the latest.
		if (timer.current !== null || value === shown) return;
		timer.current = setTimeout(() => {
			timer.current = null;
			setShown(latest.current);
		}, ms);
	}, [value, shown, ms]);
	useEffect(
		() => () => {
			if (timer.current !== null) clearTimeout(timer.current);
			timer.current = null;
		},
		[],
	);
	return shown;
}

const basename = (path: string) => path.split(/[\\/]/).pop() ?? path;

export function BuildPanel() {
	const studio = useStudio();
	const open = useBuild((s) => s.open);
	const planning = useBuild((s) => s.planning);
	const asking = useBuild((s) => s.asking);
	const pending = useBuild((s) => s.pending);
	const status = useBuild((s) => s.status);
	const error = useBuild((s) => s.error);
	const root = useRef<HTMLElement>(null);

	// Opening the panel moves focus to it, so a keyboard user lands on what Build started.
	useEffect(() => {
		if (open) root.current?.focus({ preventScroll: false });
		if (open) root.current?.scrollIntoView?.({ block: 'start' });
	}, [open]);

	if (!open) return null;
	const target = pending?.plan.target ?? asking?.target ?? status?.current ?? '';
	const all = status ? status.kind === 'build_all' : (asking?.target ?? pending?.target) === null;
	const title = all
		? t('build.titleAll')
		: target
			? t('build.titleFor', { target })
			: t('build.title');

	return (
		<section
			ref={root}
			id="build-panel"
			className={cx(ui.card, styles.panel)}
			tabIndex={-1}
			aria-labelledby="build-h"
			data-testid="build-panel"
		>
			<div className={styles.head}>
				<div>
					<h2 id="build-h">{title}</h2>
					{status ? (
						<p className={cx(text.muted, text.small, styles.sub)}>
							{t('build.version', { version: status.version })}
						</p>
					) : pending?.plan.version ? (
						<p className={cx(text.muted, text.small, styles.sub)}>
							{t('build.version', { version: pending.plan.version })}
						</p>
					) : null}
				</div>
				<button
					type="button"
					className={cx(ui.btn, ui.small)}
					onClick={() => studio.builds.close()}
				>
					{t('build.close')}
				</button>
			</div>
			{error ? (
				<p role="alert" className={text.err}>
					{error}
				</p>
			) : null}
			{planning && !status ? <p className={text.muted}>{t('build.planning')}</p> : null}
			{pending && !status ? <Pending /> : null}
			{status ? <Running /> : null}
		</section>
	);
}

/** Shows the row a cause is about: the target's row on the Overview, or the flow's screen. */
function useShowCause(fallback: string) {
	const studio = useStudio();
	return (cause: BuildCause) => {
		const at = cause.at;
		if (at?.flow) {
			studio.project.setState({ flowId: at.flow, flow: null });
			studio.go('flow');
			return;
		}
		const views = studio.targets.store.getState().views;
		const named = at?.target
			? views.find((v) => v.full_id === at.target || v.target.id === at.target)?.full_id
			: undefined;
		const row = document.getElementById(targetRowId(named ?? fallback));
		row?.scrollIntoView?.({ block: 'center' });
		row?.focus();
	};
}

function Causes({ causes, fallback }: { causes: BuildCause[]; fallback: string }) {
	const show = useShowCause(fallback);
	return (
		<ul className={styles.causes} aria-label={t('build.causes')}>
			{causes.map((c, i) => (
				<li key={i} className={styles.cause}>
					<span className={ui.error}>{c.message}</span>
					{c.at ? (
						<span className={cx(text.mono, text.dim, text.small)}>
							{[c.at.component, c.at.rule, c.at.output, c.at.step, c.at.layout]
								.filter(Boolean)
								.join(' · ')}
						</span>
					) : null}
					<button type="button" className={cx(ui.linklike, text.small)} onClick={() => show(c)}>
						{t('build.cause.show')}
					</button>
				</li>
			))}
		</ul>
	);
}

/** A build that cannot start yet: errors to fix, a runtime to name, or a version to type. */
function Pending() {
	const studio = useStudio();
	const pending = useBuild((s) => s.pending)!;
	const version = useBuild((s) => s.version);
	const saveVersion = useBuild((s) => s.saveVersion);
	const runtimeError = useBuild((s) => s.runtimeError);
	const { plan } = pending;
	const all = pending.target === null;
	const missing = plan.runtimes.filter((r) => r.required && !r.found);
	const blocked = !all && plan.blocking.length > 0;
	return (
		<>
			{blocked ? (
				<div className={styles.block}>
					<h3>{t('build.refused.title')}</h3>
					<p className={cx(text.muted, text.small)}>
						{plan.blocking.length > 0
							? tn('build.refused.count', plan.blocking.length)
							: t('build.refused.none')}
					</p>
					<Causes causes={plan.blocking} fallback={plan.target} />
				</div>
			) : null}
			{!all && missing.length > 0 ? (
				<div className={styles.block}>
					<h3>{t('build.runtime.title')}</h3>
					<p className={cx(text.muted, text.small)}>{t('build.runtime.intro')}</p>
					{missing.map((r) => (
						<div key={r.kind} className={styles.runtime}>
							<strong>{r.label}</strong>
							{r.message ? <span className={cx(text.muted, text.small)}>{r.message}</span> : null}
							<div className={styles.actions}>
								<button
									type="button"
									className={ui.btn}
									onClick={() => void studio.builds.chooseRuntime(r.kind)}
								>
									{t('build.runtime.choose')}
								</button>
								<button
									type="button"
									className={ui.btn}
									onClick={() => void openPreferences('runtimes')}
								>
									{t('runtime.openSettings')}
								</button>
							</div>
							{runtimeError?.kind === r.kind ? (
								<span role="alert" className={text.err}>
									{t('build.runtime.failed', { message: runtimeError.message })}
								</span>
							) : null}
						</div>
					))}
				</div>
			) : null}
			{plan.needs_version ? (
				<div className={styles.block}>
					<h3>{t('build.version.title')}</h3>
					<div className={styles.version}>
						<label className={ui.field}>
							<span>{t('build.version.label')}</span>
							<input
								type="text"
								value={version}
								onChange={(e) => studio.builds.setVersion(e.target.value)}
								onKeyDown={(e) => {
									if (e.key === 'Enter') void studio.builds.confirmVersion();
								}}
							/>
						</label>
						<label className={ui.check}>
							<input
								type="checkbox"
								checked={saveVersion}
								onChange={(e) => studio.builds.setSaveVersion(e.target.checked)}
							/>
							<span>{t('build.version.save')}</span>
						</label>
						<div className={styles.actions}>
							<button
								type="button"
								className={cx(ui.btn, ui.primary)}
								disabled={version.trim() === ''}
								onClick={() => void studio.builds.confirmVersion()}
							>
								{t('build.version.go')}
							</button>
						</div>
					</div>
				</div>
			) : null}
		</>
	);
}

/** A build on its way or finished: stages, progress, log and what each target wrote. */
function Running() {
	const studio = useStudio();
	const status = useBuild((s) => s.status)!;
	const cancelling = useBuild((s) => s.cancelling);
	const revealError = useBuild((s) => s.revealError);
	const running = status.state === 'running' || status.state === 'pending';
	const log = useThrottled(status.log.join('\n'), LOG_THROTTLE_MS);
	const at = status.phase ? PHASES.indexOf(status.phase) : -1;
	return (
		<>
			<div className={styles.block}>
				<div className={styles.actions}>
					<span className={cx(ui.pill, STATE_PILL[status.state])}>
						{t(STATE_LABEL[status.state])}
					</span>
					{status.current && running ? <span className={text.mono}>{status.current}</span> : null}
					{running ? (
						<button
							type="button"
							className={ui.btn}
							disabled={cancelling}
							onClick={() => void studio.builds.cancel()}
						>
							{cancelling ? t('build.cancelling') : t('build.cancel')}
						</button>
					) : null}
				</div>
				{status.message ? <p role="status">{status.message}</p> : null}
			</div>
			{running ? (
				<div className={styles.block}>
					<h3 id="build-phases-h">{t('build.phases')}</h3>
					<ol className={styles.phases} aria-labelledby="build-phases-h">
						{PHASES.map((p, i) => (
							<li
								key={p}
								className={cx(styles.phase, i < at && styles.passed, i === at && styles.current)}
								aria-current={i === at ? 'step' : undefined}
							>
								{t(PHASE_LABEL[p])}
							</li>
						))}
					</ol>
					<div className={cx(styles.meter, styles.block)}>
						<progress
							aria-label={t('build.progress')}
							{...(status.total ? { value: status.done, max: status.total } : {})}
						/>
						<span className={cx(text.small, text.muted)}>
							{status.total
								? t('build.progress.bytes', {
										done: formatBytes(status.done),
										total: formatBytes(status.total),
									})
								: t('build.progress.done', { done: formatBytes(status.done) })}
						</span>
					</div>
					{status.item ? (
						<p className={cx(text.small, text.muted)}>
							{t('build.working', { item: status.item })}
						</p>
					) : null}
				</div>
			) : null}
			{log ? (
				<div className={styles.block}>
					<h3 id="build-log-h">{t('build.log')}</h3>
					<pre
						className={styles.log}
						role="log"
						aria-live="polite"
						aria-labelledby="build-log-h"
						tabIndex={0}
					>
						{log}
					</pre>
				</div>
			) : null}
			{revealError ? (
				<p role="alert" className={text.err}>
					{t('build.reveal.failed', { message: revealError })}
				</p>
			) : null}
			{status.results.map((r) => (
				<Result key={r.target} result={r} />
			))}
		</>
	);
}

function Result({ result }: { result: TargetBuild }) {
	const studio = useStudio();
	const report = result.report;
	const renderer = result.target.split(':')[1] ?? '';
	const retro = runtimeFor(renderer) !== null && result.state === 'done';
	const [copied, setCopied] = useState<string | null>(null);
	const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
	useEffect(
		() => () => {
			if (timer.current !== null) clearTimeout(timer.current);
		},
		[],
	);
	const copy = async (sha: string) => {
		try {
			await navigator.clipboard.writeText(sha);
			setCopied(sha);
			if (timer.current !== null) clearTimeout(timer.current);
			timer.current = setTimeout(() => setCopied(null), 1500);
		} catch {
			// Copying is a convenience; the hash stays on screen.
		}
	};
	const realRender = () =>
		void studio.run(async () => {
			studio.preview.setState({ previewTarget: result.target });
			await studio.runPreview(result.target);
			studio.go('preview');
		});
	return (
		<section className={styles.result} aria-label={result.target}>
			<h3>
				<span className={text.mono}>{result.target}</span>
				<span className={cx(ui.pill, STATE_PILL[result.state])}>
					{t(STATE_LABEL[result.state])}
				</span>
			</h3>
			{result.message ? <p className={cx(text.muted, text.small)}>{result.message}</p> : null}
			{result.causes.length > 0 ? <Causes causes={result.causes} fallback={result.target} /> : null}
			{report ? (
				<>
					<p className={cx(text.small, text.muted)}>
						{t('build.outDir')}: <code>{report.out_dir}</code>{' '}
						<button
							type="button"
							className={cx(ui.btn, ui.small)}
							onClick={() => void studio.builds.reveal(report.out_dir)}
						>
							{t('build.reveal.folder')}
						</button>
					</p>
					{report.artefacts.length === 0 ? (
						<p className={text.muted}>{t('build.result.noOutputs')}</p>
					) : (
						<table className={styles.outputs}>
							<thead>
								<tr>
									<th scope="col">{t('build.col.kind')}</th>
									<th scope="col">{t('build.col.file')}</th>
									<th scope="col" className={styles.num}>
										{t('build.col.size')}
									</th>
									<th scope="col">{t('build.col.sha')}</th>
									<th scope="col">{t('build.col.actions')}</th>
								</tr>
							</thead>
							<tbody>
								{report.artefacts.map((a) => {
									const file = a.path ? basename(a.path) : '';
									return (
										<tr key={`${a.kind}-${a.path ?? a.note ?? ''}`}>
											<td className={text.mono}>{a.kind}</td>
											<td>
												{a.path ? file : <span className={text.dim}>{t('build.notWritten')}</span>}
												{a.note ? (
													<small className={cx(text.dim, text.small)}> {a.note}</small>
												) : null}
											</td>
											<td className={styles.num}>
												{a.bytes !== undefined ? formatBytes(Number(a.bytes)) : ''}
											</td>
											<td>
												{a.sha256 ? (
													<span className={styles.sha} title={a.sha256}>
														{a.sha256.slice(0, 12)}…
													</span>
												) : null}
											</td>
											<td>
												<div className={styles.actions}>
													{a.sha256 ? (
														<button
															type="button"
															className={cx(ui.btn, ui.small)}
															aria-label={t('build.sha.copy.label', { file: file || a.kind })}
															onClick={() => void copy(a.sha256!)}
														>
															{copied === a.sha256 ? t('build.sha.copied') : t('build.sha.copy')}
														</button>
													) : null}
													{a.path ? (
														<button
															type="button"
															className={cx(ui.btn, ui.small)}
															aria-label={t('build.reveal.label', { file })}
															onClick={() => void studio.builds.reveal(a.path!)}
														>
															{t('build.reveal')}
														</button>
													) : null}
												</div>
											</td>
										</tr>
									);
								})}
							</tbody>
						</table>
					)}
					{report.warnings.length > 0 ? (
						<div className={styles.block}>
							<h3>{t('build.warnings')}</h3>
							<ul className={ui.plain}>
								{report.warnings.map((w, i) => (
									<li key={i} className={text.muted}>
										{w}
									</li>
								))}
							</ul>
						</div>
					) : null}
					{retro ? (
						<div className={styles.actions}>
							<button type="button" className={ui.btn} onClick={realRender}>
								{t('build.realRender')}
							</button>
						</div>
					) : null}
				</>
			) : null}
		</section>
	);
}
