// The live view rail: one right-hand column, the same on every screen that has one, that draws what the person is making (D150).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { ReactNode } from 'react';
import { useChromeState, useStudio } from '../app/StudioContext';
import { t } from '../i18n/messages';
import { cx } from './cx';
import styles from './LiveRail.module.css';
import { setRailFolded, useRailFolded } from './railState';
import ui from './ui.module.css';

/**
 * A screen with its rail beside it. With the `liveRail` setting off the screen stands alone and a small
 * button brings the rail back; folded, the rail is a strip with a button to open it again.
 */
export function RailLayout({
	screen,
	title,
	rail,
	children,
}: {
	/** The screen's name, which keeps its fold state apart from the other screens'. */
	screen: string;
	title: string;
	rail: ReactNode;
	children: ReactNode;
}) {
	const studio = useStudio();
	const shown = useChromeState().settings.liveRail;
	const folded = useRailFolded(screen);
	// The rail is on the reading end of the screen, so its chevrons turn round in a right-to-left locale.
	const rtl = document.documentElement.dir === 'rtl';
	const set = (liveRail: boolean) =>
		void studio.run(() => studio.chrome.updateSettings({ liveRail }));
	if (!shown) {
		return (
			<div className={styles.alone}>
				<div className={styles.bring}>
					<button type="button" className={ui.btn} onClick={() => set(true)}>
						{t('rail.show')}
					</button>
				</div>
				{children}
			</div>
		);
	}
	return (
		<div className={cx(styles.layout, folded && styles.folded)} data-rail={screen}>
			<div className={styles.main}>{children}</div>
			<aside className={styles.rail} aria-label={t('rail.label')}>
				<div className={styles.head}>
					<button
						type="button"
						className={cx(ui.btn, ui.ghost, styles.fold)}
						aria-expanded={!folded}
						title={t(folded ? 'rail.expand' : 'rail.collapse')}
						aria-label={t(folded ? 'rail.expand' : 'rail.collapse')}
						onClick={() => setRailFolded(screen, !folded)}
					>
						{folded === rtl ? '›' : '‹'}
					</button>
					{folded ? null : (
						<>
							<h2 className={styles.title}>{title}</h2>
							<button type="button" className={cx(ui.btn, ui.ghost)} onClick={() => set(false)}>
								{t('rail.hide')}
							</button>
						</>
					)}
				</div>
				{folded ? null : (
					<div className={styles.body} data-testid="rail-body">
						{rail}
					</div>
				)}
			</aside>
		</div>
	);
}

/** A rail note, for a page still loading or one the backend could not give. */
export function RailNote({ children, error }: { children: ReactNode; error?: boolean }) {
	return (
		<p className={cx(styles.note, error && styles.error)} role={error ? 'alert' : undefined}>
			{children}
		</p>
	);
}
