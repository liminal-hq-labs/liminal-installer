// A small picture of the project's first page in one runtime look, drawn by the shared renderer.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The renderer takes `frame` only from the Studio's previews: a runner is the real window and draws none (D229).
// A Lintel card shows the canvas runner's own frame when the backend can draw one (D275), else the approximate look
// with a badge that says so.

import { LayoutPreview } from '@liminal-hq/installer-renderer';
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import type { PreviewSpec } from '../../lib/runtimeWording';
import type { Api } from '../../lib/api';
import type { Layout, ProjectSummary } from '../../lib/types';
import { productVars } from '../../preview/previewTarget';
import { useSidePicture, wizardFor } from '../../preview/useWizard';
import text from '../../ui/text.module.css';
import type { Loaded, RailPage } from '../../ui/useRailData';
import styles from './Runtime.module.css';
import { useLintelFrame, useStudioScheme } from './useLintelFrame';

/** A page with nothing on it, for the card that draws a placeholder instead of a page. */
const EMPTY: Layout = {
	version: 1,
	id: 'runtime-placeholder',
	root: { kind: 'window', props: {}, children: [] },
};

/**
 * Draws `natural` at its own size and scales it down to fit the box, centred. A page drawn at the window's
 * size (a web or WinUI window) has no stage of its own for the renderer to scale.
 */
function ScaledHost({ w, h, children }: { w: number; h: number; children: ReactNode }) {
	const box = useRef<HTMLDivElement>(null);
	const [fit, setFit] = useState({ scale: 1, dx: 0, dy: 0 });
	useLayoutEffect(() => {
		const el = box.current;
		if (!el) return;
		const measure = () => {
			const scale = Math.min(el.clientWidth / w, el.clientHeight / h) || 1;
			setFit({
				scale,
				dx: Math.max(0, (el.clientWidth - w * scale) / 2),
				dy: Math.max(0, (el.clientHeight - h * scale) / 2),
			});
		};
		measure();
		if (typeof ResizeObserver === 'undefined') return;
		const observer = new ResizeObserver(measure);
		observer.observe(el);
		return () => observer.disconnect();
	}, [w, h]);
	return (
		<div ref={box} className={styles.scaleBox}>
			<div
				className={styles.scaleHost}
				style={{
					width: w,
					height: h,
					transform: `translate(${fit.dx}px, ${fit.dy}px) scale(${fit.scale})`,
				}}
			>
				{children}
			</div>
		</div>
	);
}

/**
 * The page as `theme` draws it when that is not the theme the page was read for: the theme's own layout of
 * the step and its stage, which is what a target of that theme would show. Where the theme has none, or while
 * it loads, the page the target draws stands in.
 */
