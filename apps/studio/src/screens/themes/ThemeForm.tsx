// The Settings tab: the form over `theme.toml`, the pages the theme adds, and the layouts and targets it belongs to.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState } from 'react';
import { useStudio, useThemes } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import type { PageRow, ThemeEdit, ThemeView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import media from '../MediaScreen.module.css';
import styles from '../ThemesScreen.module.css';
import { useDraft } from '../media/useDraft';

const NONE = '';

/** A text field that writes when it is left. */
function Field(props: {
	id: string;
	label: string;
	value: string;
	placeholder?: string;
	disabled: boolean;
	mono?: boolean;
	onCommit(value: string): void;
}) {
	const draft = useDraft(props.value, () => null, props.onCommit);
	return (
		<div className={media.fieldBlock}>
			<label htmlFor={props.id}>{props.label}</label>
			<input
				id={props.id}
				type="text"
				className={cx(media.input, props.mono && text.mono)}
				spellCheck={false}
				autoComplete="off"
				placeholder={props.placeholder}
				disabled={props.disabled}
				{...draft.props}
			/>
		</div>
	);
}

function PageRows({
	view,
	disabled,
	onChange,
}: {
	view: ThemeView;
	disabled: boolean;
	onChange(rows: PageRow[], label: string): void;
}) {
	const [added, setAdded] = useState<PageRow>({ id: '', layout: '', skippable: false });
	const change = (index: number, patch: Partial<PageRow>) =>
		onChange(
			view.pages.map((row, i) => (i === index ? { ...row, ...patch } : row)),
			t('history.themePage', { theme: view.summary.id }),
		);
	return (
		<div className={styles.pages}>
			<h3>{t('themes.pages.title')}</h3>
			<p className={cx(text.small, text.muted)}>{t('themes.pages.help')}</p>
			{view.pages.length === 0 ? (
				<p className={text.muted}>{t('themes.pages.none')}</p>
			) : (
				<div className={media.scroll}>
					<table className={media.table}>
						<thead>
							<tr>
								<th scope="col">{t('themes.pages.id')}</th>
								<th scope="col">{t('themes.pages.layout')}</th>
								<th scope="col">{t('themes.pages.before')}</th>
								<th scope="col">{t('themes.pages.after')}</th>
								<th scope="col">{t('themes.pages.skippable')}</th>
								<th scope="col">
									<span className={styles.srOnly}>{t('themes.pages.actions')}</span>
								</th>
							</tr>
						</thead>
						<tbody>
							{view.pages.map((row, i) => (
								<tr key={row.id}>
									<th scope="row" className={text.mono}>
										{row.id}
									</th>
									<td>
										<PageField
											label={t('themes.pages.layoutOf', { page: row.id })}
											value={row.layout}
											disabled={disabled}
											onCommit={(layout) => change(i, { layout })}
										/>
									</td>
									<td>
										<PageField
											label={t('themes.pages.beforeOf', { page: row.id })}
											value={row.before ?? ''}
											disabled={disabled}
											onCommit={(before) => change(i, { before })}
										/>
									</td>
									<td>
										<PageField
											label={t('themes.pages.afterOf', { page: row.id })}
											value={row.after ?? ''}
											disabled={disabled}
											onCommit={(after) => change(i, { after })}
										/>
									</td>
									<td>
										<input
											type="checkbox"
											aria-label={t('themes.pages.skippableOf', { page: row.id })}
											checked={row.skippable}
											disabled={disabled}
											onChange={(e) => change(i, { skippable: e.target.checked })}
										/>
									</td>
									<td>
										<button
											type="button"
											className={cx(ui.btn, ui.small)}
											disabled={disabled}
											onClick={() =>
												onChange(
													view.pages.filter((_, at) => at !== i),
													t('history.themePageRemove', { theme: view.summary.id, page: row.id }),
												)
											}
										>
											{t('themes.pages.remove')}
										</button>
									</td>
								</tr>
							))}
						</tbody>
					</table>
				</div>
			)}
			<form
				className={styles.addRow}
				onSubmit={(e) => {
					e.preventDefault();
					onChange(
						[...view.pages, added],
						t('history.themePageAdd', { theme: view.summary.id, page: added.id }),
					);
					setAdded({ id: '', layout: '', skippable: false });
				}}
			>
				<label className={ui.field}>
					<span>{t('themes.pages.id')}</span>
					<input
						type="text"
						className={cx(media.input, text.mono)}
						value={added.id}
						disabled={disabled}
						onChange={(e) => setAdded({ ...added, id: e.target.value })}
					/>
				</label>
				<label className={ui.field}>
					<span>{t('themes.pages.layout')}</span>
					<input
						type="text"
						className={cx(media.input, text.mono)}
						value={added.layout}
						disabled={disabled}
						onChange={(e) => setAdded({ ...added, layout: e.target.value })}
					/>
				</label>
				<label className={ui.field}>
					<span>{t('themes.pages.before')}</span>
					<input
						type="text"
						className={cx(media.input, text.mono)}
						value={added.before ?? ''}
						disabled={disabled}
						onChange={(e) => setAdded({ ...added, before: e.target.value })}
					/>
				</label>
				<button
					type="submit"
					className={ui.btn}
					disabled={disabled || !added.id.trim() || !added.layout.trim()}
				>
					{t('themes.pages.add')}
				</button>
			</form>
		</div>
	);
}

function PageField(props: {
	label: string;
	value: string;
	disabled: boolean;
	onCommit(value: string): void;
}) {
	const draft = useDraft(props.value, () => null, props.onCommit);
	return (
		<input
			type="text"
			aria-label={props.label}
			className={cx(media.input, text.mono)}
			spellCheck={false}
			disabled={props.disabled}
			{...draft.props}
		/>
	);
}

export function ThemeForm({ view }: { view: ThemeView }) {
	const studio = useStudio();
	const busy = useThemes((s) => s.busy);
	const id = view.summary.id;
	const apply = (edit: ThemeEdit, label: string) =>
		void studio.run(() => studio.themes.edit(edit, label));
	const toggle = (renderer: string) => {
		const has = view.summary.renderers.includes(renderer);
		const renderers = has
			? view.summary.renderers.filter((r) => r !== renderer)
			: [...view.summary.renderers, renderer];
		apply({ renderers }, t('history.themeRenderers', { theme: id }));
	};
	const audio = view.assets.filter((a) => a.kind === 'audio');
	const images = view.assets.filter((a) => a.name.toLowerCase().endsWith('.bmp'));
	return (
		<div className={styles.form}>
			<Field
				id="theme-name"
				label={t('themes.form.name')}
				value={view.summary.name}
				disabled={busy}
				onCommit={(name) => apply({ name }, t('history.themeName', { theme: id }))}
			/>
			<div className={media.fieldBlock}>
				<span id="theme-id-label">{t('themes.form.id')}</span>
				<code aria-labelledby="theme-id-label">{id}</code>
			</div>
			<fieldset className={media.group}>
				<legend>{t('themes.form.renderers')}</legend>
				<div className={styles.chips}>
					{view.known_renderers.map((r) => {
						const on = view.summary.renderers.includes(r);
						return (
							<button
								key={r}
								type="button"
								role="switch"
								aria-checked={on}
								className={cx(media.switch, on && media.switchOn)}
								disabled={busy || (on && view.summary.renderers.length === 1)}
								onClick={() => toggle(r)}
							>
								{r}
							</button>
						);
					})}
				</div>
			</fieldset>
			<Field
				id="theme-fallback"
				label={t('themes.form.fallback')}
				value={view.summary.fallback ?? ''}
				placeholder={t('themes.form.fallbackNone')}
				disabled={busy}
				mono
				onCommit={(fallback) => apply({ fallback }, t('history.themeFallback', { theme: id }))}
			/>
			<div className={media.fieldBlock}>
				<label htmlFor="theme-music">{t('themes.form.music')}</label>
				<select
					id="theme-music"
					className={media.input}
					value={view.music ?? NONE}
					disabled={busy}
					onChange={(e) => apply({ music: e.target.value }, t('history.themeMusic', { theme: id }))}
				>
					<option value={NONE}>{t('themes.form.none')}</option>
					{view.music && !audio.some((a) => a.name === view.music) ? (
						<option value={view.music}>{view.music}</option>
					) : null}
					{audio.map((a) => (
						<option key={a.name} value={a.name}>
							{a.name}
						</option>
					))}
				</select>
			</div>
			<div className={media.fieldBlock}>
				<label htmlFor="theme-side">{t('themes.form.side')}</label>
				<select
					id="theme-side"
					className={media.input}
					value={view.summary.side_image ?? NONE}
					disabled={busy}
					onChange={(e) =>
						apply({ side_image: e.target.value }, t('history.themeSide', { theme: id }))
					}
				>
					<option value={NONE}>{t('themes.form.none')}</option>
					{view.summary.side_image && !images.some((a) => a.name === view.summary.side_image) ? (
						<option value={view.summary.side_image}>{view.summary.side_image}</option>
					) : null}
					{images.map((a) => (
						<option key={a.name} value={a.name}>
							{a.name}
						</option>
					))}
				</select>
				<p className={cx(text.small, text.muted)}>{t('themes.form.sideHelp')}</p>
			</div>
			<PageRows view={view} disabled={busy} onChange={(pages, label) => apply({ pages }, label)} />
			<div className={styles.links}>
				<h3>{t('themes.layouts.title')}</h3>
				{view.summary.layouts.length === 0 ? (
					<p className={text.muted}>{t('themes.layouts.none')}</p>
				) : (
					<ul className={ui.plain}>
						{view.summary.layouts.map((layout) => (
							<li key={layout}>
								<button
									type="button"
									className={ui.linklike}
									onClick={() => void studio.run(() => studio.openThemeLayout(layout))}
								>
									{layout}
								</button>
							</li>
						))}
					</ul>
				)}
			</div>
			<div className={styles.links}>
				<h3>{t('themes.targets.title')}</h3>
				{view.summary.targets.length === 0 ? (
					<p className={text.muted}>{t('themes.targets.none')}</p>
				) : (
					<ul className={ui.plain}>
						{view.summary.targets.map((target) => (
							<li key={target} className={text.mono}>
								{target}
							</li>
						))}
					</ul>
				)}
			</div>
		</div>
	);
}
