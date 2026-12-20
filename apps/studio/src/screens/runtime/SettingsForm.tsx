// The settings of the chosen option, typed from the backend's field specs and checked by the backend before each is saved.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId, useState } from 'react';
import { useRuntime, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { fieldLabel, fieldNote, optionName, valueText } from '../../lib/runtimeWording';
import type { FieldSpec, FieldValue, RuntimeOption } from '../../lib/types';
import { cx } from '../../ui/cx';
import { MessageText } from '../../ui/MessageText';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './Runtime.module.css';

type Status = { key: string; kind: 'refused' | 'warned'; text: string };

/** A default the backend words as a sentence rather than a value (`fallback when a fallback is set, else bootstrap`). */
const isValue = (spec: FieldSpec, value: string): boolean =>
	spec.kind === 'bool' ? value === 'true' || value === 'false' : spec.choices.includes(value);

function Field({
	spec,
	current,
	busy,
	onSet,
}: {
	spec: FieldSpec;
	current: FieldValue | undefined;
	busy: boolean;
	onSet(value: string): void;
}) {
	const id = useId();
	const value = current?.value ?? spec.default;
	const note = fieldNote(spec.key);
	return (
		<div className={styles.fieldRow} data-field={spec.key}>
			<div className={styles.fieldControl}>
				{spec.kind === 'bool' ? (
					<label className={ui.check} htmlFor={id}>
						<input
							id={id}
							type="checkbox"
							checked={value === 'true'}
							disabled={busy}
							onChange={(e) => onSet(String(e.target.checked))}
						/>
						<span>{fieldLabel(spec.key)}</span>
					</label>
				) : (
					<>
						<label className={styles.fieldLabel} htmlFor={id}>
							{fieldLabel(spec.key)}
						</label>
						<select id={id} value={value} disabled={busy} onChange={(e) => onSet(e.target.value)}>
							{spec.choices.map((c) => (
								<option key={c} value={c}>
									{valueText(c)}
								</option>
							))}
						</select>
					</>
				)}
				{current?.written ? (
					<button
						type="button"
						className={cx(ui.btn, ui.ghost, ui.small)}
						disabled={busy}
						aria-label={`${t('runtime.settings.reset')}: ${fieldLabel(spec.key)}`}
						onClick={() => onSet('')}
					>
						{t('runtime.settings.reset')}
					</button>
				) : null}
			</div>
			<span className={styles.fieldMeta}>
				{current?.written
					? t('runtime.settings.written')
					: isValue(spec, spec.default)
						? t('runtime.settings.default', { value: valueText(spec.default) })
						: t('runtime.settings.default', { value: valueText(value) })}
			</span>
			{note ? <span className={styles.fieldMeta}>{note}</span> : null}
		</div>
	);
}

export function SettingsForm({ option, fields }: { option: RuntimeOption; fields: FieldValue[] }) {
	const studio = useStudio();
	const busy = useRuntime((s) => s.busy);
	const [status, setStatus] = useState<Status | null>(null);
	const headingId = useId();

	const set = (spec: FieldSpec, value: string) => {
		void studio.run(async () => {
			const checked = await studio.runtime.setField(spec.key, value);
			if (!checked.ok && checked.refusal) {
				setStatus({ key: spec.key, kind: 'refused', text: checked.refusal.message });
			} else if (checked.warnings.length > 0) {
				setStatus({
					key: spec.key,
					kind: 'warned',
					text: checked.warnings.map((w) => w.message).join(' '),
				});
			} else setStatus(null);
		});
	};

	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby={headingId}>
			<h2 id={headingId}>{t('runtime.settings.title', { name: optionName(option.id) })}</h2>
			{option.fields.length === 0 ? (
				<p className={text.muted}>{t('runtime.settings.none')}</p>
			) : (
				<div className={styles.form}>
					{option.fields.map((spec) => (
						<div key={spec.key}>
							<Field
								spec={spec}
								current={fields.find((f) => f.key === spec.key)}
								busy={busy}
								onSet={(value) => set(spec, value)}
							/>
							{status?.key === spec.key ? (
								<p
									className={status.kind === 'refused' ? styles.fieldRefused : styles.fieldWarned}
									role={status.kind === 'refused' ? 'alert' : 'status'}
								>
									<MessageText
										message={t(
											status.kind === 'refused'
												? 'runtime.settings.refused'
												: 'runtime.settings.warning',
											{ reason: status.text },
										)}
									/>
								</p>
							) : null}
						</div>
					))}
				</div>
			)}
		</section>
	);
}
