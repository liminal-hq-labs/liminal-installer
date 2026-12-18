// File types, URL schemes and PATH entries: small tables with add and remove.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../../i18n/messages';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import media from '../MediaScreen.module.css';
import { FieldInput } from './Field';
import { Problems } from './Problems';
import { problemsAt, replaced, without, type SectionProps } from './editing';
import { useOwnPaths } from './ShortcutsSection';

export function FileTypesSection({ view, disabled, commit }: SectionProps) {
	const c = view.component;
	const list = c.file_types;
	const paths = useOwnPaths(c.id);
	const listId = `open-with-${c.id}`;
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby="comp-types-h">
			<h3 id="comp-types-h">{t('components.types.title')}</h3>
			<datalist id={listId}>
				{paths.map((p) => (
					<option key={p} value={p} />
				))}
			</datalist>
			{list.length === 0 ? <p className={text.muted}>{t('components.types.none')}</p> : null}
			{list.length > 0 ? (
				<div className={media.scroll}>
					<table className={media.table}>
						<thead>
							<tr>
								<th scope="col">{t('components.types.extension')}</th>
								<th scope="col">{t('components.types.name')}</th>
								<th scope="col">{t('components.types.openWith')}</th>
								<th scope="col">
									<span className={styles.srOnly}>{t('components.actions')}</span>
								</th>
							</tr>
						</thead>
						<tbody>
							{list.map((ft, i) => {
								const set = (next: typeof ft) =>
									commit({ file_types: replaced(list, i, next) }, 'history.componentFileTypes');
								return (
									<tr key={i}>
										<td>
											<FieldInput
												id={`type-${i}-ext`}
												label={t('components.types.extensionOf', { n: i + 1 })}
												value={ft.extension}
												mono
												disabled={disabled}
												onCommit={(extension) => set({ ...ft, extension })}
											/>
										</td>
										<td>
											<FieldInput
												id={`type-${i}-name`}
												label={t('components.types.nameOf', { n: i + 1 })}
												value={ft.name}
												disabled={disabled}
												onCommit={(name) => set({ ...ft, name })}
											/>
										</td>
										<td>
											<FieldInput
												id={`type-${i}-open`}
												label={t('components.types.openWithOf', { n: i + 1 })}
												value={ft.open_with ?? ''}
												mono
												list={listId}
												disabled={disabled}
												onCommit={(open) => {
													const { open_with: _was, ...rest } = ft;
													set(open === '' ? rest : { ...rest, open_with: open });
												}}
											/>
										</td>
										<td>
											<button
												type="button"
												className={cx(ui.btn, ui.small, ui.ghost)}
												disabled={disabled}
												aria-label={t('components.types.remove', { n: i + 1 })}
												onClick={() =>
													commit({ file_types: without(list, i) }, 'history.componentFileTypes')
												}
											>
												{t('components.remove')}
											</button>
											<Problems problems={problemsAt(view.problems, { fileType: ft.extension })} />
										</td>
									</tr>
								);
							})}
						</tbody>
					</table>
				</div>
			) : null}
			<div className={ui.rowActions}>
				<button
					type="button"
					className={ui.btn}
					disabled={disabled}
					onClick={() =>
						commit(
							{
								file_types: [
									...list,
									{
										extension: t('components.types.newExtension'),
										name: t('components.types.newName'),
									},
								],
							},
							'history.componentFileTypes',
						)
					}
				>
					{t('components.types.add')}
				</button>
			</div>
		</section>
	);
}

/** A list of single-line values: URL schemes or `PATH` entries. */
function TextList({
	view,
	disabled,
	commit,
	field,
	label,
	heading,
	none,
	add,
	newValue,
	itemLabel,
	removeLabel,
	history,
}: SectionProps & {
	field: 'url_schemes' | 'path';
	label: string;
	heading: string;
	none: string;
	add: string;
	newValue: string;
	itemLabel: (n: number) => string;
	removeLabel: (n: number) => string;
	history: 'history.componentUrlSchemes' | 'history.componentPath';
}) {
	const list = view.component[field];
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby={`comp-${field}-h`}>
			<h3 id={`comp-${field}-h`}>{heading}</h3>
			<p className={cx(text.small, text.dim)}>{label}</p>
			{list.length === 0 ? <p className={text.muted}>{none}</p> : null}
			<ul className={ui.plain}>
				{list.map((value, i) => (
					<li key={i} className={media.fieldRow}>
						<FieldInput
							id={`${field}-${i}`}
							label={itemLabel(i + 1)}
							value={value}
							mono
							disabled={disabled}
							onCommit={(next) => commit({ [field]: replaced(list, i, next) }, history)}
						/>
						<button
							type="button"
							className={cx(ui.btn, ui.small, ui.ghost)}
							disabled={disabled}
							aria-label={removeLabel(i + 1)}
							onClick={() => commit({ [field]: without(list, i) }, history)}
						>
							{t('components.remove')}
						</button>
					</li>
				))}
			</ul>
			<div className={ui.rowActions}>
				<button
					type="button"
					className={ui.btn}
					disabled={disabled}
					onClick={() => commit({ [field]: [...list, newValue] }, history)}
				>
					{add}
				</button>
			</div>
		</section>
	);
}

export function UrlSchemesSection(props: SectionProps) {
	return (
		<TextList
			{...props}
			field="url_schemes"
			heading={t('components.schemes.title')}
			label={t('components.schemes.help')}
			none={t('components.schemes.none')}
			add={t('components.schemes.add')}
			newValue={t('components.schemes.newValue')}
			itemLabel={(n) => t('components.schemes.itemOf', { n })}
			removeLabel={(n) => t('components.schemes.remove', { n })}
			history="history.componentUrlSchemes"
		/>
	);
}

export function PathSection(props: SectionProps) {
	return (
		<TextList
			{...props}
			field="path"
			heading={t('components.path.title')}
			label={t('components.path.help')}
			none={t('components.path.none')}
			add={t('components.path.add')}
			newValue="{install}"
			itemLabel={(n) => t('components.path.itemOf', { n })}
			removeLabel={(n) => t('components.path.remove', { n })}
			history="history.componentPath"
		/>
	);
}
