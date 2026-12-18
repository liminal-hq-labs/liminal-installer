// Pixel or vector art: a preset picker with drawings, and the art itself as JSON.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { useStudio } from '../../../app/StudioContext';
import { t } from '../../../i18n/messages';
import type { ArtPreset, PropSpec } from '../../../lib/types';
import { cx } from '../../../ui/cx';
import ui from '../../../ui/ui.module.css';
import { FieldShell } from './FieldShell';
import styles from './pickers.module.css';
import { lineKeys, useDraft } from './useDraft';
import { useChecked, type FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	differs: boolean;
	onReset: () => void;
}

type Rect = [number, number, number, number, string];

/** A small drawing of pixel art; it only displays the value, and the backend decides what is valid. */
export function ArtThumb({ art }: { art: unknown }) {
	const a = art as { width?: number; height?: number; rects?: Rect[] } | null;
	if (!a || typeof a !== 'object' || !Array.isArray(a.rects) || !a.width || !a.height)
		return <span className={styles.thumb} aria-hidden="true" />;
	return (
		<svg
			className={styles.thumb}
			viewBox={`0 0 ${a.width} ${a.height}`}
			aria-hidden="true"
			shapeRendering="crispEdges"
		>
			{a.rects.map((r, i) => (
				<rect key={i} x={r[0]} y={r[1]} width={r[2]} height={r[3]} fill={String(r[4])} />
			))}
		</svg>
	);
}

const show = (v: unknown) => (v === undefined ? '' : (JSON.stringify(v, null, '\t') ?? ''));

export function ArtField({ spec, ctx, differs, onReset }: Props) {
	const studio = useStudio();
	const [presets, setPresets] = useState<ArtPreset[]>([]);
	const [open, setOpen] = useState(false);
	const [broken, setBroken] = useState(false);
	useEffect(() => {
		let current = true;
		void Promise.resolve()
			.then(() => studio.api.listArtPresets())
			.then((list) => current && setPresets(list))
			.catch(() => current && setPresets([]));
		return () => {
			current = false;
		};
	}, [studio]);
	const [draft, setDraft, shown] = useDraft(ctx.value, show);
	let parsed: unknown;
	try {
		parsed = draft.trim() === '' ? undefined : JSON.parse(draft);
	} catch {
		parsed = undefined;
	}
	const { check, save } = useChecked(ctx, broken ? undefined : parsed);
	const notes = [...(check?.notes ?? [])];
	if (broken)
		notes.push({ severity: 'error', code: 'bad-json', message: t('layouts.field.badJson') });
	return (
		<FieldShell spec={spec} notes={notes} differs={differs} onReset={onReset} look={ctx.look}>
			{({ id, describedBy }) => (
				<>
					<div className={styles.row}>
						<ArtThumb art={ctx.value} />
						<button
							type="button"
							className={ui.btn}
							aria-expanded={open}
							aria-controls={`${id}-presets`}
							onClick={() => setOpen(!open)}
						>
							{t('layouts.field.chooseArt')}
						</button>
						{ctx.value !== undefined ? (
							<button
								type="button"
								className={cx(ui.btn, ui.ghost)}
								onClick={() => void save(undefined)}
							>
								{t('layouts.field.clear')}
							</button>
						) : null}
					</div>
					{open ? (
						<div
							className={styles.presets}
							id={`${id}-presets`}
							role="group"
							aria-label={t('layouts.field.presets')}
						>
							{presets.map((p) => (
								<button
									key={p.id}
									type="button"
									className={styles.preset}
									onClick={() => {
										setOpen(false);
										void save(p.art);
									}}
								>
									<ArtThumb art={p.art} />
									{p.name}
								</button>
							))}
						</div>
					) : null}
					<details>
						<summary>{t('layouts.field.editJson')}</summary>
						<textarea
							id={id}
							aria-describedby={describedBy}
							className={styles.json}
							value={draft}
							spellCheck={false}
							onChange={(e) => {
								setBroken(false);
								setDraft(e.target.value);
							}}
							onBlur={(e) => {
								if (e.target.value === shown) return;
								const trimmed = e.target.value.trim();
								if (trimmed === '') return void save(undefined);
								try {
									const value: unknown = JSON.parse(trimmed);
									setBroken(false);
									void save(value);
								} catch {
									setBroken(true);
								}
							}}
							onKeyDown={lineKeys(shown, setDraft)}
						/>
					</details>
				</>
			)}
		</FieldShell>
	);
}
