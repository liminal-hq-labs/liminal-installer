// The Dry-run screen: the plan, the problems and each step's screen in order.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t, tn } from '../i18n/messages';
import { formatOp, screenshotSrc } from '../lib/format';
import { FullScreenBody, type FullScreenBodyProps } from '../preview/FullScreenBody';
import { PlaybackBar, RunStage } from '../preview/RunStage';
import { useRun } from '../preview/useRun';
import { useSidePicture } from '../preview/useWizard';
import { useEffect, useRef, useState } from 'react';
import {
	stepFor,
	TerminalPreview,
	TerminalViewSwitch,
	type TerminalView,
} from '../preview/TerminalPreview';
import { hasSchemes, lookFor, type Scheme } from '@liminal-hq/installer-renderer';
import { SchemeSwitch } from '../preview/SchemeSwitch';
import { CompiledPanel } from '../preview/CompiledPanel';
import { FidelityBadge } from '../preview/FidelityBadge';
import { RealRender } from '../preview/RealRender';
import { runtimeFor } from '../preview/useRealRender';
import { dryRunPanelId, dryRunTabId, DryRunTabs, type DryRunTab } from './dryrun/DryRunTabs';
import { InstallTree } from './dryrun/InstallTree';
import { useChromeState, usePreview, useProject, useStudio } from '../app/StudioContext';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './PreviewScreen.module.css';

type OverlayBody = Omit<FullScreenBodyProps, 'fullscreen' | 'onToggleFullscreen' | 'onClose'>;

/**
 * The browser tab's full-screen preview: the page itself is the only window, so the preview fills the
 * viewport and asks the browser to go full screen too. Escape closes it. The desktop shell opens a
 * window of its own instead.
 */
function FullscreenOverlay({ body, onClose }: { body: OverlayBody; onClose: () => void }) {
	const [native, setNative] = useState(false);
	useEffect(() => {
		const onKey = (e: KeyboardEvent) => {
			// Esc the terminal view took, as the installer's own key, is already handled.
			if (e.defaultPrevented) return;
			if (e.key === 'Escape' && (e.target as HTMLElement | null)?.tagName !== 'SELECT') onClose();
		};
		const onChange = () => setNative(document.fullscreenElement !== null);
		window.addEventListener('keydown', onKey);
		document.addEventListener('fullscreenchange', onChange);
		return () => {
			window.removeEventListener('keydown', onKey);
			document.removeEventListener('fullscreenchange', onChange);
			if (document.fullscreenElement) void document.exitFullscreen().catch(() => undefined);
		};
	}, [onClose]);
	return (
		<div className={styles.overlay} role="dialog" aria-label={t('preview.closeFullScreen')}>
			<FullScreenBody
				{...body}
				fullscreen={native}
				onToggleFullscreen={() => {
					if (document.fullscreenElement) void document.exitFullscreen().catch(() => undefined);
					else void document.documentElement.requestFullscreen?.().catch(() => undefined);
				}}
				onClose={onClose}
			/>
		</div>
	);
}

