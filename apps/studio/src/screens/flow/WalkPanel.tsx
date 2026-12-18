// The walk-through panel: a scenario the person edits, the path the engine takes for it and the targets side by side.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useId, useState } from 'react';
import { t } from '../../i18n/messages';
import { errorMessage } from '../../lib/api';
import { useChromeState, usePreview, useProject, useStudio } from '../../app/StudioContext';
import type {
	CompareStatus,
	Flow,
	FlowCompare,
	FlowWalk,
	Scenario,
	WalkStep,
} from '../../lib/types';
import { EMPTY_WALK_SCENARIO, type WalkScenario } from '../../stores/preview';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './WalkPanel.module.css';

/** What a branch step did, in words. */
export function branchText(step: WalkStep): string | null {
	const b = step.branch_taken;
	if (!b) return null;
	if (b.when && b.next) return t('walk.branchWhen', { when: b.when, next: b.next });
	return b.next ? t('walk.branchDefault', { next: b.next }) : t('walk.branchEnds');
}

const COMPARE_WORD: Record<CompareStatus, () => string> = {
	shown: () => t('walk.shown'),
	skipped: () => t('walk.skipped'),
	missing_layout: () => t('walk.missing'),
	not_reached: () => t('walk.notReached'),
};

/** The name of the target the Flow screen is on: the one the pages strip draws. */
export function useWalkTarget(): string {
	const { settings } = useChromeState();
	const summary = useProject((s) => s.summary)!;
	const target = usePreview((s) => s.previewTarget);
	const ids = summary.targets.map((x) => x.full_id);
	return ids.includes(target)
		? target
		: ids.includes(settings.previewTarget)
			? settings.previewTarget
			: (ids[0] ?? '');
}

