// The Steps list: a flow's steps in the order they run, each with its problems, reordered by drag or Alt+Up and Alt+Down.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useRef, useState } from 'react';
import { t, tn } from '../../i18n/messages';
import type { FlowView, Problem, Step, WalkStep } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import styles from './StepsList.module.css';

/** One glyph per step type; decoration only, the type is also in the row's name. */
const GLYPH: Record<Step['type'], string> = {
	page: '▭',
	action: '⚙',
	branch: '⑂',
	commit: '✔',
	finish: '■',
};

interface Props {
	view: FlowView;
	selected: string | null;
	onSelect: (id: string) => void;
	/** The engine's walk for the walk-through's scenario: each row it reached is numbered or faded. */
	walk?: WalkStep[];
	/** Asks the backend to move `id` before or after `anchor`; rejects with its reason when refused. */
	onMove: (id: string, anchor: string, after: boolean) => Promise<void>;
}

export function problemsByStep(problems: Problem[]): Map<string, Problem[]> {
	const out = new Map<string, Problem[]>();
	for (const p of problems) if (p.step) out.set(p.step, [...(out.get(p.step) ?? []), p]);
	return out;
}

export function StepsList({ view, selected, onSelect, onMove, walk }: Props) {
	const { rows, flow } = view;
	const byId = new Map(flow.steps.map((s) => [s.id, s]));
	const problems = problemsByStep(view.errors);
	const walked = new Map((walk ?? []).map((w) => [w.id, w]));
	const refs = useRef(new Map<string, HTMLLIElement>());
	const [dragging, setDragging] = useState<string | null>(null);
	const [over, setOver] = useState<string | null>(null);
	const [refusal, setRefusal] = useState<string | null>(null);
	const [moved, setMoved] = useState<string | null>(null);

	const move = async (id: string, anchor: string, after: boolean) => {
		setRefusal(null);
		setMoved(null);
		try {
			await onMove(id, anchor, after);
			setMoved(t('flow.moved', { id }));
			// The list redraws in the new order; keep the keyboard on the step that moved.
			requestAnimationFrame(() => refs.current.get(id)?.focus());
		} catch (e) {
			setRefusal(t('flow.moveRefused', { reason: e instanceof Error ? e.message : String(e) }));
		}
	};

	const focusRow = (index: number) => {
		const row = rows[Math.max(0, Math.min(rows.length - 1, index))];
		if (row) refs.current.get(row.id)?.focus();
	};

	return (
		<div>
			<p className={cx(text.dim, text.small)}>{t('flow.stepsHint')}</p>
			<ol className={styles.list} aria-label={t('flow.stepsLabel', { id: flow.id })}>
				{rows.map((row, index) => {
					const step = byId.get(row.id);
					if (!step) return null;
					const own = problems.get(row.id) ?? [];
					const errored = own.some((p) => p.severity === 'error');
					return (
						<li
							key={row.id}
							ref={(el) => {
								if (el) refs.current.set(row.id, el);
								else refs.current.delete(row.id);
							}}
							className={cx(
								styles.row,
								selected === row.id && styles.selected,
								errored && styles.invalid,
								!row.reachable && styles.stray,
								walked.get(row.id)?.taken && styles.walked,
								walked.get(row.id) && !walked.get(row.id)!.taken && styles.walkSkipped,
								over === row.id && dragging !== row.id && styles.dropTarget,
							)}
							style={{ marginInlineStart: `${row.depth * 24}px` }}
							tabIndex={0}
							draggable
							aria-current={selected === row.id ? 'true' : undefined}
							aria-label={t('flow.rowLabel', { type: step.type, id: step.id })}
							onClick={() => onSelect(row.id)}
							onDragStart={(e) => {
								setDragging(row.id);
								e.dataTransfer.effectAllowed = 'move';
								e.dataTransfer.setData('text/plain', row.id);
							}}
							onDragOver={(e) => {
								if (dragging && dragging !== row.id) {
									e.preventDefault();
									setOver(row.id);
								}
							}}
							onDragLeave={() => setOver((o) => (o === row.id ? null : o))}
							onDragEnd={() => {
								setDragging(null);
								setOver(null);
							}}
							onDrop={(e) => {
								e.preventDefault();
								const from = dragging ?? e.dataTransfer.getData('text/plain');
								setDragging(null);
								setOver(null);
								if (!from || from === row.id) return;
								const fromAt = rows.findIndex((r) => r.id === from);
								void move(from, row.id, fromAt < index);
							}}
							onKeyDown={(e) => {
								if (e.target !== e.currentTarget) return;
								if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
									e.preventDefault();
									const up = e.key === 'ArrowUp';
									const neighbour = rows[index + (up ? -1 : 1)];
									if (neighbour) void move(row.id, neighbour.id, !up);
								} else if (e.key === 'ArrowDown') {
									e.preventDefault();
									focusRow(index + 1);
								} else if (e.key === 'ArrowUp') {
									e.preventDefault();
									focusRow(index - 1);
								} else if (e.key === 'Home') {
									e.preventDefault();
									focusRow(0);
								} else if (e.key === 'End') {
									e.preventDefault();
									focusRow(rows.length - 1);
								} else if (e.key === 'Enter' || e.key === ' ') {
									e.preventDefault();
									onSelect(row.id);
								}
							}}
						>
							<span className={styles.glyph} aria-hidden="true">
								{GLYPH[step.type]}
							</span>
							{walked.get(row.id)?.number ? (
								<span
									className={styles.pathNumber}
									aria-label={t('walk.number', { n: walked.get(row.id)!.number! })}
								>
									{walked.get(row.id)!.number}
								</span>
							) : null}
							<span className={styles.main}>
								<span className={styles.title}>
									<span className={styles.id}>{step.id}</span>
									<span className={styles.type}>{step.type}</span>
									{step.layout ? <span className={styles.layout}>{step.layout}</span> : null}
									{step.when ? (
										<span className={styles.chip} title={step.when}>
											{step.when}
										</span>
									) : null}
									{row.via ? (
										<span
											className={cx(styles.chip, styles.via)}
											title={t('flow.viaLabel', { when: row.via })}
										>
											{row.via}
										</span>
									) : null}
									{walked.get(row.id) && !walked.get(row.id)!.taken ? (
										<span className={styles.note}>{t('walk.skippedTag')}</span>
									) : null}
									{!row.reachable ? (
										<span className={styles.note}>{t('flow.unreachable')}</span>
									) : null}
								</span>
								{own.length > 0 ? (
									<ul className={styles.problems} aria-label={tn('flow.rowProblems', own.length)}>
										{own.map((p, i) => (
											<li key={i} className={p.severity === 'error' ? styles.error : undefined}>
												{p.message}
											</li>
										))}
									</ul>
								) : null}
							</span>
						</li>
					);
				})}
			</ol>
			<p role="status" className={refusal ? styles.refusal : text.dim}>
				{refusal ?? moved ?? ''}
			</p>
		</div>
	);
}
