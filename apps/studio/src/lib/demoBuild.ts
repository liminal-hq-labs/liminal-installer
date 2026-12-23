// The browser demo's stand-in for target editing and builds: generated data of the shapes Rust sends.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Nothing here builds. A job steps through the stages on a timer so the Build panel can be looked at; its files and
// hashes are made up, and the rules it shows (what is refused, which runtime is missing) are fixtures, not the backend's.

import { StudioError, type BuildApi } from './api';
import type { AuthoringApi } from './authoringApi';
import type {
	Artefact,
	BuildCause,
	BuildPlan,
	BuildState,
	BuildStatus,
	OutputSpec,
	Phase,
	RenameReport,
	RuntimeKind,
	RuntimeStatus,
	TargetData,
	TargetKind,
	TargetLanding,
	TargetPatch,
	TargetView,
} from './types';

/** The catalogue the demo offers: the ids a project may declare, with the renderers that suit each. */
const CATALOGUE: TargetKind[] = [
	{ id: 'dos-x86', family: 'dos', renderers: ['tui-retro'], verified: true, note: null },
	{ id: 'win16-x86', family: 'win16', renderers: ['win16'], verified: true, note: null },
	{
		id: 'windows-x86',
		family: 'windows',
		renderers: ['win32-classic'],
		verified: true,
		note: null,
	},
	{
		id: 'windows-x86_64',
		family: 'windows',
		renderers: ['win32-classic', 'web'],
		verified: true,
		note: null,
	},
	{ id: 'linux-x86_64', family: 'linux', renderers: ['tui', 'web'], verified: true, note: null },
	{
		id: 'macos-aarch64',
		family: 'macos',
		renderers: ['web'],
		verified: false,
		note: 'Writes what it can and says what is left to do.',
	},
];

const output = (
	name: string,
	description: string,
	tools: { name: string; present: boolean }[] = [],
	built = true,
): OutputSpec => ({ name, description, tools, built });

/** What a build of `id` can write, by family. */
function outputsOf(id: string): OutputSpec[] {
	if (id.startsWith('dos') || id.startsWith('win16')) {
		return [
			output('floppy-1440', 'A 1.44 MB floppy image.'),
			output('zip', 'The files in a zip archive.'),
		];
	}
	if (id.startsWith('windows')) {
		return [
			output('floppy-1440', 'A 1.44 MB floppy image.'),
			output('zip', 'The files in a zip archive.'),
			output('setup-exe', 'One SETUP.EXE with the files inside.'),
			output('msix', 'An MSIX package.', [{ name: 'makeappx', present: false }], false),
			output('web', 'A bundle for a web page.'),
		];
	}
	if (id.startsWith('linux')) {
		return [
			output('run', 'A self-extracting .run file.'),
			output('deb', 'A Debian package.', [{ name: 'dpkg-deb', present: true }]),
			output('rpm', 'An RPM package.', [{ name: 'rpmbuild', present: false }]),
		];
	}
	return [output('web', 'A bundle for a web page.')];
}

export interface DemoTargetsInit {
	targets: TargetData[];
	/** The components, each with the target ids it names (empty for every target). */
	components: { id: string; targets: string[] }[];
}

/** The demo's editable targets: the rows of `installer.toml` and the components' `targets` lists. */
export interface DemoTargets extends Pick<
	AuthoringApi,
	| 'targetCatalogue'
	| 'outputsFor'
	| 'getTargets'
	| 'addTarget'
	| 'updateTarget'
	| 'moveTarget'
	| 'renameTarget'
	| 'removeTarget'
	| 'setTargetComponents'
	| 'expandTarget'
> {
	views(): TargetView[];
	/** The target ids a component names, empty for every target. */
	componentTargets(component: string): string[];
	/** The whole state as text, for the demo's undo history. */
	snapshot(): string;
	restore(text: string | undefined): void;
}

const fullId = (target: TargetData) => `${target.id}:${target.renderer}`;

