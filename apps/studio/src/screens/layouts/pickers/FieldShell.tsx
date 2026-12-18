// The frame every inspector field shares: its name, the override dot, help, notes and Reset to base.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId, type ReactNode } from 'react';
import { t } from '../../../i18n/messages';
import type { PropNote, PropSpec } from '../../../lib/types';
import { cx } from '../../../ui/cx';
import ui from '../../../ui/ui.module.css';
import styles from './pickers.module.css';

interface Props {
	spec: PropSpec;
	notes?: PropNote[];
	/** True when the edited renderer's override holds a value that differs from the base node's. */
	differs?: boolean;
	onReset?: () => void;
	/** The renderer being looked at, to say when it does not read the property. */
	look: string;
	/** True when the control draws the name itself, as the condition box does. */
	ownLabel?: boolean;
	children: (a: { id: string; describedBy: string }) => ReactNode;
}

export function FieldShell({
	spec,
	notes = [],
	differs,
	onReset,
	look,
	ownLabel,
	children,
}: Props) {
	const id = useId();
	const helpId = `${id}-help`;
	const noteId = `${id}-notes`;
	const ignored = spec.renderers.length > 0 && !spec.renderers.includes(look);
	return (
		<div
			className={cx(styles.field, differs && styles.differs)}
			data-testid={`field-${spec.name}`}
			data-differs={differs ? 'true' : undefined}
		>
			<div className={styles.head}>
				{ownLabel ? null : (
					<label className={styles.name} htmlFor={id}>
						{spec.name}
					</label>
				)}
				{differs ? (
					<span
						className={styles.dot}
						role="img"
						aria-label={t('layouts.field.differs')}
						title={t('layouts.field.differs')}
					/>
				) : null}
				{spec.renderers.length > 0 ? (
					<span className={styles.readBy}>
						{ignored
							? t('layouts.field.notRead', { renderer: look })
							: t('layouts.field.readBy', { renderers: spec.renderers.join(', ') })}
					</span>
				) : null}
				{differs && onReset ? (
					<button type="button" className={cx(ui.btn, ui.ghost, ui.small)} onClick={onReset}>
						{t('layouts.field.reset')}
					</button>
				) : null}
			</div>
			{children({ id, describedBy: `${helpId} ${noteId}` })}
			<p className={styles.help} id={helpId}>
				{spec.help}
			</p>
			<div id={noteId} aria-live="polite">
				{notes.map((n) => (
					<p
						key={n.code + n.message}
						className={cx(styles.note, styles[n.severity])}
						data-code={n.code}
						role={n.severity === 'error' ? 'alert' : undefined}
					>
						{n.message}
					</p>
				))}
			</div>
		</div>
	);
}
