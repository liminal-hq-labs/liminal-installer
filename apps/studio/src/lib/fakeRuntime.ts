// A stand-in for the runtime commands: the browser demo draws the Runtime screen from it, and the screen's tests drive it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// Only the browser demo and the tests use this. The desktop shell asks `li-studio`, which reads `li-build`'s
// `runtime_options()` and `runtime_matrix()`; every rule here is a small copy of those, so the screen can be seen and
// tried in a browser and so a test can check that the screen words what it is told. The option table is the Rust one's
// (`crates/li-build/src/runtime.rs`), and its codes, answers and refusals follow `runtime_edit.rs`.

import { StudioError } from './api';
import type { AuthoringApi } from './authoringApi';
import type {
	FieldCheck,
	FieldSpec,
	FieldValue,
	OsRow,
	OsRowId,
	Outcome,
	RuntimeChoice,
	RuntimeOption,
	RuntimeRefusal,
	TargetInfo,
	TargetPatch,
	TargetRuntime,
	TargetView,
} from './types';

const KB = 1024;
const MB = 1_000_000;

const choice = (key: string, choices: string[], fallback: string): FieldSpec => ({
	key,
	kind: 'choice',
	choices,
	default: fallback,
});
const flag = (key: string, fallback: boolean): FieldSpec => ({
	key,
	kind: 'bool',
	choices: [],
	default: String(fallback),
});
const win32Fields = (): FieldSpec[] => [
	choice('win32.look', ['auto', 'classic', 'modern'], 'classic'),
	choice('win32.accent', ['system', 'theme'], 'system'),
];
const windowFields = (webview2: boolean): FieldSpec[] => [
	choice('window.titlebar', ['native', 'custom'], 'native'),
	choice('window.backdrop', ['mica', 'acrylic', 'none'], 'mica'),
	...(webview2 ? [flag('window.solid_when_unfocused', true)] : []),
	choice('window.accent', ['system', 'theme'], 'system'),
	...(webview2
		? [
				choice(
					'window.webview2',
					['fallback', 'bootstrap', 'require'],
					'fallback when a fallback is set, else bootstrap',
				),
			]
		: []),
];

const unknownSize = (source: string) => ({
	bytes: null,
	files: null,
	compressed_bytes: null,
	kind: 'unknown' as const,
	source,
});
const estimate = (
	bytes: number,
	files: number | null,
	compressed: number | null,
	source: string,
) => ({
	bytes,
	files,
	compressed_bytes: compressed,
	kind: 'estimate' as const,
	source,
});

const WIN95 = { name: 'windows95', build: null, x64_only: false } as const;
const WIN10 = { name: 'windows10', build: 17763, x64_only: true } as const;

