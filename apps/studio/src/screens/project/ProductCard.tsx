// The Overview's Product card: the product's text fields and its two icons, each saved through the backend as one undoable edit.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The fields, the checks that name them and every default are the backend's (D212); this card draws them and sends edits.

import { useEffect, useState } from 'react';
import { t, type MessageId } from '../../i18n/messages';
import type { IdentityView, ProductData, ProductView } from '../../lib/types';
import { cx } from '../../ui/cx';
import { MessageText } from '../../ui/MessageText';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import { IconWell } from './IconWell';
import styles from './Product.module.css';

type TextField =
	| 'name'
	| 'publisher'
	| 'description'
	| 'homepage'
	| 'support'
	| 'copyright'
	| 'licence'
	| 'licence_id'
	| 'readme';

interface FieldRow {
	field: TextField;
	label: MessageId;
	hint?: MessageId;
}

const ROWS: FieldRow[] = [
	{ field: 'name', label: 'product.field.name' },
	{ field: 'publisher', label: 'product.field.publisher' },
	{ field: 'description', label: 'product.field.description', hint: 'product.hint.description' },
	{ field: 'homepage', label: 'product.field.homepage', hint: 'product.hint.homepage' },
	{ field: 'support', label: 'product.field.support', hint: 'product.hint.support' },
	{ field: 'copyright', label: 'product.field.copyright' },
	{ field: 'licence', label: 'product.field.licence', hint: 'product.hint.licence' },
	{ field: 'licence_id', label: 'product.field.licenceId', hint: 'product.hint.licenceId' },
	{ field: 'readme', label: 'product.field.readme', hint: 'product.hint.readme' },
];

export interface ProductCardProps {
	view: ProductView;
	/** The identity of the target the panel shows, for the values a default fills in. */
	identity: IdentityView | null;
	busy: boolean;
	onField(field: TextField, value: string): void;
	onPickIcon(field: 'icon' | 'uninstall_icon'): void;
	onClearIcon(field: 'icon' | 'uninstall_icon'): void;
	onDropIcon(field: 'icon' | 'uninstall_icon', paths: string[]): void;
}

function Field({
	row,
	value,
	placeholder,
	busy,
	problems,
	onCommit,
}: {
	row: FieldRow;
	value: string;
	placeholder?: string;
	busy: boolean;
	problems: ProductView['problems'];
	onCommit(value: string): void;
}) {
	const [draft, setDraft] = useState(value);
	// A change from elsewhere (an undo, an agent) replaces what was typed.
	useEffect(() => setDraft(value), [value]);
	const id = `product-${row.field}`;
	const commit = () => {
		if (draft !== value) onCommit(draft);
	};
	return (
		<div className={styles.field}>
			<label htmlFor={id} className={ui.fieldLabel}>
				{t(row.label)}
			</label>
			<input
				id={id}
				type="text"
				value={draft}
				disabled={busy}
				placeholder={placeholder}
				aria-describedby={row.hint ? `${id}-hint` : undefined}
				aria-invalid={problems.some((p) => p.problem.severity === 'error') || undefined}
				onChange={(e) => setDraft(e.target.value)}
				onBlur={commit}
				onKeyDown={(e) => {
					if (e.key === 'Enter') commit();
					if (e.key === 'Escape') setDraft(value);
				}}
			/>
			{row.hint ? (
				<span id={`${id}-hint`} className={cx(text.dim, text.small)}>
					{t(row.hint)}
				</span>
			) : null}
			{problems.map((p, i) => (
				<span
					key={i}
					role="note"
					className={cx(text.small, p.problem.severity === 'error' ? text.err : styles.warn)}
				>
					<MessageText message={p.problem.message} />
				</span>
			))}
		</div>
	);
}

export function ProductCard({
	view,
	identity,
	busy,
	onField,
	onPickIcon,
	onClearIcon,
	onDropIcon,
}: ProductCardProps) {
	const product: ProductData = view.product;
	// What an empty box means, as the build's own derivation says it.
	const defaultFor = (field: TextField): string | undefined => {
		if (!identity) return undefined;
		if (field === 'copyright' && identity.from_default.includes('copyright'))
			return t('product.placeholder.default', { value: identity.copyright });
		if (field === 'description' && identity.from_default.includes('description'))
			return t('product.placeholder.default', { value: identity.description });
		return undefined;
	};
	return (
		<section className={ui.card} aria-labelledby="product-h">
			<h2 id="product-h">{t('product.title')}</h2>
			<p className={cx(text.dim, text.small, styles.help)}>{t('product.help')}</p>
			<div className={styles.fields}>
				{ROWS.map((row) => (
					<Field
						key={row.field}
						row={row}
						value={product[row.field]}
						placeholder={defaultFor(row.field)}
						busy={busy}
						problems={view.problems.filter((p) => p.field === row.field)}
						onCommit={(value) => onField(row.field, value)}
					/>
				))}
			</div>
			<p className={cx(text.dim, text.small, styles.help)}>{t('product.icon.drop')}</p>
			<div className={styles.wells}>
				{(
					[
						['icon', view.setup_icon],
						['uninstall_icon', view.uninstall_icon],
					] as const
				).map(([field, icon]) => (
					<IconWell
						key={field}
						icon={icon}
						busy={busy}
						problems={view.problems.filter((p) => p.field === field)}
						onPick={() => onPickIcon(field)}
						onClear={() => onClearIcon(field)}
						onDropped={(paths) => onDropIcon(field, paths)}
					/>
				))}
			</div>
		</section>
	);
}
