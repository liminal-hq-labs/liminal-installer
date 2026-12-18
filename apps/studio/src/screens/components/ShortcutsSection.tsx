// Shortcuts: a name, what it opens, where it goes and its arguments, with what the chosen target cannot do said beside it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import media from '../MediaScreen.module.css';
import { FieldInput } from './Field';
import { Problems } from './Problems';
import { problemsAt, replaced, without, type SectionProps } from './editing';

/** The install paths of the component's own files, for the target and open-with fields to suggest. */
export function useOwnPaths(component: string): string[] {
	const landing = useComponents((s) => s.landings[component]);
	return [...new Set((landing?.rows ?? []).map((r) => r.destination))];
}

export function ShortcutsSection({ view, disabled, commit }: SectionProps) {
	const places = useComponents((s) => s.places);
	const matchTarget = useComponents((s) => s.matchTarget);
	const paths = useOwnPaths(view.component.id);
	const c = view.component;
	const list = c.shortcut;
	const argsAllowed = places.length === 0 || places.every((p) => p.args_allowed);
	const listId = `shortcut-paths-${c.id}`;
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby="comp-shortcuts-h">
			<h3 id="comp-shortcuts-h">{t('components.shortcuts.title')}</h3>
			<datalist id={listId}>
				{paths.map((p) => (
					<option key={p} value={p} />
				))}
			</datalist>
			{list.length === 0 ? <p className={text.muted}>{t('components.shortcuts.none')}</p> : null}
			{list.length > 0 && !argsAllowed ? (
				<p className={cx(text.small, text.dim)}>
					{t('components.shortcuts.argsUnsupported', { target: matchTarget })}
				</p>
			) : null}
			{list.length > 0 ? (
				<div className={media.scroll}>
					<table className={media.table}>
						<thead>
							<tr>
								<th scope="col">{t('components.shortcuts.name')}</th>
								<th scope="col">{t('components.shortcuts.target')}</th>
								<th scope="col">{t('components.shortcuts.place')}</th>
								<th scope="col">{t('components.shortcuts.args')}</th>
								<th scope="col">
									<span className={styles.srOnly}>{t('components.actions')}</span>
								</th>
							</tr>
						</thead>
						<tbody>
							{list.map((s, i) => {
								const place = places.find((p) => p.name === s.in);
								const set = (next: typeof s) =>
									commit({ shortcut: replaced(list, i, next) }, 'history.componentShortcuts');
								return (
									<tr key={i}>
										<td>
											<FieldInput
												id={`shortcut-${i}-name`}
												label={t('components.shortcuts.nameOf', { n: i + 1 })}
												value={s.name}
												disabled={disabled}
												onCommit={(name) => set({ ...s, name })}
											/>
										</td>
										<td>
											<FieldInput
												id={`shortcut-${i}-target`}
												label={t('components.shortcuts.targetOf', { n: i + 1 })}
												value={s.target}
												mono
												list={listId}
												disabled={disabled}
												onCommit={(target) => set({ ...s, target })}
											/>
										</td>
										<td>
											<select
												className={media.input}
												aria-label={t('components.shortcuts.placeOf', { n: i + 1 })}
												value={s.in}
												disabled={disabled}
												onChange={(e) => set({ ...s, in: e.target.value })}
											>
												{places.some((p) => p.name === s.in) ? null : (
													<option value={s.in}>{s.in}</option>
												)}
												{places.map((p) => (
													<option
														key={p.name}
														value={p.name}
														disabled={!p.allowed && p.name !== s.in}
													>
														{p.allowed
															? p.name
															: t('components.shortcuts.refusedPlace', { name: p.name })}
													</option>
												))}
											</select>
											{place && !place.allowed ? (
												<span className={cx(text.small, text.err)} role="note">
													{place.reason}
													{place.code ? ` (${place.code})` : ''}
												</span>
											) : null}
										</td>
										<td>
											<FieldInput
												id={`shortcut-${i}-args`}
												label={t('components.shortcuts.argsOf', { n: i + 1 })}
												value={s.args ?? ''}
												mono
												disabled={disabled || !argsAllowed}
												onCommit={(args) => {
													const { args: _was, ...rest } = s;
													set(args === '' ? rest : { ...rest, args });
												}}
											/>
										</td>
										<td>
											<button
												type="button"
												className={cx(ui.btn, ui.small, ui.ghost)}
												disabled={disabled}
												aria-label={t('components.shortcuts.remove', { n: i + 1 })}
												onClick={() =>
													commit({ shortcut: without(list, i) }, 'history.componentShortcuts')
												}
											>
												{t('components.remove')}
											</button>
											<Problems problems={problemsAt(view.problems, { shortcut: s.name })} />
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
								shortcut: [
									...list,
									{
										name: t('components.shortcuts.newName'),
										target: paths[0] ?? '{install}/',
										in: 'start_menu',
									},
								],
							},
							'history.componentShortcuts',
						)
					}
				>
					{t('components.shortcuts.add')}
				</button>
			</div>
		</section>
	);
}
