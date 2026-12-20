// What runs where: each kind of Windows, what a person sees on it, which target runs and how sure that is.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId } from 'react';
import { t } from '../../i18n/messages';
import { certaintyText, osText, outcomeText } from '../../lib/runtimeWording';
import type { Certainty, OsRow } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './Runtime.module.css';

const PILL: Record<Certainty, string | undefined> = {
	verified: ui.pillOk,
	'by-reading': undefined,
	'not-verified': ui.pillWarning,
};

export function MatrixTable({ rows }: { rows: OsRow[] }) {
	const headingId = useId();
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby={headingId}>
			<h2 id={headingId}>{t('runtime.matrix.title')}</h2>
			<p className={text.muted}>{t('runtime.matrix.help')}</p>
			{rows.length === 0 ? (
				<p className={text.muted}>{t('runtime.matrix.none')}</p>
			) : (
				<div className={styles.wrap}>
					<table data-testid="runtime-matrix" aria-labelledby={headingId}>
						<thead>
							<tr>
								{(
									[
										'runtime.matrix.col.windows',
										'runtime.matrix.col.sees',
										'runtime.matrix.col.runs',
										'runtime.matrix.col.certainty',
									] as const
								).map((c) => (
									<th key={c} scope="col">
										{t(c)}
									</th>
								))}
							</tr>
						</thead>
						<tbody>
							{rows.map((row) => (
								<tr key={row.id} data-os={row.id} data-certainty={row.certainty}>
									<th scope="row">{osText(row.id)}</th>
									<td>{outcomeText(row.outcome)}</td>
									<td className={text.mono}>{row.runs ?? t('runtime.matrix.runsNone')}</td>
									<td className={styles.certain}>
										<span className={cx(ui.pill, PILL[row.certainty])}>
											{certaintyText(row.certainty)}
										</span>
									</td>
								</tr>
							))}
						</tbody>
					</table>
				</div>
			)}
		</section>
	);
}
