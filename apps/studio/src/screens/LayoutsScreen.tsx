// The Layouts screen: the whole composed screen of a page (theme stage and page), a node tree editor and a live preview.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { t } from '../i18n/messages';
import type { LayoutEntry } from '../lib/types';
import { useProject, useStudio } from '../app/StudioContext';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './LayoutsScreen.module.css';
import { Inspector } from './layouts/Inspector';
import { PreviewPane } from './layouts/PreviewPane';
import { useDropHint } from './layouts/dropHint';
import { Tree } from './layouts/Tree';

/** The project's layouts in the backend's order: the flow's step order within each group. */
function useLayoutEntries(): LayoutEntry[] {
	const studio = useStudio();
	const summary = useProject((s) => s.summary);
	const flowId = useProject((s) => s.flowId);
	const [entries, setEntries] = useState<LayoutEntry[]>([]);
	useEffect(() => {
		let current = true;
		studio.api
			.listLayouts(flowId || undefined)
			.then((list) => current && setEntries(list))
			.catch(() => current && setEntries([]));
		return () => {
			current = false;
		};
	}, [studio, summary, flowId]);
	return entries;
}

const groupLabel = (group: string) =>
	group === '' ? t('layouts.sharedGroup') : t('layouts.themeGroup', { theme: group });
const groupName = (group: string) =>
	group === '' ? t('layouts.sharedName') : t('layouts.themeName', { theme: group });

function LayoutPicker() {
	const studio = useStudio();
	const entries = useLayoutEntries();
	const layoutId = useProject((s) => s.layoutId);
	const groups = [...new Set(entries.map((e) => e.group))];
	const selected = entries.find((e) => e.id === layoutId);
	const sharedAlso = selected?.also_in.some((id) => !id.includes('/')) ?? false;
	const others = selected?.also_in.map((id) =>
		groupName(id.includes('/') ? id.split('/')[0]! : ''),
	);
	return (
		<div className={styles.picker}>
			<label className={cx(ui.field, ui.inline)}>
				<span className={ui.fieldLabel}>{t('layouts.layout')}</span>
				<select
					aria-label={t('layouts.layout')}
					value={layoutId}
					onChange={(e) => void studio.run(() => studio.loadLayout(e.target.value))}
				>
					{entries.length === 0 ? <option value={layoutId}>{layoutId}</option> : null}
					{groups.map((g) => (
						<optgroup key={g} label={groupLabel(g)}>
							{entries
								.filter((e) => e.group === g)
								.map((e) => (
									<option key={e.id} value={e.id}>
										{e.step === undefined && !e.stage
											? t('layouts.unusedOption', { name: e.name })
											: e.name}
									</option>
								))}
						</optgroup>
					))}
				</select>
			</label>
			<p className={cx(text.muted, text.small)} data-testid="layout-group-help">
				{t('layouts.groupHelp')}
			</p>
			{selected ? (
				<p className={cx(text.muted, text.small)} data-testid="layout-source">
					<span>{t('layouts.file', { path: selected.path })}</span>
					{selected.step === undefined && !selected.stage ? (
						<span> · {t('layouts.unusedNote')}</span>
					) : null}
					{selected.group !== '' && sharedAlso ? (
						<span className={ui.chip}>{t('layouts.overridesShared')}</span>
					) : null}
					{others && others.length > 0 ? (
						<span> · {t('layouts.alsoIn', { groups: others.join(', ') })}</span>
					) : null}
				</p>
			) : null}
		</div>
	);
}

/** Why the drop under the pointer is refused, while a drag is over a node that refuses it. */
function DropHint() {
	const hint = useDropHint();
	// The slot keeps its height, so the layout under the pointer does not jump while a drag is over a node.
	return (
		<div className={styles.dropHintSlot}>
			{hint ? (
				<p
					className={styles.dropHint}
					role="status"
					aria-label={t('dnd.hintLabel')}
					data-testid="drop-hint"
				>
					{hint}
				</p>
			) : null}
		</div>
	);
}

export function LayoutsScreen() {
	const layout = useProject((s) => s.layout);
	const schema = useProject((s) => s.nodeSchema);
	const schemaError = useProject((s) => s.nodeSchemaError);
	if (schemaError)
		return (
			<p className={text.muted} role="alert">
				{t('layouts.schemaFailed', { message: schemaError })}
			</p>
		);
	if (!layout || !schema) return <p className={text.muted}>{t('common.loading')}</p>;
	return (
		<div className={ui.screen}>
			<div className={ui.screenHead}>
				<div>
					<h1>{t('layouts.title')}</h1>
					<p className={text.muted}>{t('layouts.intro')}</p>
				</div>
			</div>
			<LayoutPicker />
			<div className={styles.paneArea}>
				<DropHint />
				<div className={styles.layoutGrid}>
					<section className={ui.card} aria-label={t('layouts.nodeTree')}>
						<Tree />
					</section>
					<section className={ui.card} aria-label={t('layouts.nodeProperties')}>
						<Inspector />
					</section>
					<section className={ui.card} aria-label={t('layouts.livePreview')}>
						<PreviewPane layout={layout} />
					</section>
				</div>
			</div>
		</div>
	);
}
