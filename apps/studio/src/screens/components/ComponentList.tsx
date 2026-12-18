// The list of components: a listbox with arrow keys, Home, End, type-ahead and Alt+Up and Alt+Down to reorder.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useRef, type KeyboardEvent } from 'react';
import { t, tn } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import type { ComponentLanding, ComponentView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';

export interface ComponentListProps {
	items: ComponentView[];
	selected: string | null;
	landings: Record<string, ComponentLanding>;
	onSelect(id: string): void;
	onMove(id: string, to: number): void;
}

/** The element id of a list row. */
export const componentRowId = (id: string): string => `component-row-${id}`;

export function ComponentList({ items, selected, landings, onSelect, onMove }: ComponentListProps) {
	// Type-ahead without a timer: a letter typed soon after the last one extends the word.
	const typed = useRef({ word: '', at: 0 });
	const keys = (e: KeyboardEvent<HTMLElement>) => {
		const at = items.findIndex((x) => x.component.id === selected);
		const focusRow = (id: string) =>
			queueMicrotask(() => document.getElementById(componentRowId(id))?.focus());
		const go = (i: number) => {
			const next = items[Math.max(0, Math.min(items.length - 1, i))];
			if (!next) return;
			e.preventDefault();
			onSelect(next.component.id);
			focusRow(next.component.id);
		};
		if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && selected) {
			const to = at + (e.key === 'ArrowUp' ? -1 : 1);
			if (to < 0 || to >= items.length) return;
			e.preventDefault();
			onMove(selected, to);
			focusRow(selected);
		} else if (e.key === 'ArrowDown') go(at + 1);
		else if (e.key === 'ArrowUp') go(at - 1);
		else if (e.key === 'Home') go(0);
		else if (e.key === 'End') go(items.length - 1);
		else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
			const now = e.timeStamp || Date.now();
			const word = now - typed.current.at < 800 ? typed.current.word + e.key : e.key;
			typed.current = { word, at: now };
			const lower = word.toLowerCase();
			const found = items.find((x) => x.component.name.toLowerCase().startsWith(lower));
			if (found) {
				e.preventDefault();
				onSelect(found.component.id);
				focusRow(found.component.id);
			}
		}
	};
	return (
		<div
			role="listbox"
			aria-label={t('components.list.label')}
			className={styles.list}
			onKeyDown={keys}
			data-testid="components-list"
		>
			{items.map((view) => {
				const c = view.component;
				const on = c.id === selected;
				const landing = landings[c.id];
				return (
					<div
						key={c.id}
						id={componentRowId(c.id)}
						role="option"
						aria-selected={on}
						tabIndex={on || (!selected && items[0] === view) ? 0 : -1}
						className={cx(styles.row, on && styles.rowOn)}
						onClick={() => onSelect(c.id)}
					>
						<span className={styles.rowMain}>
							<span className={styles.rowTitle}>
								<strong>{c.name}</strong>
								<span className={cx(text.mono, text.dim)}>{c.id}</span>
								{view.problems.length > 0 ? (
									<span
										className={styles.problemDot}
										role="img"
										aria-label={tn('components.list.problems', view.problems.length)}
										title={tn('components.list.problems', view.problems.length)}
									/>
								) : null}
							</span>
							<span className={styles.chips}>
								<span className={ui.chip}>
									{c.required ? t('components.list.required') : t('components.list.optional')}
								</span>
								{!c.required && !c.default ? (
									<span className={ui.chip}>{t('components.list.unticked')}</span>
								) : null}
								{view.generated ? (
									<span className={ui.chip}>{t('components.list.generated')}</span>
								) : null}
								{c.targets.length === 0 ? (
									<span className={ui.chip}>{t('components.targets.all')}</span>
								) : (
									c.targets.map((id) => (
										<span key={id} className={ui.chip}>
											{id}
										</span>
									))
								)}
							</span>
							<span className={cx(text.small, text.muted)}>
								{landing
									? t('components.size', { size: formatBytes(landing.bytes) })
									: t('components.list.noSize')}
							</span>
						</span>
					</div>
				);
			})}
		</div>
	);
}
