// The browser demo's stand-in for the authoring backend: components, matching, staging and the lists, from fixtures.
//
// The desktop never uses this. The rules it imitates (what a source matches, which folders a target has, what a
// check says) are the backend's; here they are a small copy so the screens can be seen and tested in a browser.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { StudioError } from './api';
import type { AuthoringApi } from './authoringApi';
import { noProduct } from './productApi';
import type {
	ComponentData,
	ComponentLanding,
	ComponentPatch,
	ComponentView,
	FileRuleData,
	JobProgress,
	LandingRow,
	FieldCheck,
	OutputSpec,
	PickKind,
	Placeholder,
	Problem,
	Reference,
	RenameReport,
	ShortcutPlace,
	SourceKind,
	SourceMatches,
	StageResult,
	StagedFile,
	StagedList,
	StagedUse,
	StagedWrite,
	StageStarted,
	TargetData,
	TargetInfo,
	TargetKind,
	TargetLanding,
	TargetRuntime,
	TargetView,
	UnstagedRow,
	UnstageResult,
} from './types';

// ---- a small reader for the example's `components.toml`

type Value = string | boolean | number | Value[] | { [key: string]: Value };

/** Reads the TOML the example manifests use: strings, booleans, arrays and inline tables under `[[component]]`. */
function readValue(text: string, at: { i: number }): Value {
	const skip = () => {
		for (;;) {
			const ch = text[at.i];
			if (ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r') at.i++;
			else if (ch === '#') while (at.i < text.length && text[at.i] !== '\n') at.i++;
			else return;
		}
	};
	skip();
	const ch = text[at.i];
	if (ch === '"') {
		const end = text.indexOf('"', at.i + 1);
		const out = text.slice(at.i + 1, end);
		at.i = end + 1;
		return out;
	}
	if (ch === '[') {
		at.i++;
		const out: Value[] = [];
		for (;;) {
			skip();
			if (text[at.i] === ']') {
				at.i++;
				return out;
			}
			out.push(readValue(text, at));
			skip();
			if (text[at.i] === ',') at.i++;
		}
	}
	if (ch === '{') {
		at.i++;
		const out: { [key: string]: Value } = {};
		for (;;) {
			skip();
			if (text[at.i] === '}') {
				at.i++;
				return out;
			}
			const eq = text.indexOf('=', at.i);
			const key = text.slice(at.i, eq).trim();
			at.i = eq + 1;
			out[key] = readValue(text, at);
			skip();
			if (text[at.i] === ',') at.i++;
		}
	}
	const word = /^[A-Za-z0-9_.-]+/.exec(text.slice(at.i))![0];
	at.i += word.length;
	return word === 'true' ? true : word === 'false' ? false : Number(word);
}

/** The `[[component]]` tables of a `components.toml`. */
export function readComponentsToml(text: string): ComponentData[] {
	const out: ComponentData[] = [];
	const at = { i: 0 };
	const header = /^\[\[component\]\]\s*$/gm;
	const starts = [...text.matchAll(header)].map((m) => m.index! + m[0].length);
	for (const start of starts) {
		const fields: Record<string, Value> = {};
		const end = text.indexOf('\n[[', start);
		const body = text.slice(start, end < 0 ? undefined : end);
		at.i = 0;
		for (;;) {
			const line = /^[ \t]*([A-Za-z_]+)[ \t]*=/m.exec(body.slice(at.i));
			if (!line) break;
			at.i += line.index + line[0].length;
			fields[line[1]!] = readValue(body, at);
		}
		const list = <T>(key: string): T[] => (fields[key] as T[] | undefined) ?? [];
		out.push({
			id: String(fields.id),
			name: String(fields.name ?? ''),
			required: fields.required === true,
			default: fields.default !== false,
			targets: list<string>('targets'),
			files: list<FileRuleData>('files'),
			shortcut: list<ComponentData['shortcut'][number]>('shortcut'),
			file_types: list<ComponentData['file_types'][number]>('file_types'),
			url_schemes: list<string>('url_schemes'),
			path: list<string>('path'),
		});
	}
	return out;
}

// ---- fixtures

const SIZES: Record<string, number> = {
	'dist/dos-x86/FIZZ.EXE': 412_160,
	'dist/win16-x86/FIZZ.EXE': 388_096,
	'dist/windows-x86/FIZZ.EXE': 1_204_224,
	'dist/linux-x86_64/FIZZ': 2_883_584,
	'dist/levels/EP1.LVL': 96_256,
	'dist/levels/EP1.PAL': 768,
	'dist/sound/ADLIB.DRV': 14_336,
	'dist/sound/SBPRO.DRV': 18_944,
	'dist/art/FIZZ.PNG': 6_144,
};

/** What a fresh demo project has besides the usual files, and the two programs it lacks. */
const FRESH_ADDED: Record<string, number> = {
	'dist/windows-x86_64/FIZZ.EXE': 1_380_352,
	'dist/bonus/B1.LVL': 41_984,
	'dist/screensaver/FIZZ.SCR': 73_728,
};
const FRESH_LACKING = ['dist/dos-x86/FIZZ.EXE', 'dist/win16-x86/FIZZ.EXE'];

const FIZZ_ART =
	"data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E%3Crect width='32' height='32' fill='%23222244'/%3E%3Ccircle cx='16' cy='16' r='9' fill='%23a78bfa'/%3E%3Ccircle cx='13' cy='14' r='2' fill='%23fff'/%3E%3C/svg%3E";

const IMAGE_EXTENSION = /\.(png|bmp|ico|gif|jpe?g|svg)$/i;

/** A component the Tauri import made, so the screen can show the read-only state. */
const GENERATED: ComponentData = {
	id: 'tauri-shell',
	name: 'Desktop shell (from the Tauri import)',
	required: true,
	default: true,
	targets: ['windows-x86_64'],
	files: [{ from: 'dist/{target}/FIZZ.EXE', to: '{install}/FIZZ-SHELL.EXE' }],
	shortcut: [],
	file_types: [],
	url_schemes: ['fizz'],
	path: [],
};

const ALL_PLACEHOLDERS: [string, string][] = [
	['{install}', "The product's own folder"],
	['{windows}', 'The Windows folder'],
	['{system}', 'The Windows system folder'],
	['{user_data}', "The person's application data"],
	['{system_data}', 'Application data shared by every person'],
	['{start_menu}', 'The Start menu, or the Program Manager group'],
	['{desktop}', 'The desktop'],
	['{startup}', 'The Startup folder'],
	['{temp}', 'A folder for temporary files'],
];

const RETRO = ['tui-retro', 'win16'];
const WITH_SYSTEM_FOLDER = ['win16', 'win32-classic'];

/** What a placeholder is on a target, for the sample column. */
function sampleDirs(target: TargetInfo): Record<string, string> {
	if (target.id.startsWith('dos')) return { '{install}': 'C:\\FIZZ', '{temp}': 'C:\\TEMP' };
	if (target.id.startsWith('win16'))
		return {
			'{install}': 'C:\\FIZZ',
			'{windows}': 'C:\\WINDOWS',
			'{system}': 'C:\\WINDOWS\\SYSTEM',
			'{start_menu}': 'Program Manager',
			'{temp}': 'C:\\TEMP',
		};
	if (target.id.startsWith('linux'))
		return {
			'{install}': '/opt/lieutenant-fizz',
			'{user_data}': '~/.local/share',
			'{system_data}': '/var/lib',
			'{start_menu}': '~/.local/share/applications',
			'{desktop}': '~/Desktop',
			'{startup}': '~/.config/autostart',
			'{temp}': '/tmp',
		};
	return {
		'{install}': 'C:\\Program Files\\Lieutenant Fizz',
		'{windows}': 'C:\\Windows',
		'{system}': 'C:\\Windows\\System32',
		'{user_data}': 'C:\\Users\\You\\AppData\\Roaming',
		'{system_data}': 'C:\\ProgramData',
		'{start_menu}': 'C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs',
		'{desktop}': 'C:\\Users\\You\\Desktop',
		'{startup}': 'C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\Startup',
		'{temp}': 'C:\\Temp',
	};
}

const basename = (path: string) => path.split(/[\\/]/).pop() ?? path;
const dirname = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf('/') + 1));

