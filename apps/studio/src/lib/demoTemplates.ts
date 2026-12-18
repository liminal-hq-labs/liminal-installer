// The browser demo's stand-in for the project templates: the bundled templates read at build time and drawn by the shared renderer.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// The desktop app asks the backend for all of this (`list_templates`, `check_template`, `preview_template`, `plan_template`).
// A browser has no backend, so this reads the same template folders with Vite and answers in the same shapes. Its checks are
// plain stand-ins, not the engine's.

import { t } from '../i18n/messages';
import { composeScreen } from '@liminal-hq/installer-renderer';
import { StudioError, type TemplatesApi } from './api';
import { resolveForRenderer } from './layoutEdit';
import type {
	Flow,
	Layout,
	Preview,
	TemplateInfo,
	TemplateParam,
	TemplatePlan,
	TemplatePreview,
	TemplateProblem,
	TemplateRequest,
	TemplateValue,
} from './types';

const root = '../../../../templates/project/';
const raw = import.meta.glob(
	[
		'../../../../templates/project/*/{template.toml,preview.json}',
		'../../../../templates/project/*/files/{installer.toml,components.toml,flows/*.json,layouts/*.json,themes/*/layouts/*.json,themes/*/theme.toml}',
	],
	{ query: '?raw', import: 'default', eager: true },
) as Record<string, string>;

const unquote = (s: string): string => s.replace(/^"|"$/g, '');
const stripComment = (line: string): string => {
	let quoted = false;
	for (let i = 0; i < line.length; i++) {
		if (line[i] === '"') quoted = !quoted;
		else if (line[i] === '#' && !quoted) return line.slice(0, i);
	}
	return line;
};

function scalar(text: string): string | number | boolean | string[] {
	const v = text.trim();
	if (v.startsWith('[')) return [...v.matchAll(/"([^"]*)"/g)].map((m) => m[1]!);
	if (v === 'true' || v === 'false') return v === 'true';
	if (/^\d+$/.test(v)) return Number(v);
	return unquote(v);
}

interface Parsed {
	info: TemplateInfo;
	order: number;
	folder: string;
}

function parseTemplate(folder: string, text: string): Parsed {
	const header: Record<string, ReturnType<typeof scalar>> = {};
	const params: Record<string, ReturnType<typeof scalar>>[] = [];
	let into: Record<string, ReturnType<typeof scalar>> | null = null;
	for (const line of text.split('\n')) {
		const l = stripComment(line).trim();
		if (!l) continue;
		if (l === '[template]') into = header;
		else if (l === '[[param]]') into = params[params.push({}) - 1] ?? null;
		else if (into && l.includes('=')) {
			const i = l.indexOf('=');
			into[l.slice(0, i).trim()] = scalar(l.slice(i + 1));
		}
	}
	const fixed = (id: string, label: string, kind: string): TemplateParam => ({
		id,
		label,
		kind,
		multi: false,
		choices: [],
	});
	const declared: TemplateParam[] = params.map((p) => ({
		id: String(p.id),
		label: String(p.label ?? p.id),
		kind: String(p.kind),
		multi: p.multi === true,
		choices: Array.isArray(p.choices) ? p.choices : [],
		...(p.default !== undefined ? { default: p.default as TemplateValue } : {}),
	}));
	return {
		folder,
		order: typeof header.order === 'number' ? header.order : Number.MAX_SAFE_INTEGER,
		info: {
			kind: 'project',
			id: String(header.id),
			version: Number(header.version ?? 1),
			name: String(header.name),
			description: String(header.description ?? ''),
			renderers: Array.isArray(header.renderers) ? header.renderers : [],
			params: [
				fixed('product.id', 'Product id', 'id'),
				fixed('product.name', 'Product name', 'text'),
				fixed('product.publisher', 'Publisher', 'text'),
				...declared,
			],
		},
	};
}

const templates = (): Parsed[] =>
	Object.entries(raw)
		.filter(([path]) => path.endsWith('/template.toml'))
		.map(([path, text]) => parseTemplate(path.slice(root.length).split('/')[0]!, text))
		.sort((a, b) => a.order - b.order || a.info.id.localeCompare(b.info.id));

const find = (id: string): Parsed => {
	const found = templates().find((t) => t.info.id === id);
	if (!found) throw new StudioError('not_found', `template: no project template named ${id}`);
	return found;
};

const fileOf = (folder: string, rel: string): string | undefined => raw[`${root}${folder}/${rel}`];

