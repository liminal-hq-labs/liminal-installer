// A combobox for a node's bind: suggestions for the node's kind from the backend, and any typed value.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useId, useState } from 'react';
import { t } from '../i18n/messages';
import type { BindSuggestion } from '../lib/types';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './BindPicker.module.css';

interface Props {
	value: string;
	suggestions: BindSuggestion[];
	/** Called with the trimmed value when it changes, by choosing a suggestion, Enter or leaving the field. */
	onCommit: (value: string) => void;
}

export function BindPicker({ value, suggestions, onCommit }: Props) {
	const id = useId();
	const listId = `${id}-list`;
	const [draft, setDraft] = useState(value);
	const [open, setOpen] = useState(false);
	const [active, setActive] = useState(-1);
	useEffect(() => setDraft(value), [value]);
	// Show everything until the person types something other than the current value.
	const query = draft === value ? '' : draft.trim().toLowerCase();
	const shown = suggestions.filter((s) => s.bind.toLowerCase().includes(query));
	const listOpen = open && shown.length > 0;
	const commit = (next: string) => {
		const trimmed = next.trim();
		setDraft(trimmed);
		setOpen(false);
		setActive(-1);
		if (trimmed !== value) onCommit(trimmed);
	};
	return (
		<div className={ui.field}>
			<label htmlFor={id} className={ui.fieldLabel}>
				{t('layouts.bind')}
			</label>
			<div className={styles.wrap}>
				<input
					id={id}
					type="text"
					role="combobox"
					aria-expanded={listOpen}
					aria-controls={listId}
					aria-autocomplete="list"
					aria-activedescendant={listOpen && active >= 0 ? `${id}-opt-${active}` : undefined}
					className={text.mono}
					value={draft}
					placeholder={t('layouts.bindPlaceholder')}
					onChange={(e) => {
						setDraft(e.target.value);
						setOpen(true);
						setActive(-1);
					}}
					onFocus={() => setOpen(true)}
					onBlur={() => commit(draft)}
					onKeyDown={(e) => {
						if (e.key === 'ArrowDown') {
							e.preventDefault();
							setOpen(true);
							setActive((i) => (shown.length ? (i + 1) % shown.length : -1));
						} else if (e.key === 'ArrowUp') {
							e.preventDefault();
							setActive((i) => (shown.length ? (i <= 0 ? shown.length - 1 : i - 1) : -1));
						} else if (e.key === 'Enter') {
							e.preventDefault();
							commit(listOpen && active >= 0 ? shown[active]!.bind : draft);
						} else if (e.key === 'Escape' && listOpen) {
							e.preventDefault();
							e.stopPropagation();
							setOpen(false);
						}
					}}
				/>
				<ul
					id={listId}
					role="listbox"
					aria-label={t('layouts.bindSuggestions')}
					className={styles.list}
					hidden={!listOpen}
				>
					{shown.map((s, i) => (
						<li
							key={s.bind}
							id={`${id}-opt-${i}`}
							role="option"
							aria-selected={i === active}
							className={cx(styles.option, i === active && styles.active)}
							// Keep focus in the input so choosing does not blur it first.
							onMouseDown={(e) => e.preventDefault()}
							onClick={() => commit(s.bind)}
						>
							<span className={text.mono}>{s.bind}</span>
							<span className={cx(text.muted, text.small)}>{s.description}</span>
						</li>
					))}
				</ul>
			</div>
		</div>
	);
}
