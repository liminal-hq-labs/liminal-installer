// The Layouts screen's node tree: an ARIA tree with drag and drop, the keyboard moves and the insert panel.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useRef, useState, type DragEvent, type KeyboardEvent } from 'react';
import { beginDrag, endDrag, draggingNow, placeAt } from '@liminal-hq/installer-renderer/edit';
import { refKey, screenRows, type Ref } from '@liminal-hq/installer-renderer';
import { t } from '../../i18n/messages';
import { describeNode } from '../../lib/layoutEdit';
import { useProject } from '../../app/StudioContext';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../LayoutsScreen.module.css';
import { setDropHint } from './dropHint';
import { InsertPanel } from './InsertPanel';
import { nodeName, useLayoutEdit } from './useLayoutEdit';
import { same, useScreenParts } from './useScreenParts';

const clear = (list: Element | null) => {
	list?.querySelectorAll('[data-drop]').forEach((el) => el.removeAttribute('data-drop'));
	list?.querySelectorAll('[data-dragging]').forEach((el) => el.removeAttribute('data-dragging'));
};

export function Tree() {
	const edit = useLayoutEdit();
	const layoutPath = useProject((s) => s.layoutPath);
	const { stage, page, step, openIsStage, activeScope } = useScreenParts();
	const canStage = Boolean(stage) && !openIsStage;
	const rows = screenRows(stage?.root ?? null, page?.root ?? null, step);
	const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set());
	const searchRef = useRef<HTMLInputElement | null>(null);
	const listRef = useRef<HTMLUListElement | null>(null);
	const typed = useRef({ text: '', at: 0 });

	// The rows in view: those with no collapsed ancestor.
	const visible = rows.filter((row, i) => {
		for (let up = i - 1, depth = row.depth; up >= 0 && depth > 0; up--) {
			const above = rows[up]!;
			if (above.depth < depth) {
				depth = above.depth;
				if (collapsed.has(refKey(above.ref))) return false;
			}
		}
		return true;
	});
	const isSelected = (ref: Ref) => ref.scope === activeScope && same(ref.path, layoutPath);
	const selectedAt = visible.findIndex((r) => isSelected(r.ref));
	const focusRow = (ref: Ref) =>
		listRef.current?.querySelector<HTMLElement>(`[data-key="${refKey(ref)}"]`)?.focus();
	const go = (to: Ref | undefined) => {
		if (!to) return;
		edit.select(to);
		focusRow(to);
	};
	const toggle = (key: string, open: boolean) =>
		setCollapsed((was) => {
			const next = new Set(was);
			if (open) next.delete(key);
			else next.add(key);
			return next;
		});

	const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
		if ((e.target as HTMLElement).closest('input, textarea, select')) return;
		const at = selectedAt < 0 ? 0 : selectedAt;
		const here = visible[at];
		const key = e.key;
		const done = () => {
			e.preventDefault();
			e.stopPropagation();
		};
		if (e.altKey && !e.ctrlKey && !e.metaKey) {
			const move = { ArrowUp: 'up', ArrowDown: 'down', ArrowRight: 'indent', ArrowLeft: 'outdent' }[
				key
			] as 'up' | 'down' | 'indent' | 'outdent' | undefined;
			if (move) {
				done();
				void edit.step(move);
			}
			return;
		}
		if (e.ctrlKey || e.metaKey) {
			const lower = key.toLowerCase();
			const action = { c: edit.copyNode, x: edit.cut, v: edit.paste, d: edit.duplicate }[
				lower as 'c' | 'x' | 'v' | 'd'
			];
			if (action) {
				done();
				void action();
			}
			return;
		}
		if (key === 'ArrowDown') {
			done();
			go(visible[Math.min(at + 1, visible.length - 1)]?.ref);
		} else if (key === 'ArrowUp') {
			done();
			go(visible[Math.max(at - 1, 0)]?.ref);
		} else if (key === 'Home') {
			done();
			go(visible[0]?.ref);
		} else if (key === 'End') {
			done();
			go(visible[visible.length - 1]?.ref);
		} else if (key === 'ArrowRight' && here) {
			done();
			const k = refKey(here.ref);
			if (collapsed.has(k)) toggle(k, true);
			else if (visible[at + 1] && visible[at + 1]!.depth > here.depth) go(visible[at + 1]!.ref);
		} else if (key === 'ArrowLeft' && here) {
			done();
			const k = refKey(here.ref);
			const hasKids = visible[at + 1] && visible[at + 1]!.depth > here.depth;
			if (hasKids && !collapsed.has(k)) toggle(k, false);
			else {
				const parent = [...visible.slice(0, at)].reverse().find((r) => r.depth < here.depth);
				go(parent?.ref);
			}
		} else if (key === 'Escape') {
			if (edit.selected.path.length === 0) return;
			done();
			go({ scope: edit.selected.scope, path: edit.selected.path.slice(0, -1) });
		} else if (key === 'Delete') {
			done();
			void edit.remove();
		} else if (key === '/') {
			done();
			searchRef.current?.focus();
		} else if (key === 'Enter' || key === ' ') {
			if (here) {
				done();
				edit.select(here.ref);
			}
		} else if (key.length === 1 && !e.altKey) {
			// Type-ahead: a letter, or letters typed in quick succession, go to the next row that starts with them.
			const now = Date.now();
			const word = now - typed.current.at < 800 ? typed.current.text + key : key;
			typed.current = { text: word, at: now };
			const lower = word.toLowerCase();
			const starts = (i: number) =>
				describeNode(visible[i]!.node).toLowerCase().startsWith(lower) ||
				nodeName(visible[i]!.node).toLowerCase().startsWith(lower);
			const order = visible.map((_, i) => (at + (word.length > 1 ? 0 : 1) + i) % visible.length);
			const hit = order.find(starts);
			if (hit !== undefined) {
				done();
				go(visible[hit]!.ref);
			}
		}
	};

	const rowDrop = (e: DragEvent<HTMLLIElement>, key: string, drop: boolean) => {
		const payload = draggingNow();
		if (!payload) return;
		const row = e.currentTarget;
		clear(listRef.current);
		const place = placeAt(row.getBoundingClientRect(), e.clientY, edit.accepts(key).length > 0);
		const why = edit.refusal(payload, key, place);
		if (why) {
			if (!drop) {
				row.setAttribute('data-drop', 'refused');
				setDropHint(why);
			}
			return;
		}
		e.preventDefault();
		if (drop) {
			setDropHint(null);
			endDrag();
			void edit.drop(payload, key, place);
		} else {
			if (e.dataTransfer) e.dataTransfer.dropEffect = payload.type === 'palette' ? 'copy' : 'move';
			row.setAttribute('data-drop', place);
			setDropHint(null);
		}
	};

	return (
		<div>
			<ul
				ref={listRef}
				className={styles.tree}
				role="tree"
				aria-label={t('layouts.nodes')}
				aria-describedby="tree-help"
				onKeyDown={onKeyDown}
				onDragLeave={(e) => {
					if (e.relatedTarget instanceof Node && e.currentTarget.contains(e.relatedTarget)) return;
					clear(e.currentTarget);
					setDropHint(null);
				}}
			>
				{visible.map(({ ref, depth, node: n }, i) => {
					const key = refKey(ref);
					const selected = isSelected(ref);
					const shared = ref.scope === 'stage' && !openIsStage && canStage;
					const isParent = rows[rows.findIndex((r) => refKey(r.ref) === key) + 1]?.depth! > depth;
					const open = !collapsed.has(key);
					return (
						<li
							key={key}
							role="treeitem"
							aria-selected={selected}
							aria-level={depth + 1}
							aria-expanded={isParent ? open : undefined}
							className={cx(selected && styles.selected, shared && styles.shared)}
							style={{ paddingInlineStart: 8 + depth * 16 }}
							// One row is in the tab order: the selected one, or the first when nothing is selected.
							tabIndex={selected || (selectedAt < 0 && i === 0) ? 0 : -1}
							data-scope={ref.scope}
							data-key={key}
							draggable={ref.path.length > 0}
							onClick={() => edit.select(ref)}
							onDragStart={(e) => {
								e.stopPropagation();
								beginDrag(e, { type: 'node', key });
								e.currentTarget.setAttribute('data-dragging', 'true');
							}}
							onDragEnd={() => {
								endDrag();
								clear(listRef.current);
								setDropHint(null);
							}}
							onDragOver={(e) => rowDrop(e, key, false)}
							onDrop={(e) => rowDrop(e, key, true)}
						>
							<span
								className={styles.twisty}
								aria-hidden="true"
								title={
									isParent
										? open
											? t('tree.collapse', { node: nodeName(n) })
											: t('tree.expand', { node: nodeName(n) })
										: undefined
								}
								onClick={(e) => {
									if (!isParent) return;
									e.stopPropagation();
									toggle(key, !open);
								}}
							>
								{isParent ? (open ? '▾' : '▸') : ''}
							</span>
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
			<p className={cx(text.dim, text.small)} id="tree-help">
				{t('dnd.help')}
			</p>
			<div className={ui.toolbar}>
				<button
					type="button"
					className={cx(ui.btn, ui.ghost)}
					disabled={edit.selected.path.length === 0}
					aria-label={t('layouts.moveUp')}
					onClick={() => void edit.step('up')}
				>
					↑
				</button>
				<button
					type="button"
					className={cx(ui.btn, ui.ghost)}
					disabled={edit.selected.path.length === 0}
					aria-label={t('layouts.moveDown')}
					onClick={() => void edit.step('down')}
				>
					↓
				</button>
				<button
					type="button"
					className={cx(ui.btn, ui.danger)}
					disabled={edit.selected.path.length === 0 || edit.selectedNode?.kind === 'slot'}
					onClick={() => void edit.remove()}
				>
					{t('layouts.remove')}
				</button>
			</div>
			<InsertPanel searchRef={searchRef} />
		</div>
	);
}