/** What a pattern with `*` matches, as a regular expression over a path below `installer/`. */
function patternRegExp(pattern: string): RegExp {
	const body = pattern
		.split('*')
		.map((part) => part.replace(/[.+?^${}()|[\]\\]/g, '\\$&'))
		.join('[^/]*');
	return new RegExp(`^${body}$`);
}

export interface DemoAuthoringOptions {
	/** Start as a new project: the game's program for two targets is not staged, and every other file is. */
	fresh?: boolean;
	/** The project's components as `components.toml` has them. */
	componentsToml: string;
	targets(): TargetInfo[];
	/** The flow conditions and other places that name a component. */
	references(component: string): Reference[];
	/** Media entries whose `exclude` list names `component`, and the same with it taken out. */
	mediaWithExclude(component: string): string[];
}

export interface DemoAuthoring extends AuthoringApi {
	/** The components, in file order (the Overview's list reads them). */
	list(): ComponentData[];
	/** The document's text, for the history entry's before and after. */
	snapshot(): string;
	restore(text: string | undefined): void;
	/** Sets what the history records for the change a method made; set by the demo backend. */
	onEdit: (label: string, before: string) => void;
	/** Says the staged files changed (a copy ended, files were removed), as the backend's `files` change event does. */
	onFiles: (label: string) => void;
}

