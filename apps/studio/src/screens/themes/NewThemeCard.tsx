// New theme: a theme template, an id and a name, and which target should use the theme from the start.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useState } from 'react';
import { useProject, useStudio, useThemes } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import type { TemplateParam, TemplateValue } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import media from '../MediaScreen.module.css';
import styles from '../ThemesScreen.module.css';

const NO_TARGET = '';
const WHOLE_PROJECT = 'project';

/** The value a parameter starts with: the template's own default, else empty. */
const initial = (param: TemplateParam): TemplateValue =>
	param.default ?? (param.kind === 'bool' ? false : param.multi ? [] : (param.choices[0] ?? ''));

function ParamField({
	param,
	value,
	onChange,
}: {
	param: TemplateParam;
	value: TemplateValue;
	onChange(next: TemplateValue): void;
}) {
	const id = `new-theme-param-${param.id}`;
	if (param.kind === 'bool') {
		return (
			<label className={ui.check}>
				<input
					type="checkbox"
					checked={value === true}
					onChange={(e) => onChange(e.target.checked)}
				/>
				{param.label}
			</label>
		);
	}
	if (param.kind === 'choice' && !param.multi) {
		return (
			<div className={media.fieldBlock}>
				<label htmlFor={id}>{param.label}</label>
				<select
					id={id}
					className={media.input}
					value={typeof value === 'string' ? value : ''}
					onChange={(e) => onChange(e.target.value)}
				>
					{param.choices.map((choice) => (
						<option key={choice} value={choice}>
							{choice}
						</option>
					))}
				</select>
			</div>
		);
	}
	return (
		<div className={media.fieldBlock}>
			<label htmlFor={id}>{param.label}</label>
			<input
				id={id}
				type="text"
				className={media.input}
				value={typeof value === 'string' ? value : ''}
				onChange={(e) => onChange(e.target.value)}
			/>
		</div>
	);
}

export function NewThemeCard() {
	const studio = useStudio();
	const templates = useThemes((s) => s.templates);
	const busy = useThemes((s) => s.busy);
	const targets = useProject((s) => s.summary?.targets ?? []);
	const [template, setTemplate] = useState(templates[0]?.id ?? '');
	const [id, setId] = useState('');
	const [name, setName] = useState('');
	const [useFor, setUseFor] = useState(NO_TARGET);
	const [params, setParams] = useState<Record<string, TemplateValue>>({});
	const chosen = templates.find((x) => x.id === template);
	const value = (param: TemplateParam) => params[param.id] ?? initial(param);

	const create = () =>
		void studio.run(async () => {
			const ok = await studio.themes.create({
				template,
				id: id.trim(),
				...(name.trim() ? { name: name.trim() } : {}),
				params: Object.fromEntries((chosen?.params ?? []).map((p) => [p.id, value(p)])),
				...(useFor ? { use_for: useFor } : {}),
			});
			if (ok) studio.toasts.show(t('themes.new.done', { id: id.trim() }), false, 3000);
		});

	return (
		<section className={cx(ui.card, styles.newCard)} aria-labelledby="new-theme-h">
			<h2 id="new-theme-h">{t('themes.new.title')}</h2>
			{templates.length === 0 ? (
				<p className={text.muted}>{t('themes.new.noTemplates')}</p>
			) : (
				<form
					className={styles.newForm}
					onSubmit={(e) => {
						e.preventDefault();
						create();
					}}
				>
					<div className={media.fieldBlock}>
						<label htmlFor="new-theme-template">{t('themes.new.template')}</label>
						<select
							id="new-theme-template"
							className={media.input}
							value={template}
							onChange={(e) => {
								setTemplate(e.target.value);
								setParams({});
							}}
						>
							{templates.map((x) => (
								<option key={x.id} value={x.id}>
									{x.name}
								</option>
							))}
						</select>
						{chosen ? <p className={cx(text.small, text.muted)}>{chosen.description}</p> : null}
					</div>
					<div className={media.fieldBlock}>
						<label htmlFor="new-theme-id">{t('themes.new.id')}</label>
						<input
							id="new-theme-id"
							type="text"
							className={cx(media.input, text.mono)}
							spellCheck={false}
							autoComplete="off"
							value={id}
							onChange={(e) => setId(e.target.value)}
						/>
						<p className={cx(text.small, text.muted)}>{t('themes.new.idHelp')}</p>
					</div>
					<div className={media.fieldBlock}>
						<label htmlFor="new-theme-name">{t('themes.new.name')}</label>
						<input
							id="new-theme-name"
							type="text"
							className={media.input}
							autoComplete="off"
							value={name}
							placeholder={id}
							onChange={(e) => setName(e.target.value)}
						/>
					</div>
					{(chosen?.params ?? []).map((param) => (
						<ParamField
							key={param.id}
							param={param}
							value={value(param)}
							onChange={(next) => setParams({ ...params, [param.id]: next })}
						/>
					))}
					<div className={media.fieldBlock}>
						<label htmlFor="new-theme-use">{t('themes.new.useFor')}</label>
						<select
							id="new-theme-use"
							className={media.input}
							value={useFor}
							onChange={(e) => setUseFor(e.target.value)}
						>
							<option value={NO_TARGET}>{t('themes.new.useNone')}</option>
							<option value={WHOLE_PROJECT}>{t('themes.new.useProject')}</option>
							{targets.map((target) => (
								<option key={target.full_id} value={target.full_id}>
									{t('themes.new.useTarget', { target: target.full_id })}
								</option>
							))}
						</select>
					</div>
					<div className={ui.toolbar}>
						<button
							type="submit"
							className={cx(ui.btn, ui.primary)}
							disabled={busy || !template || !id.trim()}
						>
							{t('themes.new.create')}
						</button>
						<button
							type="button"
							className={ui.btn}
							onClick={() => studio.themes.setCreating(false)}
						>
							{t('common.cancel')}
						</button>
					</div>
				</form>
			)}
			{templates.length === 0 ? (
				<div className={ui.toolbar}>
					<button type="button" className={ui.btn} onClick={() => studio.themes.setCreating(false)}>
						{t('common.close')}
					</button>
				</div>
			) : null}
		</section>
	);
}
