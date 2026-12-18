// The entries of a checklist or radio group as a small table, or the name of a list.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { t } from '../../../i18n/messages';
import type { PropSpec } from '../../../lib/types';
import { cx } from '../../../ui/cx';
import text from '../../../ui/text.module.css';
import ui from '../../../ui/ui.module.css';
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

interface Entry {
	id?: string;
	label?: string;
	description?: string;
	required?: boolean;
	checked?: boolean;
	badges?: (string | { text: string; tone?: string })[];
	[more: string]: unknown;
}

const badgeText = (badge: string | { text: string }): string =>
	typeof badge === 'string' ? badge : badge.text;

/** The entry with badges for `words`, keeping the tone of a badge whose text did not change. */
function withBadges(row: Entry, words: string[]): Entry {
	const next: Entry = { ...row };
	if (words.length === 0) delete next.badges;
	else
		next.badges = words.map((word) => {
			const old = (row.badges ?? []).find((b) => typeof b !== 'string' && b.text === word);
			return typeof old === 'object' ? { ...old } : { text: word };
		});
	return next;
}

const entriesOf = (value: unknown): Entry[] => (Array.isArray(value) ? (value as Entry[]) : []);

/** The name of a list, such as `components`. A new list starts as that one, the usual choice. */
const NAMED_DEFAULT = 'components';

export function ItemsField({ spec, ctx, differs, onReset }: Props) {
	const named = typeof ctx.value === 'string';
	const [rows, setRows] = useState<Entry[]>(entriesOf(ctx.value));
	const savedRows = JSON.stringify(entriesOf(ctx.value));
	useEffect(() => setRows(JSON.parse(savedRows) as Entry[]), [savedRows]);
	const [name, setName, shownName] = useDraft(named ? ctx.value : undefined, textOf);
	const draft = named ? (name.trim() === '' ? undefined : name.trim()) : rows;
	const { check, save } = useChecked(ctx, draft);
	const [badgeDrafts, setBadgeDrafts] = useState<Record<number, string>>({});
	const change = (index: number, patch: Partial<Entry>, now = false) => {
		const next = rows.map((r, i) => (i === index ? { ...r, ...patch } : r));
		for (const row of next)
			for (const k of Object.keys(row)) if (row[k] === undefined) delete row[k];
		setRows(next);
		if (now) void save(next);
	};
	const commitRows = (next = rows) => {
		if (JSON.stringify(next) !== savedRows) void save(next);
	};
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
					<select
						id={id}
						aria-describedby={describedBy}
						value={named ? 'named' : 'entries'}
						onChange={(e) => void save(e.target.value === 'named' ? NAMED_DEFAULT : [])}
					>
						<option value="entries">{t('layouts.items.entries')}</option>
						<option value="named">{t('layouts.items.named')}</option>
					</select>
					{named ? (
						<input
							type="text"
							aria-label={t('layouts.items.listName')}
							className={text.mono}
							value={name}
							onChange={(e) => setName(e.target.value)}
							onBlur={(e) => {
								if (e.target.value.trim() !== shownName)
									void save(e.target.value.trim() === '' ? undefined : e.target.value.trim());
							}}
							onKeyDown={lineKeys(shownName, setName)}
						/>
					) : (
						<>
							{rows.map((row, i) => (
								<div
									key={i}
									className={styles.entry}
									role="group"
									aria-label={t('layouts.items.entryOf', { row: i + 1 })}
								>
									<label className={styles.cell}>
										<span>{t('layouts.items.id')}</span>
										<input
											type="text"
											aria-label={t('layouts.items.idOf', { row: i + 1 })}
											className={text.mono}
											value={row.id ?? ''}
											onChange={(e) => change(i, { id: e.target.value })}
											onBlur={() => commitRows()}
											onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
										/>
									</label>
									<label className={styles.cell}>
										<span>{t('layouts.items.label')}</span>
										<input
											type="text"
											aria-label={t('layouts.items.labelOf', { row: i + 1 })}
											value={row.label ?? ''}
											onChange={(e) => change(i, { label: e.target.value })}
											onBlur={() => commitRows()}
											onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
										/>
									</label>
									<label className={cx(styles.cell, styles.wide)}>
										<span>{t('layouts.items.description')}</span>
										<input
											type="text"
											aria-label={t('layouts.items.descriptionOf', { row: i + 1 })}
											value={row.description ?? ''}
											onChange={(e) => change(i, { description: e.target.value || undefined })}
											onBlur={() => commitRows()}
											onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
										/>
									</label>
									<label className={cx(styles.cell, styles.wide)}>
										<span>{t('layouts.items.badges')}</span>
										<input
											type="text"
											aria-label={t('layouts.items.badgesOf', { row: i + 1 })}
											value={badgeDrafts[i] ?? (row.badges ?? []).map(badgeText).join(', ')}
											onChange={(e) => setBadgeDrafts({ ...badgeDrafts, [i]: e.target.value })}
											onBlur={(e) => {
												const words = e.target.value
													.split(',')
													.map((b) => b.trim())
													.filter(Boolean);
												setBadgeDrafts({});
												const next = rows.map((r, j) => (j === i ? withBadges(r, words) : r));
												setRows(next);
												commitRows(next);
											}}
											onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
										/>
									</label>
									<div className={cx(styles.row, styles.wide)}>
										<label className={ui.check}>
											<input
												type="checkbox"
												aria-label={t('layouts.items.requiredOf', { row: i + 1 })}
												checked={row.required === true}
												onChange={(e) =>
													change(i, { required: e.target.checked || undefined }, true)
												}
											/>
											{t('layouts.items.required')}
										</label>
										<label className={ui.check}>
											<input
												type="checkbox"
												aria-label={t('layouts.items.checkedOf', { row: i + 1 })}
												checked={row.checked === true}
												onChange={(e) =>
													change(i, { checked: e.target.checked || undefined }, true)
												}
											/>
											{t('layouts.items.checked')}
										</label>
										<button
											type="button"
											className={cx(ui.btn, ui.ghost, ui.small)}
											aria-label={t('layouts.items.removeRow', { row: i + 1 })}
											onClick={() => commitRows(rows.filter((_, j) => j !== i))}
										>
											{t('layouts.items.remove')}
										</button>
									</div>
								</div>
							))}
							<div className={styles.row}>
								<button
									type="button"
									className={ui.btn}
									onClick={() =>
										commitRows([...rows, { id: `item-${rows.length + 1}`, label: '' }])
									}
								>
									{t('layouts.items.add')}
								</button>
							</div>
						</>
					)}
				</>
			)}
		</FieldShell>
	);
}
