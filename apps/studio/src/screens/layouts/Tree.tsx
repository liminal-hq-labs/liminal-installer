// The Layouts screen's node tree and its add-node palette.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState } from 'react';
import { t } from '../../i18n/messages';
import { describeNode, getNode, insertNodes, moveNode, removeNode } from '../../lib/layoutEdit';
import { GROUPS, PALETTE, paletteItem } from '../../lib/palette';
import { refKey, screenRows, type Ref, type Scope } from '@liminal-hq/installer-renderer';
import type { Layout } from '../../lib/types';
import { useProject, useStudio } from '../../app/StudioContext';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../LayoutsScreen.module.css';
import { same, useScreenParts } from './useScreenParts';

export function Tree() {
	const studio = useStudio();
	const layoutPath = useProject((s) => s.layoutPath);
	const { stage, page, step, openIsStage, active, activeScope } = useScreenParts();
	const [addId, setAddId] = useState('text');
	const item = paletteItem(addId) ?? PALETTE[0]!;
	const [scopeChoice, setScopeChoice] = useState<Scope | null>(null);
	const canStage = Boolean(stage) && !openIsStage;
	const target: Scope =
		scopeChoice && (scopeChoice === 'page' || canStage)
			? scopeChoice
			: item.scope === 'stage' && canStage
				? 'stage'
				: openIsStage
					? 'stage'
					: 'page';
	const save = (next: Layout, label: string) =>
		void studio.run(() => studio.saveLayout(next, label));
	const select = (ref: Ref) =>
		studio.project.setState({ layoutScope: ref.scope, layoutPath: ref.path });
	const node = active ? getNode(active.root, layoutPath) : undefined;
	const rows = screenRows(stage?.root ?? null, page?.root ?? null, step);
	const targetLayout = target === 'stage' ? stage : (page ?? stage);
	return (
		<div>
			<ul className={styles.tree} role="tree" aria-label={t('layouts.nodes')}>
				{rows.map(({ ref, depth, node: n }) => {
					const selected = ref.scope === activeScope && same(ref.path, layoutPath);
					const shared = ref.scope === 'stage' && !openIsStage && canStage;
					return (
						<li
							key={refKey(ref)}
							role="treeitem"
							aria-selected={selected}
							className={cx(selected && styles.selected, shared && styles.shared)}
							style={{ paddingInlineStart: 8 + depth * 16 }}
							tabIndex={0}
							data-scope={ref.scope}
							onClick={() => select(ref)}
							onKeyDown={(e) => {
								if (e.key === 'Enter') select(ref);
							}}
						>
							<span className={styles.kind}>{describeNode(n)}</span>
							{shared ? (
								<span className={cx(ui.chip, styles.scopeChip)} title={t('layouts.scopeStageHint')}>
									{t('layouts.scopeStage')}
								</span>
							) : null}
							{Object.keys(n.overrides ?? {}).map((r) => (
								<span key={r} className={ui.chip} title={t('layouts.hasOverride', { renderer: r })}>
									{r}
								</span>
							))}
						</li>
					);
				})}
			</ul>
			<div className={styles.palette}>
				<label className={ui.field}>
					<span className={ui.fieldLabel}>{t('layouts.kindToAdd')}</span>
					<select
						aria-label={t('layouts.kindToAdd')}
						value={addId}
						onChange={(e) => {
							setAddId(e.target.value);
							setScopeChoice(null);
						}}
					>
						{GROUPS.map((g) => (
							<optgroup key={g.id} label={g.label()}>
								{PALETTE.filter((p) => p.group === g.id).map((p) => (
									<option key={p.id} value={p.id}>
										{p.label()}
									</option>
								))}
							</optgroup>
						))}
					</select>
				</label>
				<p className={cx(text.dim, text.small)} data-testid="palette-hint">
					{item.hint()}
				</p>
				{canStage ? (
					<div role="radiogroup" aria-label={t('layouts.addTo')} className={styles.scopePick}>
						{(['page', 'stage'] as const).map((sc) => (
							<label key={sc} className={ui.check}>
								<input
									type="radio"
									name="add-scope"
									checked={target === sc}
									onChange={() => setScopeChoice(sc)}
								/>
								{sc === 'page' ? t('layouts.addToPage') : t('layouts.addToStage')}
							</label>
						))}
					</div>
				) : null}
			</div>
			<div className={ui.toolbar}>
				<button
					type="button"
					className={ui.btn}
					disabled={!targetLayout}
					onClick={() => {
						if (!targetLayout) return;
						// Inside the selection when it is in the layout being added to, else at that layout's root.
						const at = targetLayout === active ? layoutPath : [];
						const r = insertNodes(targetLayout, at, item.build());
						select({ scope: targetLayout === stage ? 'stage' : 'page', path: r.path });
						save(
							r.layout,
							t('history.addNode', { kind: item.label().toLowerCase(), id: targetLayout.id }),
						);
					}}
				>
					{t('layouts.addChild')}
				</button>
				<button
					type="button"
					className={cx(ui.btn, ui.ghost)}
					disabled={layoutPath.length === 0}
					aria-label={t('layouts.moveUp')}
					onClick={() => {
						if (!active) return;
						const r = moveNode(active, layoutPath, -1);
						select({ scope: activeScope, path: r.path });
						save(r.layout, t('history.moveNode', { id: active.id }));
					}}
				>
					↑
				</button>
				<button
					type="button"
					className={cx(ui.btn, ui.ghost)}
					disabled={layoutPath.length === 0}
					aria-label={t('layouts.moveDown')}
					onClick={() => {
						if (!active) return;
						const r = moveNode(active, layoutPath, 1);
						select({ scope: activeScope, path: r.path });
						save(r.layout, t('history.moveNode', { id: active.id }));
					}}
				>
					↓
				</button>
				<button
					type="button"
					className={cx(ui.btn, ui.danger)}
					disabled={layoutPath.length === 0 || node?.kind === 'slot'}
					onClick={() => {
						if (!active) return;
						const p = layoutPath;
						select({ scope: activeScope, path: p.slice(0, -1) });
						save(removeNode(active, p), t('history.removeNode', { id: active.id }));
					}}
				>
					{t('layouts.remove')}
				</button>
			</div>
		</div>
	);
}
