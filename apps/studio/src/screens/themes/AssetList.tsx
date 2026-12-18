// The Assets tab: every file of the theme's folder but `theme.toml` and the layouts, with what uses each.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useStudio, useThemes } from '../../app/StudioContext';
import { t, tn, type MessageId } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import type { AssetInfo, AssetKind, ThemeView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import media from '../MediaScreen.module.css';
import styles from '../ThemesScreen.module.css';

const KIND_MESSAGE: Record<AssetKind, MessageId> = {
	image: 'themes.kind.image',
	audio: 'themes.kind.audio',
	other: 'themes.kind.other',
};

const isBitmap = (a: AssetInfo) => a.name.toLowerCase().endsWith('.bmp');

/** What an asset is used for, in words. */
function usage(users: string[]): string {
	return users
		.map((user) => {
			if (user === 'win32.side_image') return t('themes.asset.usedSide');
			if (user === 'audio.music') return t('themes.asset.usedMusic');
			return t('themes.asset.usedLayout', { layout: user.replace(/^layout:/, '') });
		})
		.join(', ');
}

export function AssetList({ view }: { view: ThemeView }) {
	const studio = useStudio();
	const busy = useThemes((s) => s.busy);
	const revision = useThemes((s) => s.revision);
	const id = view.summary.id;

	/** Picks a file and imports it as `name`, or beside the others by its own name. */
	const importFile = (name: string | null) =>
		studio.run(async () => {
			const source = await studio.api.pickAsset(studio.project.getState().summary?.root);
			if (!source) return;
			const result = await studio.themes.importAsset(source, name);
			if (result && !result.undoable) {
				studio.toasts.show(t('themes.notUndoable', { name: result.name }), false, 6000);
			}
		});
	const use = (edit: { side_image: string } | { music: string }, label: string) =>
		void studio.run(() => studio.themes.edit(edit, label));

	return (
		<div className={styles.assets}>
			<div className={ui.toolbar}>
				<button
					type="button"
					className={ui.btn}
					disabled={busy}
					onClick={() => void importFile(null)}
				>
					{t('themes.assets.import')}
				</button>
				<span className={cx(text.small, text.muted)}>
					{tn('themes.assets.count', view.assets.length)}
				</span>
			</div>
			{view.assets.length === 0 ? (
				<p className={text.muted}>{t('themes.assets.none')}</p>
			) : (
				<div className={media.scroll}>
					<table className={media.table} aria-label={t('themes.assets.label')}>
						<thead>
							<tr>
								<th scope="col">
									<span className={styles.srOnly}>{t('themes.assets.thumb')}</span>
								</th>
								<th scope="col">{t('themes.assets.name')}</th>
								<th scope="col">{t('themes.assets.kind')}</th>
								<th scope="col" className={media.num}>
									{t('themes.assets.size')}
								</th>
								<th scope="col">{t('themes.assets.usedBy')}</th>
								<th scope="col">
									<span className={styles.srOnly}>{t('themes.pages.actions')}</span>
								</th>
							</tr>
						</thead>
						<tbody>
							{view.assets.map((a) => (
								<tr key={a.name} data-asset={a.name}>
									<td>
										{a.kind === 'image' && a.path ? (
											<img
												className={styles.thumb}
												src={studio.api.assetUrl(a.path, `${revision}-${a.size}`)}
												alt=""
												width={40}
												height={40}
											/>
										) : null}
									</td>
									<th scope="row" className={text.mono}>
										{a.name}
									</th>
									<td>{t(KIND_MESSAGE[a.kind])}</td>
									<td className={media.num}>
										{a.width && a.height ? `${a.width}×${a.height} · ` : ''}
										{t('themes.assets.bytes', { bytes: formatBytes(a.size) })}
									</td>
									<td className={text.small}>
										{a.used_by.length > 0 ? usage(a.used_by) : t('themes.asset.unused')}
									</td>
									<td>
										<div className={styles.rowButtons}>
											<button
												type="button"
												className={cx(ui.btn, ui.small)}
												disabled={busy}
												onClick={() => void importFile(a.name)}
											>
												{t('themes.assets.replace')}
											</button>
											{isBitmap(a) && view.summary.side_image !== a.name ? (
												<button
													type="button"
													className={cx(ui.btn, ui.small)}
													disabled={busy}
													onClick={() =>
														use({ side_image: a.name }, t('history.themeSide', { theme: id }))
													}
												>
													{t('themes.assets.useSide')}
												</button>
											) : null}
											{a.kind === 'audio' && view.music !== a.name ? (
												<button
													type="button"
													className={cx(ui.btn, ui.small)}
													disabled={busy}
													onClick={() =>
														use({ music: a.name }, t('history.themeMusic', { theme: id }))
													}
												>
													{t('themes.assets.useMusic')}
												</button>
											) : null}
											<button
												type="button"
												className={cx(ui.btn, ui.small, ui.danger)}
												disabled={busy}
												onClick={() => void studio.run(() => studio.removeThemeAsset(a.name))}
											>
												{t('themes.assets.remove')}
											</button>
										</div>
									</td>
								</tr>
							))}
						</tbody>
					</table>
				</div>
			)}
			<p className={cx(text.small, text.muted)}>{t('themes.assets.undoNote')}</p>
		</div>
	);
}
