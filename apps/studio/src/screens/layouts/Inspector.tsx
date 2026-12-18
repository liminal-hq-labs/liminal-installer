// The Layouts screen's inspector: the selected node's kind, bind and properties.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { Fragment, useEffect, useState } from 'react';
import { t, tn } from '../../i18n/messages';
import {
	NODE_KINDS,
	RENDERERS,
	effectiveNode,
	getNode,
	hasOverride,
	parsePropValue,
	propToText,
	setBind,
	setKind,
	setProp,
	toggleOverride,
} from '../../lib/layoutEdit';
import { BindPicker } from '../BindPicker';
import { METER_SOURCES, meterLabel } from '../../lib/palette';
import { attachStage, detachStage, isStageId } from '@liminal-hq/installer-renderer';
import type { BindSuggestion, Layout, LayoutNode, NodeSchema } from '../../lib/types';
import { useProject, useStudio } from '../../app/StudioContext';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../LayoutsScreen.module.css';
import fieldStyles from './pickers/pickers.module.css';
import { useScreenParts } from './useScreenParts';
import { PROP_GROUPS, groupOf } from './pickers/groups';
import { PropField } from './pickers/PropField';

const GROUP_TITLES = {
	content: 'layouts.group.content',
	layout: 'layouts.group.layout',
	behaviour: 'layouts.group.behaviour',
	renderer: 'layouts.group.renderer',
} as const;

/** The node kinds the backend's schema lists, in the order the editor shows them. */
const kindsOf = (schema: NodeSchema | null): string[] => {
	const order = (k: string) => {
		const at = (NODE_KINDS as readonly string[]).indexOf(k);
		return at < 0 ? NODE_KINDS.length : at;
	};
	return schema
		? schema.kinds.map((x) => x.kind).sort((x, y) => order(x) - order(y))
		: [...NODE_KINDS];
};

/** The Bind field: the backend's suggestions for the node's kind, read again when the layout changes. */
function BindField({
	kind,
	layout,
	value,
	onCommit,
}: {
	kind: string;
	layout: Layout;
	value: string;
	onCommit: (value: string) => void;
}) {
	const studio = useStudio();
	const [suggestions, setSuggestions] = useState<BindSuggestion[]>([]);
	useEffect(() => {
		let current = true;
		studio.api
			.listBinds(kind)
			.then((list) => current && setSuggestions(list))
			.catch(() => current && setSuggestions([]));
		return () => {
			current = false;
		};
	}, [studio, kind, layout]);
	return <BindPicker value={value} suggestions={suggestions} onCommit={onCommit} />;
}

