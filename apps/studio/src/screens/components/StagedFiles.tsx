// Staged files: everything under `installer/dist/`, what uses it, where it came from, with thumbnails for pictures.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { useComponents, useStudio } from '../../app/StudioContext';
import { t, tn } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import type { StagedFile } from '../../lib/types';
import { MessageText } from '../../ui/MessageText';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import media from '../MediaScreen.module.css';

/** A bitmap or an icon: the files a thumbnail is worth drawing for. Only decides whether to ask for one. */
const PICTURE = /\.(png|bmp|ico|gif|jpe?g|svg)$/i;

/** A picture the backend let the web view load; nothing while it is being let through or when it cannot be. */
function Thumbnail({ file, revision }: { file: StagedFile; revision: number }) {
	const studio = useStudio();
	const [src, setSrc] = useState<string | null>(null);
	useEffect(() => {
		let current = true;
		setSrc(null);
		if (PICTURE.test(file.path))
			void studio.components.thumbnail(file.path).then((url) => {
				if (current) setSrc(url);
			});
		return () => {
			current = false;
		};
	}, [studio, file.path, revision]);
	return src ? (
		<img className={styles.thumb} src={src} alt="" width={32} height={32} />
	) : (
		<span className={styles.thumb} aria-hidden="true" />
	);
}

/** The rules that use a file, grouped by component with the targets each applies on. */
function usesByComponent(file: StagedFile): [string, string[]][] {
	const by = new Map<string, string[]>();
	for (const u of file.users) by.set(u.component, [...(by.get(u.component) ?? []), u.target]);
	return [...by];
}

export function StagedFiles() {
	const studio = useStudio();
	const staged = useComponents((s) => s.staged);
	const stage = useComponents((s) => s.stage);
	const busy = useComponents((s) => s.busy);
	const revision = useComponents((s) => s.revision);
	if (!staged) return null;
	const refreshable = staged.files.filter((f) => f.origin && f.origin_found);
	return (
		<section
			className={cx(ui.card, styles.section)}
			aria-labelledby="staged-h"
			data-testid="staged-files"
		>
			<div className={styles.sectionHead}>
				<h2 id="staged-h">{t('components.staged.title')}</h2>
				<button
					type="button"
					className={ui.btn}
					disabled={busy || refreshable.length === 0}
					onClick={() => void studio.run(() => studio.components.refreshStaged())}
				>
					{t('components.staged.refreshAll')}
				</button>
			</div>
			<p className={cx(text.small, text.dim)}>{t('components.staged.help')}</p>
			{staged.git_note ? (
				<p className={cx(text.small, styles.warn)} role="note">
					<MessageText message={staged.git_note.message} />{' '}
					<code className={text.mono}>{staged.git_note.line}</code>
				</p>
			) : null}
			{stage ? (
				<p className={cx(text.small, stage.error ? text.err : text.muted)} aria-live="polite">
					{stage.error
						? stage.error
						: stage.running
							? t('components.stage.copying', { path: stage.item || '…' })
							: tn('components.stage.done', stage.written)}
					{stage.change ? ` ${stage.change}` : ''}
					{stage.warnings.map((w) => ` ${w}`).join('')}
				</p>
			) : null}
			{staged.files.length === 0 ? (
				<p className={text.muted}>{t('components.staged.none')}</p>
			) : (
				<div className={media.scroll}>
					<table className={media.table}>
						<thead>
							<tr>
								<th scope="col">
									<span className={styles.srOnly}>{t('components.staged.picture')}</span>
								</th>
								<th scope="col">{t('components.staged.file')}</th>
								<th scope="col" className={media.num}>
									{t('components.staged.size')}
								</th>
								<th scope="col">{t('components.staged.usedBy')}</th>
								<th scope="col">{t('components.staged.origin')}</th>
								<th scope="col">
									<span className={styles.srOnly}>{t('components.actions')}</span>
								</th>
							</tr>
						</thead>
						<tbody>
							{staged.files.map((f) => (
								<tr key={f.path} data-unused={f.unused}>
									<td>
										<Thumbnail file={f} revision={revision} />
									</td>
									<th scope="row" className={text.mono}>
										{f.path}
									</th>
									<td className={media.num}>{formatBytes(f.bytes)}</td>
									<td>
										{f.unused ? (
											<span className={ui.pill}>{t('components.staged.unused')}</span>
										) : (
											<ul className={ui.plain}>
												{usesByComponent(f).map(([component, targets]) => (
													<li key={component} className={cx(text.small, text.muted)}>
														{targets.length > 2
															? tn('components.staged.useMany', targets.length, { component })
															: t('components.staged.use', {
																	component,
																	target: targets.join(', '),
																})}
													</li>
												))}
											</ul>
										)}
									</td>
									<td className={cx(text.small, text.mono)}>
										{f.origin ? (
											<>
												{f.origin}
												{!f.origin_found ? (
													<span className={text.err}> {t('components.staged.originGone')}</span>
												) : f.origin_changed ? (
													<span className={styles.warn}>
														{' '}
														{t('components.staged.originChanged')}
													</span>
												) : null}
											</>
										) : (
											<span className={text.dim}>{t('components.staged.noOrigin')}</span>
										)}
									</td>
									<td className={styles.rowButtons}>
										<button
											type="button"
											className={cx(ui.btn, ui.small)}
											disabled={busy || !f.origin || !f.origin_found}
											aria-label={t('components.staged.refreshOne', { path: f.path })}
											onClick={() =>
												void studio.run(() => studio.components.refreshStaged([f.path]))
											}
										>
											{t('components.staged.refresh')}
										</button>
										{f.unused ? (
											<button
												type="button"
												className={cx(ui.btn, ui.small, ui.danger)}
												disabled={busy}
												aria-label={t('components.staged.removeOne', { path: f.path })}
												onClick={() => void studio.run(() => studio.removeStagedFiles([f.path]))}
											>
												{t('components.remove')}
											</button>
										) : null}
									</td>
								</tr>
							))}
						</tbody>
						<tfoot>
							<tr>
								<th scope="row" colSpan={2}>
									{tn('components.staged.count', staged.files.length)}
								</th>
								<td className={media.num}>{formatBytes(staged.bytes)}</td>
								<td colSpan={3} />
							</tr>
						</tfoot>
					</table>
				</div>
			)}
		</section>
	);
}