export function demoTargets(
	init: DemoTargetsInit,
	changed: (label: string, snapshotBefore: string) => void,
): DemoTargets {
	let rows: TargetData[] = init.targets.map((x) => ({ ...x, outputs: [...x.outputs] }));
	let lists = new Map(init.components.map((c) => [c.id, [...c.targets]]));
	const known = (id: string) => CATALOGUE.some((c) => c.id === id);
	const view = (target: TargetData): TargetView => ({
		target,
		full_id: fullId(target),
		components: [...lists]
			.filter(([, on]) => on.length === 0 || on.includes(target.id))
			.map(([id]) => id),
		known: known(target.id),
		problems: [],
	});
	const find = (full: string) => {
		const at = rows.findIndex((x) => fullId(x) === full);
		if (at < 0) throw new StudioError('not_found', `target \`${full}\``);
		return at;
	};
	const snapshot = () => JSON.stringify({ rows, lists: [...lists] });
	/** Runs one edit as one undo entry. */
	const edit = async <T>(label: string, work: () => T): Promise<T> => {
		const before = snapshot();
		const result = work();
		changed(label, before);
		return result;
	};
	const none: RenameReport = { id: '', rewritten: [], references: [], notes: [], unused_files: [] };
	return {
		views: () => rows.map(view),
		componentTargets: (component) => lists.get(component) ?? [],
		snapshot,
		restore: (text) => {
			if (!text) return;
			const state = JSON.parse(text) as { rows: TargetData[]; lists: [string, string[]][] };
			rows = state.rows;
			lists = new Map(state.lists);
		},
		targetCatalogue: async () => CATALOGUE,
		outputsFor: async (target) => outputsOf(target),
		getTargets: async () => rows.map(view),
		addTarget: (target, label) =>
			edit(label, () => {
				if (rows.some((x) => fullId(x) === fullId(target))) {
					throw new StudioError('invalid_input', `the project already has \`${fullId(target)}\``);
				}
				rows = [...rows, { ...target }];
				return view(rows[rows.length - 1]!);
			}),
		updateTarget: (target, patch: TargetPatch, label) =>
			edit(label, () => {
				const at = find(target);
				const old = rows[at]!;
				const next: TargetData = { ...old, outputs: patch.outputs ?? old.outputs };
				if (patch.renderer !== undefined) next.renderer = patch.renderer;
				if (patch.theme !== undefined) {
					if (patch.theme === '') delete next.theme;
					else next.theme = patch.theme;
				}
				rows = rows.map((x, i) => (i === at ? next : x));
				return view(next);
			}),
		moveTarget: (target, index, label) =>
			edit(label, () => {
				const at = find(target);
				const next = [...rows];
				const [moved] = next.splice(at, 1);
				next.splice(index, 0, moved!);
				rows = next;
				return rows.map(view);
			}),
		renameTarget: (target, newId, label) =>
			edit(label, () => {
				const at = find(target);
				const old = rows[at]!;
				for (const [id, on] of lists)
					lists.set(
						id,
						on.map((x) => (x === old.id ? newId : x)),
					);
				rows = rows.map((x, i) => (i === at ? { ...x, id: newId } : x));
				return { ...none, id: newId };
			}),
		removeTarget: (target, label) =>
			edit(label, () => {
				const at = find(target);
				rows = rows.filter((_, i) => i !== at);
				return { ...none, id: target };
			}),
		setTargetComponents: (target, components, label) =>
			edit(label, () => {
				const at = find(target);
				const id = rows[at]!.id;
				for (const [component, on] of lists) {
					const wants = components.includes(component);
					const explicit = on.length === 0 ? [...new Set(rows.map((x) => x.id))] : on;
					const next = wants ? [...new Set([...explicit, id])] : explicit.filter((x) => x !== id);
					const every = new Set(rows.map((x) => x.id));
					lists.set(
						component,
						next.length === every.size && [...every].every((x) => next.includes(x)) ? [] : next,
					);
				}
				return view(rows[at]!);
			}),
		expandTarget: async (target): Promise<TargetLanding> => {
			const v = view(rows[find(target)]!);
			const files = v.components.length * 3;
			return {
				target,
				rows: Array.from({ length: files }, (_, i) => ({
					component: v.components[i % Math.max(v.components.length, 1)] ?? '',
					rule: 'dist/*',
					target,
					source: `dist/FILE${i}.DAT`,
					staged: i % 7 !== 6,
					destination: `{install}/FILE${i}.DAT`,
					sample: `C:\\FIZZ\\FILE${i}.DAT`,
					bytes: 24_000 + i * 1_500,
				})),
				roots: [],
				bytes: files * 40_000,
				staged: files - Math.floor(files / 7),
				missing: Math.floor(files / 7),
				media: [],
			};
		},
	};
}