export function demoAuthoring(options: DemoAuthoringOptions): DemoAuthoring {
	let components: ComponentData[] = [...readComponentsToml(options.componentsToml), GENERATED];
	const files = new Map<string, number>(Object.entries(SIZES));
	if (options.fresh) {
		for (const [path, bytes] of Object.entries(FRESH_ADDED)) files.set(path, bytes);
		for (const path of FRESH_LACKING) files.delete(path);
	}
	const origins = new Map<string, string>([
		['dist/dos-x86/FIZZ.EXE', '/home/you/fizz/build/dos/FIZZ.EXE'],
		['dist/windows-x86/FIZZ.EXE', '/home/you/fizz/build/win32/FIZZ.EXE'],
	]);
	const changedOrigins = new Set<string>(['dist/windows-x86/FIZZ.EXE']);
	const jobs = new Map<string, JobProgress>();
	let jobCount = 0;

	const self: DemoAuthoring = {
		onEdit: () => undefined,
		onFiles: () => undefined,
		list: () => components,
		snapshot: () => JSON.stringify(components),
		restore: (text: string | undefined) => {
			if (text !== undefined) components = JSON.parse(text) as ComponentData[];
		},
	} as unknown as DemoAuthoring;

	const invalid = (message: string) => new StudioError('invalid_input', message);
	const generated = (id: string) => id === GENERATED.id;
	const find = (id: string): ComponentData => {
		const found = components.find((c) => c.id === id);
		if (!found) throw new StudioError('not_found', `component \`${id}\` is not in the project`);
		return found;
	};
	const writable = (id: string): ComponentData => {
		const found = find(id);
		if (generated(id))
			throw invalid(
				`\`${id}\` was made by the Tauri import and the next import replaces it; change it on the Tauri screen`,
			);
		return found;
	};
	/** Runs a change and records it as one history entry. */
	const change = <T>(label: string, action: () => T): T => {
		const before = self.snapshot();
		const result = action();
		self.onEdit(label, before);
		return result;
	};

	const targetOf = (target: string): TargetInfo => {
		const found = options.targets().find((x) => x.full_id === target || x.id === target);
		if (!found) throw new StudioError('not_found', `target \`${target}\` is not in the project`);
		return found;
	};
	const appliesTo = (c: ComponentData): TargetInfo[] =>
		options.targets().filter((x) => c.targets.length === 0 || c.targets.includes(x.id));

	/** The other targets that get the same component, which a rename of its rule reaches. */
	const sharedWith = (c: ComponentData, target: TargetInfo): string[] => [
		...new Set(
			appliesTo(c)
				.filter((x) => x.id !== target.id)
				.map((x) => x.id),
		),
	];

	const filled = (from: string, target: TargetInfo) => from.replaceAll('{target}', target.id);
	const kindOf = (from: string): SourceKind =>
		from.endsWith('/') ? 'tree' : from.includes('*') ? 'pattern' : 'file';
	const matchesOf = (from: string, target: TargetInfo): SourceMatches => {
		const pattern = filled(from, target);
		const kind = kindOf(pattern);
		const problem =
			pattern.startsWith('/') || pattern.includes('..')
				? 'a source stays below `installer/`'
				: undefined;
		const test =
			kind === 'tree'
				? (p: string) => p.startsWith(pattern)
				: kind === 'pattern'
					? (
							(re) => (p: string) =>
								re.test(p)
						)(patternRegExp(pattern))
					: (p: string) => p === pattern;
		const matches = problem
			? []
			: [...files.entries()]
					.filter(([path]) => test(path))
					.sort(([a], [b]) => a.localeCompare(b))
					.map(([path, bytes]) => ({
						path,
						relative: kind === 'tree' ? path.slice(pattern.length) : basename(path),
						bytes,
					}));
		return {
			from,
			pattern,
			target: target.full_id,
			kind,
			matches,
			bytes: matches.reduce((sum, m) => sum + m.bytes, 0),
			...(problem ? { problem } : {}),
		};
	};

	const landingOf = (c: ComponentData, target: TargetInfo): ComponentLanding => {
		const dirs = sampleDirs(target);
		const separator = target.id.startsWith('linux') ? '/' : '\\';
		const resolve = (text: string) => {
			const end = text.indexOf('}');
			if (!text.startsWith('{') || end < 0) return text;
			const dir = dirs[text.slice(0, end + 1)];
			return dir === undefined ? text : dir + text.slice(end + 1).replaceAll('/', separator);
		};
		const rows: LandingRow[] = c.files.flatMap((rule): LandingRow[] => {
			const found = matchesOf(rule.from, target);
			if (found.matches.length === 0)
				return [
					{
						component: c.id,
						rule: rule.from,
						target: target.full_id,
						source: found.pattern,
						staged: false,
						destination: rule.to,
						sample: resolve(rule.to),
						bytes: 0,
					},
				];
			return found.matches.map((m) => {
				const destination = rule.to.endsWith('/') ? `${rule.to}${m.relative}` : rule.to;
				return {
					component: c.id,
					rule: rule.from,
					target: target.full_id,
					source: m.path,
					staged: true,
					destination,
					sample: resolve(destination),
					bytes: m.bytes,
				};
			});
		});
		return {
			component: c.id,
			target: target.full_id,
			rows,
			bytes: rows.reduce((sum, r) => sum + r.bytes, 0),
			missing: rows.filter((r) => !r.staged).length,
		};
	};

	const problemsOf = (c: ComponentData): Problem[] =>
		appliesTo(c).flatMap((target) =>
			c.files
				.filter((rule) => matchesOf(rule.from, target).matches.length === 0)
				.map((rule): Problem => ({
					severity: 'error',
					scope: `component:${c.id}`,
					code: 'missing-source',
					message: `no file matches \`${filled(rule.from, target)}\` for target \`${target.full_id}\``,
					at: { component: c.id, rule: rule.from, target: target.full_id },
				})),
		);
	const viewOf = (c: ComponentData): ComponentView => ({
		component: c,
		generated: generated(c.id),
		problems: problemsOf(c),
	});
	const views = () => components.map(viewOf);

	const validate = (c: ComponentData) => {
		if (!/^[a-z0-9][a-z0-9_-]*$/.test(c.id))
			throw invalid(`\`${c.id}\` should be lower-case letters, digits, \`-\` or \`_\``);
		if (c.name.trim() === '') throw invalid('a component needs a name');
		for (const rule of c.files) {
			if (rule.from.trim() === '') throw invalid('a file needs a source');
			if (rule.to.trim() === '') throw invalid('a file needs a destination');
			if (rule.from.startsWith('/') || rule.from.includes('..'))
				throw invalid(`source \`${rule.from}\` has to stay below \`installer/\``);
		}
		for (const type of c.file_types)
			if (!/^\.[A-Za-z0-9]+$/.test(type.extension))
				throw invalid(`\`${type.extension}\` should start with a dot and hold letters or digits`);
	};

	// ---- staging

	const writeStaged = (path: string, bytes: number, origin: string) => {
		files.set(path, bytes);
		origins.set(path, origin);
		changedOrigins.delete(path);
	};
	const fakeBytes = (name: string) =>
		4096 + [...name].reduce((n, ch) => n + ch.charCodeAt(0) * 37, 0) * 11;

	const stage = (
		component: string,
		rule: number,
		target: string,
		paths: string[],
		label: string,
		mode: string,
	): StageStarted => {
		const c = writable(component);
		const info = targetOf(target);
		const current = c.files[rule];
		if (!current)
			throw new StudioError('not_found', `component \`${component}\` has no rule ${rule}`);
		if (paths.length === 0) throw invalid('nothing was picked');
		const pattern = filled(current.from, info);
		const kind = kindOf(pattern);
		const written: StagedWrite[] = [];
		const warnings: string[] = [];
		let ruleChange: StageStarted['rule_change'] = null;
		let next = c;
		if (kind === 'file') {
			const picked = basename(paths[0]!);
			const keep = mode !== 'rule_name' && picked !== basename(pattern);
			const to = keep ? `${dirname(pattern)}${picked}` : pattern;
			written.push({ path: to, bytes: fakeBytes(picked), sha256: 'demo' });
			writeStaged(to, fakeBytes(picked), paths[0]!);
			if (keep) {
				const fromAfter = `${dirname(current.from)}${picked}`;
				const oldDest = basename(pattern);
				const followed: string[] = [];
				const swap = (text: string | undefined) => {
					if (text?.endsWith(`/${oldDest}`) || text === oldDest)
						return text.replace(new RegExp(`${oldDest.replace('.', '\\.')}$`), picked);
					return text;
				};
				next = {
					...c,
					files: c.files.map((r, i) => (i === rule ? { ...r, from: fromAfter } : r)),
					shortcut: c.shortcut.map((s) => {
						const target2 = swap(s.target);
						if (target2 !== s.target) followed.push(`shortcut ${s.name}`);
						return { ...s, target: target2 ?? s.target };
					}),
					file_types: c.file_types.map((f) => {
						const open = swap(f.open_with);
						if (open !== f.open_with) followed.push(`file type ${f.extension}`);
						return open === undefined ? f : { ...f, open_with: open };
					}),
				};
				ruleChange = { from_before: current.from, from_after: fromAfter, followed };
				const shared = sharedWith(c, info);
				if (shared.length > 0)
					warnings.push(
						`the rule \`${current.from}\` of component \`${c.id}\` is shared, so renaming it to \`${picked}\` also renames it for target${shared.length === 1 ? '' : 's'} ${shared.map((x) => `\`${x}\``).join(', ')}; \`split_component_for_target\` gives \`${info.id}\` a copy of its own`,
					);
				if (
					info.renderer &&
					RETRO.includes(info.renderer) &&
					!/^[^.]{1,8}(\.[^.]{0,3})?$/.test(picked)
				)
					warnings.push(`\`${picked}\` is not an 8.3 name, and \`${info.full_id}\` needs one`);
			}
		} else if (kind === 'pattern') {
			for (const path of paths) {
				const to = `${dirname(pattern)}${basename(path)}`;
				written.push({ path: to, bytes: fakeBytes(basename(path)), sha256: 'demo' });
				writeStaged(to, fakeBytes(basename(path)), path);
			}
		} else {
			for (const name of ['DATA1.DAT', 'DATA2.DAT', 'INDEX.TXT']) {
				const to = `${pattern}${name}`;
				written.push({ path: to, bytes: fakeBytes(name), sha256: 'demo' });
				writeStaged(to, fakeBytes(name), `${paths[0]}/${name}`);
			}
		}
		if (next !== c)
			change(label, () => {
				components = components.map((x) => (x.id === c.id ? next : x));
			});
		const job = `stage-${++jobCount}`;
		const result: StageResult = { written, unchanged: [], warnings };
		jobs.set(job, {
			id: job,
			kind: 'stage',
			state: 'done',
			item: '',
			done: written.length,
			total: written.length,
			log: written.map((w) => w.path),
			result,
		});
		self.onFiles(label);
		return { job, rule_change: ruleChange, warnings };
	};

	const usersOf = (path: string): StagedUse[] =>
		components.flatMap((c) =>
			appliesTo(c).flatMap((target) =>
				c.files
					.filter((rule) => matchesOf(rule.from, target).matches.some((m) => m.path === path))
					.map((rule) => ({ component: c.id, rule: rule.from, target: target.full_id })),
			),
		);
	const stagedList = (): StagedList => {
		const list: StagedFile[] = [...files.entries()]
			.sort(([a], [b]) => a.localeCompare(b))
			.map(([path, bytes]) => {
				const users = usersOf(path);
				const origin = origins.get(path);
				return {
					path,
					absolute: `/demo/project/installer/${path}`,
					bytes,
					users,
					unused: users.length === 0,
					...(origin ? { origin } : {}),
					origin_found: origin !== undefined,
					origin_changed: changedOrigins.has(path),
				};
			});
		return {
			files: list,
			bytes: list.reduce((sum, f) => sum + f.bytes, 0),
			git_note: {
				line: 'installer/dist/',
				message:
					'`installer/dist/` is in a git checkout and is not ignored; add `installer/dist/` to `.gitignore` if it holds build output.',
			},
		};
	};

	const targetView = (x: TargetInfo): TargetView => {
		const data: TargetData = {
			id: x.id,
			renderer: x.renderer,
			...(x.theme ? { theme: x.theme } : {}),
			outputs: x.outputs,
		};
		return {
			target: data,
			full_id: x.full_id,
			components: components
				.filter((c) => appliesTo(c).some((t) => t.full_id === x.full_id))
				.map((c) => c.id),
			known: true,
			problems: [],
		};
	};

	const reportFor = (id: string, rewritten: string[], unused: string[]): RenameReport => ({
		id,
		rewritten,
		references: options.references(id),
		notes: [],
		unused_files: unused,
	});

	const api: AuthoringApi = {
		...noProduct,
		targetCatalogue: async (): Promise<TargetKind[]> => [],
		outputsFor: async (): Promise<OutputSpec[]> => [],
		listDestPlaceholders: async (target): Promise<Placeholder[]> => {
			const info = targetOf(target);
			const dirs = sampleDirs(info);
			const system = WITH_SYSTEM_FOLDER.includes(info.renderer);
			return ALL_PLACEHOLDERS.map(([name, description]) => {
				const isSystem = name === '{windows}' || name === '{system}';
				const refused = isSystem && !system;
				const missing = !isSystem && name !== '{install}' && dirs[name] === undefined;
				return {
					name,
					description,
					sample: dirs[name] ?? '',
					allowed: !refused && !missing,
					...(refused ? { code: 'system-folder-unsupported' } : {}),
					...(refused
						? {
								reason: `target \`${info.id}\` (\`${info.renderer}\`) has no Windows folder; only Windows 3.x and Windows 95 and later do`,
							}
						: missing
							? { reason: `target \`${info.id}\` has no such folder` }
							: {}),
					flat: isSystem,
				};
			});
		},
		listShortcutPlaces: async (target): Promise<ShortcutPlace[]> => {
			const info = targetOf(target);
			const retro = RETRO.includes(info.renderer);
			return [
				['start_menu', 'The Start menu (the Program Manager group on Windows 3.x)'],
				['desktop', 'The desktop'],
				['startup', 'The Startup folder, so the program starts when the person logs in'],
			].map(([name, description]) => {
				const blocked = retro && name === 'startup';
				return {
					name: name!,
					description: description!,
					allowed: !blocked,
					...(blocked
						? {
								code: 'startup-unsupported',
								reason: `target \`${info.id}\` (\`${info.renderer}\`) has no place for it; the shortcut is left out of that build`,
							}
						: {}),
					args_allowed: !retro,
				};
			});
		},
		getComponents: async () => views(),
		addComponent: async (component, label) =>
			change(label, () => {
				validate(component);
				if (components.some((c) => c.id === component.id))
					throw invalid(`a component called \`${component.id}\` already exists`);
				components = [...components, component];
				return viewOf(component);
			}),
		updateComponent: async (id, patch: ComponentPatch, label) =>
			change(label, () => {
				const before = writable(id);
				const after: ComponentData = {
					...before,
					...(patch.name !== undefined ? { name: patch.name } : {}),
					...(patch.required !== undefined ? { required: patch.required } : {}),
					...(patch.default !== undefined ? { default: patch.default } : {}),
					...(patch.targets !== undefined ? { targets: patch.targets } : {}),
					...(patch.files !== undefined ? { files: patch.files } : {}),
					...(patch.shortcut !== undefined ? { shortcut: patch.shortcut } : {}),
					...(patch.file_types !== undefined ? { file_types: patch.file_types } : {}),
					...(patch.url_schemes !== undefined ? { url_schemes: patch.url_schemes } : {}),
					...(patch.path !== undefined ? { path: patch.path } : {}),
				};
				validate(after);
				components = components.map((c) => (c.id === id ? after : c));
				return viewOf(after);
			}),
		moveComponent: async (id, index, label) =>
			change(label, () => {
				const moving = writable(id);
				const rest = components.filter((c) => c.id !== id);
				rest.splice(Math.max(0, Math.min(rest.length, index)), 0, moving);
				components = rest;
				return views();
			}),
		renameComponent: async (id, newId, label) =>
			change(label, () => {
				writable(id);
				if (!/^[a-z0-9][a-z0-9_-]*$/.test(newId))
					throw invalid(`\`${newId}\` should be lower-case letters, digits, \`-\` or \`_\``);
				if (newId !== id && components.some((c) => c.id === newId))
					throw invalid(`a component called \`${newId}\` already exists`);
				const rewritten = options.mediaWithExclude(id).map((m) => `medium ${m}`);
				const report = reportFor(newId, rewritten, []);
				report.references = options.references(id);
				components = components.map((c) => (c.id === id ? { ...c, id: newId } : c));
				return report;
			}),
		splitComponentForTarget: async (id, target, label) =>
			change(label, () => {
				const original = writable(id);
				const info = targetOf(target);
				if (!appliesTo(original).some((x) => x.id === info.id))
					throw invalid(`\`${id}\` does not apply to target \`${info.id}\``);
				const rest = [
					...new Set(
						appliesTo(original)
							.filter((x) => x.id !== info.id)
							.map((x) => x.id),
					),
				];
				if (rest.length === 0)
					throw invalid(
						`\`${id}\` applies only to target \`${info.id}\`, so there is nothing to split`,
					);
				const taken = (name: string) => components.some((c) => c.id === name);
				let newId = `${id}-${info.id}`;
				for (let n = 2; taken(newId); n++) newId = `${id}-${info.id}-${n}`;
				const copy: ComponentData = {
					...original,
					id: newId,
					name: `${original.name} (${info.id})`,
					targets: [info.id],
				};
				const at = components.findIndex((c) => c.id === id);
				components = components.flatMap((c, i) =>
					i === at ? [{ ...original, targets: rest }, copy] : [c],
				);
				return viewOf(copy);
			}),
		removeComponent: async (id, label) =>
			change(label, () => {
				writable(id);
				const before = stagedList().files.filter((f) => f.users.every((u) => u.component === id));
				const report = reportFor(
					id,
					options.mediaWithExclude(id).map((m) => `medium ${m}`),
					before.filter((f) => f.users.length > 0).map((f) => f.path),
				);
				components = components.filter((c) => c.id !== id);
				return report;
			}),
		getTargets: async () => options.targets().map(targetView),
		addTarget: async () => {
			throw invalid('the demo edits components only');
		},
		updateTarget: async () => {
			throw invalid('the demo edits components only');
		},
		moveTarget: async () => {
			throw invalid('the demo edits components only');
		},
		renameTarget: async () => {
			throw invalid('the demo edits components only');
		},
		removeTarget: async () => {
			throw invalid('the demo edits components only');
		},
		setTargetComponents: async () => {
			throw invalid('the demo edits components only');
		},
		listRuntimeOptions: async () => [],
		getTargetRuntime: async (target): Promise<TargetRuntime> => {
			const info = targetOf(target);
			return {
				target: info.full_id,
				option: null,
				renderer: info.renderer,
				theme: info.theme ?? null,
				fields: [],
				fallback: null,
				choices: [],
				matrix: [],
				fallback_candidates: [],
				can_add_classic_fallback: false,
				problems: [],
			};
		},
		setTargetRuntime: async () => {
			throw invalid('the demo edits components only');
		},
		setTargetRuntimeField: async () => {
			throw invalid('the demo edits components only');
		},
		checkRuntimeField: async (): Promise<FieldCheck> => ({ ok: true, refusal: null, warnings: [] }),
		setTargetFallback: async () => {
			throw invalid('the demo edits components only');
		},
		addClassicFallback: async () => {
			throw invalid('the demo edits components only');
		},
		matchSources: async (from, target) => matchesOf(from, targetOf(target)),
		expandComponent: async (component, target) => landingOf(find(component), targetOf(target)),
		expandTarget: async (target): Promise<TargetLanding> => {
			const info = targetOf(target);
			const rows = components
				.filter((c) => appliesTo(c).includes(info))
				.flatMap((c) => landingOf(c, info).rows);
			const roots = new Map<string, { files: number; bytes: number }>();
			for (const row of rows) {
				const root = /^\{[a-z_]+\}/.exec(row.destination)?.[0] ?? '';
				const entry = roots.get(root) ?? { files: 0, bytes: 0 };
				entry.files++;
				entry.bytes += row.bytes;
				roots.set(root, entry);
			}
			return {
				target: info.full_id,
				rows,
				roots: [...roots].map(([root, v]) => ({ root, ...v })),
				bytes: rows.reduce((sum, r) => sum + r.bytes, 0),
				staged: rows.filter((r) => r.staged).length,
				missing: rows.filter((r) => !r.staged).length,
				media: [],
			};
		},
		listUnstaged: async (): Promise<UnstagedRow[]> =>
			components.flatMap((c) =>
				appliesTo(c).flatMap((target) =>
					c.files.flatMap((rule, index) => {
						const found = matchesOf(rule.from, target);
						if (found.matches.length > 0) return [];
						const pick: PickKind =
							found.kind === 'tree' ? 'folder' : found.kind === 'pattern' ? 'files' : 'file';
						return [
							{
								component: c.id,
								component_name: c.name,
								rule: index,
								from: rule.from,
								source: found.pattern,
								target: target.full_id,
								pick,
								retro: RETRO.includes(target.renderer),
								shared_with:
									found.kind === 'file' && !(rule.from.split('/').pop() ?? '').includes('{target}')
										? sharedWith(c, target)
										: [],
							},
						];
					}),
				),
			),
		stageFiles: async (component, rule, target, paths, label, mode, _replace) =>
			stage(component, rule, target, paths, label, mode ?? 'keep_name'),
		stageStatus: async (job) => {
			const found = jobs.get(job);
			if (!found) throw new StudioError('not_found', `job \`${job}\``);
			return found;
		},
		stageCancel: async () => false,
		listStaged: async () => stagedList(),
		unstageFiles: async (paths, force): Promise<UnstageResult> => {
			const removed: string[] = [];
			const kept: string[] = [];
			for (const path of paths) {
				if (!files.has(path)) continue;
				if (usersOf(path).length > 0 && !force) kept.push(path);
				else {
					files.delete(path);
					origins.delete(path);
					removed.push(path);
				}
			}
			if (removed.length > 0) self.onFiles('Removed staged files');
			return { removed, kept };
		},
		refreshStaged: async (paths) => {
			const job = `refresh-${++jobCount}`;
			const targets = paths ?? [...files.keys()];
			for (const path of targets) changedOrigins.delete(path);
			jobs.set(job, {
				id: job,
				kind: 'refresh',
				state: 'done',
				item: '',
				done: targets.length,
				total: targets.length,
				log: [],
				result: { written: [], unchanged: targets, warnings: [] } satisfies StageResult,
			});
			self.onFiles('Refreshed staged files');
			return { job, rule_change: null, warnings: [] };
		},
		grantStagedAsset: async (path) => {
			if (!files.has(path)) throw new StudioError('not_found', `staged file \`${path}\``);
			return `/demo/project/installer/${path}`;
		},
		stagedAssetUrl: (absolute) => (IMAGE_EXTENSION.test(absolute) ? FIZZ_ART : absolute),
		pickStageFiles: async (kind, _startIn, source) => {
			const build = '/home/you/fizz/build';
			const name = basename(source ?? '') || 'FIZZ.EXE';
			if (kind === 'folder') return [`${build}/data`];
			if (kind === 'file') return [`${build}/${name}`];
			// Several files that fit the pattern: `*.DRV` gets two drivers, `FIZZ*` gets the program and its data.
			if (name.startsWith('*.')) return ['ONE', 'TWO'].map((n) => `${build}/${n}${name.slice(1)}`);
			const prefix = name.replace(/\*.*$/, '');
			return prefix === ''
				? ['ONE.DAT', 'TWO.DAT'].map((n) => `${build}/${n}`)
				: [`${build}/${prefix}.EXE`, `${build}/${prefix}.DAT`];
		},
		onFilesDropped: async () => () => undefined,
	};
	return Object.assign(self, api);
}
