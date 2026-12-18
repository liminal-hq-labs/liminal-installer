// The Themes screen: the project's themes, and for the one picked its settings, assets, side picture and `theme.toml`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useStudio, useThemes } from '../app/StudioContext';
import { t, tn } from '../i18n/messages';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './ThemesScreen.module.css';
import { NewThemeCard } from './themes/NewThemeCard';
import { ThemeDetail } from './themes/ThemeDetail';
import { ThemeList } from './themes/ThemeList';

export function ThemesScreen() {
	const studio = useStudio();
	const items = useThemes((s) => s.items);
	const selected = useThemes((s) => s.selected);
	const view = useThemes((s) => s.view);
	const loaded = useThemes((s) => s.loaded);
	const loading = useThemes((s) => s.loading);
	const busy = useThemes((s) => s.busy);
	const error = useThemes((s) => s.error);
	const creating = useThemes((s) => s.creating);

	return (
		<div className={ui.screen}>
			<div className={ui.screenHead}>
				<div>
					<h1>{t('themes.title')}</h1>
					<p className={text.muted}>{t('themes.intro')}</p>
				</div>
				<div className={ui.toolbar}>
					<button
						type="button"
						className={cx(ui.btn, ui.primary)}
						disabled={busy || !loaded || creating}
						onClick={() => studio.themes.setCreating(true)}
					>
						{t('themes.new')}
					</button>
				</div>
			</div>
			{error ? (
				<p className={text.err} role="alert">
					{error}
				</p>
			) : null}
			{creating ? <NewThemeCard /> : null}
			{!loaded ? (
				loading ? (
					<p className={text.muted}>{t('themes.loading')}</p>
				) : null
			) : items.length === 0 ? (
				<section className={cx(ui.card, styles.empty)} aria-labelledby="themes-empty-h">
					<h2 id="themes-empty-h">{t('themes.empty.title')}</h2>
					<p className={text.muted}>{t('themes.empty.help')}</p>
				</section>
			) : (
				<div className={styles.body}>
					<ThemeList
						items={items}
						selected={selected}
						onSelect={(id) => void studio.run(() => studio.themes.select(id))}
					/>
					{view ? (
						<ThemeDetail view={view} />
					) : (
						<p className={text.muted}>{t('themes.detail.pick')}</p>
					)}
				</div>
			)}
			<p className={cx(text.small, text.dim)} aria-live="polite">
				{loaded ? tn('themes.count', items.length) : ''}
			</p>
		</div>
	);
}