// ---- builds -----------------------------------------------------------------------------------------------------

const STAGES: readonly Phase[] = ['check', 'compile', 'pack', 'runtime', 'write', 'package'];
/** Ticks a stage takes, and the length of one in milliseconds. */
const TICKS = 3;
const TICK_MS = 500;

/** A fixed-looking SHA-256 for a made-up file. */
function fakeSha(seed: string): string {
	let hash = 2166136261;
	let out = '';
	for (let round = 0; round < 8; round++) {
		for (const ch of `${seed}${round}`) hash = Math.imul(hash ^ ch.charCodeAt(0), 16777619) >>> 0;
		out += hash.toString(16).padStart(8, '0');
	}
	return out;
}

const RUNTIME_LABEL: Record<RuntimeKind, string> = {
	dos: 'DOS runtime (SETUP.EXE)',
	win32: 'Windows 95 runtime (SETUP.EXE)',
	win16: 'Windows 3.1 runtime (SETUP.EXE)',
	'web-runner': 'Web runner',
	engine: 'liminal-engine',
	'winui-shell': 'WinUI 3 shell',
	'canvas-runner': 'Lintel runner',
	'canvas-host-runner': 'Lintel runner for previews',
};

/** The runtime a renderer carries. */
const RUNTIME_OF: Record<string, RuntimeKind | undefined> = {
	'tui-retro': 'dos',
	win16: 'win16',
	'win32-classic': 'win32',
	web: 'web-runner',
	winui3: 'winui-shell',
};

