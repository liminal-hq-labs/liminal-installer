// The New project window's body: pick a template, answer its parameters, see its first page and its files, then create.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { createdAnswer } from '../chrome/dialogWindow';
import type { DialogResult } from '../chrome/dialogWindow';
import chrome from '../chrome/Chrome.module.css';
import { t, tn, type MessageId } from '../i18n/messages';
import { errorMessage } from '../lib/api';
import type { Host } from '../lib/host';
import type { Settings } from '../lib/settings';
import type { TemplateInfo, TemplatePlan, TemplatePreview, TemplateValue } from '../lib/types';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import {
	folderName,
	joinPath,
	problemsById,
	requestFor,
	suggestId,
	valueOf,
	type Answers,
} from './answers';
import { ParamField } from './ParamField';
import { TemplateGallery, type Thumb } from './TemplateGallery';
import { Thumbnail } from './Thumbnail';
import styles from './Templates.module.css';

/** How long a pause in typing is before the backend is asked again. */
const SETTLE_MS = 180;

/** The words the Studio has for the three answers every project template asks. Other labels come from the template. */
const OWN_LABELS: Record<string, { label: MessageId; placeholder: MessageId }> = {
	'product.name': { label: 'newProject.name', placeholder: 'newProject.namePlaceholder' },
	'product.id': { label: 'newProject.id', placeholder: 'newProject.idPlaceholder' },
	'product.publisher': {
		label: 'newProject.publisher',
		placeholder: 'newProject.publisherPlaceholder',
	},
};
/** The product's fields lead the form, in this order, whatever order the template lists them. */
const LEAD = ['product.name', 'product.id', 'product.publisher'];