function problems(info: TemplateInfo, given: Record<string, TemplateValue>): TemplateProblem[] {
	const out: TemplateProblem[] = [];
	for (const key of Object.keys(given))
		if (!info.params.some((p) => p.id === key))
			out.push({
				param: key,
				kind: 'unknown_param',
				message: `the template has no parameter ${key}`,
			});
	for (const p of info.params) {
		const v = given[p.id] ?? p.default;
		const bad = (message: string) => out.push({ param: p.id, kind: 'invalid_param', message });
		if (v === undefined) {
			out.push({ param: p.id, kind: 'missing_param', message: 'a value is needed' });
		} else if (p.kind === 'id') {
			if (typeof v !== 'string' || !/^[\w-]+(\.[\w-]+)+$/.test(v))
				bad('use reverse-DNS form with letters, digits, `-` and `_`, such as hq.liminal.planboard');
		} else if (p.kind === 'text') {
			if (typeof v !== 'string' || !v.trim()) bad('it cannot be empty');
			else if (/["\\]/.test(v)) bad('it cannot hold quotes, backslashes or line breaks');
		} else if (p.kind === 'choice') {
			const chosen = Array.isArray(v) ? v : [v];
			const stray = chosen.find((c) => typeof c !== 'string' || !p.choices.includes(c));
			if (stray !== undefined)
				bad(`${JSON.stringify(stray)} is not one of ${p.choices.join(', ')}`);
		}
	}
	return out;
}

/** Fills `{{name}}` from the answers, leaving anything else as it is. */
const fill = (text: string, values: Record<string, string>): string =>
	text.replace(/\{\{\s*([\w.-]+)\s*\}\}/g, (m, key: string) => values[key] ?? m);

const samples: Record<string, string> = {
	'product.id': 'example.product',
	'product.name': 'Example product',
	'product.publisher': 'Example publisher',
};

function preview(request: TemplateRequest): TemplatePreview {
	const { info, folder } = find(request.id);
	const answers: Record<string, TemplateValue> = { ...request.params };
	for (const bad of problems(info, answers)) {
		const sample = samples[bad.param];
		if (sample) answers[bad.param] = sample;
	}
	const values: Record<string, string> = {
		'product.slug':
			String(answers['product.id'] ?? samples['product.id'])
				.split('.')
				.pop() ?? '',
		year: String(new Date().getFullYear()),
	};
	for (const p of info.params) {
		const v = answers[p.id] ?? p.default;
		if (v !== undefined) values[p.id] = Array.isArray(v) ? v.join(',') : String(v);
	}
	const choice = JSON.parse(fileOf(folder, 'preview.json') ?? '{}') as {
		flow: string;
		step: string;
		target: string;
	};
	const installer = fileOf(folder, 'files/installer.toml') ?? '';
	const defaultTheme = /^\[defaults\][^[]*?\btheme\s*=\s*"([^"]+)"/ms.exec(installer)?.[1] ?? '';
	const block =
		installer
			.split(/^(?=\[\[target\]\])/m)
			.find(
				(b) => b.startsWith('[[target]]') && new RegExp(`\\bid\\s*=\\s*"${choice.target}"`).test(b),
			) ?? '';
	const renderer = /\brenderer\s*=\s*"([^"]+)"/.exec(block)?.[1] ?? info.renderers[0] ?? 'canvas';
	const theme = /\btheme\s*=\s*"([^"]+)"/.exec(block)?.[1] ?? defaultTheme;
	const flow = JSON.parse(
		fill(fileOf(folder, `files/flows/${choice.flow}.flow.json`) ?? '{"steps":[]}', values),
	) as Flow;
	const step = flow.steps.find((s) => s.id === choice.step);
	if (!step) throw new StudioError('not_found', `step ${choice.step} in the preview of ${info.id}`);
	const layoutFile = (id: string): Layout | undefined => {
		const text =
			fileOf(folder, `files/themes/${theme}/layouts/${id}.layout.json`) ??
			fileOf(folder, `files/layouts/${id}.layout.json`);
		return text ? (JSON.parse(fill(text, values)) as Layout) : undefined;
	};
	const stage = layoutFile('stage');
	const page = step.layout ? layoutFile(step.layout) : undefined;
	const targetId = choice.target;
	const winish = targetId.startsWith('dos') || targetId.startsWith('win');
	const slug = values['product.slug'] ?? 'app';
	const vars: Record<string, string> = {
		'product.id': values['product.id'] ?? '',
		'product.name': values['product.name'] ?? '',
		'product.publisher': values['product.publisher'] ?? '',
		'product.version': '1.0.0',
		'target.id': targetId,
		'target.renderer': renderer,
		'install.path': winish ? `C:\\${slug.toUpperCase()}` : `~/.local/share/${slug}`,
		'install.size': '12 MB',
		'system.free_space': '12.4 GB',
		'system.free_space_after': '12.3 GB',
	};
	const shown: Preview = {
		target: `${targetId}:${renderer}`,
		renderer,
		theme: theme || null,
		product: {
			id: vars['product.id']!,
			name: vars['product.name']!,
			version: '1.0.0',
			publisher: vars['product.publisher']!,
		},
		vars,
		plan: { ops: [] },
		problems: [],
		steps: [
			{
				id: step.id,
				kind: step.type,
				layout: step.layout ?? null,
				skipped: false,
				screenshot: null,
				...(page
					? {
							layout_tree: composeScreen(
								stage ? resolveForRenderer(stage.root, renderer) : null,
								resolveForRenderer(page.root, renderer),
								{ id: step.id, kind: step.type },
							).root,
						}
					: {}),
				state: { 'components.selected': [], 'licence.accepted': 'yes', 'install.scope': 'user' },
			},
		],
	};
	return { flow: choice.flow, step: choice.step, preview: shown };
}

/** The templates of the browser demo. */
export function demoTemplates(): TemplatesApi {
	return {
		listTemplates: async () => templates().map((t) => t.info),
		checkTemplate: async (request) => problems(find(request.id).info, request.params),
		previewTemplate: async (request) => preview(request),
		planTemplate: async (request): Promise<TemplatePlan> => {
			const { info, folder } = find(request.id);
			const lead = `${root}${folder}/files/`;
			return {
				kind: 'project',
				id: info.id,
				writes: Object.entries(raw)
					.filter(([path]) => path.startsWith(lead))
					.map(([path, text]) => ({
						path: path.slice(lead.length),
						bytes: text.length,
						replaces: false,
					})),
				renamed: [],
				made: request.dest ?? '',
			};
		},
		applyTemplate: async () => {
			throw new StudioError('backend', t('host.newNeedsDesktop'));
		},
	};
}
