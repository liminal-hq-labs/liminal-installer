// A box for a condition: the backend's parser marks what it cannot read, and completion offers what could be typed.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useId, useRef, useState } from 'react';
import { t } from '../../i18n/messages';
import { useStudio } from '../../app/StudioContext';
import type { ConditionCheck, ConditionCompletion } from '../../lib/types';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './ConditionBox.module.css';

interface Props {
	value: string | undefined;
	/** Names the box for a screen reader and above the field. */
	label: string;
	/** The flow whose layouts' state is offered; every layout's when left out. */
	flow?: string;
	/** Called with the trimmed text when it changes: on Enter, on leaving the box or on choosing a suggestion. */
	onCommit: (value: string) => void;
}

const WORD = /[A-Za-z0-9_.'"-]*$/;
const MAX_SHOWN = 8;

/** The heading of a group of suggestions. */
function groupLabel(group: string): string {
	switch (group) {
		case 'target':
			return t('flow.conditionGroup.target');
		case 'component':
			return t('flow.conditionGroup.component');
		case 'state':
			return t('flow.conditionGroup.state');
		default:
			return t('flow.conditionGroup.system');
	}
}

/** The text split around the error span, which the backend counts in UTF-16 units as a string does. */
function around(value: string, span: { start: number; end: number }) {
	return [value.slice(0, span.start), value.slice(span.start, span.end), value.slice(span.end)];
}

export function ConditionBox({ value, label, flow, onCommit }: Props) {
	const { api } = useStudio();
	const id = useId();
	const listId = `${id}-list`;
	const noteId = `${id}-note`;
	const input = useRef<HTMLInputElement>(null);
	const [draft, setDraft] = useState(value ?? '');
	const [caret, setCaret] = useState(0);
	const [check, setCheck] = useState<ConditionCheck | null>(null);
	const [open, setOpen] = useState(false);
	const [forced, setForced] = useState(false);
	const [active, setActive] = useState(-1);
	useEffect(() => setDraft(value ?? ''), [value]);

	// The backend reads the text a moment after the last key, and only the newest answer is kept.
	useEffect(() => {
		let current = true;
		const timer = setTimeout(() => {
			api
				.checkCondition(draft, flow)
				.then((c) => current && setCheck(c))
				.catch(() => current && setCheck(null));
		}, 120);
		return () => {
			current = false;
			clearTimeout(timer);
		};
	}, [api, draft, flow]);

	const token = WORD.exec(draft.slice(0, caret))?.[0] ?? '';
	const query = token.toLowerCase();
	const shown: ConditionCompletion[] = (check?.completions ?? [])
		.filter((c) => c.text.toLowerCase().includes(query) && c.text !== token)
		.slice(0, MAX_SHOWN);
	const listOpen = open && (forced || query !== '') && shown.length > 0;

	const commit = (next: string) => {
		const trimmed = next.trim();
		setDraft(trimmed);
		if (trimmed !== (value ?? '')) onCommit(trimmed);
	};
	const accept = (c: ConditionCompletion) => {
		const before = draft.slice(0, caret - token.length);
		const after = draft.slice(caret);
		const next = before + c.text + after;
		const at = (before + c.text).length;
		setDraft(next);
		setCaret(at);
		setOpen(false);
		setForced(false);
		setActive(-1);
		requestAnimationFrame(() => input.current?.setSelectionRange(at, at));
	};

	const span = check && !check.ok ? check.span : undefined;
	let note: string | null = null;
	if (check && !check.ok) note = check.message ?? null;
	else if (check?.unknown_components.length)
		note = t('flow.conditionUnknownComponent', { id: check.unknown_components.join(', ') });
	else if (check && draft.trim() === '') note = t('flow.conditionEmpty');
	const bad = !!span || !!check?.unknown_components.length;

	return (
		<div className={ui.field}>
			<label htmlFor={id} className={ui.fieldLabel}>
				{label}
			</label>
			<div className={styles.wrap}>
				<input
					ref={input}
					id={id}
					type="text"
					role="combobox"
					aria-expanded={listOpen}
					aria-controls={listId}
					aria-autocomplete="list"
					aria-invalid={bad}
					aria-describedby={noteId}
					aria-activedescendant={listOpen && active >= 0 ? `${id}-opt-${active}` : undefined}
					className={text.mono}
					value={draft}
					spellCheck={false}
					onChange={(e) => {
						setDraft(e.target.value);
						setCaret(e.target.selectionStart ?? e.target.value.length);
						setOpen(true);
						setForced(false);
						setActive(-1);
					}}
					onSelect={(e) => setCaret(e.currentTarget.selectionStart ?? 0)}
					onBlur={() => {
						setOpen(false);
						commit(draft);
					}}
					onKeyDown={(e) => {
						if (e.key === ' ' && e.ctrlKey) {
							e.preventDefault();
							setOpen(true);
							setForced(true);
						} else if (listOpen && e.key === 'ArrowDown') {
							e.preventDefault();
							setActive((a) => (a + 1) % shown.length);
						} else if (listOpen && e.key === 'ArrowUp') {
							e.preventDefault();
							setActive((a) => (a <= 0 ? shown.length - 1 : a - 1));
						} else if (listOpen && (e.key === 'Enter' || e.key === 'Tab') && active >= 0) {
							e.preventDefault();
							accept(shown[active]!);
						} else if (e.key === 'Escape' && listOpen) {
							e.preventDefault();
							setOpen(false);
						} else if (e.key === 'Enter') {
							e.currentTarget.blur();
						}
					}}
				/>
				<ul
					id={listId}
					role="listbox"
					aria-label={t('flow.conditionSuggestions')}
					className={styles.list}
					hidden={!listOpen}
				>
					{shown.map((c, i) => (
						<li
							key={c.text}
							id={`${id}-opt-${i}`}
							role="option"
							aria-selected={i === active}
							className={i === active ? `${styles.option} ${styles.active}` : styles.option}
							// Keep the focus in the box so choosing does not count as leaving it.
							onMouseDown={(e) => {
								e.preventDefault();
								accept(c);
							}}
						>
							<span className={text.mono}>{c.text}</span>
							<span className={styles.detail}>
								{groupLabel(c.group)} · {c.detail}
							</span>
						</li>
					))}
				</ul>
			</div>
			{span ? (
				<div className={`${styles.mirror} ${text.mono}`} aria-hidden="true">
					{around(draft, span).map((part, i) =>
						i === 1 ? <mark key={i}>{part}</mark> : <span key={i}>{part}</span>,
					)}
				</div>
			) : null}
			<p id={noteId} role="status" className={bad ? styles.bad : styles.note}>
				{note ?? (check ? t('flow.conditionOk') : '')}
			</p>
		</div>
	);
}