/** The options, as `runtime_options()` lists them, in the order a person is shown them. */
export const FAKE_OPTIONS: readonly RuntimeOption[] = [
	{
		id: 'dos-text',
		renderer: 'tui-retro',
		look: null,
		status: 'ready',
		target_ids: ['dos-x86'],
		size: unknownSize('the runtime file the build finds'),
		needs: [],
		notes: ['size-measured-at-build'],
		reach: { name: 'dos', build: null, x64_only: false },
		below_reach: 'not-applicable',
		preview: 'dos-text',
		fields: [],
	},
	{
		id: 'win16',
		renderer: 'win16',
		look: null,
		status: 'ready',
		target_ids: ['win16-x86'],
		size: unknownSize('the runtime file the build finds'),
		needs: [],
		notes: ['size-measured-at-build'],
		reach: { name: 'windows31', build: null, x64_only: false },
		below_reach: 'not-applicable',
		preview: 'win31',
		fields: [],
	},
	{
		id: 'win32-classic',
		renderer: 'win32-classic',
		look: 'classic',
		status: 'ready',
		target_ids: ['windows-x86', 'windows-x86_64'],
		size: estimate(
			218 * KB,
			null,
			82 * KB,
			'the stamped SETUP.EXE, 82 KB deflated, plus SETUP.LPK',
		),
		needs: [],
		notes: [],
		reach: WIN95,
		below_reach: 'not-applicable',
		preview: 'win95',
		fields: win32Fields(),
	},
	{
		id: 'win32-modern',
		renderer: 'win32-classic',
		look: 'auto',
		status: 'ready',
		target_ids: ['windows-x86', 'windows-x86_64'],
		size: estimate(221 * KB, null, null, 'the Win32 look spike: the classic runtime plus 3 KB'),
		needs: [],
		notes: ['older-windows-keeps-classic'],
		reach: WIN95,
		below_reach: 'classic-look',
		preview: 'win32-modern',
		fields: win32Fields(),
	},
	{
		id: 'web-native',
		renderer: 'web',
		look: null,
		status: 'ready',
		target_ids: ['windows-x86_64'],
		size: estimate(14_100_000, 1, null, 'the web runner of the native-fit spike'),
		needs: ['webview2'],
		notes: [],
		reach: WIN10,
		below_reach: 'fallback-or-message',
		preview: 'native-fit',
		fields: windowFields(true),
	},
	{
		id: 'winui3',
		renderer: 'winui3',
		look: null,
		status: 'experimental',
		target_ids: ['windows-x86_64'],
		size: estimate(68 * MB, 240, 26 * MB, 'the WinUI 3 spike: 68 MB in 240 files, 26 MB zipped'),
		needs: [],
		notes: ['ships-windows-app-sdk', 'runtime-may-outweigh-product'],
		reach: WIN10,
		below_reach: 'fallback-or-message',
		preview: 'winui-approximate',
		fields: windowFields(false),
	},
	{
		id: 'lintel',
		renderer: 'canvas',
		look: null,
		status: 'experimental',
		target_ids: ['windows-x86_64', 'linux-x86_64'],
		size: estimate(
			12_500_000,
			1,
			null,
			"the Lintel spike's CPU build, 7.8 MB, plus the engine as `li_setup.dll` measures it, 4.6 MB",
		),
		needs: [],
		notes: ['draws-own-title-bar', 'no-backdrop'],
		reach: WIN10,
		below_reach: 'fallback-or-message',
		preview: 'lintel-frame',
		fields: [choice('window.accent', ['system', 'theme'], 'system')],
	},
];

/** The Lintel option as a Linux target sees it, as `lintel_on_linux` states it: no Windows facts carry over. */
const lintelOnLinux = (option: RuntimeOption): RuntimeOption => ({
	...option,
	size: unknownSize('the Linux runner is not built yet'),
	notes: ['linux-window-not-built', 'draws-own-title-bar'],
	reach: { name: 'linux', build: null, x64_only: true },
	below_reach: 'not-applicable',
});

/** The options a target id may choose, with the facts that hold on its system (`options_for_target_id`). */
const optionsFor = (id: string): RuntimeOption[] =>
	FAKE_OPTIONS.filter((o) => o.target_ids.includes(id)).map((o) =>
		o.id === 'lintel' && id === 'linux-x86_64' ? lintelOnLinux(o) : o,
	);

const ROWS: readonly OsRowId[] = [
	'windows9x',
	'nt4-and2000',
	'xp',
	'vista-to81',
	'windows10-before1809',
	'windows10-from1809',
	'windows11',
	'windows10-and11-x86',
	'windows11-arm64',
];

/** What the fake keeps for a target beyond what the target list carries: the tables the Rust model writes. */
interface Written {
	look?: string;
	win32Accent?: string;
	window: Record<string, string>;
	fallback?: string;
}

