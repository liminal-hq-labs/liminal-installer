// The Side picture tab: the Win32 wizard at its true size, with the picture at its own pixels and the findings about it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useStudio, useThemes } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import type { ThemeView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ThemesScreen.module.css';

/** The codes the panel reports itself, so the theme's list of findings shows the rest. */
export const SIDE_CODES = new Set(['bad-side-image', 'light-foot']);

/** Fixed sample values for the page beside the picture; the wizard draws the real flow's pages. */
const SAMPLE_STEP = 2;
const SAMPLE_STEPS = 6;

export function SidePanel({ view }: { view: ThemeView }) {
	const studio = useStudio();
	const revision = useThemes((s) => s.revision);
	const side = view.side;
	if (!side) {
		return (
			<div className={styles.sideEmpty}>
				<p>{t('themes.side.none')}</p>
				<p className={cx(text.small, text.muted)}>{t('themes.side.noneHelp')}</p>
				<button type="button" className={ui.btn} onClick={() => studio.themes.setTab('assets')}>
					{t('themes.side.goToAssets')}
				</button>
			</div>
		);
	}
	const findings = view.problems.filter((p) => SIDE_CODES.has(p.code));
	const usable = side.window_width !== undefined && side.window_height !== undefined;
	const src = side.path ? studio.api.assetUrl(side.path, `${revision}-${side.bytes}`) : null;
	const { limits } = side;
	return (
		<div className={styles.side}>
			<dl className={styles.facts}>
				<dt>{t('themes.side.file')}</dt>
				<dd className={text.mono}>{side.name}</dd>
				<dt>{t('themes.side.pixels')}</dt>
				<dd>
					{side.width && side.height
						? side.bits
							? t('themes.side.pixelsValue', {
									width: side.width,
									height: side.height,
									bits: side.bits,
								})
							: t('themes.side.pixelsOnly', { width: side.width, height: side.height })
						: t('themes.side.unknown')}
				</dd>
				<dt>{t('themes.side.bytes')}</dt>
				<dd>
					{t('themes.side.bytesValue', {
						bytes: formatBytes(side.bytes),
						max: formatBytes(limits.max_bytes),
					})}
				</dd>
				<dt>{t('themes.side.window')}</dt>
				<dd>
					{usable
						? t('themes.side.windowValue', {
								width: side.window_width ?? 0,
								height: side.window_height ?? 0,
							})
						: t('themes.side.unknown')}
				</dd>
				<dt>{t('themes.side.foot')}</dt>
				<dd>
					{side.foot_luma === undefined
						? t('themes.side.unknown')
						: t('themes.side.footValue', {
								percent: Math.round(side.foot_luma * 100),
								rows: limits.foot_rows,
							})}
				</dd>
			</dl>
			<p className={cx(text.small, text.muted)}>
				{t('themes.side.limits', {
					width: limits.max_width,
					height: limits.max_height,
					kib: Math.round(limits.max_bytes / 1024),
				})}
			</p>
			{findings.length > 0 ? (
				<ul className={ui.problems} role="alert" aria-label={t('themes.side.findings')}>
					{findings.map((p) => (
						<li key={p.code} className={p.severity === 'error' ? ui.error : undefined}>
							<strong>{p.code}</strong>
							{` · ${p.message}`}
						</li>
					))}
				</ul>
			) : (
				<p className={text.ok}>{t('themes.side.fine')}</p>
			)}
			{usable ? (
				<p className={cx(text.small, text.dim)}>
					{t('themes.side.trueSize', { width: side.window_width ?? 0 })}
				</p>
			) : null}
			<div className={styles.stage}>
				<div
					className={styles.wizard}
					role="img"
					aria-label={t('themes.side.wizardLabel', {
						width: side.window_width ?? side.width ?? 0,
						height: side.window_height ?? side.height ?? 0,
					})}
					data-testid="side-wizard"
				>
					<div className={styles.title}>{t('themes.side.windowTitle')}</div>
					<div
						className={styles.client}
						style={{
							width: side.window_width ?? (side.width ?? limits.max_width) + limits.page_width,
							height: side.window_height ?? (side.height ?? limits.max_height) + limits.button_row,
						}}
					>
						<div
							className={styles.picture}
							style={{
								width: side.width ?? limits.max_width,
								height: side.height ?? limits.max_height,
							}}
						>
							{src ? (
								<img
									className={styles.pixels}
									src={src}
									alt=""
									width={side.width}
									height={side.height}
									data-testid="side-picture"
								/>
							) : (
								<span className={styles.missing}>{t('themes.side.missing')}</span>
							)}
							<span
								className={cx(styles.footGuide, side.light_foot && styles.footLight)}
								style={{ height: limits.foot_rows }}
								aria-hidden="true"
							/>
							<span className={styles.step}>
								{t('themes.side.step', { n: SAMPLE_STEP, m: SAMPLE_STEPS })}
							</span>
						</div>
						<div
							className={styles.page}
							style={{ width: limits.page_width, height: side.height ?? limits.max_height }}
						>
							<strong>{t('themes.side.pageTitle')}</strong>
							<p>{t('themes.side.pageText')}</p>
							<div className={styles.licence}>{t('themes.side.pageLicence')}</div>
						</div>
						<div className={styles.buttons} style={{ height: limits.button_row }}>
							<span className={styles.button}>{t('themes.side.back')}</span>
							<span className={styles.button}>{t('themes.side.next')}</span>
							<span className={styles.button}>{t('themes.side.cancel')}</span>
						</div>
					</div>
				</div>
			</div>
			<p className={cx(text.small, text.muted)}>{t('themes.side.notReal')}</p>
		</div>
	);
}
