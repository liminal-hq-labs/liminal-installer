// What lands where: every file the component installs on the chosen target, with its place on a sample machine and its size.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents } from '../../app/StudioContext';
import { t, tn } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import media from '../MediaScreen.module.css';
import type { SectionProps } from './editing';

export function LandingSection({ view }: Pick<SectionProps, 'view'>) {
	const landing = useComponents((s) => s.landings[view.component.id]);
	const matchTarget = useComponents((s) => s.matchTarget);
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby="comp-landing-h">
			<h3 id="comp-landing-h">{t('components.landing.title', { target: matchTarget })}</h3>
			{!landing ? (
				<p className={text.muted}>{t('components.landing.notOnTarget', { target: matchTarget })}</p>
			) : landing.rows.length === 0 ? (
				<p className={text.muted}>{t('components.landing.none')}</p>
			) : (
				<div className={media.scroll}>
					<table className={media.table}>
						<thead>
							<tr>
								<th scope="col">{t('components.landing.source')}</th>
								<th scope="col">{t('components.landing.destination')}</th>
								<th scope="col" className={media.num}>
									{t('components.landing.size')}
								</th>
							</tr>
						</thead>
						<tbody>
							{landing.rows.map((row, i) => (
								<tr key={`${row.source}-${i}`} data-staged={row.staged}>
									<td className={text.mono}>{row.source}</td>
									<td>
										<span className={text.mono}>{row.destination}</span>
										<br />
										<span className={cx(text.small, text.dim, text.mono)}>{row.sample}</span>
									</td>
									<td className={cx(media.num, !row.staged && text.err)}>
										{row.staged
											? t('components.size', { size: formatBytes(row.bytes) })
											: t('components.landing.notStaged')}
									</td>
								</tr>
							))}
						</tbody>
						<tfoot>
							<tr>
								<th scope="row" colSpan={2}>
									{tn('components.landing.total', landing.rows.length - landing.missing)}
									{landing.missing > 0
										? ` · ${tn('components.landing.missing', landing.missing)}`
										: ''}
								</th>
								<td className={media.num}>
									{t('components.size', { size: formatBytes(landing.bytes) })}
								</td>
							</tr>
						</tfoot>
					</table>
				</div>
			)}
		</section>
	);
}