/** What the fake needs from the demo's targets and themes. */
export interface FakeRuntimeHost {
	targets(): TargetInfo[];
	themes(): { id: string; renderers: string[] }[];
	defaultTheme(): string | null;
	outputsFor(id: string, renderer: string): Promise<{ name: string }[]>;
	addTarget: AuthoringApi['addTarget'];
	updateTarget(target: string, patch: TargetPatch, label: string): Promise<TargetView>;
}

type RuntimeCalls = Pick<
	AuthoringApi,
	| 'listRuntimeOptions'
	| 'getTargetRuntime'
	| 'setTargetRuntime'
	| 'setTargetRuntimeField'
	| 'checkRuntimeField'
	| 'setTargetFallback'
	| 'addClassicFallback'
>;

const refusal = (code: string, message: string): RuntimeRefusal => ({ code, message });
const refuse = (code: string, message: string) =>
	new StudioError('invalid_input', `${code}: ${message}`);
const names = (items: string[]) =>
	items.length === 0 ? 'none' : items.map((i) => `\`${i}\``).join(', ');
const fullOf = (t: Pick<TargetInfo, 'id' | 'renderer'>) => `${t.id}:${t.renderer}`;
const isWindowed = (renderer: string) =>
	renderer === 'web' || renderer === 'winui3' || renderer === 'canvas';
/** A modern window on Windows, which the classic Windows target can stand in for. */
const takesClassic = (t: Pick<TargetInfo, 'id' | 'renderer'>) =>
	isWindowed(t.renderer) && /^windows-/.test(t.id);