export function Inspector() {
	const studio = useStudio();
	const layoutPath = useProject((s) => s.layoutPath);
	const summary = useProject((s) => s.summary)!;
	const layoutId = useProject((s) => s.layoutId);
	const { page, stage, step, openIsStage, active, activeScope } = useScreenParts();
	const layout = active;
	const r = useProject((s) => s.overrideRenderer);
	const schema = useProject((s) => s.nodeSchema);
	const layoutRenderer = useProject((s) => s.layoutRenderer);
	const [newKey, setNewKey] = useState('');
	if (!layout) return <p className={text.muted}>{t('layouts.selectNode')}</p>;
	const base = getNode(layout.root, layoutPath);
	if (!base) return <p className={text.muted}>{t('layouts.selectNode')}</p>;
	const theme = layoutId.includes('/') ? layoutId.split('/')[0]! : '';
	const pagesAffected = summary.layouts.filter(
		(id) => id.startsWith(`${theme}/`) && !isStageId(id),
	).length;
	const hasStage = Boolean(stage) && !openIsStage;
	const ownBackdrop = page?.root.kind === 'backdrop' && hasStage;
	const overridden = r ? hasOverride(base, r) : false;
	const node = effectiveNode(base, overridden ? r : null);
	const editR = overridden ? r : null;
	const save = (next: Layout, label: string) =>
		void studio.run(() => studio.saveLayout(next, label));
	const kindSpec = schema?.kinds.find((k) => k.kind === node.kind);
	// The meter's own box below draws these, so the generic list leaves them out.
	const handled = node.kind === 'meter' ? ['source', 'label', 'low_below', 'place', 'region'] : [];
	const specs = [...(kindSpec?.props ?? []), ...(schema?.common ?? [])].filter(
		(p, i, all) =>
			p.name !== 'bind' &&
			!handled.includes(p.name) &&
			all.findIndex((q) => q.name === p.name) === i,
	);
	const known = new Set([...specs.map((p) => p.name), ...handled]);
	// What the node carries that its kind does not read stays editable as plain text, so a typo can be fixed or removed.
	const props = Object.entries(node.props ?? {}).filter(([k]) => !known.has(k));
	const look = editR ?? layoutRenderer;
	const showBind = !schema || kindSpec?.props.some((p) => p.name === 'bind') || Boolean(node.bind);
	return (
		<div>
			{hasStage && activeScope === 'stage' ? (
				<div className={styles.notice} role="note" data-testid="stage-notice">
					<strong>{t('layouts.scopeStageHint')}</strong>
					<span>{tn('layouts.stageNotice', pagesAffected, { theme })}</span>
					{page ? (
						<button
							type="button"
							className={ui.btn}
							onClick={() =>
								save(detachStage(stage!, page, step), t('history.detachStage', { id: page.id }))
							}
						>
							{t('layouts.detach')}
						</button>
					) : null}
				</div>
			) : null}
			{hasStage && activeScope === 'page' ? (
				<p className={cx(text.dim, text.small)}>{t('layouts.scopePage')}</p>
			) : null}
			{ownBackdrop && page ? (
				<div className={styles.notice} role="note">
					<span>{t('layouts.ownBackdrop')}</span>
					<button
						type="button"
						className={ui.btn}
						onClick={() => save(attachStage(page), t('history.attachStage', { id: page.id }))}
					>
						{t('layouts.useStage')}
					</button>
				</div>
			) : null}
			<h3>{t('layouts.node')}</h3>
			<label className={ui.field}>
				<span className={ui.fieldLabel}>{t('layouts.editFor')}</span>
				<select
					value={r ?? ''}
					onChange={(e) => studio.project.setState({ overrideRenderer: e.target.value || null })}
				>
					<option value="">{t('layouts.allRenderers')}</option>
					{RENDERERS.map((x) => (
						<option key={x} value={x}>
							{x}
						</option>
					))}
				</select>
			</label>
			{r ? (
				<label className={ui.check}>
					<input
						type="checkbox"
						checked={overridden}
						onChange={(e) =>
							save(
								toggleOverride(layout, layoutPath, r, e.target.checked),
								e.target.checked
									? t('history.addOverride', { renderer: r, id: layout.id })
									: t('history.removeOverride', { renderer: r, id: layout.id }),
							)
						}
					/>
					{t('layouts.overrideFor', { renderer: r })}
				</label>
			) : null}
			<label className={ui.field}>
				<span className={ui.fieldLabel}>{t('layouts.kind')}</span>
				<select
					value={node.kind}
					onChange={(e) =>
						save(
							setKind(layout, layoutPath, e.target.value, editR),
							t('history.changeKind', { id: layout.id }),
						)
					}
				>
					{kindsOf(schema).map((k) => (
						<option key={k} value={k}>
							{k}
						</option>
					))}
				</select>
			</label>
			{showBind ? (
				<BindField
					kind={node.kind}
					layout={layout}
					value={node.bind ?? ''}
					onCommit={(next) =>
						save(setBind(layout, layoutPath, next, editR), t('history.bindNode', { id: layout.id }))
					}
				/>
			) : null}
			{node.kind === 'meter' ? (
				<MeterFields
					node={node}
					onChange={(next, key) => save(next(layout, layoutPath, editR), key)}
					id={layout.id}
				/>
			) : null}
			{PROP_GROUPS.map((group) => {
				const inGroup = specs.filter((p) => groupOf(p) === group);
				if (inGroup.length === 0) return null;
				return (
					<Fragment key={group}>
						<h3 className={fieldStyles.group}>{t(GROUP_TITLES[group])}</h3>
						{inGroup.map((spec) => {
							const value = node.props?.[spec.name];
							const baseValue = base.props?.[spec.name];
							const differs = editR !== null && JSON.stringify(value) !== JSON.stringify(baseValue);
							return (
								<PropField
									key={`${layoutId}:${layoutPath.join('.')}:${editR ?? ''}:${spec.name}`}
									spec={spec}
									differs={differs}
									onReset={() =>
										save(
											setProp(layout, layoutPath, spec.name, structuredClone(baseValue), editR),
											t('history.resetProp', { prop: spec.name, id: layout.id }),
										)
									}
									ctx={{
										kind: node.kind,
										name: spec.name,
										look,
										editR,
										value,
										commit: (next) =>
											save(
												setProp(layout, layoutPath, spec.name, next, editR),
												t('history.editProp', { prop: spec.name, id: layout.id }),
											),
									}}
								/>
							);
						})}
					</Fragment>
				);
			})}
			<h3 className={fieldStyles.group}>{t('layouts.properties')}</h3>
			{props.map(([k, v]) => (
				<div key={k} className={ui.propRow}>
					<label className={cx(ui.propKey, text.mono, text.small)} htmlFor={`prop-${k}`}>
						{k}
					</label>
					<input
						id={`prop-${k}`}
						key={`${layoutPath.join('.')}:${k}:${propToText(v)}`}
						type="text"
						className={text.mono}
						defaultValue={propToText(v)}
						onBlur={(e) => {
							if (e.target.value !== propToText(v))
								save(
									setProp(layout, layoutPath, k, parsePropValue(e.target.value, v), editR),
									t('history.editProp', { prop: k, id: layout.id }),
								);
						}}
						onKeyDown={(e) => {
							if (e.key === 'Enter') e.currentTarget.blur();
						}}
					/>
					<button
						type="button"
						className={cx(ui.btn, ui.ghost, ui.small)}
						aria-label={t('layouts.removeProp', { prop: k })}
						onClick={() =>
							save(
								setProp(layout, layoutPath, k, undefined, editR),
								t('history.removeProp', { prop: k, id: layout.id }),
							)
						}
					>
						×
					</button>
				</div>
			))}
			<div className={ui.propRow}>
				<input
					type="text"
					className={text.mono}
					placeholder={t('layouts.newProp')}
					aria-label={t('layouts.newPropName')}
					value={newKey}
					onChange={(e) => setNewKey(e.target.value)}
				/>
				<button
					type="button"
					className={ui.btn}
					onClick={() => {
						const key = newKey.trim();
						if (key) {
							save(
								setProp(layout, layoutPath, key, 'value', editR),
								t('history.addProp', { prop: key, id: layout.id }),
							);
							setNewKey('');
						}
					}}
				>
					{t('layouts.add')}
				</button>
			</div>
		</div>
	);
}

