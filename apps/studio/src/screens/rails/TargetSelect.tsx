// The target a rail draws for, chosen from the project's own.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useId } from 'react';
import { t } from '../../i18n/messages';
import type { TargetInfo } from '../../lib/types';
import text from '../../ui/text.module.css';
import styles from './Rails.module.css';

export function TargetSelect({
	targets,
	value,
	onChange,
}: {
	targets: TargetInfo[];
	value: string;
	onChange(fullId: string): void;
}) {
	const id = useId();
	return (
		<label className={styles.targetPick} htmlFor={id}>
			<span className={text.dim}>{t('rail.target.pick')}</span>
			<select id={id} value={value} onChange={(e) => onChange(e.target.value)}>
				{targets.map((x) => (
					<option key={x.full_id} value={x.full_id}>
						{x.full_id}
					</option>
				))}
			</select>
		</label>
	);
}

/** The target to draw for: the one chosen when the project has it, else the dry run's, else the first. */
export function pickTarget(targets: TargetInfo[], ...wanted: string[]): string {
	return wanted.find((w) => w && targets.some((x) => x.full_id === w)) ?? targets[0]?.full_id ?? '';
}
