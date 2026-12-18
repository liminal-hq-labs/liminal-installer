// Add page: pick a page template, see the files it would write, and add it to the flow as one undoable step.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useId, useState } from 'react';
import { t } from '../../i18n/messages';
import { errorMessage } from '../../lib/api';
import { useStudio } from '../../app/StudioContext';
import type { Flow, TemplateInfo, TemplatePlan, TemplateRequest } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './AddPage.module.css';

interface Props {
	flow: Flow;
	/** The step the page goes after unless another is chosen; the commit step's predecessor when empty. */
	after: string | null;
	onClose: () => void;
	/** Called with the id of the step that was added. */
	onAdded: (id: string) => void;
}

export function AddPage({ flow, after, onClose, onAdded }: Props) {
	const { api, run } = useStudio();
	const id = useId();
	const [templates, setTemplates] = useState<TemplateInfo[] | null>(null);
	const [chosen, setChosen] = useState<string>('');
	const [at, setAt] = useState<string>(after ?? '');
	const [plan, setPlan] = useState<TemplatePlan | null>(null);
	const [refusal, setRefusal] = useState<string | null>(null);

	useEffect(() => {
		let current = true;
		api
			.listPageTemplates()
			.then((list) => {
				if (!current) return;
				setTemplates(list);
				setChosen((c) => c || (list[0]?.id ?? ''));
			})
			.catch(() => current && setTemplates([]));
		return () => {
			current = false;
		};
	}, [api]);

	const request = (): TemplateRequest => ({
		kind: 'page',
		id: chosen,
		params: {},
		flow: flow.id,
		...(at ? { at } : {}),
	});

	// What the choice would write, asked of the backend each time the choice or the place changes.
	useEffect(() => {
		if (!chosen) return;
		let current = true;
		api
			.planPage(request())
			.then((p) => {
				if (!current) return;
				setPlan(p);
				setRefusal(null);
			})
			.catch((e) => {
				if (!current) return;
				setPlan(null);
				setRefusal(t('flow.addPageRefused', { reason: errorMessage(e) }));
			});
		return () => {
			current = false;
		};
		// `request` reads exactly these.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [api, chosen, at, flow]);

	const add = () =>
		void run(async () => {
			const done = await api.addPage(request(), t('history.addPage', { id: chosen }));
			onAdded(done.made ?? chosen);
			onClose();
		});

	return (
		<section className={cx(ui.card, styles.panel)} aria-labelledby={`${id}-title`}>
			<h3 id={`${id}-title`}>{t('flow.addPageTitle')}</h3>
			<p className={text.muted}>{t('flow.addPageIntro', { flow: flow.id })}</p>
			{templates === null ? <p className={text.dim}>{t('flow.addPageLoading')}</p> : null}
			{templates?.length === 0 ? <p className={text.dim}>{t('flow.addPageNone')}</p> : null}
			{templates && templates.length > 0 ? (
				<div className={styles.body}>
					<ul className={styles.choices} role="radiogroup" aria-label={t('flow.addPageList')}>
						{templates.map((tpl) => (
							<li key={tpl.id}>
								<label className={cx(styles.choice, chosen === tpl.id && styles.picked)}>
									<input
										type="radio"
										name={`${id}-page`}
										checked={chosen === tpl.id}
										onChange={() => setChosen(tpl.id)}
									/>
									<span>
										<span className={styles.name}>{tpl.name}</span>
										<span className={styles.desc}>{tpl.description}</span>
									</span>
								</label>
							</li>
						))}
					</ul>
					<div className={styles.side}>
						<label className={ui.field}>
							<span className={ui.fieldLabel}>{t('flow.addPageAfter')}</span>
							<select value={at} onChange={(e) => setAt(e.target.value)}>
								<option value="">{t('flow.addPageBeforeCommit')}</option>
								{flow.steps
									.filter((s) => s.type !== 'finish')
									.map((s) => (
										<option key={s.id} value={s.id}>
											{s.id}
										</option>
									))}
							</select>
						</label>
						{refusal ? (
							<p role="alert" className={text.err}>
								{refusal}
							</p>
						) : null}
						{plan ? (
							<>
								<h4>{t('flow.addPageFiles')}</h4>
								<ul className={cx(ui.plain, styles.files)}>
									{plan.writes.map((w) => (
										<li key={w.path}>
											<span className={text.mono}>{w.path}</span>
											{w.replaces ? (
												<span className={styles.replaces}> · {t('flow.addPageReplaces')}</span>
											) : null}
										</li>
									))}
								</ul>
								{plan.renamed.length > 0 ? (
									<>
										<h4>{t('flow.addPageRenames')}</h4>
										<ul className={ui.plain}>
											{plan.renamed.map((r) => (
												<li key={`${r.what}-${r.from}`}>
													{t('flow.addPageRename', { what: r.what, from: r.from, to: r.to })}
												</li>
											))}
										</ul>
									</>
								) : null}
							</>
						) : null}
					</div>
				</div>
			) : null}
			<div className={ui.rowActions}>
				<button
					type="button"
					className={cx(ui.btn, ui.primary)}
					disabled={!plan || !!refusal}
					onClick={add}
				>
					{t('flow.addPageSubmit')}
				</button>
				<button type="button" className={ui.btn} onClick={onClose}>
					{t('common.cancel')}
				</button>
			</div>
		</section>
	);
}
