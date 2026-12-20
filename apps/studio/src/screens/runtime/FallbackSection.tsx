// The fallback: which other target of the project runs where this one cannot, or a classic one added and linked in one step.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId } from 'react';
import { useRuntime, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import type { TargetRuntime } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './Runtime.module.css';

export function FallbackSection({ view }: { view: TargetRuntime }) {
	const studio = useStudio();
	const busy = useRuntime((s) => s.busy);
	const headingId = useId();
	const selectId = useId();
	// A fallback the file names stays in the list even when it no longer qualifies, so the select says what is written.
	const options =
		view.fallback && !view.fallback_candidates.includes(view.fallback)
			? [view.fallback, ...view.fallback_candidates]
			: view.fallback_candidates;
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby={headingId}>
			<h2 id={headingId}>{t('runtime.fallback.title')}</h2>
			<p className={text.muted}>{t('runtime.fallback.help')}</p>
			<div className={styles.fieldControl}>
				<label className={styles.fieldLabel} htmlFor={selectId}>
					{t('runtime.fallback.label')}
				</label>
				<select
					id={selectId}
					value={view.fallback ?? ''}
					disabled={busy}
					onChange={(e) => void studio.run(() => studio.runtime.setFallback(e.target.value))}
				>
					<option value="">{t('runtime.fallback.none')}</option>
					{options.map((id) => (
						<option key={id} value={id}>
							{id}
						</option>
					))}
				</select>
				{view.can_add_classic_fallback ? (
					<button
						type="button"
						className={ui.btn}
						disabled={busy}
						onClick={() => void studio.run(() => studio.runtime.addClassicFallback())}
					>
						{t('runtime.fallback.add')}
					</button>
				) : null}
			</div>
			{view.can_add_classic_fallback ? (
				<span className={styles.fieldMeta}>{t('runtime.fallback.addHelp')}</span>
			) : null}
		</section>
	);
}
