// One template parameter as a typed field: text, choice, multiple choice, bool or path.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId } from 'react';
import { t } from '../i18n/messages';
import type { TemplateParam, TemplateValue } from '../lib/types';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './Templates.module.css';

/**
 * The field for `param`. `problem` is what the backend said is wrong with the current value, shown when the person has
 * been in the field. `label` replaces the backend's label where the Studio has its own words for it.
 */
export function ParamField({
	param,
	label,
	value,
	problem,
	autoFocus,
	placeholder,
	required,
	onChange,
	onBlur,
	onBrowse,
}: {
	param: TemplateParam;
	label: string;
	value: TemplateValue;
	problem?: string | undefined;
	autoFocus?: boolean;
	placeholder?: string;
	/** The person must give a value: the template has no default for it. */
	required?: boolean;
	onChange(value: TemplateValue): void;
	onBlur(): void;
	/** Asks for a file; without it a path is typed only. */
	onBrowse?: () => void;
}) {
	const base = useId();
	const errorId = `${base}-error`;
	const inputId = `${base}-input`;
	const described = problem ? errorId : undefined;
	const error = problem ? (
		<span id={errorId} className={cx(text.err, text.small)} role="alert">
			{problem}
		</span>
	) : null;

	if (param.kind === 'bool') {
		return (
			<div className={ui.field}>
				<label className={ui.check}>
					<input
						type="checkbox"
						checked={value === true}
						onChange={(e) => onChange(e.target.checked)}
						onBlur={onBlur}
					/>
					<span>{label}</span>
				</label>
				{error}
			</div>
		);
	}

	if (param.kind === 'choice' && param.multi) {
		const chosen = Array.isArray(value) ? value : [];
		return (
			<fieldset className={styles.group} aria-describedby={described} onBlur={onBlur}>
				<legend>{label}</legend>
				{param.choices.map((choice) => (
					<label key={choice} className={ui.check}>
						<input
							type="checkbox"
							checked={chosen.includes(choice)}
							onChange={(e) =>
								onChange(
									e.target.checked
										? param.choices.filter((c) => c === choice || chosen.includes(c))
										: chosen.filter((c) => c !== choice),
								)
							}
						/>
						<code>{choice}</code>
					</label>
				))}
				{error}
			</fieldset>
		);
	}

	if (param.kind === 'choice') {
		return (
			<div className={ui.field}>
				<label htmlFor={inputId}>{label}</label>
				<select
					id={inputId}
					value={typeof value === 'string' ? value : ''}
					onChange={(e) => onChange(e.target.value)}
					onBlur={onBlur}
					aria-describedby={described}
					aria-invalid={problem ? true : undefined}
				>
					{typeof value === 'string' && !param.choices.includes(value) ? (
						<option value="">{t('newProject.choice.none')}</option>
					) : null}
					{param.choices.map((choice) => (
						<option key={choice} value={choice}>
							{choice}
						</option>
					))}
				</select>
				{error}
			</div>
		);
	}

	const input = (
		<input
			id={inputId}
			type="text"
			value={typeof value === 'string' ? value : ''}
			autoFocus={autoFocus}
			placeholder={placeholder}
			onChange={(e) => onChange(e.target.value)}
			onBlur={onBlur}
			aria-describedby={described}
			aria-invalid={problem ? true : undefined}
			aria-required={required ? true : undefined}
		/>
	);
	return (
		<div className={ui.field}>
			<span className={styles.labelRow}>
				<label htmlFor={inputId}>{label}</label>
				{required ? (
					<span className={cx(text.dim, text.small)} aria-hidden="true">
						{t('newProject.required')}
					</span>
				) : null}
			</span>
			{param.kind === 'path' && onBrowse ? (
				<span className={styles.row}>
					{input}
					<button type="button" className={ui.btn} onClick={onBrowse}>
						{t('newProject.browse')}
					</button>
				</span>
			) : (
				input
			)}
			{error}
		</div>
	);
}
