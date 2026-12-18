// Fields for the plain property types: text, number, on or off, a choice, a list and a bind.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState } from 'react';
import { t } from '../../../i18n/messages';
import type { PropSpec } from '../../../lib/types';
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

/** One-line text, a number, or JSON for a list: the draft is saved when the field is left or Enter is pressed. */
export function ScalarField({ spec, ctx, differs, onReset }: Props) {
	const multi = spec.type === 'list';
	const [draft, setDraft, shown] = useDraft(ctx.value, (v) =>
		multi && Array.isArray(v) ? JSON.stringify(v) : textOf(v),
	);
	const [broken, setBroken] = useState(false);
	// A number or list is checked as what it will be saved as; text as typed.
	const parsed = ((): unknown => {
		const trimmed = draft.trim();
		if (trimmed === '') return undefined;
		if (spec.type === 'number') return Number.isNaN(Number(trimmed)) ? trimmed : Number(trimmed);
		if (multi) {
			try {
				return JSON.parse(trimmed);
			} catch {
				return undefined;
			}
		}
		return draft;
	})();
	const { check, save } = useChecked(ctx, broken ? undefined : parsed);
	const onBlur = (value: string) => {
		if (value === shown) return;
		const trimmed = value.trim();
		if (multi && trimmed !== '') {
			try {
				JSON.parse(trimmed);
			} catch {
				setBroken(true);
				return;
			}
		}
		setBroken(false);
		void save(
			trimmed === ''
				? undefined
				: spec.type === 'number'
					? Number.isNaN(Number(trimmed))
						? trimmed
						: Number(trimmed)
					: multi
						? JSON.parse(trimmed)
						: value,
		);
	};
	const notes = [...(check?.notes ?? [])];
	if (broken)
		notes.push({ severity: 'error', code: 'bad-json', message: t('layouts.field.badJson') });
	return (
		<FieldShell spec={spec} notes={notes} differs={differs} onReset={onReset} look={ctx.look}>
			{({ id, describedBy }) =>
				multi ? (
					<textarea
						id={id}
						aria-describedby={describedBy}
						className={cx(styles.json, text.mono)}
						value={draft}
						onChange={(e) => {
							setBroken(false);
							setDraft(e.target.value);
						}}
						onBlur={(e) => onBlur(e.target.value)}
						onKeyDown={lineKeys(shown, setDraft)}
					/>
				) : (
					<input
						id={id}
						aria-describedby={describedBy}
						type={spec.type === 'number' ? 'number' : 'text'}
						step={spec.type === 'number' ? 'any' : undefined}
						value={draft}
						onChange={(e) => setDraft(e.target.value)}
						onBlur={(e) => onBlur(e.target.value)}
						onKeyDown={lineKeys(shown, setDraft)}
					/>
				)
			}
		</FieldShell>
	);
}

/** A choice of the schema's values, or on and off, with "default" for not set. A change is saved at once. */
export function ChoiceField({ spec, ctx, differs, onReset }: Props) {
	const bool = spec.type === 'bool';
	const options = bool ? ['true', 'false'] : spec.values;
	const current = ctx.value === undefined ? '' : String(ctx.value);
	const { check, save } = useChecked(ctx, undefined);
	return (
		<FieldShell
			spec={spec}
			notes={check?.notes}
			differs={differs}
			onReset={onReset}
			look={ctx.look}
		>
			{({ id, describedBy }) => (
				<select
					id={id}
					aria-describedby={describedBy}
					value={current}
					onChange={(e) => {
						const v = e.target.value;
						void save(v === '' ? undefined : bool ? v === 'true' : v);
					}}
				>
					<option value="">{t('layouts.field.default')}</option>
					{bool
						? options.map((o) => (
								<option key={o} value={o}>
									{o === 'true' ? t('layouts.field.on') : t('layouts.field.off')}
								</option>
							))
						: options.map((o) => (
								<option key={o} value={o}>
									{o}
								</option>
							))}
				</select>
			)}
		</FieldShell>
	);
}