export function demoBuilds(views: () => TargetView[], root: string): BuildApi {
	const found = new Map<RuntimeKind, string>([
		['dos', '/opt/liminal/runtimes/dos/SETUP.EXE'],
		['win16', '/opt/liminal/runtimes/win16/SETUP.EXE'],
	]);
	let version: string | null = null;
	let counter = 0;
	let builds: BuildStatus[] = [];
	const listeners = new Set<(status: BuildStatus) => void>();
	const timers = new Map<string, ReturnType<typeof setTimeout>>();

	const runtimeStatus = (kind: RuntimeKind, required: boolean): RuntimeStatus => {
		const path = found.get(kind);
		return {
			kind,
			label: RUNTIME_LABEL[kind],
			required,
			found: path !== undefined,
			...(path ? { configured: path, path, source: 'named', build_id: fakeSha(path) } : {}),
			...(!path
				? {
						message: `No ${RUNTIME_LABEL[kind]} was found. Name one in Preferences, set its environment variable, or build it in a checkout.`,
					}
				: {}),
		};
	};

	/** The errors the demo says refuse a target: one target is missing two staged files. */
	const blockingOf = (full: string): BuildCause[] =>
		full.startsWith('win16-x86')
			? [
					{
						kind: 'missing_source',
						code: 'missing-source',
						message: 'Component `savegames`: `dist/FIZZ16.EXE` matches no file for win16-x86.',
						at: { component: 'savegames', rule: 'dist/FIZZ16.EXE', target: full },
					},
					{
						kind: 'check_error',
						code: 'missing-source',
						message: 'Component `screensaver`: `dist/FIZZSAVE.SCR` matches no file for win16-x86.',
						at: { component: 'screensaver', rule: 'dist/FIZZSAVE.SCR', target: full },
					},
				]
			: [];

	const planOf = (full: string): BuildPlan => {
		const view = views().find((v) => v.full_id === full);
		const kind = RUNTIME_OF[view?.target.renderer ?? ''];
		return {
			target: full,
			...(version ? { version } : {}),
			version_source: version ? 'literal' : 'git-tag',
			needs_version: version === null,
			out_dir: `${root}/build/${view?.target.id ?? full}`,
			outputs: view?.target.outputs ?? [],
			runtimes: kind ? [runtimeStatus(kind, kind !== 'web-runner' && kind !== 'winui-shell')] : [],
			blocking: blockingOf(full),
		};
	};

	const publish = (status: BuildStatus) => {
		builds = [status, ...builds.filter((b) => b.job !== status.job)];
		listeners.forEach((l) => l(status));
	};

	const artefactsOf = (full: string): Artefact[] => {
		const view = views().find((v) => v.full_id === full);
		const id = view?.target.id ?? full;
		const names = view?.target.outputs.length ? view.target.outputs : ['floppy-1440'];
		return names.map((kind, i) => {
			const file =
				kind === 'floppy-1440' ? 'FIZZ.IMG' : kind === 'zip' ? 'FIZZ.ZIP' : `fizz-${kind}.bin`;
			const path = `${root}/build/${id}/${file}`;
			return kind === 'msix'
				? { kind, note: 'wrote the MSIX inputs; run `makeappx pack …` to finish' }
				: {
						kind,
						path,
						bytes: BigInt(1_338_000 - i * 211_000) as unknown as bigint,
						sha256: fakeSha(path),
					};
		});
	};

	/** What a target's job ends as in the demo, with its causes. */
	function outcomeOf(full: string): { state: BuildState; causes: BuildCause[]; message?: string } {
		const view = views().find((v) => v.full_id === full);
		const blocking = blockingOf(full);
		if (blocking.length > 0) {
			return {
				state: 'refused',
				causes: blocking,
				message: `Not building ${full}: ${blocking.length} errors to fix first`,
			};
		}
		const kind = RUNTIME_OF[view?.target.renderer ?? ''];
		if (kind && kind !== 'web-runner' && kind !== 'winui-shell' && !found.has(kind)) {
			return {
				state: 'failed',
				causes: [
					{
						kind: 'runtime_missing',
						message: `No ${RUNTIME_LABEL[kind]} was found.`,
						at: { target: full },
					},
				],
				message: `${full} was not built: a runtime is missing`,
			};
		}
		if (view?.target.id.startsWith('linux')) {
			return {
				state: 'failed',
				causes: [
					{
						kind: 'tool_missing',
						message: '`makeself` is not on PATH, so the .run was not written.',
						at: { target: full, output: 'run' },
					},
				],
				message: `${full} failed: makeself is not installed`,
			};
		}
		return { state: 'done', causes: [] };
	}

	/** Starts a job over `targets`, stepping it on a timer. */
	function start(all: boolean, targets: string[]): BuildStatus {
		const job = `job-${++counter}`;
		const status: BuildStatus = {
			job,
			kind: all ? 'build_all' : 'build',
			version: version ?? '0.0.0',
			state: 'running',
			current: targets[0] ?? '',
			phase: 'check',
			item: '',
			done: 0,
			total: 1_338_000,
			log: [],
			results: [],
		};
		let which = 0;
		let tick = 0;
		const log = (line: string) => {
			status.log = [...status.log, line].slice(-40);
		};
		const step = () => {
			timers.delete(job);
			if (status.state !== 'running') return;
			const full = targets[which]!;
			const outcome = outcomeOf(full);
			const stage = Math.floor(tick / TICKS);
			if (
				outcome.state === 'refused' ||
				stage >= STAGES.length ||
				(outcome.state === 'failed' && stage >= 3)
			) {
				const view = views().find((v) => v.full_id === full);
				status.results = [
					...status.results,
					{
						target: full,
						state: outcome.state,
						causes: outcome.causes,
						...(outcome.message ? { message: outcome.message } : {}),
						...(outcome.state === 'done'
							? {
									report: {
										target: full,
										version: status.version,
										out_dir: `${root}/build/${view?.target.id ?? full}`,
										artefacts: artefactsOf(full),
										warnings:
											view?.target.renderer === 'web'
												? ['The web runner was not found; the bundle holds a placeholder.']
												: [],
										diagnostics: [],
									},
								}
							: {}),
					},
				];
				log(`${full}: ${outcome.state}`);
				which += 1;
				tick = 0;
				if (which >= targets.length) {
					const built = status.results.filter((r) => r.state === 'done').length;
					status.state = all ? (built > 0 ? 'done' : 'failed') : (outcome.state as BuildState);
					delete status.current;
					delete status.phase;
					status.item = '';
					if (all) {
						const refused = status.results.filter((r) => r.state === 'refused').length;
						const failed = status.results.filter((r) => r.state === 'failed').length;
						status.message = `Built ${built} of ${targets.length} targets: ${refused} not started, ${failed} failed.`;
					} else if (outcome.message) status.message = outcome.message;
					else status.message = `Built ${full}.`;
					publish({ ...status });
					return;
				}
				status.current = targets[which]!;
			} else {
				status.phase = STAGES[stage]!;
				const within = (tick % TICKS) / TICKS;
				status.item =
					status.phase === 'write' ? 'FIZZ.IMG' : status.phase === 'runtime' ? 'SETUP.EXE' : '';
				status.done = Math.round(1_338_000 * ((stage + within) / STAGES.length));
				log(`${full}: ${status.phase} (${(tick % TICKS) + 1}/${TICKS})`);
				tick += 1;
			}
			publish({ ...status, log: [...status.log], results: [...status.results] });
			timers.set(job, setTimeout(step, TICK_MS));
		};
		builds = [{ ...status }, ...builds];
		timers.set(job, setTimeout(step, TICK_MS));
		return { ...status };
	}

	const find = (job: string) => {
		const b = builds.find((x) => x.job === job);
		if (!b) throw new StudioError('not_found', `build \`${job}\``);
		return b;
	};

	return {
		getBuildPlan: async (target) => planOf(target),
		buildTarget: async (target, options) => {
			if (version === null) {
				if (!options?.version) {
					throw new StudioError(
						'invalid_input',
						'the version comes from a git tag, but none was found: enter a version to build with',
					);
				}
				if (options.saveVersion) version = options.version;
			}
			const blocking = blockingOf(target);
			if (blocking.length > 0) {
				const refused: BuildStatus = {
					job: `job-${++counter}`,
					kind: 'build',
					version: options?.version ?? version ?? '0.0.0',
					state: 'refused',
					item: '',
					done: 0,
					log: [],
					results: [
						{
							target,
							state: 'refused',
							causes: blocking,
							message: `Not building ${target}: ${blocking.length} errors to fix first`,
						},
					],
					message: `Not building ${target}: ${blocking.length} errors to fix first`,
				};
				builds = [refused, ...builds];
				return refused;
			}
			return start(false, [target]);
		},
		buildAll: async (options) => {
			if (version === null) {
				if (!options?.version) {
					throw new StudioError('invalid_input', 'enter a version to build with');
				}
				if (options.saveVersion) version = options.version;
			}
			return start(
				true,
				views().map((v) => v.full_id),
			);
		},
		buildStatus: async (job) => find(job),
		buildCancel: async (job) => {
			const b = find(job);
			const timer = timers.get(job);
			if (timer) clearTimeout(timer);
			timers.delete(job);
			const cancelled: BuildStatus = { ...b, state: 'cancelled', message: 'Cancelled.' };
			delete cancelled.phase;
			delete cancelled.current;
			publish(cancelled);
			return cancelled;
		},
		listBuilds: async () => builds,
		getBuildRuntimes: async () =>
			(Object.keys(RUNTIME_LABEL) as RuntimeKind[]).map((k) => runtimeStatus(k, false)),
		setBuildRuntime: async (runtime, path) => {
			if (path) found.set(runtime, path);
			else found.delete(runtime);
			return (Object.keys(RUNTIME_LABEL) as RuntimeKind[]).map((k) => runtimeStatus(k, false));
		},
		onJob: async (handler) => {
			listeners.add(handler);
			return () => listeners.delete(handler);
		},
		// The demo's file picker hands out a made-up file; the real one asks the system.
		pickRuntime: async (runtime) => `/home/you/runtimes/${runtime}/SETUP.EXE`,
		// There is no file manager in a browser: the demo takes the request and shows nothing.
		revealBuildOutput: async () => undefined,
	} as BuildApi;
}