export function PreviewScreen() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const { settings } = useChromeState();
	const previewTarget = usePreview((s) => s.previewTarget);
	const pv = usePreview((s) => s.preview);
	const previewStep = usePreview((s) => s.previewStep);
	const targets = summary.targets;
	const shown = pv?.steps[previewStep];
	const view = usePreview((s) => s.previewView);
	const setView = (next: TerminalView) => studio.preview.setState({ previewView: next });
	const scheme = usePreview((s) => s.previewScheme);
	const setScheme = (next: Scheme) => studio.preview.setState({ previewScheme: next });
	const setStep = (i: number) => studio.preview.setState({ previewStep: i });
	const run = useRun(pv, summary.components, previewStep, setStep);
	const fullscreen = usePreview((s) => s.fullscreen);
	const tab = usePreview((s) => s.dryRunTab);
	const setTab = (next: DryRunTab) => studio.preview.setState({ dryRunTab: next });
	const closeFullscreen = () => studio.preview.setState({ fullscreen: false });
	const go = (delta: -1 | 1) => run.onAction(delta < 0 ? 'back' : 'next');
	const updating = usePreview((s) => s.previewUpdating);
	const rerunError = usePreview((s) => s.previewError);
	const targetInfo = targets.find((x) => x.full_id === previewTarget);
	const stale = Boolean(pv && pv.target !== previewTarget);
	const skippedCount = pv?.steps.filter((x) => x.skipped).length ?? 0;
	const renderer = pv?.renderer ?? targetInfo?.renderer ?? 'canvas';
	const isTui = renderer.startsWith('tui');
	const treeStyle =
		typeof shown?.layout_tree?.props?.style === 'string'
			? shown.layout_tree.props.style
			: undefined;
	const real = isTui && view === 'terminal' && pv && shown?.layout && !shown.skipped;
	// A retro target's own setup program draws its pages: its compiled content and a real render of the step.
	const history = useProject((s) => s.history);
	const [compiledOpen, setCompiledOpen] = useState(false);
	// The first visit runs the preview, and so does a target the held preview is not for (D166).
	const needsRun = Boolean(previewTarget) && (!pv || pv.target !== previewTarget);
	const asked = useRef<string | null>(null);
	useEffect(() => {
		if (!needsRun) asked.current = null;
		else if (asked.current !== previewTarget) {
			asked.current = previewTarget;
			void studio.run(() => studio.runPreview(previewTarget));
		}
	}, [needsRun, previewTarget, studio]);
	const side = useSidePicture(studio.api, pv?.theme ?? targetInfo?.theme, renderer);
	const retro = pv !== null && runtimeFor(renderer) !== null && shown && !shown.skipped;

	return (
		<div className={ui.screen}>
			<div className={ui.screenHead}>
				<div>
					<h1>{t('preview.title')}</h1>
					<p className={text.muted}>{t('preview.intro')}</p>
				</div>
			</div>
			<div className={ui.toolbar}>
				<select
					aria-label={t('preview.target')}
					value={previewTarget}
					onChange={(e) => {
						const target = e.target.value;
						studio.preview.setState({ previewTarget: target });
						void studio.run(() => studio.runPreview(target));
					}}
				>
					{targets.map((x) => (
						<option key={x.full_id} value={x.full_id}>
							{`${x.id} · ${x.renderer}`}
						</option>
					))}
				</select>
				<button
					type="button"
					className={cx(ui.btn, ui.primary)}
					onClick={() => void studio.run(() => studio.runPreview(previewTarget))}
				>
					{t('preview.run')}
				</button>
				{updating ? (
					<span className={cx(text.dim, text.small)} role="status">
						{t('preview.updating')}
					</span>
				) : null}
				{isTui ? <TerminalViewSwitch value={view} onChange={setView} /> : null}
				{hasSchemes(lookFor(renderer, pv?.theme ?? targetInfo?.theme, treeStyle)) ? (
					<SchemeSwitch value={scheme} onChange={setScheme} />
				) : null}
				{pv ? (
					<FidelityBadge
						renderer={renderer}
						terminal={Boolean(real)}
						onOpen={retro ? () => setCompiledOpen(true) : undefined}
					/>
				) : null}
				{pv ? (
					<span className={stale ? cx(ui.chip, styles.stale) : cx(text.dim, text.small)}>
						{stale
							? t('preview.stale', { target: pv.target })
							: t('preview.showing', {
									target: pv.target,
									theme: pv.theme ? ` · ${t('preview.theme', { theme: pv.theme })}` : '',
									renderer: pv.renderer ?? '',
									look: lookFor(renderer, pv.theme),
								})}
					</span>
				) : null}
			</div>
			{rerunError !== null ? (
				<p className={text.err} role="alert">
					{pv
						? t('preview.rerunFailed', { why: rerunError })
						: t('preview.rerunFailedFirst', { why: rerunError })}
				</p>
			) : null}
			<DryRunTabs current={tab} onSelect={setTab} />
			{tab === 'tree' ? (
				<div role="tabpanel" id={dryRunPanelId('tree')} aria-labelledby={dryRunTabId('tree')}>
					<InstallTree />
				</div>
			) : !pv ? (
				<p className={text.muted}>{t('preview.runToSee')}</p>
			) : (
				<div className={styles.previewGrid}>
					<section className={ui.card} aria-label={t('preview.steps')}>
						<h2>{t('preview.steps')}</h2>
						<ol className={styles.steps}>
							{pv.steps.map((st, i) =>
								st.skipped && !settings.showSkippedSteps ? null : (
									<li
										key={`${st.id}-${i}`}
										className={cx(i === previewStep && styles.active, st.skipped && styles.skipped)}
									>
										<button
											type="button"
											className={ui.linklike}
											disabled={st.skipped}
											onClick={() => setStep(i)}
										>
											{st.id}
										</button>
										<span className={cx(text.dim, text.small)}>
											{` ${st.kind}${st.skipped ? ` · ${t('preview.skippedForTarget')}` : ''}`}
										</span>
									</li>
								),
							)}
						</ol>
					</section>
					<section className={ui.card} aria-label={t('preview.screen')}>
						<div className={ui.toolbar}>
							<button type="button" className={ui.btn} onClick={() => go(-1)}>
								{t('preview.back')}
							</button>
							<strong>{shown?.id ?? ''}</strong>
							<button type="button" className={ui.btn} onClick={() => go(1)}>
								{t('preview.next')}
							</button>
							<button
								type="button"
								className={ui.btn}
								onClick={() =>
									void studio.run(() => studio.app().dispatch('view.fullScreenPreview'))
								}
							>
								{t('preview.fullScreen')}
							</button>
						</div>
						{real ? (
							<TerminalPreview
								api={studio.api}
								target={pv.target}
								page={shown.id}
								state={shown.state}
								label={t('terminal.label', { id: shown.id })}
								onOutcome={(o) => {
									const step = stepFor(o);
									if (step === 'cancel') setStep(0);
									else if (step) go(step === 'back' ? -1 : 1);
								}}
							/>
						) : pv && shown?.layout_tree ? (
							<>
								<div
									className={styles.host}
									aria-label={t('preview.screenOfStep', { id: shown.id })}
								>
									{(() => {
										const live = (
											<RunStage
												pv={pv}
												step={shown}
												run={run}
												components={summary.components}
												renderer={renderer}
												theme={pv.theme ?? targetInfo?.theme}
												scheme={scheme}
												side={side}
											/>
										);
										return retro ? (
											<RealRender
												api={studio.api}
												target={pv.target}
												step={shown.id}
												renderer={renderer}
												refreshKey={history}
												live={live}
											/>
										) : (
											live
										);
									})()}
								</div>
								<PlaybackBar run={run} step={shown} />
							</>
						) : (
							<>
								<div className={styles.host} aria-label={t('preview.screen')} />
								<p className={text.muted}>{shown ? t('preview.noScreen') : ''}</p>
							</>
						)}
						{retro ? (
							<details
								open={compiledOpen}
								onToggle={(e) => setCompiledOpen((e.currentTarget as HTMLDetailsElement).open)}
							>
								<summary>{t('compiled.title')}</summary>
								{compiledOpen ? (
									<CompiledPanel
										api={studio.api}
										target={pv.target}
										step={shown.id}
										renderer={renderer}
										refreshKey={history}
									/>
								) : null}
							</details>
						) : null}
						{skippedCount > 0 ? (
							<p className={cx(text.dim, text.small)}>{tn('preview.skippedNote', skippedCount)}</p>
						) : null}
						{shown?.screenshot ? (
							<details className={styles.textVersion}>
								<summary>{t('preview.textVersion')}</summary>
								<img
									className={styles.shot}
									src={screenshotSrc(shown.screenshot)}
									alt={t('preview.textVersionOfStep', { id: shown.id })}
								/>
							</details>
						) : null}
					</section>
					<section className={cx(ui.card, styles.plan)} aria-label={t('preview.plan')}>
						<h2>{t('preview.planOps', { count: pv.plan.ops.length })}</h2>
						<p className={cx(text.dim, text.small)} data-testid="plan-summary">
							{run.vars['plan.summary']}
						</p>
						<p className={cx(text.dim, text.small)} data-testid="space-summary">
							{t('preview.spaceRequired', {
								size: run.vars['install.size'] ?? '',
								after: run.vars['system.free_space_after'] ?? '',
							})}
						</p>
						{run.derived.fits ? null : (
							<p className={text.err} role="alert">
								{t('preview.notEnoughSpace')}
							</p>
						)}
						<h3>{t('preview.selectedComponents', { count: run.selected.length })}</h3>
						<ul className={styles.ops}>
							{summary.components
								.filter((c) => run.selected.includes(c.id))
								.map((c) => (
									<li key={c.id}>
										<code className={styles.opName}>{c.id}</code>{' '}
										<span className={cx(text.mono, text.small)}>{c.files}</span>
									</li>
								))}
						</ul>
						<ol className={styles.ops}>
							{pv.plan.ops.map((op, i) => {
								const f = formatOp(op);
								return (
									<li key={i}>
										<code className={styles.opName}>{f.name}</code>{' '}
										<span className={cx(text.mono, text.small)}>{f.detail}</span>
									</li>
								);
							})}
						</ol>
						<h2>{t('preview.problemsCount', { count: pv.problems.length })}</h2>
						{pv.problems.length === 0 ? (
							<p className={text.ok}>{t('preview.none')}</p>
						) : (
							<ul className={ui.problems}>
								{pv.problems.map((p, i) => (
									<li key={i} className={p.severity === 'error' ? ui.error : undefined}>
										<span className={cx(text.mono, text.small)}>{p.scope}</span> {p.message}
									</li>
								))}
							</ul>
						)}
					</section>
				</div>
			)}
			{fullscreen ? (
				<FullscreenOverlay
					onClose={closeFullscreen}
					body={{
						pv,
						run,
						components: summary.components,
						targets,
						target: previewTarget,
						index: previewStep,
						setIndex: setStep,
						view,
						onView: setView,
						scheme,
						onScheme: setScheme,
						side,
						api: studio.api,
						onTarget: (target) => {
							studio.preview.setState({ previewTarget: target });
							void studio.run(() => studio.runPreview(target));
						},
					}}
				/>
			) : null}
		</div>
	);
}
