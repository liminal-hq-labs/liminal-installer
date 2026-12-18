// The title bar's quick-action strip: Undo, Redo, Save and Open, built from the menu's command table.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../i18n/messages';
import { MenuIcon } from './menuIcons';
import { quickActions, type MenuState } from './menuModel';
import styles from './QuickActions.module.css';

interface Props {
	state: MenuState;
	/** The same handler the menus and key presses use. */
	onAction(id: string): void;
}

export function QuickActions({ state, onAction }: Props) {
	return (
		<div className={styles.strip} role="toolbar" aria-label={t('chrome.quickActions')}>
			{quickActions(state).map((action) => (
				<button
					key={action.id}
					type="button"
					className={styles.button}
					data-action={action.id}
					aria-label={action.label}
					aria-keyshortcuts={action.shortcut?.replace('Ctrl', 'Control')}
					title={
						action.shortcut
							? t('chrome.quickActionTip', { label: action.label, shortcut: action.shortcut })
							: action.label
					}
					disabled={action.disabled}
					onClick={() => onAction(action.id)}
				>
					<MenuIcon name={action.icon} />
				</button>
			))}
		</div>
	);
}
