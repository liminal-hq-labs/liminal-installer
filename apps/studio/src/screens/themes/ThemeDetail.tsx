// The picked theme: its heading, what is wrong with it and the tabs that show and change it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { KeyboardEvent } from 'react';
import { useStudio, useThemes } from '../../app/StudioContext';
import { t, type MessageId } from '../../i18n/messages';
import type { ThemeView } from '../../lib/types';
import type { ThemeTab } from '../../stores/themes';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ThemesScreen.module.css';
import { AssetList } from './AssetList';
import { SIDE_CODES, SidePanel } from './SidePanel';
import { ThemeForm } from './ThemeForm';
import { TomlEditor } from './TomlEditor';

const TABS: { id: ThemeTab; label: MessageId }[] = [
	{ id: 'form', label: 'themes.tab.form' },
	{ id: 'assets', label: 'themes.tab.assets' },
	{ id: 'side', label: 'themes.tab.side' },
	{ id: 'toml', label: 'themes.tab.toml' },
];

const tabId = (id: ThemeTab) => `themes-tab-${id}`;
const panelId = (id: ThemeTab) => `themes-panel-${id}`;

export function ThemeDetail({ view }: { view: ThemeView }) {
	const studio = useStudio();
	const tab = useThemes((s) => s.tab);
	const setTab = (next: ThemeTab) => studio.themes.setTab(next);
	const keys = (e: KeyboardEvent<HTMLElement>) => {
		const at = TABS.findIndex((x) => x.id === tab);
		// In right-to-left text the next tab is on the left.
		const rtl = document.documentElement.dir === 'rtl';
		const step: Record<string, number> = { ArrowRight: rtl ? -1 : 1, ArrowLeft: rtl ? 1 : -1 };
		let next = step[e.key] === undefined ? -1 : (at + step[e.key]! + TABS.length) % TABS.length;
		if (e.key === 'Home') next = 0;
		if (e.key === 'End') next = TABS.length - 1;
		if (next < 0) return;
		e.preventDefault();
		const target = TABS[next]!;
		setTab(target.id);
		queueMicrotask(() => document.getElementById(tabId(target.id))?.focus());
	};
	// The Side picture tab reports its own findings, so they are not listed twice there.
	const problems =
		tab === 'side' ? view.problems.filter((p) => !SIDE_CODES.has(p.code)) : view.problems;
	return (
		<section className={styles.detail} aria-labelledby="theme-detail-h">
			<div className={styles.detailHead}>
				<div className={styles.headText}>
					<h2 id="theme-detail-h">{view.summary.name}</h2>
					<p className={cx(text.mono, text.dim)}>{`themes/${view.summary.id}/theme.toml`}</p>
				</div>
			</div>
			{problems.length > 0 ? (
				<ul className={ui.problems} aria-label={t('themes.problems.label')}>
					{problems.map((p, i) => (
						<li key={`${p.code}-${i}`} className={p.severity === 'error' ? ui.error : undefined}>
							<strong>{p.code}</strong>
							{` · ${p.message}`}
						</li>
					))}
				</ul>
			) : null}
			<div role="tablist" aria-label={t('themes.tabs.label')} className={ui.tabs} onKeyDown={keys}>
				{TABS.map((x) => (
					<button
						key={x.id}
						type="button"
						role="tab"
						id={tabId(x.id)}
						aria-selected={x.id === tab}
						aria-controls={panelId(x.id)}
						tabIndex={x.id === tab ? 0 : -1}
						className={cx(ui.tab, x.id === tab && ui.active)}
						onClick={() => setTab(x.id)}
					>
						{t(x.label)}
					</button>
				))}
			</div>
			<div role="tabpanel" id={panelId(tab)} aria-labelledby={tabId(tab)} className={styles.panel}>
				{tab === 'form' ? <ThemeForm view={view} /> : null}
				{tab === 'assets' ? <AssetList view={view} /> : null}
				{tab === 'side' ? <SidePanel view={view} /> : null}
				{tab === 'toml' ? <TomlEditor view={view} /> : null}
			</div>
		</section>
	);
}
