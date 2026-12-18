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
/** The two parameters every theme template carries; the backend lists them with the template's own. */
const ID_PARAM = 'theme.id';
const NAME_PARAM = 'theme.name';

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

/** The theme's id: the template's `theme.id` parameter, or the built-in field when the template lists none. */
function IdField({
	inputId,
	label,
	value,
	onChange,
}: {
	inputId: string;
	label: string;
	value: string;
	onChange(next: string): void;
}) {
	return (
		<div className={media.fieldBlock}>
			<label htmlFor={inputId}>{label}</label>
			<input
				id={inputId}
				type="text"
				className={cx(media.input, text.mono)}
				spellCheck={false}
				autoComplete="off"
				value={value}
				onChange={(e) => onChange(e.target.value)}
			/>
			<p className={cx(text.small, text.muted)}>{t('themes.new.idHelp')}</p>
		</div>
	);
}

/** The theme's name: the template's `theme.name` parameter, or the built-in field. It shows the id until a name is typed. */
function NameField({
	inputId,
	label,
	value,
	placeholder,
	onChange,
}: {
	inputId: string;
	label: string;
	value: string;
	placeholder: string;
	onChange(next: string): void;
}) {
	return (
		<div className={media.fieldBlock}>
			<label htmlFor={inputId}>{label}</label>
			<input
				id={inputId}
				type="text"
				className={media.input}
				autoComplete="off"
				value={value}
				placeholder={placeholder}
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
	const has = (key: string) => chosen?.params.some((p) => p.id === key) ?? false;
	const own = (chosen?.params ?? []).filter((p) => p.id !== ID_PARAM && p.id !== NAME_PARAM);

	const create = () =>
		void studio.run(async () => {
			const ok = await studio.themes.create({
				template,
				id: id.trim(),
				...(name.trim() ? { name: name.trim() } : {}),
				params: Object.fromEntries(own.map((p) => [p.id, value(p)])),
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
					{has(ID_PARAM) ? null : (
						<IdField
							inputId="new-theme-id"
							label={t('themes.new.id')}
							value={id}
							onChange={setId}
						/>
					)}
					{has(NAME_PARAM) ? null : (
						<NameField
							inputId="new-theme-name"
							label={t('themes.new.name')}
							value={name}
							placeholder={id}
							onChange={setName}
						/>
					)}
					{(chosen?.params ?? []).map((param) =>
						param.id === ID_PARAM ? (
							<IdField
								key={param.id}
								inputId={`new-theme-param-${param.id}`}
								label={param.label}
								value={id}
								onChange={setId}
							/>
						) : param.id === NAME_PARAM ? (
							<NameField
								key={param.id}
								inputId={`new-theme-param-${param.id}`}
								label={param.label}
								value={name}
								placeholder={id}
								onChange={setName}
							/>
						) : (
							<ParamField
								key={param.id}
								param={param}
								value={value(param)}
								onChange={(next) => setParams({ ...params, [param.id]: next })}
							/>
						),
					)}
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
