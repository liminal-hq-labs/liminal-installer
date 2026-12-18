// The browser demo's themes: the examples' `theme.toml` files and assets, edited in memory with generated side pictures.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// Only the browser demo uses this. The desktop shell asks `li-studio`, which owns every rule here (what
// `bad-side-image` is, how light a foot may be, how `theme.toml` is edited); the demo stands in with just
// enough to let the screen be looked at and tried out, and writes plain lines, not the format-keeping edit.

import { StudioError, type ThemesApi } from './api';
import type {
	AssetInfo,
	AssetKind,
	PageRow,
	SideImageInfo,
	SideLimits,
	TargetInfo,
	TemplateInfo,
	ThemeEdit,
	ThemeProblem,
	ThemeSummary,
	ThemeView,
} from './types';

/** What a generated picture looks like: a dark foot, a light foot, or one that breaks the limits. */
export type DemoPicture = 'dark' | 'light' | 'broken' | 'nonbitmap';

export interface DemoAsset {
	name: string;
	size: number;
	/** What the page loads the asset from. */
	url: string;
	picture?: DemoPicture;
}

export interface DemoThemeState {
	toml: string;
	assets: DemoAsset[];
}

/** The undoable state of every theme and which theme each target uses. */
export interface DemoThemesSnapshot {
	themes: Record<string, DemoThemeState>;
	uses: Record<string, string>;
	defaultTheme: string | null;
}

const LIMITS: SideLimits = {
	max_width: 320,
	max_height: 600,
	max_bytes: 262144,
	page_width: 336,
	button_row: 52,
	foot_rows: 24,
	light_foot_above: 0.5,
};

const RENDERERS = ['tui', 'tui-retro', 'win16', 'win32-classic', 'canvas', 'web'];

const IMAGE = /\.(bmp|png|jpe?g|gif|svg|webp)$/i;
const AUDIO = /\.(mod|xm|s3m|it|midi?|wav|ogg|mp3|flac)$/i;
const kindOf = (name: string): AssetKind =>
	IMAGE.test(name) ? 'image' : AUDIO.test(name) ? 'audio' : 'other';

// ---- generated pictures ----

type Rgb = [number, number, number];

/** The picture's pixel at (x, y), y counted from the top: a night sky over a lit horizon, with a foot of its own. */
function pixel(kind: DemoPicture, x: number, y: number, h: number): Rgb {
	const foot = y >= h - 24;
	if (kind === 'light' && foot) return [236, 232, 214];
	if (foot) return [8, 10, 34];
	const t = y / h;
	const base: Rgb = [Math.round(18 + 40 * t), Math.round(24 + 70 * t), Math.round(70 + 120 * t)];
	// A few pixel-art stars and a sun-lit stripe, so the picture reads as art and not a gradient.
	if ((x * 7 + y * 13) % 97 === 0 && t < 0.6) return [250, 250, 220];
	if (Math.abs(y - h * 0.62) < 2) return [255, 196, 90];
	return base;
}

/** A 24-bit, bottom-up Windows bitmap of `w` by `h`. */
function bitmap(w: number, h: number, at: (x: number, y: number) => Rgb): Uint8Array {
	const stride = Math.ceil((w * 24) / 32) * 4;
	const out = new Uint8Array(54 + stride * h);
	const view = new DataView(out.buffer);
	out.set([0x42, 0x4d]);
	view.setUint32(2, out.length, true);
	view.setUint32(10, 54, true);
	view.setUint32(14, 40, true);
	view.setUint32(18, w, true);
	view.setUint32(22, h, true);
	view.setUint16(26, 1, true);
	view.setUint16(28, 24, true);
	for (let row = 0; row < h; row++) {
		const y = h - 1 - row;
		for (let x = 0; x < w; x++) {
			const [r, g, b] = at(x, y);
			const o = 54 + row * stride + x * 3;
			out[o] = b;
			out[o + 1] = g;
			out[o + 2] = r;
		}
	}
	return out;
}

