// The list of the project's themes: one row for each, with the renderers it draws for and who uses it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { KeyboardEvent } from 'react';
import { t, tn } from '../../i18n/messages';
import type { ThemeSummary } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ThemesScreen.module.css';

export interface ThemeListProps {
	items: ThemeSummary[];
	selected: string | null;
	onSelect(id: string): void;
}

/** The element id of a list row. */
export const rowId = (id: string): string => `theme-row-${id}`;

export function ThemeList({ items, selected, onSelect }: ThemeListProps) {
	const keys = (e: KeyboardEvent<HTMLElement>) => {
		const at = items.findIndex((x) => x.id === selected);
		const go = (i: number) => {
			const next = items[Math.max(0, Math.min(items.length - 1, i))];
			if (!next) return;
			e.preventDefault();
			onSelect(next.id);
			// The roving tab stop follows the selection, so focus goes to the row that now has it.
			queueMicrotask(() => document.getElementById(rowId(next.id))?.focus());
		};
		if (e.key === 'ArrowDown') go(at + 1);
		else if (e.key === 'ArrowUp') go(at - 1);
		else if (e.key === 'Home') go(0);
		else if (e.key === 'End') go(items.length - 1);
	};
	return (
		<div
			role="listbox"
			aria-label={t('themes.list.label')}
			className={styles.list}
			onKeyDown={keys}
			data-testid="themes-list"
		>
			{items.map((theme) => {
				const on = theme.id === selected;
				return (
					<div
						key={theme.id}
						id={rowId(theme.id)}
						role="option"
						aria-selected={on}
						tabIndex={on || (!selected && items[0] === theme) ? 0 : -1}
						className={cx(styles.row, on && styles.rowOn)}
						onClick={() => onSelect(theme.id)}
					>
						<span className={styles.rowMain}>
							<span className={styles.rowTitle}>
								<strong>{theme.name}</strong>
								<span className={cx(text.mono, text.dim)}>{theme.id}</span>
							</span>
							<span className={styles.chips}>
								{theme.renderers.map((r) => (
									<span key={r} className={ui.chip}>
										{r}
									</span>
								))}
							</span>
							<span className={cx(text.small, text.muted)}>
								{theme.targets.length > 0
									? tn('themes.list.targets', theme.targets.length)
									: t('themes.list.unused')}
								{theme.has_stage ? ` · ${t('themes.list.stage')}` : ''}
							</span>
							{theme.problems > 0 ? (
								<span className={cx(text.small, styles.rowWarn)}>
									{tn('themes.list.problems', theme.problems)}
								</span>
							) : null}
						</span>
						{theme.is_default ? (
							<span className={cx(ui.pill, ui.pillOk)}>{t('themes.list.default')}</span>
						) : null}
					</div>
				);
			})}
		</div>
	);
}