export function fakeRuntime(host: FakeRuntimeHost): RuntimeCalls {
	const written = new Map<string, Written>();
	const own = (full: string): Written => {
		let w = written.get(full);
		if (!w) written.set(full, (w = { window: {} }));
		return w;
	};
	const info = (target: string): TargetInfo => {
		const found = host.targets().find((x) => x.full_id === target || x.id === target);
		if (!found) throw new StudioError('not_found', `target \`${target}\` is not in the project`);
		return found;
	};
	const optionId = (t: TargetInfo, w: Written): string | null => {
		switch (t.renderer) {
			case 'tui-retro':
				return 'dos-text';
			case 'win16':
				return 'win16';
			case 'win32-classic':
				return (w.look ?? 'classic') === 'classic' ? 'win32-classic' : 'win32-modern';
			case 'web':
				return 'web-native';
			case 'winui3':
				return 'winui3';
			case 'canvas':
				return t.id === 'windows-x86_64' || t.id === 'linux-x86_64' ? 'lintel' : null;
			default:
				return null;
		}
	};
	const optionOf = (id: string | null) => FAKE_OPTIONS.find((o) => o.id === id) ?? null;
	const themeIn = (t: TargetInfo) => t.theme ?? host.defaultTheme();
	// Mirrors `li_build::runtime::theme_supports_renderer`: listed, or a renderer that reads any theme (D252).
	const themeSupports = (listed: string[], renderer: string) =>
		listed.includes(renderer) || renderer === 'winui3';
	const themesFor = (renderer: string) =>
		host
			.themes()
			.filter((x) => themeSupports(x.renderers, renderer))
			.map((x) => x.id);
	const themeDraws = (theme: string | null, renderer: string) => {
		const found = host.themes().find((x) => x.id === theme);
		return found ? themeSupports(found.renderers, renderer) : true;
	};

	const refusalFor = (t: TargetInfo, option: RuntimeOption): RuntimeRefusal | null => {
		if (option.status === 'placeholder')
			return refusal(
				'runtime-placeholder',
				`\`${option.id}\` is a placeholder: nothing builds it yet`,
			);
		if (option.renderer !== t.renderer && !themeDraws(themeIn(t), option.renderer))
			return refusal(
				'theme-cannot-draw',
				`theme \`${themeIn(t) ?? ''}\` does not list renderer \`${option.renderer}\`; the themes that do are ${names(themesFor(option.renderer))}`,
			);
		return null;
	};

	const fieldValue = (w: Written, spec: FieldSpec): FieldValue => {
		const [table, key] = spec.key.split('.') as [string, string];
		const given =
			spec.key === 'win32.look'
				? w.look
				: spec.key === 'win32.accent'
					? w.win32Accent
					: table === 'window'
						? w.window[key]
						: undefined;
		const fallback =
			spec.key === 'window.webview2' ? (w.fallback ? 'fallback' : 'bootstrap') : spec.default;
		return { key: spec.key, value: given ?? fallback, written: given !== undefined };
	};

	const matrix = (t: TargetInfo, w: Written): OsRow[] => {
		if (!/^windows-/.test(t.id)) return [];
		const runs = fullOf(t);
		const look = w.look ?? 'classic';
		const row = (id: OsRowId, outcome: Outcome, certainty: OsRow['certainty']): OsRow => ({
			id,
			outcome,
			runs,
			certainty,
		});
		if (t.renderer === 'win32-classic')
			return ROWS.map((id) => {
				if (look === 'classic')
					return row(
						id,
						'classic-look',
						id === 'windows11'
							? 'verified'
							: id === 'windows9x' ||
								  id === 'nt4-and2000' ||
								  id === 'windows10-and11-x86' ||
								  id === 'windows11-arm64'
								? 'not-verified'
								: 'by-reading',
					);
				if (id === 'windows9x' || id === 'nt4-and2000')
					return row(id, 'classic-look', 'not-verified');
				if (look === 'auto' && (id === 'xp' || id === 'vista-to81'))
					return row(id, 'themed-controls-classic-layout', 'by-reading');
				if (
					id === 'windows10-and11-x86' ||
					id === 'windows11-arm64' ||
					id === 'windows10-before1809' ||
					id === 'windows10-from1809'
				)
					return row(id, 'modern-look', 'not-verified');
				return row(id, 'modern-look', 'by-reading');
			});
		if (t.renderer === 'web' || t.renderer === 'winui3' || t.renderer === 'canvas') {
			const window: Outcome =
				t.renderer === 'web'
					? 'web-window'
					: t.renderer === 'winui3'
						? 'winui-window'
						: 'canvas-window';
			return ROWS.map((id): OsRow => {
				if (id === 'windows10-from1809') return row(id, window, 'not-verified');
				// No Lintel window has been run through a build on any Windows.
				if (id === 'windows11')
					return row(id, window, window === 'canvas-window' ? 'not-verified' : 'verified');
				if (id === 'windows11-arm64') return row(id, window, 'not-verified');
				return w.fallback
					? { id, outcome: 'runs-fallback', runs: w.fallback, certainty: 'not-verified' }
					: { id, outcome: 'message', runs: null, certainty: 'not-verified' };
			});
		}
		return [];
	};

	const classicTheme = () => {
		const themes = themesFor('win32-classic');
		return themes.find((x) => x.includes('classic')) ?? themes[0] ?? null;
	};

	const view = (target: string): TargetRuntime => {
		const t = info(target);
		const w = own(t.full_id);
		const id = optionId(t, w);
		const option = optionsFor(t.id).find((o) => o.id === id) ?? optionOf(id);
		const candidates = takesClassic(t)
			? host
					.targets()
					.filter(
						(x) =>
							x.full_id !== t.full_id && x.renderer === 'win32-classic' && /^windows-/.test(x.id),
					)
					.map((x) => x.full_id)
			: [];
		const problems: TargetRuntime['problems'] = [];
		if (t.renderer === 'winui3')
			problems.push({
				severity: 'warning',
				scope: `target:${t.full_id}`,
				message: `target \`${t.full_id}\`: the WinUI 3 runtime (about 68 MB) is larger than this product's files`,
				code: 'runtime-outweighs-product',
			});
		return {
			target: t.full_id,
			option: id,
			renderer: t.renderer,
			theme: themeIn(t),
			fields: (option?.fields ?? []).map((spec) => fieldValue(w, spec)),
			fallback: w.fallback ?? null,
			choices: optionsFor(t.id).map((o): RuntimeChoice => ({
				option: o,
				selected: o.id === id,
				refusal: o.id === id ? null : refusalFor(t, o),
				themes: themesFor(o.renderer),
			})),
			matrix: matrix(t, w),
			fallback_candidates: candidates,
			can_add_classic_fallback: takesClassic(t) && !w.fallback && classicTheme() !== null,
			problems,
		};
	};

	const checkField = (t: TargetInfo, key: string, value: string): FieldCheck => {
		const w = own(t.full_id);
		const option = optionOf(optionId(t, w));
		const no = (r: RuntimeRefusal): FieldCheck => ({ ok: false, refusal: r, warnings: [] });
		if (!option)
			return no(refusal('field-unused', `the \`${t.renderer}\` renderer has no runtime option`));
		const spec = option.fields.find((f) => f.key === key);
		if (!spec)
			return no(
				refusal(
					'field-unused',
					`the \`${option.id}\` option does not read \`${key}\`; it reads ${names(option.fields.map((f) => f.key))}`,
				),
			);
		if (value !== '') {
			if (spec.kind === 'choice' && !spec.choices.includes(value))
				return no(
					refusal(
						'value-invalid',
						`\`${value}\` is not a value of \`${key}\`; the values are ${names(spec.choices)}`,
					),
				);
			if (spec.kind === 'bool' && value !== 'true' && value !== 'false')
				return no(
					refusal(
						'value-invalid',
						`\`${value}\` is not a value of \`${key}\`; it is \`true\` or \`false\``,
					),
				);
		}
		const warnings: RuntimeRefusal[] = [];
		if (key === 'window.webview2' && value === 'fallback' && !w.fallback)
			warnings.push(
				refusal(
					'webview2-no-fallback',
					'this target runs its fallback when WebView2 is missing, but names no fallback',
				),
			);
		return { ok: true, refusal: null, warnings };
	};

	/** Moves what a target has written when its renderer changes: the tables the new one does not read go. */
	const carry = (from: string, to: string, option: RuntimeOption) => {
		const old = written.get(from);
		written.delete(from);
		const next: Written = { window: {} };
		if (old?.fallback) next.fallback = old.fallback;
		if (option.renderer === 'win32-classic') next.look = option.look ?? 'classic';
		if (old && option.renderer === 'win32-classic' && old.win32Accent)
			next.win32Accent = old.win32Accent;
		if (old && isWindowed(option.renderer)) next.window = { ...old.window };
		written.set(to, next);
	};

	return {
		listRuntimeOptions: async (target) => view(target).choices,
		getTargetRuntime: async (target) => view(target),
		setTargetRuntime: async (target, option, label, theme, outputs) => {
			const before = info(target);
			const chosen = FAKE_OPTIONS.find((o) => o.id === option);
			if (!chosen)
				throw refuse(
					'unknown-option',
					`\`${option}\` is not a runtime option; the options are ${names(FAKE_OPTIONS.map((o) => o.id))}`,
				);
			if (!chosen.target_ids.includes(before.id))
				throw refuse(
					'option-not-for-target',
					`\`${option}\` cannot be chosen for a \`${before.id}\` target`,
				);
			if (chosen.status === 'placeholder')
				throw refuse(
					'runtime-placeholder',
					`\`${option}\` is a placeholder: nothing builds it yet`,
				);
			if (theme && !host.themes().some((x) => x.id === theme))
				throw refuse('unknown-theme', `theme \`${theme}\` is not in this project`);
			const after = { ...before, renderer: chosen.renderer };
			if (chosen.renderer !== before.renderer) {
				const inForce = theme ?? themeIn(before);
				if (!themeDraws(inForce, chosen.renderer))
					throw refuse(
						'theme-cannot-draw',
						`theme \`${inForce ?? ''}\` does not list renderer \`${chosen.renderer}\`; choose one of ${names(themesFor(chosen.renderer))} as the target's theme`,
					);
				if (host.targets().some((x) => x.full_id === fullOf(after)))
					throw refuse('target-exists', `the project already has a target \`${fullOf(after)}\``);
				const user = host
					.targets()
					.find((x) => written.get(x.full_id)?.fallback === before.full_id);
				if (user)
					throw refuse(
						'fallback-in-use',
						`target \`${user.full_id}\` names this target as its fallback; change that first`,
					);
				const wanted = outputs ?? before.outputs;
				const builds = (await host.outputsFor(before.id, chosen.renderer)).map((o) => o.name);
				const unbuilt = wanted.filter((o) => !builds.includes(o));
				if (unbuilt.length > 0)
					throw refuse(
						'outputs-not-built',
						`a \`${chosen.renderer}\` target does not build ${names(unbuilt)}; the outputs it builds are ${names(builds)}`,
					);
				await host.updateTarget(
					before.full_id,
					{
						renderer: chosen.renderer,
						...(theme ? { theme } : {}),
						...(outputs ? { outputs } : {}),
					},
					label,
				);
				// The fallbacks that name the old id are kept by name in Rust; the fake has refused that case above.
				carry(before.full_id, fullOf(after), chosen);
			} else {
				const w = own(before.full_id);
				if (chosen.renderer === 'win32-classic') w.look = chosen.look ?? 'classic';
				if (theme) await host.updateTarget(before.full_id, { theme }, label);
			}
			return view(fullOf(after));
		},
		setTargetRuntimeField: async (target, key, value) => {
			const t = info(target);
			const checked = checkField(t, key, value);
			if (checked.refusal) throw refuse(checked.refusal.code, checked.refusal.message);
			const w = own(t.full_id);
			const sub = key.split('.')[1]!;
			if (key === 'win32.look') {
				if (value === '') delete w.look;
				else w.look = value;
			} else if (key === 'win32.accent') {
				if (value === '') delete w.win32Accent;
				else w.win32Accent = value;
			} else if (value === '') delete w.window[sub];
			else w.window[sub] = value;
			return view(t.full_id);
		},
		checkRuntimeField: async (target, key, value) => checkField(info(target), key, value),
		setTargetFallback: async (target, fallback) => {
			const t = info(target);
			const w = own(t.full_id);
			if (!fallback) delete w.fallback;
			else {
				if (!view(t.full_id).fallback_candidates.includes(fallback))
					throw refuse(
						'fallback-missing',
						`target \`${t.full_id}\` names a fallback \`${fallback}\` that does not qualify`,
					);
				w.fallback = fallback;
			}
			return view(t.full_id);
		},
		addClassicFallback: async (target, label) => {
			const t = info(target);
			if (!isWindowed(t.renderer))
				throw refuse(
					'fallback-needs-window',
					`only a \`web\`, \`winui3\` or \`canvas\` target has a fallback; this one is \`${t.renderer}\``,
				);
			if (!takesClassic(t))
				throw refuse(
					'fallback-family',
					`the classic Windows setup cannot be the fallback of a \`${t.id}\` target`,
				);
			const w = own(t.full_id);
			if (w.fallback)
				throw refuse(
					'fallback-already-set',
					`target \`${t.full_id}\` already falls back to \`${w.fallback}\``,
				);
			const classic = 'windows-x86:win32-classic';
			if (!host.targets().some((x) => x.full_id === classic)) {
				const theme = classicTheme();
				if (!theme)
					throw refuse(
						'no-classic-theme',
						'no theme in this project lists the `win32-classic` renderer',
					);
				await host.addTarget(
					{ id: 'windows-x86', renderer: 'win32-classic', theme, outputs: ['zip'] },
					label,
				);
			}
			w.fallback = classic;
			return view(t.full_id);
		},
	};
}