/** Runs `work` after `SETTLE_MS` of quiet, dropping the result of a run that a newer one has replaced. */
function useSettled(work: (current: () => boolean) => Promise<void> | void, deps: unknown[]): void {
	useEffect(() => {
		let live = true;
		const timer = setTimeout(() => void work(() => live), SETTLE_MS);
		return () => {
			live = false;
			clearTimeout(timer);
		};
		// The caller names what the work depends on.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, deps);
}

export function NewProjectForm({
	host,
	settings,
	onAnswer,
}: {
	host: Host;
	settings: Settings;
	onAnswer(result: DialogResult): void;
}) {
	const api = host.templates;
	const [templates, setTemplates] = useState<TemplateInfo[] | null>(null);
	const [loadError, setLoadError] = useState<string | null>(null);
	const [thumbs, setThumbs] = useState<Record<string, Thumb | undefined>>({});
	const [selectedId, setSelectedId] = useState('');
	const [answersById, setAnswersById] = useState<Record<string, Answers>>({});
	const [idTouched, setIdTouched] = useState(false);
	const [touched, setTouched] = useState<Record<string, boolean>>({});
	const [parent, setParent] = useState(settings.projectsFolder);
	const [problems, setProblems] = useState<Record<string, string> | null>(null);
	const [shown, setShown] = useState<TemplatePreview | null>(null);
	const [shownError, setShownError] = useState<string | null>(null);
	const [plan, setPlan] = useState<TemplatePlan | null>(null);
	const [planError, setPlanError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState<string | null>(null);
	const formRef = useRef<HTMLFormElement>(null);
	const whyOffId = useId();

	const template = templates?.find((tpl) => tpl.id === selectedId);
	const stored = answersById[selectedId];
	const answers = useMemo<Answers>(() => {
		const own = stored ?? {};
		const name = typeof own['product.name'] === 'string' ? own['product.name'] : '';
		// The publisher from Preferences starts the form, so it is asked once; clearing the field leaves it empty.
		const start =
			own['product.publisher'] === undefined && settings.publisher
				? { ...own, 'product.publisher': settings.publisher }
				: own;
		return idTouched ? start : { ...start, 'product.id': suggestId(name) };
	}, [stored, idTouched, settings.publisher]);
	const name = typeof answers['product.name'] === 'string' ? answers['product.name'] : '';
	const leaf = folderName(name);
	const dest = leaf && parent.trim() ? joinPath(parent.trim(), leaf) : '';
	const ready = !!template && problems !== null && Object.keys(problems).length === 0 && !!dest;

	// The templates, in the gallery's order, then a thumbnail each. A thumbnail never holds up the form.
	useEffect(() => {
		let live = true;
		void api.listTemplates().then(
			(list) => {
				if (!live) return;
				setTemplates(list);
				setSelectedId((id) => id || list[0]?.id || '');
				for (const tpl of list) {
					void api.previewTemplate(requestFor(tpl, {})).then(
						(p) => live && setThumbs((all) => ({ ...all, [tpl.id]: p })),
						() => live && setThumbs((all) => ({ ...all, [tpl.id]: 'failed' })),
					);
				}
			},
			(e) => live && setLoadError(errorMessage(e)),
		);
		return () => {
			live = false;
		};
	}, [api]);

	// The backend checks the answers as they are typed.
	useSettled(
		async (current) => {
			if (!template) return;
			try {
				const found = await api.checkTemplate(requestFor(template, answers));
				if (current()) setProblems(problemsById(found));
			} catch (e) {
				if (current()) setProblems({ '': errorMessage(e) });
			}
		},
		[template, answers, api],
	);

	// The first page, redrawn with the answers.
	useSettled(
		async (current) => {
			if (!template) return;
			try {
				const next = await api.previewTemplate(requestFor(template, answers));
				if (!current()) return;
				setShown(next);
				setShownError(null);
			} catch (e) {
				if (current()) setShownError(errorMessage(e));
			}
		},
		[template, answers, api],
	);

	// The files, once the answers fit and there is a folder to make the project in.
	useSettled(
		async (current) => {
			if (!template || !ready) {
				setPlan(null);
				setPlanError(null);
				return;
			}
			try {
				const next = await api.planTemplate(requestFor(template, answers, dest));
				if (!current()) return;
				setPlan(next);
				setPlanError(null);
			} catch (e) {
				if (!current()) return;
				setPlan(null);
				setPlanError(errorMessage(e));
			}
		},
		[template, answers, dest, ready, api],
	);

	const pick = (id: string) => {
		if (id === selectedId) return;
		setAnswersById((all) => {
			if (all[id]) return all;
			// A new template starts with the product's answers already given.
			const carried: Answers = {};
			for (const key of LEAD) {
				const v = all[selectedId]?.[key];
				if (v !== undefined && (key !== 'product.id' || idTouched)) carried[key] = v;
			}
			return { ...all, [id]: carried };
		});
		setProblems(null);
		setShown(null);
		setPlan(null);
		setSelectedId(id);
	};

	const change = (id: string, value: TemplateValue) => {
		if (id === 'product.id') setIdTouched(true);
		setAnswersById((all) => ({ ...all, [selectedId]: { ...all[selectedId], [id]: value } }));
	};

	const create = async () => {
		if (!template || !ready || busy) return;
		setBusy(true);
		setError(null);
		try {
			const made = await api.applyTemplate(requestFor(template, answers, dest));
			onAnswer(createdAnswer(dest, made.then_import));
		} catch (e) {
			setError(errorMessage(e));
			setBusy(false);
		}
	};

	const browseFile = (id: string) =>
		void host.browse('file', t('newProject.chooseFile')).then(
			(p) => p && change(id, p),
			(e) => setError(errorMessage(e)),
		);

	/** Why Create project is off, from the backend's check: the fields that need an answer, named by their labels. */
	const labelOf = (param: TemplateInfo['params'][number]) =>
		OWN_LABELS[param.id] ? t(OWN_LABELS[param.id]!.label) : param.label;
	const blocked = template
		? template.params.filter((param) => problems?.[param.id] !== undefined)
		: [];
	const whyOff = ((): string | null => {
		if (!template || ready || busy) return null;
		if (problems === null) return null;
		if (problems['']) return problems[''];
		if (blocked.length > 0)
			return t('newProject.needs', { fields: blocked.map((param) => labelOf(param)).join(', ') });
		if (!parent.trim()) return t('newProject.needsFolder');
		if (!leaf) return t('newProject.needsName');
		return null;
	})();

	const params = template
		? [
				...LEAD.map((id) => template.params.find((p) => p.id === id)).filter((p) => !!p),
				...template.params.filter((p) => !LEAD.includes(p.id)),
			]
		: [];

	return (
		<form
			ref={formRef}
			className={cx(chrome.newProject, styles.root)}
			onSubmit={(e) => {
				e.preventDefault();
				void create();
			}}
		>
			<div className={chrome.dlgScroll}>
				<section aria-labelledby="np-templates">
					<h2 id="np-templates" className={styles.heading}>
						{t('newProject.templates')}
					</h2>
					<p className={cx(text.dim, text.small)}>{t('newProject.templatesHint')}</p>
					{loadError ? (
						<p className={text.err} role="alert">
							{t('newProject.templatesFailed', { why: loadError })}
						</p>
					) : templates === null ? (
						<p className={text.dim} role="status">
							{t('newProject.loadingTemplates')}
						</p>
					) : templates.length === 0 ? (
						<p className={text.dim}>{t('newProject.noTemplates')}</p>
					) : (
						<TemplateGallery
							templates={templates}
							selectedId={selectedId}
							thumbs={thumbs}
							onPick={pick}
						/>
					)}
				</section>

				{template ? (
					<div className={styles.columns}>
						<div className={styles.form}>
							<h2 className={styles.heading}>{template.name}</h2>
							{params.map((param, index) => {
								const own = OWN_LABELS[param.id];
								const shownProblem = touched[param.id] ? problems?.[param.id] : undefined;
								return (
									<ParamField
										key={`${template.id}/${param.id}`}
										param={param}
										label={labelOf(param)}
										required={param.default === undefined && param.kind !== 'bool'}
										value={valueOf(param, answers)}
										problem={shownProblem}
										autoFocus={index === 0}
										{...(own ? { placeholder: t(own.placeholder) } : {})}
										onChange={(v) => change(param.id, v)}
										onBlur={() => setTouched((all) => ({ ...all, [param.id]: true }))}
										{...(param.kind === 'path' ? { onBrowse: () => browseFile(param.id) } : {})}
									/>
								);
							})}
							<label className={ui.field}>
								<span>{t('newProject.createIn')}</span>
								<span className={styles.row}>
									<input
										type="text"
										value={parent}
										onChange={(e) => setParent(e.target.value)}
										placeholder={t('newProject.folderPlaceholder')}
									/>
									<button
										type="button"
										className={ui.btn}
										onClick={() =>
											void host
												.browse('folder', t('newProject.chooseFolder'), parent || undefined)
												.then(
													(p) => p && setParent(p),
													(e) => setError(errorMessage(e)),
												)
										}
									>
										{t('newProject.browse')}
									</button>
								</span>
							</label>
							{dest ? (
								<>
									<p className={cx(text.dim, text.small)}>{t('newProject.willCreate')}</p>
									<p className={styles.folderLine}>
										<code>{dest}</code>
									</p>
									<p className={cx(text.dim, text.small)}>
										{t('newProject.filesGoIn', { folder: `${dest}/installer` })}
									</p>
								</>
							) : (
								<p className={cx(text.dim, text.small)}>{t('newProject.sameFiles')}</p>
							)}
						</div>

						<div className={styles.side}>
							<h2 className={styles.heading}>{t('newProject.livePreview')}</h2>
							<div className={styles.big}>
								<Thumbnail
									shown={shown ?? undefined}
									failed={shownError !== null}
									label={t('newProject.thumbnail', { template: template.name })}
								/>
							</div>
							{shown ? (
								<p className={cx(text.dim, text.small)}>
									{t('newProject.drawnFor', {
										target: shown.preview.target.split(':')[0] ?? '',
										renderer: shown.preview.renderer,
									})}
								</p>
							) : null}
							{shownError ? (
								<p className={cx(text.err, text.small)}>
									{t('newProject.previewFailed', { why: shownError })}
								</p>
							) : null}
							<h2 className={styles.heading}>
								{plan ? tn('newProject.files', plan.writes.length) : t('newProject.files')}
							</h2>
							{plan ? (
								<ul className={styles.files} aria-label={t('newProject.files')}>
									{plan.writes.map((w) => (
										<li key={w.path}>
											<span>{w.path}</span>
											<span className={text.dim}>
												{t('newProject.fileSize', { bytes: w.bytes })}
											</span>
										</li>
									))}
								</ul>
							) : planError ? (
								<p className={cx(text.err, text.small)} role="alert">
									{planError}
								</p>
							) : (
								<p className={cx(text.dim, text.small)}>{t('newProject.filesWait')}</p>
							)}
						</div>
					</div>
				) : null}
			</div>

			{error ? (
				<p className={text.err} role="alert">
					{error}
				</p>
			) : null}
			<div className={chrome.dlgActions}>
				{whyOff ? (
					<p
						id={whyOffId}
						className={cx(text.dim, text.small, styles.whyOff)}
						data-testid="why-off"
					>
						{whyOff}
					</p>
				) : null}
				<button type="button" className={ui.btn} onClick={() => onAnswer(null)}>
					{t('common.cancel')}
				</button>
				<button
					type="submit"
					className={cx(ui.btn, ui.primary)}
					disabled={!ready || busy}
					aria-describedby={whyOff ? whyOffId : undefined}
				>
					{busy ? t('newProject.creating') : t('newProject.create')}
				</button>
			</div>
		</form>
	);
}