function useThemedPage(
	api: Pick<Api, 'getLayout'>,
	page: Loaded<RailPage | null>,
	targetTheme: string | null,
	theme: string | null,
): Loaded<RailPage | null> {
	const [own, setOwn] = useState<{ key: string; page: RailPage | null } | null>(null);
	const base = page.data;
	const wants = base !== null && theme !== null && theme !== targetTheme;
	const name = base ? (base.steps?.find((x) => x.id === base.step.id)?.layout ?? base.step.id) : '';
	const key = `${theme}|${name}`;
	useEffect(() => {
		if (!wants || !base) return;
		let live = true;
		Promise.all([
			api.getLayout(`${theme}/${name}`),
			api.getLayout(`${theme}/stage`).catch(() => null),
		]).then(
			([layout, stage]) => live && setOwn({ key, page: { ...base, layout, stage } }),
			() => live && setOwn({ key, page: null }),
		);
		return () => {
			live = false;
		};
		// `key` names the theme and step; `base` changes with a new read of the page.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [api, wants, key, base]);
	if (!wants) return page;
	if (own?.key === key) return own.page ? { data: own.page, error: null, loading: false } : page;
	return { data: null, error: null, loading: true };
}

export interface RuntimePreviewProps {
	spec: PreviewSpec;
	page: Loaded<RailPage | null>;
	summary: ProjectSummary;
	/** The theme the page is drawn in. */
	theme: string | null;
	/** The theme the page was read for, the target's own. */
	targetTheme: string | null;
	/** Accessible name of the picture. */
	label: string;
	/** The target, as `os-arch:renderer`, whose page a Lintel frame is drawn for. */
	target?: string;
}

/** The picture, or a note while the page loads. It only shows; nothing in it takes a click or focus. */
export function RuntimePreview(props: RuntimePreviewProps) {
	if (props.spec.lintel && props.target) return <LintelPreview {...props} target={props.target} />;
	return <DrawnPreview {...props} />;
}

/**
 * The Lintel runner's frame of the page, inside the corners and shadow the system adds (marked `data-frame`), or the
 * approximate look badged as one. The runner draws the target's own theme, so a card drawn in another theme is
 * always approximate.
 */
function LintelPreview(props: RuntimePreviewProps & { target: string }) {
	const studio = useStudio();
	const scheme = useStudioScheme();
	const sameTheme = props.theme === props.targetTheme;
	const step = sameTheme ? (props.page.data?.step.id ?? null) : null;
	const frame = useLintelFrame(studio.api, props.target, props.page.loading ? null : step, scheme);
	const approximate = { ...props.spec, lintel: false };
	if (frame.state === 'frame')
		return (
			<div className={styles.thumb} role="img" aria-label={props.label} data-lintel="frame">
				<div className={styles.thumbInner} aria-hidden="true" inert>
					<div className={styles.lintelFrame} data-frame={props.spec.frame ?? 'none'}>
						<img src={studio.api.realRenderImageSrc(frame.image)} alt="" />
					</div>
				</div>
				<span className={styles.lintelBadge}>{t('runtime.card.lintelFrame')}</span>
			</div>
		);
	if (frame.state === 'drawing' && step !== null)
		return (
			<div className={styles.thumb} role="img" aria-label={props.label} data-lintel="drawing">
				<span className={text.dim}>{t('runtime.card.lintelDrawing')}</span>
			</div>
		);
	return <DrawnPreview {...props} spec={approximate} note={t('runtime.card.lintelApproximate')} />;
}

/** The page drawn by the shared renderer, with `note` over its foot when the picture is only a likeness. */
function DrawnPreview({
	spec,
	page: read,
	summary,
	theme,
	targetTheme,
	label,
	note,
}: RuntimePreviewProps & { note?: string }) {
	const studio = useStudio();
	const page = useThemedPage(studio.api, read, targetTheme, theme);
	const side = useSidePicture(studio.api, theme, spec.renderer);
	const shown = page.data;
	const layout = spec.placeholder ? EMPTY : shown?.layout;
	if (!layout) {
		return (
			<div className={styles.thumb} role="img" aria-label={label}>
				<span className={text.dim}>
					{page.error ?? t(page.loading ? 'runtime.card.previewLoading' : 'rail.page.none')}
				</span>
			</div>
		);
	}
	const step = shown?.step ?? { id: '', kind: 'page' };
	const draw = (natural: boolean) => (
		<LayoutPreview
			layout={layout}
			stage={spec.placeholder ? null : (shown?.stage ?? null)}
			step={step}
			renderer={spec.renderer}
			options={{
				theme,
				components: summary.components,
				vars: productVars(summary),
				wizard: wizardFor(side, shown?.steps ?? [], step.id),
				fit: natural ? 'native' : 'contain',
				badge: spec.badge ?? false,
				...(spec.win32Look ? { win32Look: spec.win32Look } : {}),
				...(spec.frame ? { frame: spec.frame } : {}),
				...(spec.placeholder ? { placeholder: spec.placeholder } : {}),
			}}
		/>
	);
	return (
		<div
			className={styles.thumb}
			role="img"
			aria-label={label}
			data-frame-spec={spec.frame}
			{...(note ? { 'data-lintel': 'approximate' } : {})}
		>
			<div className={styles.thumbInner} aria-hidden="true" inert>
				{spec.natural ? (
					<ScaledHost w={spec.natural.w} h={spec.natural.h}>
						{draw(true)}
					</ScaledHost>
				) : (
					draw(false)
				)}
			</div>
			{note ? <span className={styles.lintelBadge}>{note}</span> : null}
		</div>
	);
}
