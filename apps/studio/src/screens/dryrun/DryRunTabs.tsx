// The tabs of the Dry run screen: the steps and plan, and what lands where.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { KeyboardEvent } from 'react';
import { t, type MessageId } from '../../i18n/messages';
import { cx } from '../../ui/cx';
import ui from '../../ui/ui.module.css';

export type DryRunTab = 'run' | 'tree';

const TABS: { id: DryRunTab; label: MessageId }[] = [
	{ id: 'run', label: 'preview.tab.run' },
	{ id: 'tree', label: 'preview.tab.tree' },
];

export const dryRunTabId = (id: DryRunTab): string => `dryrun-tab-${id}`;
export const dryRunPanelId = (id: DryRunTab): string => `dryrun-panel-${id}`;

/** A `tablist` the arrow keys move along, as the Media screen's. */
export function DryRunTabs({
	current,
	onSelect,
}: {
	current: DryRunTab;
	onSelect(tab: DryRunTab): void;
}) {
	const keys = (e: KeyboardEvent<HTMLElement>) => {
		const at = TABS.findIndex((x) => x.id === current);
		const rtl = document.documentElement.dir === 'rtl';
		const step: Record<string, number> = { ArrowRight: rtl ? -1 : 1, ArrowLeft: rtl ? 1 : -1 };
		let next = step[e.key] === undefined ? -1 : (at + step[e.key]! + TABS.length) % TABS.length;
		if (e.key === 'Home') next = 0;
		if (e.key === 'End') next = TABS.length - 1;
		if (next < 0) return;
		e.preventDefault();
		const target = TABS[next]!;
		onSelect(target.id);
		queueMicrotask(() => document.getElementById(dryRunTabId(target.id))?.focus());
	};
	return (
		<div role="tablist" aria-label={t('preview.tabs.label')} className={ui.tabs} onKeyDown={keys}>
			{TABS.map((x) => (
				<button
					key={x.id}
					type="button"
					role="tab"
					id={dryRunTabId(x.id)}
					aria-selected={x.id === current}
					aria-controls={dryRunPanelId(x.id)}
					tabIndex={x.id === current ? 0 : -1}
					className={cx(ui.tab, x.id === current && ui.active)}
					onClick={() => onSelect(x.id)}
				>
					{t(x.label)}
				</button>
			))}
		</div>
	);
}
