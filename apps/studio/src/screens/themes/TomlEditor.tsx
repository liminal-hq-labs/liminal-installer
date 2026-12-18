// The `theme.toml` editor: the file as written, comments and all, saved as one undoable change the backend checks.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useRef, useState } from 'react';
import { useStudio, useThemes } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import type { ThemeView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ThemesScreen.module.css';

export function TomlEditor({ view }: { view: ThemeView }) {
	const studio = useStudio();
	const busy = useThemes((s) => s.busy);
	const [draft, setDraft] = useState(view.toml);
	// An undo, or a change from an agent, replaces the file under the editor: the draft follows it.
	const seen = useRef(view.toml);
	if (seen.current !== view.toml) {
		seen.current = view.toml;
		setDraft(view.toml);
	}
	const dirty = draft !== view.toml;
	const save = () =>
		void studio.run(() =>
			studio.themes.edit({ toml: draft }, t('history.themeToml', { theme: view.summary.id })),
		);
	return (
		<div className={styles.tomlBlock}>
			<label htmlFor="theme-toml" className={text.small}>
				{t('themes.toml.label', { path: `themes/${view.summary.id}/theme.toml` })}
			</label>
			<textarea
				id="theme-toml"
				className={cx(styles.toml, text.mono)}
				value={draft}
				spellCheck={false}
				wrap="off"
				onChange={(e) => setDraft(e.target.value)}
				onKeyDown={(e) => {
					if ((e.ctrlKey || e.metaKey) && e.key === 's') {
						e.preventDefault();
						if (dirty && !busy) save();
					}
				}}
			/>
			<p className={cx(text.small, text.muted)}>{t('themes.toml.help')}</p>
			<div className={ui.toolbar}>
				<button
					type="button"
					className={cx(ui.btn, ui.primary)}
					disabled={!dirty || busy}
					onClick={save}
				>
					{t('common.save')}
				</button>
				<button
					type="button"
					className={ui.btn}
					disabled={!dirty}
					onClick={() => setDraft(view.toml)}
				>
					{t('themes.toml.revert')}
				</button>
			</div>
		</div>
	);
}
