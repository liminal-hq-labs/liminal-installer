// The real render of a retro target's page: a button, a job with progress and cancel, and the picture beside the live look.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState, type KeyboardEvent, type ReactNode } from 'react';
import { t } from '../i18n/messages';
import type { LookApi } from '../lib/api';
import { openPreferences } from '../preferences/openPreferences';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import { runtimeName } from './FidelityBadge';
import { runtimeFor, useRealRender } from './useRealRender';
import styles from './look.module.css';

/** How the live look and the real picture are shown together. */
export type CompareMode = 'live' | 'real' | 'side';

const MODES: { mode: CompareMode; label: Parameters<typeof t>[0] }[] = [
	{ mode: 'live', label: 'real.compare.live' },
	{ mode: 'side', label: 'real.compare.side' },
	{ mode: 'real', label: 'real.compare.real' },
];

/** The compare control: three choices as one radio group that Left and Right arrows move through. */
export function CompareSwitch({
	value,
	onChange,
}: {
	value: CompareMode;
	onChange: (mode: CompareMode) => void;
}) {
	const move = (e: KeyboardEvent, delta: number) => {
		e.preventDefault();
		const at = MODES.findIndex((m) => m.mode === value);
		const next = MODES[(at + delta + MODES.length) % MODES.length]!;
		onChange(next.mode);
		// Focus follows the choice, as in a native radio group.
		const group = (e.currentTarget as HTMLElement).parentElement;
		queueMicrotask(() => group?.querySelector<HTMLElement>(`[data-mode="${next.mode}"]`)?.focus());
	};
	return (
		<div
			role="radiogroup"
			aria-label={t('real.compare')}
			aria-describedby="real-compare-help"
			className={styles.compare}
		>
			{MODES.map(({ mode, label }) => (
				<button
					key={mode}
					type="button"
					role="radio"
					aria-checked={value === mode}
					tabIndex={value === mode ? 0 : -1}
					data-mode={mode}
					className={cx(ui.btn, ui.small, value === mode && styles.chosen)}
					onClick={() => onChange(mode)}
					onKeyDown={(e) => {
						if (e.key === 'ArrowRight' || e.key === 'ArrowDown') move(e, 1);
						else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') move(e, -1);
					}}
				>
					{t(label)}
				</button>
			))}
			<span id="real-compare-help" className={styles.visuallyHidden}>
				{t('real.compareHelp')}
			</span>
		</div>
	);
}

/**
 * The real render of `step` on `target`, around `live`, the live look it is compared with. It shows
 * only `live` until a picture exists. A picture made before an edit stays on show, marked stale, and
 * is made again on request, or by itself when the switch is on.
 */
export function RealRender({
	api,
	target,
	step,
	renderer,
	refreshKey,
	live,
	pollMs,
}: {
	api: LookApi;
	target: string;
	/** The flow step to run, or null when the open layout is not a step of the flow. */
	step: string | null;
	renderer: string;
	refreshKey?: unknown;
	live: ReactNode;
	pollMs?: number;
}) {
	const [auto, setAuto] = useState(false);
	const [mode, setMode] = useState<CompareMode>('side');
	const runtime = runtimeFor(renderer);
	const name = runtimeName(renderer);
	const render = useRealRender(api, {
		target,
		step: step ?? '',
		refreshKey,
		auto,
		...(pollMs ? { pollMs } : {}),
	});
	if (!runtime) return <>{live}</>;
	if (step === null)
		return (
			<>
				<p className={cx(text.muted, text.small)} data-testid="real-no-step">
					{t('real.noStep')}
				</p>
				{live}
			</>
		);
	const { image, stale, job, running, outcome, error, missing } = render;
	const shown: CompareMode = image ? mode : 'live';
	const seconds = (ms: number) => (ms / 1000).toFixed(1);
	const picture = image ? (
		<figure className={cx(styles.shot, stale && styles.staleShot)} data-testid="real-image">
			<img src={api.realRenderImageSrc(image)} alt={t('real.alt', { runtime: name, step })} />
			<figcaption className={cx(text.dim, text.small)}>{t('real.realCaption')}</figcaption>
		</figure>
	) : null;
	const controls = (
		<div className={ui.toolbar}>
			<button
				type="button"
				className={cx(ui.btn, !image && ui.primary)}
				disabled={running || missing !== null}
				onClick={render.start}
			>
				{image ? t('real.renderAgain') : t('real.render')}
			</button>
			{running ? (
				<button type="button" className={ui.btn} onClick={render.cancel}>
					{t('real.cancel')}
				</button>
			) : null}
			{stale ? (
				<span className={cx(ui.chip, styles.staleTag)} data-testid="real-stale">
					{t('real.stale')}
				</span>
			) : image ? (
				<span className={cx(text.dim, text.small)}>{t('real.fresh')}</span>
			) : null}
			<label className={styles.autoSwitch}>
				<input type="checkbox" checked={auto} onChange={(e) => setAuto(e.target.checked)} />{' '}
				{t('real.auto')}
			</label>
			{image ? <CompareSwitch value={mode} onChange={setMode} /> : null}
		</div>
	);
	return (
		<div className={styles.real} data-testid="real-render">
			<div className={cx(styles.compareArea, shown === 'side' && styles.sideBySide)}>
				{shown !== 'real' ? (
					<div className={styles.liveCol}>
						<span className={cx(text.dim, text.small)} data-testid="real-approx-caption">
							{t('real.approxCaption')}
						</span>
						{live}
					</div>
				) : null}
				{shown !== 'live' ? picture : null}
			</div>
			<section className={styles.realSection} aria-labelledby="real-render-heading">
				<h3 id="real-render-heading" className={styles.realHeading}>
					{t('real.title')}
				</h3>
				<p className={cx(text.muted, text.small)} data-testid="real-hint">
					{t('real.hint', { runtime: name })}
				</p>
				{controls}
				{running ? (
					<p role="status" className={text.muted} data-testid="real-progress">
						{job?.state === 'queued'
							? t('real.queued')
							: t('real.running', { runtime: name, seconds: seconds(job?.elapsed_ms ?? 0) })}
					</p>
				) : null}
				{missing ? (
					<p className={text.err} role="alert" data-testid="real-missing">
						{t('real.missing', { missing: missing.missing.join(', '), hint: missing.hint })}
						{missing.missing.some((name) => name.endsWith(' runtime')) ? (
							<button
								type="button"
								className={cx(ui.btn, ui.small, styles.settingsLink)}
								onClick={() => void openPreferences('runtimes')}
							>
								{t('runtime.openSettings')}
							</button>
						) : null}
					</p>
				) : null}
				{error && !missing ? (
					<p className={text.err} role="alert">
						{t('real.failed', { message: error })}
					</p>
				) : outcome === 'cancelled' ? (
					<p className={text.muted}>{t('real.cancelled')}</p>
				) : null}
				{image && !running ? (
					<p className={cx(text.dim, text.small)}>
						{image.cached
							? t('real.tookCached', { seconds: seconds(image.elapsed_ms) })
							: t('real.took', { seconds: seconds(image.elapsed_ms) })}{' '}
						{t('real.notVerified')}
					</p>
				) : null}
			</section>
		</div>
	);
}
