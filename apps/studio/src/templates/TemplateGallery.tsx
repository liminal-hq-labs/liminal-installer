// The gallery of project templates: a card each, with a live thumbnail, the name, the renderers, the targets and the description.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useRef, type KeyboardEvent } from 'react';
import { t } from '../i18n/messages';
import type { TemplateInfo, TemplatePreview } from '../lib/types';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import { defaultTargets } from './answers';
import { Thumbnail } from './Thumbnail';
import styles from './Templates.module.css';

/** What is known about a template's thumbnail: still loading (absent), drawn, or failed. */
export type Thumb = TemplatePreview | 'failed';

/**
 * A listbox of cards. Arrow keys move between them (Home and End go to the ends), Enter or Space picks the one that has focus,
 * and a click picks too. Only the picked card is in the tab order.
 */
export function TemplateGallery({
	templates,
	selectedId,
	thumbs,
	onPick,
}: {
	templates: TemplateInfo[];
	selectedId: string;
	thumbs: Record<string, Thumb | undefined>;
	onPick(id: string): void;
}) {
	const refs = useRef<Record<string, HTMLElement | null>>({});
	const focusAt = (index: number) => {
		const target = templates[(index + templates.length) % templates.length];
		if (target) refs.current[target.id]?.focus();
	};
	const onKey = (e: KeyboardEvent<HTMLElement>, index: number) => {
		const rtl = getComputedStyle(e.currentTarget).direction === 'rtl';
		const forward = rtl ? 'ArrowLeft' : 'ArrowRight';
		const back = rtl ? 'ArrowRight' : 'ArrowLeft';
		if (e.key === forward || e.key === 'ArrowDown') focusAt(index + 1);
		else if (e.key === back || e.key === 'ArrowUp') focusAt(index - 1);
		else if (e.key === 'Home') focusAt(0);
		else if (e.key === 'End') focusAt(templates.length - 1);
		else if (e.key === 'Enter' || e.key === ' ') onPick(templates[index]!.id);
		else return;
		e.preventDefault();
	};
	return (
		<div role="listbox" aria-label={t('newProject.templates')} className={styles.gallery}>
			{templates.map((tpl, index) => {
				const thumb = thumbs[tpl.id];
				const targets = defaultTargets(tpl);
				const picked = tpl.id === selectedId;
				return (
					<div
						key={tpl.id}
						ref={(el) => void (refs.current[tpl.id] = el)}
						role="option"
						data-template={tpl.id}
						aria-selected={picked}
						aria-describedby={`tpl-${tpl.id}-about`}
						tabIndex={picked ? 0 : -1}
						className={cx(styles.card, picked && styles.picked)}
						onClick={() => onPick(tpl.id)}
						onKeyDown={(e) => onKey(e, index)}
					>
						<Thumbnail
							shown={thumb && thumb !== 'failed' ? thumb : undefined}
							failed={thumb === 'failed'}
							label={t('newProject.thumbnail', { template: tpl.name })}
						/>
						<span className={styles.cardName}>{tpl.name}</span>
						<span id={`tpl-${tpl.id}-about`} className={cx(styles.cardAbout, text.dim)}>
							{tpl.description}
						</span>
						<span className={styles.badges}>
							{tpl.renderers.map((r) => (
								<code key={r} className={styles.badge}>
									{r}
								</code>
							))}
						</span>
						{targets.length > 0 ? (
							<span className={cx(styles.targets, text.dim, text.small)}>
								{`${t('newProject.targetsOf')}: `}
								<code>{targets.join(', ')}</code>
							</span>
						) : null}
					</div>
				);
			})}
		</div>
	);
}
