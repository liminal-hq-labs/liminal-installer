// Identity: the id, the name, Required, Starts ticked and the targets the component applies to.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import { Field } from './Field';
import { problemsAt, type SectionProps } from './editing';
import { Problems } from './Problems';

export function IdentitySection({ view, disabled, commit }: SectionProps) {
	const studio = useStudio();
	const targets = useComponents((s) => s.targets);
	const c = view.component;
	// The distinct `os-arch` ids: a component lists ids, and two targets may share one.
	const ids = [...new Set(targets.map((x) => x.target.id))];
	const applies = c.targets.length === 0 ? ids : c.targets;
	const toggle = (id: string) => {
		const next = applies.includes(id) ? applies.filter((x) => x !== id) : [...applies, id];
		if (next.length === 0) return;
		const ordered = ids.filter((x) => next.includes(x));
		commit({ targets: ordered.length === ids.length ? [] : ordered }, 'history.componentTargets');
	};
	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby="comp-identity-h">
			<h3 id="comp-identity-h">{t('components.identity.title')}</h3>
			<Problems problems={problemsAt(view.problems, {})} />
			<div className={styles.formGrid}>
				<Field
					id="comp-id"
					label={t('components.identity.id')}
					hint={t('components.identity.idHint')}
					value={c.id}
					mono
					disabled={disabled}
					onCommit={(id) => void studio.run(() => studio.components.rename(c.id, id))}
				/>
				<Field
					id="comp-name"
					label={t('components.identity.name')}
					value={c.name}
					disabled={disabled}
					onCommit={(name) => commit({ name }, 'history.componentName')}
				/>
			</div>
			<label className={ui.check}>
				<input
					type="checkbox"
					checked={c.required}
					disabled={disabled}
					onChange={(e) =>
						commit(
							// A required component is always installed, so the backend refuses one that starts unticked.
							e.target.checked ? { required: true, default: true } : { required: false },
							'history.componentRequired',
						)
					}
				/>
				{t('components.identity.required')}
			</label>
			<label className={ui.check}>
				<input
					type="checkbox"
					checked={c.required || c.default}
					disabled={disabled || c.required}
					aria-describedby="comp-default-hint"
					onChange={(e) => commit({ default: e.target.checked }, 'history.componentDefault')}
				/>
				{t('components.identity.default')}
			</label>
			<p id="comp-default-hint" className={cx(text.small, text.dim)}>
				{c.required
					? t('components.identity.defaultRequired')
					: t('components.identity.defaultHint')}
			</p>
			<fieldset className={styles.fieldset} disabled={disabled}>
				<legend>{t('components.identity.applies')}</legend>
				<label className={ui.check}>
					<input
						type="checkbox"
						checked={c.targets.length === 0}
						disabled={disabled || c.targets.length === 0}
						onChange={() => commit({ targets: [] }, 'history.componentTargets')}
					/>
					{t('components.targets.all')}
				</label>
				{ids.map((id) => (
					<label key={id} className={ui.check}>
						<input
							type="checkbox"
							checked={applies.includes(id)}
							disabled={disabled || (applies.length === 1 && applies.includes(id))}
							onChange={() => toggle(id)}
						/>
						<span className={text.mono}>{id}</span>
					</label>
				))}
			</fieldset>
		</section>
	);
}
