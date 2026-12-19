// One icon of the Product card: its pictures, where it comes from, the checks about it, and a picker, a drop zone and a way back to the default.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../../i18n/messages';
import type { FieldProblem, IconView } from '../../lib/types';
import { DropZone } from '../../staging/DropZone';
import { cx } from '../../ui/cx';
import { MessageText } from '../../ui/MessageText';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import { IconShowcase } from './IconShowcase';
import styles from './Product.module.css';

export interface IconWellProps {
	icon: IconView;
	problems: FieldProblem[];
	busy: boolean;
	onPick(): void;
	onClear(): void;
	onDropped(paths: string[]): void;
}

export function IconWell({ icon, problems, busy, onPick, onClear, onDropped }: IconWellProps) {
	const setup = icon.field === 'icon';
	const name = t(setup ? 'product.icon.setup' : 'product.icon.uninstall');
	const which = t(setup ? 'product.icon.setupLower' : 'product.icon.uninstallLower');
	return (
		<DropZone disabled={busy} label={t('product.icon.dropLabel', { which })} onDropped={onDropped}>
			<div className={styles.well}>
				<h3 className={styles.wellTitle}>{name}</h3>
				<p className={cx(text.small, icon.readable ? text.muted : text.err)}>
					{!icon.readable
						? t('product.icon.unreadable')
						: icon.is_default
							? t('product.icon.isDefault')
							: t('product.icon.isOwn', { path: icon.path ?? '' })}
					{icon.is_default ? <span className={styles.badge}>{t('product.default')}</span> : null}
				</p>
				<IconShowcase icon={icon} name={name} />
				<div className={styles.wellActions}>
					<button
						type="button"
						className={cx(ui.btn, ui.small)}
						disabled={busy}
						aria-label={t('product.icon.chooseFor', { which })}
						onClick={onPick}
					>
						{t('product.icon.choose')}
					</button>
					<button
						type="button"
						className={cx(ui.btn, ui.small)}
						disabled={busy || icon.is_default}
						aria-label={t('product.icon.clearFor', { which })}
						onClick={onClear}
					>
						{t('product.icon.clear')}
					</button>
				</div>
				{problems.length > 0 ? (
					<ul className={cx(ui.problems, styles.problems)}>
						{problems.map((p, i) => (
							<li key={i} className={p.problem.severity === 'error' ? ui.error : undefined}>
								<MessageText message={p.problem.message} />
							</li>
						))}
					</ul>
				) : null}
			</div>
		</DropZone>
	);
}