export function WalkPanel({ flow }: { flow: Flow }) {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const target = useWalkTarget();
	const scenario = usePreview((s) => s.walkScenario);
	const walk = usePreview((s) => s.walk);
	const [failure, setFailure] = useState<string | null>(null);
	const [compare, setCompare] = useState<FlowCompare | null>(null);
	const [comparing, setComparing] = useState(false);
	const [newKey, setNewKey] = useState('');
	const [newValue, setNewValue] = useState('');
	const listId = useId();
	const [stateNames, setStateNames] = useState<string[]>([]);

	const edit = (next: Partial<WalkScenario>) =>
		studio.preview.setState({ walkScenario: { ...scenario, ...next } });

	// Names a person could answer: the backend's own completions for this flow.
	useEffect(() => {
		let current = true;
		studio.api.checkCondition('', flow.id).then(
			(c) =>
				current &&
				setStateNames(
					c.completions
						.filter((x) => x.group === 'state')
						.map((x) => x.text.replace(/^state\./, '')),
				),
			() => undefined,
		);
		return () => {
			current = false;
		};
	}, [studio, flow.id]);

	// Walk again when the flow, the target or the scenario changes.
	useEffect(() => {
		if (!target) return;
		let current = true;
		const request: Scenario = {
			target,
			...(scenario.components ? { components: scenario.components } : {}),
			state: scenario.state,
			system: scenario.system,
		};
		const timer = setTimeout(() => {
			studio.api.walkFlow(flow.id, request).then(
				(w) => {
					if (!current) return;
					setFailure(null);
					studio.preview.setState({ walk: w });
				},
				(e) => {
					if (!current) return;
					setFailure(errorMessage(e));
					studio.preview.setState({ walk: null });
				},
			);
		}, 150);
		return () => {
			current = false;
			clearTimeout(timer);
		};
	}, [studio, flow, target, scenario]);

	// The comparison is read when asked for and again after the flow changes.
	useEffect(() => {
		if (!comparing) return;
		let current = true;
		studio.api.compareFlowTargets(flow.id).then(
			(c) => current && setCompare(c),
			(e) => current && setFailure(errorMessage(e)),
		);
		return () => {
			current = false;
		};
	}, [studio, flow, comparing]);

	const shown: FlowWalk | null = walk && walk.flow === flow.id ? walk : null;
	const targetInfo = summary.targets.find((x) => x.full_id === target);
	const components = summary.components.filter((c) => targetInfo?.components.includes(c.id));
	const chosen = scenario.components ?? shown?.scenario.components ?? [];
	const changed =
		scenario.components !== null ||
		Object.keys(scenario.state).length > 0 ||
		Object.keys(scenario.system).length > 0;

	const addAnswer = () => {
		const key = newKey.trim();
		if (!key) return;
		edit({ state: { ...scenario.state, [key]: newValue } });
		setNewKey('');
		setNewValue('');
	};

	return (
		<section className={cx(ui.card, styles.panel)} aria-label={t('walk.title')}>
			<div className={styles.head}>
				<h3>{t('walk.title')}</h3>
				<span className={styles.actions}>
					<button
						type="button"
						className={cx(ui.btn, ui.small)}
						aria-pressed={comparing}
						onClick={() => setComparing((c) => !c)}
					>
						{comparing ? t('walk.compareHide') : t('walk.compare')}
					</button>
					<button
						type="button"
						className={cx(ui.btn, ui.ghost, ui.small)}
						disabled={!changed}
						onClick={() => studio.preview.setState({ walkScenario: EMPTY_WALK_SCENARIO })}
					>
						{t('walk.reset')}
					</button>
				</span>
			</div>
			<p className={cx(text.dim, text.small)}>{t('walk.intro')}</p>
			<div className={styles.body}>
				<div className={styles.scenario}>
					<label className={cx(ui.field, ui.inline)}>
						<span className={ui.fieldLabel}>{t('walk.target')}</span>
						<select
							value={target}
							onChange={(e) => void studio.run(() => studio.runPreview(e.target.value))}
						>
							{summary.targets.map((x) => (
								<option key={x.full_id} value={x.full_id}>
									{x.full_id}
								</option>
							))}
						</select>
					</label>
					<fieldset className={styles.group}>
						<legend>{t('walk.components')}</legend>
						{scenario.components === null ? (
							<span className={cx(text.dim, text.small)}>{t('walk.componentsDefault')}</span>
						) : null}
						{components.map((c) => (
							<label key={c.id} className={styles.check}>
								<input
									type="checkbox"
									checked={chosen.includes(c.id)}
									disabled={c.required}
									onChange={(e) =>
										edit({
											components: e.target.checked
												? [...chosen, c.id]
												: chosen.filter((x) => x !== c.id),
										})
									}
								/>
								{c.name}
							</label>
						))}
					</fieldset>
					<fieldset className={styles.group}>
						<legend>{t('walk.state')}</legend>
						{Object.entries(scenario.state).map(([key, value]) => (
							<span key={key} className={styles.pair}>
								<code>{key}</code>
								<input
									key={value}
									type="text"
									className={text.mono}
									defaultValue={value}
									aria-label={key}
									onBlur={(e) =>
										e.target.value !== value &&
										edit({ state: { ...scenario.state, [key]: e.target.value } })
									}
									onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
								/>
								<button
									type="button"
									className={cx(ui.btn, ui.ghost, ui.small)}
									aria-label={t('walk.stateRemove', { key })}
									onClick={() => {
										const { [key]: _gone, ...rest } = scenario.state;
										edit({ state: rest });
									}}
								>
									×
								</button>
							</span>
						))}
						<span className={styles.pair}>
							<input
								type="text"
								list={listId}
								className={text.mono}
								placeholder={t('walk.stateKey')}
								aria-label={t('walk.stateKey')}
								value={newKey}
								onChange={(e) => setNewKey(e.target.value)}
							/>
							<datalist id={listId}>
								{stateNames.map((n) => (
									<option key={n} value={n} />
								))}
							</datalist>
							<input
								type="text"
								className={text.mono}
								placeholder={t('walk.stateValue')}
								aria-label={t('walk.stateValue')}
								value={newValue}
								onChange={(e) => setNewValue(e.target.value)}
								onKeyDown={(e) => e.key === 'Enter' && addAnswer()}
							/>
							<button type="button" className={cx(ui.btn, ui.small)} onClick={addAnswer}>
								{t('walk.stateAdd')}
							</button>
						</span>
					</fieldset>
					<fieldset className={styles.group}>
						<legend>{t('walk.system')}</legend>
						{Object.entries(shown?.system ?? {}).map(([key, value]) => (
							<label key={key} className={styles.pair}>
								<code>{key}</code>
								<input
									key={value}
									type="text"
									className={text.mono}
									defaultValue={value}
									aria-label={`system.${key}`}
									onBlur={(e) =>
										e.target.value !== value &&
										edit({ system: { ...scenario.system, [key]: e.target.value } })
									}
									onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
								/>
							</label>
						))}
					</fieldset>
				</div>
				<div className={styles.path}>
					<h4>{t('walk.path')}</h4>
					{failure ? <p className={text.err}>{failure}</p> : null}
					{!shown && !failure ? <p className={text.dim}>{t('walk.loading')}</p> : null}
					{shown?.problems.map((p, i) => (
						<p key={i} className={text.err}>
							{p.step ? `${p.step}: ` : ''}
							{p.message}
						</p>
					))}
					<ol className={styles.steps} aria-label={t('walk.pathLabel', { flow: flow.id, target })}>
						{shown?.steps.map((step) => (
							<li
								key={step.id}
								className={cx(styles.step, !step.taken && styles.skipped)}
								title={step.skipped_because ?? undefined}
							>
								<button
									type="button"
									className={styles.stepButton}
									onClick={() => studio.project.setState({ selectedStep: step.id })}
								>
									<span
										className={styles.badge}
										aria-label={step.number ? t('walk.number', { n: step.number }) : undefined}
									>
										{step.number ?? '–'}
									</span>
									<span className={styles.id}>{step.id}</span>
									<span className={styles.kind}>{step.kind}</span>
									{step.screen ? <span className={styles.kind}>{step.screen}</span> : null}
									{step.screen_missing ? (
										<span className={styles.warn}>{t('walk.missingLayout')}</span>
									) : null}
								</button>
								{step.skipped_because ? (
									<span className={styles.why}>
										{t('walk.skippedBecause', { when: step.skipped_because })}
									</span>
								) : null}
								{branchText(step) ? <span className={styles.why}>{branchText(step)}</span> : null}
							</li>
						))}
					</ol>
				</div>
			</div>
			{comparing && compare && compare.flow === flow.id ? (
				<div className={styles.compareWrap}>
					<table className={styles.compare} aria-label={t('walk.compareLabel', { flow: flow.id })}>
						<thead>
							<tr>
								<th scope="col">{t('walk.compareStep')}</th>
								{compare.targets.map((c) => (
									<th key={c.target} scope="col">
										{c.target}
									</th>
								))}
							</tr>
						</thead>
						<tbody>
							{compare.steps.map((id, row) => (
								<tr key={id}>
									<th scope="row">{id}</th>
									{compare.targets.map((c) => {
										const cell = c.cells[row]!;
										return (
											<td
												key={c.target}
												className={styles[`c_${cell.status}`]}
												title={cell.why ?? undefined}
											>
												{COMPARE_WORD[cell.status]()}
											</td>
										);
									})}
								</tr>
							))}
						</tbody>
					</table>
				</div>
			) : null}
		</section>
	);
}
