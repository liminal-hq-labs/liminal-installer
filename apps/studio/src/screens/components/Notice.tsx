// What a rename or a remove left to look at: the places that name the component, and the staged files only it used.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';

export function Notice() {
	const studio = useStudio();
	const notice = useComponents((s) => s.notice);
	if (!notice) return null;
	const { report, kind, was } = notice;
	return (
		<section
			className={cx(ui.card, styles.notice)}
			aria-labelledby="components-notice-h"
			role="status"
		>
			<h2 id="components-notice-h">
				{kind === 'rename'
					? t('components.notice.renamed', { was, now: report.id })
					: t('components.notice.removed', { was })}
			</h2>
			{report.rewritten.length > 0 ? (
				<>
					<p>{t('components.notice.rewritten')}</p>
					<ul className={ui.plain}>
						{report.rewritten.map((line) => (
							<li key={line} className={text.small}>
								{line}
							</li>
						))}
					</ul>
				</>
			) : null}
			{report.references.length > 0 ? (
				<>
					<p>{t('components.notice.references')}</p>
					<ul className={ui.plain}>
						{report.references.map((r, i) => (
							<li key={i} className={text.small}>
								<button
									type="button"
									className={ui.linklike}
									onClick={() => studio.go('flow')}
									aria-label={t('components.notice.openStep', { flow: r.flow, step: r.step })}
								>
									{`${r.flow} · ${r.step}`}
								</button>{' '}
								<code className={text.mono}>{r.text}</code>
							</li>
						))}
					</ul>
				</>
			) : null}
			{report.unused_files.length > 0 ? (
				<>
					<p>{t('components.notice.unused')}</p>
					<ul className={ui.plain}>
						{report.unused_files.map((f) => (
							<li key={f} className={cx(text.small, text.mono)}>
								{f}
							</li>
						))}
					</ul>
				</>
			) : null}
			<div className={ui.rowActions}>
				<button type="button" className={ui.btn} onClick={() => studio.components.dismissNotice()}>
					{t('common.close')}
				</button>
			</div>
		</section>
	);
}