function dataUrl(bytes: Uint8Array, mime: string): string {
	let binary = '';
	for (let i = 0; i < bytes.length; i += 0x8000)
		binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
	return `data:${mime};base64,${btoa(binary)}`;
}

const SIZES: Record<DemoPicture, [number, number]> = {
	dark: [164, 328],
	light: [164, 328],
	broken: [400, 700],
	nonbitmap: [0, 0],
};

/** A generated picture as an asset named `name`. */
export function demoPicture(name: string, picture: DemoPicture): DemoAsset {
	const [w, h] = SIZES[picture];
	if (picture === 'nonbitmap') {
		return {
			name,
			size: 6,
			url: dataUrl(new TextEncoder().encode('GIF89a'), 'image/gif'),
			picture,
		};
	}
	const bytes = bitmap(w, h, (x, y) => pixel(picture, x, y, h));
	return { name, size: bytes.length, url: dataUrl(bytes, 'image/bmp'), picture };
}

/** What the wizard would make of a generated picture, standing in for the backend's answer. */
function sideInfo(
	name: string,
	asset: DemoAsset | undefined,
	problems: ThemeProblem[],
): SideImageInfo {
	const base: SideImageInfo = {
		name,
		bytes: asset?.size ?? 0,
		light_foot: false,
		limits: LIMITS,
	};
	if (!asset) {
		problems.push({
			code: 'bad-side-image',
			severity: 'error',
			message: `cannot read the side image themes/${name}: no such file`,
		});
		return base;
	}
	const [w, h] = SIZES[asset.picture ?? 'dark'];
	const info: SideImageInfo = { ...base, path: asset.url };
	if (asset.picture === 'nonbitmap') {
		problems.push({
			code: 'bad-side-image',
			severity: 'error',
			message: `${name}: the side image is not a Windows bitmap (.bmp)`,
		});
		return info;
	}
	if (asset.picture === 'broken') {
		problems.push({
			code: 'bad-side-image',
			severity: 'error',
			message: `${name}: the side image must be a bitmap of at most 320 by 600 pixels`,
		});
		return { ...info, width: w, height: h };
	}
	const light = asset.picture === 'light';
	const luma = light ? 0.9 : 0.04;
	if (light) {
		problems.push({
			code: 'light-foot',
			severity: 'warning',
			message: `the bottom 24 rows of the side image are light (mean luma 90%), so the white \`Step N of M\` caption will be hard to read`,
		});
	}
	return {
		...info,
		width: w,
		height: h,
		bits: 24,
		window_width: w + 336,
		window_height: h + 52,
		foot_luma: luma,
		light_foot: light,
	};
}

// ---- reading and writing theme.toml lines ----

function section(text: string, name: string): Record<string, string> {
	const out: Record<string, string> = {};
	let inside = false;
	for (const line of text.split('\n')) {
		const header = /^\s*\[([^\]]+)\]/.exec(line);
		if (header) inside = header[1] === name;
		else if (inside) {
			const m = /^\s*([A-Za-z_][\w-]*)\s*=\s*(.*?)\s*$/.exec(line);
			if (m) out[m[1]!] = m[2]!.replace(/\s+#.*$/, '');
		}
	}
	return out;
}

const unq = (s: string | undefined) => (s ?? '').replace(/^"|"$/g, '');
const strings = (s: string | undefined) => [...(s ?? '').matchAll(/"([^"]*)"/g)].map((m) => m[1]!);
const quote = (s: string) => JSON.stringify(s);

function readRows(text: string): PageRow[] {
	return Object.entries(section(text, 'pages')).map(([id, raw]) => {
		const field = (k: string) => new RegExp(`${k}\\s*=\\s*"([^"]*)"`).exec(raw)?.[1];
		return {
			id,
			layout: field('layout') ?? '',
			before: field('before'),
			after: field('after'),
			skippable: /skippable\s*=\s*true/.test(raw),
		};
	});
}

const rowText = (r: PageRow) =>
	`${r.id} = { layout = ${quote(r.layout)}${r.before ? `, before = ${quote(r.before)}` : ''}${r.after ? `, after = ${quote(r.after)}` : ''}${r.skippable ? ', skippable = true' : ''} }`;

