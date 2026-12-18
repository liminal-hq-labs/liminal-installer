// A colour: swatches of the look's palette, a hex box, the contrast against the panel and the DOS snap.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { useStudio } from '../../../app/StudioContext';
import { t } from '../../../i18n/messages';
import type { PropSpec, Swatch } from '../../../lib/types';
import text from '../../../ui/text.module.css';
import { FieldShell } from './FieldShell';
import styles from './pickers.module.css';
import { lineKeys, textOf, useDraft } from './useDraft';
import { useChecked, type FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	differs: boolean;
	onReset: () => void;
}

export function ColourField({ spec, ctx, differs, onReset }: Props) {
	const studio = useStudio();
	const [swatches, setSwatches] = useState<Swatch[]>([]);
	useEffect(() => {
		let current = true;
		void Promise.resolve()
			.then(() => studio.api.listSwatches(ctx.look))
			.then((list) => current && setSwatches(list))
			.catch(() => current && setSwatches([]));
		return () => {
			current = false;
		};
	}, [studio, ctx.look]);
	const [draft, setDraft, shown] = useDraft(ctx.value, textOf);
	const { check, save } = useChecked(ctx, draft.trim() === '' ? undefined : draft.trim());
	const notes = [...(check?.notes ?? [])];
	if (check?.contrast !== undefined)
		notes.unshift({
			severity: 'info',
			code: 'contrast',
			message: t('layouts.field.contrast', { ratio: check.contrast.toFixed(1) }),
		});
	const swatch = check?.value !== undefined ? String(check.value) : draft.trim();
	return (
		<FieldShell spec={spec} notes={notes} differs={differs} onReset={onReset} look={ctx.look}>
			{({ id, describedBy }) => (
				<>
					<div className={styles.row}>
						<span
							className={styles.preview}
							aria-hidden="true"
							style={{ background: /^#[0-9a-f]{3,6}$/i.test(swatch) ? swatch : 'transparent' }}
						/>
						<input
							id={id}
							type="text"
							aria-describedby={describedBy}
							className={text.mono}
							value={draft}
							placeholder={t('layouts.field.colourExample')}
							spellCheck={false}
							onChange={(e) => setDraft(e.target.value)}
							onBlur={(e) => {
								if (e.target.value.trim() !== shown)
									void save(e.target.value.trim() === '' ? undefined : e.target.value.trim());
							}}
							onKeyDown={lineKeys(shown, setDraft)}
						/>
					</div>
					<div className={styles.swatches} role="group" aria-label={t('layouts.field.swatches')}>
						{swatches.map((s) => (
							<button
								key={s.hex + s.name}
								type="button"
								className={styles.swatch}
								style={{ background: s.hex }}
								title={`${s.name} ${s.hex}`}
								aria-label={`${s.name} ${s.hex}`}
								aria-pressed={s.hex === shown.toLowerCase()}
								onClick={() => void save(s.hex)}
							/>
						))}
					</div>
				</>
			)}
		</FieldShell>
	);
}