/** The settings of a status meter: what it measures, its label, the free-space warning level and where it is drawn. */
function MeterFields({
	node,
	onChange,
	id,
}: {
	node: LayoutNode;
	onChange: (
		next: (layout: Layout, path: number[], r: string | null) => Layout,
		label: string,
	) => void;
	id: string;
}) {
	const p = node.props ?? {};
	const source = typeof p.source === 'string' ? p.source : 'total';
	const set = (key: string, value: unknown, extra?: [string, unknown]) =>
		onChange(
			(l, path, r) => {
				const a = setProp(l, path, key, value, r);
				return extra ? setProp(a, path, extra[0], extra[1], r) : a;
			},
			t('history.editProp', { prop: key, id }),
		);
	return (
		<fieldset className={styles.meterFields}>
			<legend>{t('layouts.meterSettings')}</legend>
			<label className={ui.field}>
				<span className={ui.fieldLabel}>{t('layouts.meterSource')}</span>
				<select value={source} onChange={(e) => set('source', e.target.value)}>
					{METER_SOURCES.map((x) => (
						<option key={x} value={x}>
							{meterLabel(x)}
						</option>
					))}
				</select>
			</label>
			<label className={ui.field}>
				<span className={ui.fieldLabel}>{t('layouts.meterLabel')}</span>
				<input
					key={String(p.label ?? '')}
					type="text"
					defaultValue={String(p.label ?? '')}
					onBlur={(e) => e.target.value !== p.label && set('label', e.target.value)}
				/>
			</label>
			{source === 'free_space' ? (
				<label className={ui.field}>
					<span className={ui.fieldLabel}>{t('layouts.meterWarn')}</span>
					<input
						key={String(p.low_below ?? '')}
						type="number"
						min={0}
						max={1}
						step={0.01}
						defaultValue={typeof p.low_below === 'number' ? p.low_below : 0.05}
						onBlur={(e) => {
							const v = Number(e.target.value);
							if (Number.isFinite(v) && v !== p.low_below) set('low_below', v);
						}}
					/>
				</label>
			) : null}
			<label className={ui.field}>
				<span className={ui.fieldLabel}>{t('layouts.meterPlace')}</span>
				<select
					value={p.place === 'dialog' ? 'dialog' : 'backdrop'}
					onChange={(e) =>
						e.target.value === 'dialog'
							? set('place', 'dialog', ['region', undefined])
							: set('place', 'backdrop', ['region', 'status'])
					}
				>
					<option value="backdrop">{t('layouts.placeBackdrop')}</option>
					<option value="dialog">{t('layouts.placeDialog')}</option>
				</select>
			</label>
		</fieldset>
	);
}
