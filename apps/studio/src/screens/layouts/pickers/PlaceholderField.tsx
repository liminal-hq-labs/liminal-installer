// A text that may hold {placeholders}: typing a brace offers the names a screen fills in.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useRef, useState } from 'react';
import { useStudio } from '../../../app/StudioContext';
import { t } from '../../../i18n/messages';
import type { PlaceholderInfo, PropSpec } from '../../../lib/types';
import { cx } from '../../../ui/cx';
import text from '../../../ui/text.module.css';
import { FieldShell } from './FieldShell';
import styles from './pickers.module.css';
import { lineKeys, textOf, useDraft } from './useDraft';
import { useChecked, type FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	differs: boolean;
	onReset: () => void;
}

/** The word being typed after an unclosed `{` before `caret`, with where it starts. */
function openBrace(value: string, caret: number): { from: number; query: string } | null {
	const before = value.slice(0, caret);
	const from = before.lastIndexOf('{');
	if (from < 0 || before.indexOf('}', from) >= 0) return null;
	const query = before.slice(from + 1);
	return /^[a-z_.]*$/.test(query) ? { from, query } : null;
}

export function PlaceholderField({ spec, ctx, differs, onReset }: Props) {
	const studio = useStudio();
	const [names, setNames] = useState<PlaceholderInfo[]>([]);
	useEffect(() => {
		let current = true;
		void Promise.resolve()
			.then(() => studio.api.listPlaceholders())
			.then((list) => current && setNames(list))
			.catch(() => current && setNames([]));
		return () => {
			current = false;
		};
	}, [studio]);
	const [draft, setDraft, shown] = useDraft(ctx.value, textOf);
	const [caret, setCaret] = useState(0);
	const [active, setActive] = useState(0);
	const [open, setOpen] = useState(true);
	const input = useRef<HTMLInputElement>(null);
	const frame = useRef(0);
	// A pending caret move must not outlive the field.
	useEffect(() => () => cancelAnimationFrame(frame.current), []);
	const { check, save } = useChecked(ctx, draft === '' ? undefined : draft);
	const brace = open ? openBrace(draft, caret) : null;
	const matches = brace ? names.filter((n) => n.name.startsWith(brace.query)) : [];
	const insert = (name: string) => {
		if (!brace) return;
		const after = draft.slice(caret);
		const next = `${draft.slice(0, brace.from)}{${name}}${after.startsWith('}') ? after.slice(1) : after}`;
		const at = brace.from + name.length + 2;
		setDraft(next);
		setCaret(at);
		setActive(0);
		cancelAnimationFrame(frame.current);
		frame.current = requestAnimationFrame(() => input.current?.setSelectionRange(at, at));
	};
	const keys = lineKeys(shown, setDraft);
	return (
		<FieldShell
			spec={spec}
			notes={check?.notes}
			differs={differs}
			onReset={onReset}
			look={ctx.look}
		>
			{({ id, describedBy }) => (
				<>
					<input
						ref={input}
						id={id}
						type="text"
						role="combobox"
						aria-expanded={matches.length > 0}
						aria-controls={`${id}-list`}
						aria-autocomplete="list"
						aria-describedby={describedBy}
						value={draft}
						onChange={(e) => {
							setDraft(e.target.value);
							setCaret(e.target.selectionStart ?? e.target.value.length);
							setActive(0);
							setOpen(true);
						}}
						onSelect={(e) => setCaret(e.currentTarget.selectionStart ?? 0)}
						onBlur={(e) => {
							if (e.target.value !== shown)
								void save(e.target.value === '' ? undefined : e.target.value);
						}}
						onKeyDown={(e) => {
							if (matches.length > 0) {
								if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
									e.preventDefault();
									const step = e.key === 'ArrowDown' ? 1 : -1;
									setActive((active + step + matches.length) % matches.length);
									return;
								}
								if (e.key === 'Enter' || e.key === 'Tab') {
									e.preventDefault();
									insert(matches[active]!.name);
									return;
								}
								if (e.key === 'Escape') {
									e.preventDefault();
									setOpen(false);
									return;
								}
							}
							keys(e);
						}}
					/>
					{matches.length > 0 ? (
						<ul className={styles.suggest} id={`${id}-list`} role="listbox">
							{matches.map((m, i) => (
								<li key={m.name} role="presentation">
									<button
										type="button"
										role="option"
										aria-selected={i === active}
										tabIndex={-1}
										onMouseDown={(e) => e.preventDefault()}
										onClick={() => insert(m.name)}
									>
										<span className={cx(text.mono, text.small)}>{`{${m.name}}`}</span>
										<span className={cx(text.dim, text.small)}>{m.help}</span>
									</button>
								</li>
							))}
						</ul>
					) : null}
					<span className={styles.help}>{t('layouts.field.placeholderHint')}</span>
				</>
			)}
		</FieldShell>
	);
}
