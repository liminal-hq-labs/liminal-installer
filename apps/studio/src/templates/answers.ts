// Turns a form's answers into the backend's template request. The backend owns every rule about them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type {
	TemplateInfo,
	TemplateParam,
	TemplateProblem,
	TemplateRequest,
	TemplateValue,
} from '../lib/types';

/** What the person has entered, by parameter id. A parameter they have not touched is absent. */
export type Answers = Record<string, TemplateValue>;

/** The value a field shows: the answer, else the template's default, else an empty one of the right shape. */
export function valueOf(param: TemplateParam, answers: Answers): TemplateValue {
	const given = answers[param.id];
	if (given !== undefined) return given;
	if (param.default !== undefined) return param.default;
	if (param.kind === 'bool') return false;
	return param.multi ? [] : '';
}

/**
 * The request for a template. A text answer that is empty is left out, so the backend reports it as
 * missing rather than as an empty value; everything else goes as typed.
 */
export function requestFor(
	template: Pick<TemplateInfo, 'kind' | 'id'>,
	answers: Answers,
	dest?: string,
): TemplateRequest {
	const params: Record<string, TemplateValue> = {};
	for (const [id, value] of Object.entries(answers)) {
		if (typeof value === 'string' && value.trim() === '') continue;
		params[id] = value;
	}
	return { kind: template.kind, id: template.id, params, ...(dest ? { dest } : {}) };
}

/** The backend's problems keyed by parameter id. */
export function problemsById(problems: TemplateProblem[]): Record<string, string> {
	const out: Record<string, string> = {};
	for (const p of problems) out[p.param] = p.message;
	return out;
}

/** The targets a template sets up by default, for its card: the default of its `targets` choice. */
export function defaultTargets(template: TemplateInfo): string[] {
	const targets = template.params.find((p) => p.id === 'targets');
	return Array.isArray(targets?.default) ? targets.default : [];
}

/** A folder name for a product name: lowercase words joined with dashes. */
export const folderName = (name: string): string =>
	name
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, '-')
		.replace(/^-+|-+$/g, '');

/** A first guess at a product id while the person has not typed one. */
export const suggestId = (name: string): string => {
	const leaf = folderName(name);
	return leaf ? `example.${leaf.replace(/-/g, '')}` : '';
};

/** Joins a folder and a name with the separator the folder already uses. */
export const joinPath = (folder: string, leaf: string): string =>
	`${folder.replace(/[\\/]+$/, '')}${folder.includes('\\') && !folder.includes('/') ? '\\' : '/'}${leaf}`;
