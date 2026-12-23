// The option cards: one radio card for each runtime option the target may choose, with its preview and four honest lines.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Arrow keys move between the cards and Enter (or Space) chooses the one with focus. Every line is the backend's
// data, worded here: nothing on a card is a rule.

import { useId, useState, type KeyboardEvent } from 'react';
import { useRuntime, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import {
	belowText,
	needsText,
	noteText,
	optionName,
	previewForOption,
	reachText,
	sizeText,
	statusText,
} from '../../lib/runtimeWording';
import type { ProjectSummary, RuntimeChoice, TargetInfo } from '../../lib/types';
import { cx } from '../../ui/cx';
import { MessageText } from '../../ui/MessageText';
import text from '../../ui/text.module.css';
import type { Loaded, RailPage } from '../../ui/useRailData';
import ui from '../../ui/ui.module.css';
import { RuntimePreview } from './RuntimePreview';
import styles from './Runtime.module.css';

const PILL = {
	ready: ui.pillOk,
	experimental: ui.pillWarning,
	placeholder: undefined,
} as const;

/** The refusal codes the screen words itself; any other is shown as the backend says it. */
const OWN_WORDING = { 'runtime-placeholder': 'runtime.card.notBuilt' } as const;

/** The element id of a card. */
export const cardId = (option: string): string => `runtime-card-${option}`;

/** The theme a card draws in: the target's own when the option's renderer lists it, else the first that does. */
export function themeForCard(choice: RuntimeChoice, target: TargetInfo): string | null {
	if (target.theme && choice.themes.includes(target.theme)) return target.theme;
	return choice.themes[0] ?? target.theme;
}

export function OptionCards({
	target,
	choices,
	page,
	summary,
}: {
	target: TargetInfo;
	choices: RuntimeChoice[];
	page: Loaded<RailPage | null>;
	summary: ProjectSummary;
}) {
	const studio = useStudio();
	const busy = useRuntime((s) => s.busy);
	const refused = useRuntime((s) => s.refused);
	const labelId = useId();
	const selectedAt = Math.max(
		0,
		choices.findIndex((c) => c.selected),
	);
	const [focusAt, setFocusAt] = useState<number | null>(null);
	const tabStop = Math.min(focusAt ?? selectedAt, choices.length - 1);
	// A theme chosen on a card whose option the target's theme cannot draw, by option.
	const [themes, setThemes] = useState<Record<string, string>>({});

	const canChoose = (c: RuntimeChoice) => !c.selected && !busy && c.refusal === null;
	const choose = (c: RuntimeChoice, theme?: string) => {
		if (c.selected || busy) return;
		void studio.run(() => studio.runtime.choose(c.option.id, theme));
	};

	const keys = (e: KeyboardEvent<HTMLElement>, index: number) => {
		const rtl =
			getComputedStyle(e.currentTarget).direction === 'rtl' ||
			e.currentTarget.closest('[dir="rtl"]') !== null;
		const move = (to: number) => {
			const next = Math.max(0, Math.min(choices.length - 1, to));
			e.preventDefault();
			setFocusAt(next);
			// The roving tab stop follows focus, so focus goes to the card that now has it.
			queueMicrotask(() => document.getElementById(cardId(choices[next]!.option.id))?.focus());
		};
		if (e.key === 'ArrowRight') move(index + (rtl ? -1 : 1));
		else if (e.key === 'ArrowLeft') move(index + (rtl ? 1 : -1));
		else if (e.key === 'ArrowDown') move(index + 1);
		else if (e.key === 'ArrowUp') move(index - 1);
		else if (e.key === 'Home') move(0);
		else if (e.key === 'End') move(choices.length - 1);
		else if (e.key === 'Enter' || e.key === ' ') {
			e.preventDefault();
			const c = choices[index]!;
			if (canChoose(c)) choose(c);
		}
	};

	return (
		<section className={cx(ui.card, styles.section)} aria-labelledby={labelId}>
			<h2 id={labelId}>{t('runtime.cards.title')}</h2>
			<div
				role="radiogroup"
				aria-label={t('runtime.cards.label', { target: target.full_id })}
				className={styles.cards}
				data-testid="runtime-cards"
			>
				{choices.map((c, index) => {
					const option = c.option;
					const name = optionName(option.id);
					const theme = themeForCard(c, target);
					const factsId = `${cardId(option.id)}-facts`;
					const refusal = c.refusal;
					// A theme the target's own cannot draw may be swapped in on the card; any other refusal blocks it.
					const swappable = refusal?.code === 'theme-cannot-draw';
					const blocked = refusal !== null && !swappable;
					const lastRefusal = refused?.option === option.id ? refused.refusal : null;
					const picked = themes[option.id] ?? c.themes[0] ?? '';
					return (
						<div key={option.id} className={styles.cardWrap}>
							<div
								id={cardId(option.id)}
								role="radio"
								aria-checked={c.selected}
								aria-disabled={blocked || undefined}
								aria-label={t('runtime.card.label', {
									name,
									status: statusText(option.status),
								})}
								aria-describedby={factsId}
								tabIndex={index === tabStop ? 0 : -1}
								className={styles.card}
								data-option={option.id}
								data-status={option.status}
								onFocus={() => setFocusAt(index)}
								onKeyDown={(e) => keys(e, index)}
								onClick={() => canChoose(c) && !swappable && choose(c)}
							>
								<span className={styles.cardHead}>
									<strong className={styles.cardName}>{name}</strong>
									<span className={cx(ui.pill, PILL[option.status])}>
										{statusText(option.status)}
									</span>
									{c.selected ? (
										<span className={cx(ui.pill, ui.pillOk)}>{t('runtime.card.chosen')}</span>
									) : null}
								</span>
								<RuntimePreview
									spec={previewForOption(option)}
									page={page}
									summary={summary}
									theme={theme}
									targetTheme={target.theme}
									target={target.full_id}
									label={t('runtime.card.preview', { name })}
								/>
								<dl id={factsId} className={styles.lines}>
									<dt>{t('runtime.line.size')}</dt>
									<dd>{sizeText(option.size)}</dd>
									<dt>{t('runtime.line.needs')}</dt>
									<dd>{needsText(option.needs)}</dd>
									<dt>{t('runtime.line.runs')}</dt>
									<dd>{reachText(option.reach)}</dd>
									<dt>{t('runtime.line.older')}</dt>
									<dd>{belowText(option.below_reach)}</dd>
								</dl>
								{option.notes.length > 0 ? (
									<ul className={styles.notes}>
										{option.notes.map((n) => (
											<li key={n}>{noteText(n)}</li>
										))}
									</ul>
								) : null}
								{refusal ? (
									<p className={styles.refusal}>
										<MessageText
											message={t('runtime.card.refused', {
												reason:
													refusal.code in OWN_WORDING
														? t(OWN_WORDING[refusal.code as keyof typeof OWN_WORDING])
														: refusal.message,
											})}
										/>
									</p>
								) : null}
							</div>
							{swappable && c.themes.length > 0 ? (
								<div className={styles.themePick}>
									<div className={styles.themeRow}>
										<select
											aria-label={t('runtime.card.theme', { name })}
											value={picked}
											onChange={(e) => setThemes({ ...themes, [option.id]: e.target.value })}
										>
											{c.themes.map((id) => (
												<option key={id} value={id}>
													{id}
												</option>
											))}
										</select>
										<button
											type="button"
											className={ui.btn}
											disabled={busy}
											onClick={() => choose(c, picked)}
										>
											{t('runtime.card.useTheme')}
										</button>
									</div>
								</div>
							) : null}
							{lastRefusal ? (
								<p className={cx(text.small, text.err)} role="alert">
									<MessageText message={lastRefusal.message} />
								</p>
							) : null}
						</div>
					);
				})}
			</div>
		</section>
	);
}