/** Sets (or with null removes) `key` in `[name]`, keeping the other lines. */
function setKey(text: string, name: string, key: string, raw: string | null): string {
	const lines = text.split('\n');
	const start = lines.findIndex((l) => new RegExp(`^\\s*\\[${name}\\]`).test(l));
	if (start < 0) {
		if (raw === null) return text;
		return `${text.replace(/\n*$/, '\n')}\n[${name}]\n${key} = ${raw}\n`;
	}
	let end = lines.findIndex((l, i) => i > start && /^\s*\[/.test(l));
	if (end < 0) end = lines.length;
	const at = lines.findIndex(
		(l, i) => i > start && i < end && new RegExp(`^\\s*${key}\\s*=`).test(l),
	);
	if (raw === null) {
		if (at >= 0) lines.splice(at, 1);
		const empty = lines.slice(start + 1, end - (at >= 0 ? 1 : 0)).every((l) => l.trim() === '');
		if (empty) lines.splice(start, end - (at >= 0 ? 1 : 0) - start);
	} else if (at >= 0) {
		lines[at] = lines[at]!.replace(
			/=\s*[^#]*?(\s*(#.*)?)$/,
			(_, tail: string) => `= ${raw}${tail}`,
		);
	} else {
		let last = end - 1;
		while (last > start && lines[last]!.trim() === '') last--;
		lines.splice(last + 1, 0, `${key} = ${raw}`);
	}
	return lines.join('\n');
}

function setRows(text: string, rows: PageRow[]): string {
	const lines = text.split('\n');
	const start = lines.findIndex((l) => /^\s*\[pages\]/.test(l));
	const body = rows.map(rowText);
	if (start < 0)
		return body.length ? `${text.replace(/\n*$/, '\n')}\n[pages]\n${body.join('\n')}\n` : text;
	let end = lines.findIndex((l, i) => i > start && /^\s*\[/.test(l));
	if (end < 0) end = lines.length;
	const comments = lines.slice(start + 1, end).filter((l) => /^\s*#/.test(l));
	const tail = lines.slice(start + 1, end).filter((l) => l.trim() === '').length > 0 ? [''] : [];
	lines.splice(
		start,
		end - start,
		...(body.length ? ['[pages]', ...comments, ...body, ...tail] : []),
	);
	return lines.join('\n');
}

function applyEdit(text: string, edit: ThemeEdit): string {
	if (edit.toml !== undefined) return edit.toml;
	let next = text;
	if (edit.name !== undefined) next = setKey(next, 'theme', 'name', quote(edit.name));
	if (edit.renderers !== undefined)
		next = setKey(next, 'theme', 'renderers', `[${edit.renderers.map(quote).join(', ')}]`);
	if (edit.fallback !== undefined)
		next = setKey(next, 'theme', 'fallback', edit.fallback ? quote(edit.fallback) : null);
	if (edit.pages !== undefined) next = setRows(next, edit.pages);
	if (edit.music !== undefined)
		next = setKey(next, 'audio', 'music', edit.music ? quote(edit.music) : null);
	if (edit.side_image !== undefined)
		next = setKey(next, 'win32', 'side_image', edit.side_image ? quote(edit.side_image) : null);
	return next;
}

// ---- the demo ----

export interface DemoThemeSources {
	/** Each example theme's `theme.toml` and files, by theme id. */
	themes: Record<string, DemoThemeState>;
	targets: () => TargetInfo[];
	layoutIds: () => string[];
	defaultTheme: string | null;
}

export interface DemoThemes extends ThemesApi {
	snapshot(): string;
	restore(text: string | undefined): void;
	/** The target's theme after New theme's choice, or null for the example's own. */
	themeFor(target: string): string | null;
	defaultTheme(): string | null;
	infos(): { id: string; name: string; renderers: string[] }[];
}

/** Every theme template lists these first, as the backend's `list_templates` does. */
const IDENTITY: TemplateInfo['params'] = [
	{ id: 'theme.id', label: 'Theme id', kind: 'text', multi: false, choices: [] },
	{ id: 'theme.name', label: 'Theme name', kind: 'text', multi: false, choices: [] },
];

const TEMPLATES: TemplateInfo[] = [
	{
		kind: 'theme',
		id: 'neutral',
		version: 1,
		name: 'Neutral',
		description: 'The plain look every renderer ships with.',
		renderers: ['canvas', 'web', 'tui'],
		params: [...IDENTITY],
	},
	{
		kind: 'theme',
		id: 'classic-wizard',
		version: 1,
		name: 'Classic wizard',
		description: 'The Windows 95 setup look, with a side picture.',
		renderers: ['win16', 'win32-classic'],
		params: [...IDENTITY],
	},
	{
		kind: 'theme',
		id: 'dos-blue',
		version: 1,
		name: 'DOS blue',
		description: 'VGA text on a blue backdrop.',
		renderers: ['tui-retro'],
		params: [...IDENTITY],
	},
];

export function demoThemes(sources: DemoThemeSources): DemoThemes {
	let themes: Record<string, DemoThemeState> = structuredClone(sources.themes);
	let uses: Record<string, string> = {};
	let defaultTheme = sources.defaultTheme;
	// The example's Windows 95 theme gets a side picture, so the panel has something to show.
	const win95 = themes['fizz-win95'];
	if (win95 && !section(win95.toml, 'win32').side_image) {
		win95.toml = setKey(win95.toml, 'win32', 'side_image', quote('side.bmp'));
		win95.assets = [demoPicture('side.bmp', 'dark'), ...win95.assets];
	}
	let picks = 0;

	const themeOf = (id: string): DemoThemeState => {
		const found = themes[id];
		if (!found) throw new Error(`theme "${id}" not found`);
		return found;
	};
	const targetsUsing = (id: string) =>
		sources
			.targets()
			.filter((t) => (uses[t.full_id] ?? t.theme ?? defaultTheme) === id)
			.map((t) => t.full_id);

	const viewOf = (id: string): ThemeView => {
		const state = themeOf(id);
		const theme = section(state.toml, 'theme');
		const side = unq(section(state.toml, 'win32').side_image);
		const music = unq(section(state.toml, 'audio').music);
		const layoutIds = sources.layoutIds().filter((l) => l.startsWith(`${id}/`));
		const problems: ThemeProblem[] = [];
		const sideAsset = state.assets.find((a) => a.name === side);
		const sideDetails = side ? sideInfo(side, sideAsset, problems) : undefined;
		if (music && !state.assets.some((a) => a.name === music)) {
			problems.push({
				code: 'missing-music',
				severity: 'warning',
				message: `the music \`${music}\` is not in the theme's folder`,
			});
		}
		const pages = readRows(state.toml);
		for (const page of pages) {
			if (
				!layoutIds.includes(`${id}/${page.layout}`) &&
				!sources.layoutIds().includes(page.layout)
			) {
				problems.push({
					code: 'missing-layout',
					severity: 'error',
					message: `theme page \`${page.id}\` uses layout \`${page.layout}\`, which the theme does not have`,
				});
			}
		}
		const layoutText = sources.layoutIds();
		const assets: AssetInfo[] = state.assets.map((a) => {
			const used_by: string[] = [];
			if (a.name === side) used_by.push('win32.side_image');
			if (a.name === music) used_by.push('audio.music');
			if (/billboard-\d/.test(a.name)) {
				used_by.push(...layoutText.filter((l) => l === `${id}/copying`).map((l) => `layout:${l}`));
			}
			const [w, h] = a.picture ? SIZES[a.picture] : [0, 0];
			return {
				name: a.name,
				kind: kindOf(a.name),
				size: a.size,
				path: a.url,
				...(w > 0 ? { width: w, height: h } : {}),
				used_by,
			};
		});
		const summary: ThemeSummary = {
			id,
			name: unq(theme.name),
			renderers: strings(theme.renderers),
			...(theme.fallback ? { fallback: unq(theme.fallback) } : {}),
			targets: targetsUsing(id),
			is_default: defaultTheme === id,
			has_stage: layoutIds.includes(`${id}/stage`),
			...(side ? { side_image: side } : {}),
			layouts: layoutIds,
			assets: assets.length,
			problems: problems.length,
		};
		return {
			summary,
			toml: state.toml,
			pages,
			...(music ? { music } : {}),
			assets,
			...(sideDetails ? { side: sideDetails } : {}),
			problems,
			known_renderers: RENDERERS,
		};
	};

	return {
		snapshot: () => JSON.stringify({ themes, uses, defaultTheme } satisfies DemoThemesSnapshot),
		restore: (text) => {
			if (text === undefined) return;
			const state = JSON.parse(text) as DemoThemesSnapshot;
			themes = state.themes;
			uses = state.uses;
			defaultTheme = state.defaultTheme;
		},
		themeFor: (target) => uses[target] ?? null,
		defaultTheme: () => defaultTheme,
		infos: () =>
			Object.keys(themes).map((id) => {
				const { name, renderers } = viewOf(id).summary;
				return { id, name, renderers };
			}),
		listThemes: async () => Object.keys(themes).map((id) => viewOf(id).summary),
		getTheme: async (id) => viewOf(id),
		updateTheme: async (id, edit) => {
			const state = themeOf(id);
			state.toml = applyEdit(state.toml, edit);
			return viewOf(id);
		},
		importAsset: async (theme, source, name) => {
			const state = themeOf(theme);
			const file = source.split('/').pop() ?? source;
			const picture: DemoPicture | undefined = file.includes('light')
				? 'light'
				: file.includes('broken')
					? 'broken'
					: file.includes('notabitmap')
						? 'nonbitmap'
						: file.endsWith('.bmp')
							? 'dark'
							: undefined;
			const target = name ?? `assets/${file}`;
			const side = unq(section(state.toml, 'win32').side_image);
			if (target === side && (picture === 'broken' || picture === 'nonbitmap')) {
				throw new StudioError(
					'invalid_input',
					`invalid bad-side-image: ${file} is not a usable side image`,
				);
			}
			const asset: DemoAsset = picture
				? demoPicture(target, picture)
				: { name: target, size: 4096, url: '' };
			const replaced = state.assets.some((a) => a.name === target);
			state.assets = [...state.assets.filter((a) => a.name !== target), asset].sort((a, b) =>
				a.name.localeCompare(b.name),
			);
			return { theme, name: target, undoable: true, replaced, bytes: asset.size };
		},
		removeAsset: async (theme, name) => {
			const state = themeOf(theme);
			const found = state.assets.find((a) => a.name === name);
			if (!found) throw new Error(`asset "${name}" not found`);
			state.assets = state.assets.filter((a) => a.name !== name);
			return { theme, name, undoable: true, replaced: false, bytes: found.size };
		},
		// The demo has no file dialog: each press picks the next generated picture.
		pickAsset: async () => {
			const names = ['light-foot.bmp', 'broken-too-big.bmp', 'side-night.bmp'];
			return `demo/${names[picks++ % names.length]}`;
		},
		listThemeTemplates: async () => TEMPLATES,
		newTheme: async (request) => {
			if (themes[request.id]) throw new Error(`theme "${request.id}" already exists`);
			const template = TEMPLATES.find((x) => x.id === request.template);
			const renderers = template?.renderers ?? ['tui'];
			themes[request.id] = {
				toml: `# ${request.name ?? request.id}\n\n[theme]\nid        = ${quote(request.id)}\nname      = ${quote(request.name ?? request.id)}\nrenderers = [${renderers.map(quote).join(', ')}]\nfallback  = "plain"\n`,
				assets: [],
			};
			if (request.use_for === 'project') defaultTheme = request.id;
			else if (request.use_for) uses[request.use_for] = request.id;
			return { kind: 'theme', id: request.template, writes: [], renamed: [], made: request.id };
		},
		assetUrl: (path) => path,
	};
}
