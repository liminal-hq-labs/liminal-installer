// A text field that writes when it is left or Enter is pressed, and puts the stored value back on Escape.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import media from '../MediaScreen.module.css';
import { useDraft } from '../media/useDraft';

export interface FieldProps {
	id: string;
	/** The accessible name; shown above the field when `visibleLabel` is set. */
	label: string;
	value: string;
	disabled?: boolean;
	mono?: boolean;
	placeholder?: string;
	/** The id of a `datalist` that suggests values; free text is still allowed. */
	list?: string;
	describedBy?: string;
	onCommit(value: string): void;
}

/** The field alone, for a table cell. */
export function FieldInput(props: FieldProps) {
	const draft = useDraft(props.value, () => null, props.onCommit);
	return (
		<input
			id={props.id}
			type="text"
			className={cx(media.input, props.mono && text.mono)}
			aria-label={props.label}
			aria-describedby={props.describedBy}
			spellCheck={false}
			autoComplete="off"
			placeholder={props.placeholder}
			list={props.list}
			disabled={props.disabled}
			{...draft.props}
		/>
	);
}

/** A labelled field for a form. */
export function Field(props: FieldProps & { hint?: string }) {
	return (
		<div className={media.fieldBlock}>
			<label htmlFor={props.id}>{props.label}</label>
			<FieldInput {...props} describedBy={props.hint ? `${props.id}-hint` : props.describedBy} />
			{props.hint ? (
				<p id={`${props.id}-hint`} className={cx(text.small, text.dim)}>
					{props.hint}
				</p>
			) : null}
		</div>
	);
}
