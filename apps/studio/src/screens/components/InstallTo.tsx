// Install to: the folder a file goes to, as a placeholder from the backend's list and a sub-folder after it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../../i18n/messages';
import type { Placeholder } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import media from '../MediaScreen.module.css';
import { FieldInput } from './Field';

/** A destination as its placeholder and what follows it; a destination with no placeholder has an empty first part. */
export function splitDestination(to: string): { root: string; rest: string } {
	const m = /^(\{[a-z_]+\})\/?(.*)$/s.exec(to);
	return m ? { root: m[1]!, rest: m[2]! } : { root: '', rest: to };
}

export interface InstallToProps {
	id: string;
	label: string;
	to: string;
	/** The folders the chosen target offers, with the ones it cannot take marked and explained. */
	placeholders: Placeholder[];
	disabled: boolean;
	onCommit(to: string): void;
}

export function InstallTo({ id, label, to, placeholders, disabled, onCommit }: InstallToProps) {
	const { root, rest } = splitDestination(to);
	const chosen = placeholders.find((p) => p.name === root);
	const join = (name: string, after: string) => (name ? `${name}/${after}` : after);
	return (
		<div className={media.fieldRow}>
			<select
				id={id}
				className={media.input}
				aria-label={t('components.files.folderOf', { what: label })}
				value={root}
				disabled={disabled}
				onChange={(e) => onCommit(join(e.target.value, rest))}
			>
				{root === '' ? <option value="">{t('components.files.noFolder')}</option> : null}
				{placeholders.map((p) => (
					<option key={p.name} value={p.name} disabled={!p.allowed && p.name !== root}>
						{p.allowed
							? `${p.name} ${p.description}`
							: t('components.files.refusedFolder', { name: p.name })}
					</option>
				))}
			</select>
			<FieldInput
				id={`${id}-sub`}
				label={t('components.files.subfolderOf', { what: label })}
				value={rest}
				mono
				disabled={disabled}
				onCommit={(after) => onCommit(join(root, after))}
			/>
			{chosen ? (
				<span className={cx(text.small, chosen.allowed ? text.dim : text.err)}>
					{chosen.allowed
						? t('components.files.sample', { name: chosen.name, sample: chosen.sample || '—' })
						: `${chosen.reason ?? ''}${chosen.code ? ` (${chosen.code})` : ''}`}
				</span>
			) : null}
		</div>
	);
}
