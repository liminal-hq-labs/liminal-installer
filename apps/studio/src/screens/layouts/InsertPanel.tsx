// The insert palette: a search box and the node kinds and presets by group, each drawn small in the current look.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useMemo, useState, type RefObject } from 'react';
import { LayoutPreview, lookFor, type Scope } from '@liminal-hq/installer-renderer';
import { beginDrag, endDrag } from '@liminal-hq/installer-renderer/edit';
import { t } from '../../i18n/messages';
import { GROUPS, PALETTE, type PaletteItem } from '../../lib/palette';
import type { Layout } from '../../lib/types';
import { productVars } from '../../preview/previewTarget';
import { useProject } from '../../app/StudioContext';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../LayoutsScreen.module.css';
import { setDropHint } from './dropHint';
import { useLayoutEdit } from './useLayoutEdit';
import { useScreenParts } from './useScreenParts';

/** What an item looks like, small: the nodes it builds, in a window of the current look. */
function Drawing({ item }: { item: PaletteItem }) {
	const renderer = useProject((s) => s.layoutRenderer);
	const summary = useProject((s) => s.summary);
	const layoutId = useProject((s) => s.layoutId);
	const themeId = layoutId.includes('/') ? layoutId.split('/')[0]! : null;
	const sample = useMemo<Layout>(
		() => ({
			version: 1,
			id: `insert-${item.id}`,
			root: { kind: item.scope === 'stage' ? 'backdrop' : 'window', children: item.build() },
		}),
		[item],
	);
	if (!renderer) return null;
	const look = lookFor(renderer, themeId);
	return (
		<div className={styles.drawing} aria-hidden="true" inert data-look={look}>
			<LayoutPreview
				layout={sample}
				renderer={renderer}
				options={{
					theme: themeId,
					vars: summary ? productVars(summary) : {},
					fit: 'contain',
					badge: false,
				}}
			/>
		</div>
	);
}

export function InsertPanel({ searchRef }: { searchRef: RefObject<HTMLInputElement | null> }) {
	const edit = useLayoutEdit();
	const { stage, openIsStage } = useScreenParts();
	const [query, setQuery] = useState('');
	const [scopeChoice, setScopeChoice] = useState<Scope | null>(null);
	const canStage = Boolean(stage) && !openIsStage;
	const needle = query.trim().toLowerCase();
	const matches = (item: PaletteItem) =>
		needle === '' ||
		`${item.label()} ${item.hint()} ${item.id} ${item.kinds.join(' ')}`
			.toLowerCase()
			.includes(needle);
	const shown = GROUPS.map((g) => ({
		group: g,
		items: PALETTE.filter((p) => p.group === g.id && matches(p)),
	})).filter((g) => g.items.length > 0);
	const targetFor = (item: PaletteItem): Scope =>
		scopeChoice && (scopeChoice === 'page' || canStage)
			? scopeChoice
			: item.scope === 'stage' && canStage
				? 'stage'
				: openIsStage
					? 'stage'
					: 'page';
	const insert = (item: PaletteItem) => {
		const scope = targetFor(item);
		const layout = edit.layoutFor(scope);
		if (!layout) return;
		// Inside the selection when it is in the layout being added to, else at that layout's root.
		const at = edit.selected.scope === scope && layout === edit.active ? edit.selected.path : [];
		void edit.insertAt(
			scope,
			at,
			'auto',
			item.build(),
			t('history.addNode', { kind: item.label().toLowerCase(), id: layout.id }),
		);
	};
	return (
		<div className={styles.palette}>
			<label className={ui.field}>
				<span className={ui.fieldLabel}>{t('insert.title')}</span>
				<input
					ref={searchRef}
					type="search"
					aria-label={t('insert.search')}
					placeholder={t('insert.searchHint')}
					value={query}
					onChange={(e) => setQuery(e.target.value)}
					onKeyDown={(e) => {
						if (e.key === 'Escape') {
							setQuery('');
							e.currentTarget.blur();
						}
					}}
				/>
			</label>
			<p className={cx(text.dim, text.small)}>{t('insert.help')}</p>
			{canStage ? (
				<div role="radiogroup" aria-label={t('layouts.addTo')} className={styles.scopePick}>
					{(['page', 'stage'] as const).map((sc) => (
						<label key={sc} className={ui.check}>
							<input
								type="radio"
								name="add-scope"
								checked={(scopeChoice ?? 'page') === sc}
								onChange={() => setScopeChoice(sc)}
							/>
							{sc === 'page' ? t('layouts.addToPage') : t('layouts.addToStage')}
						</label>
					))}
				</div>
			) : null}
			{shown.length === 0 ? (
				<p className={cx(text.muted, text.small)} role="status">
					{t('insert.none', { query })}
				</p>
			) : null}
			<div className={styles.insertScroll}>
				{shown.map(({ group, items }) => (
					<section key={group.id} aria-label={group.label()}>
						<h4 className={styles.groupHead}>{group.label()}</h4>
						<ul className={styles.insertList}>
							{items.map((item) => (
								<li key={item.id}>
									<div
										role="button"
										tabIndex={0}
										className={styles.insertItem}
										draggable
										data-testid={`insert-${item.id}`}
										aria-label={t('insert.item', { item: item.label() })}
										title={item.hint()}
										onClick={() => insert(item)}
										onKeyDown={(e) => {
											if (e.key !== 'Enter' && e.key !== ' ') return;
											e.preventDefault();
											insert(item);
										}}
										onDragStart={(e) => beginDrag(e, { type: 'palette', id: item.id })}
										onDragEnd={() => {
											endDrag();
											setDropHint(null);
										}}
									>
										<Drawing item={item} />
										<span className={styles.insertText}>
											<strong>{item.label()}</strong>
											<span className={cx(text.dim, text.small)}>{item.hint()}</span>
										</span>
									</div>
								</li>
							))}
						</ul>
					</section>
				))}
			</div>
		</div>
	);
}
