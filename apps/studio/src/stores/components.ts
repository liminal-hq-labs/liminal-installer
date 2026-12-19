// The components store: the project's components as the backend reports them, the one picked, what its files match and the staged files.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createStore, type StoreApi } from 'zustand/vanilla';
import { t } from '../i18n/messages';
import { errorMessage, type Api } from '../lib/api';
import type {
	ComponentData,
	ComponentLanding,
	ComponentPatch,
	ComponentView,
	JobProgress,
	Placeholder,
	RenameReport,
	ShortcutPlace,
	SourceMatches,
	StageResult,
	StagedList,
	TargetView,
	UnstageResult,
} from '../lib/types';

/** What the screen shows of a copy that is running or has just finished. */
export interface StageProgress {
	job: string;
	running: boolean;
	done: number;
	total: number | null;
	item: string;
	/** The rule edit that went with it, such as the `from` that followed a different file name. */
	change: string | null;
	warnings: string[];
	error: string | null;
	written: number;
}

/** What a rename or remove left to look at. */
export interface Notice {
	kind: 'rename' | 'remove';
	/** The id the component had. */
	was: string;
	report: RenameReport;
}

export interface ComponentsState {
	items: ComponentView[];
	/** The project's targets, for Applies to and Show matches for. */
	targets: TargetView[];
	selected: string | null;
	/** The target (`os-arch:renderer`) the matches and What lands where are for. */
	matchTarget: string;
	/** The folders a destination may start with on the chosen target. */
	placeholders: Placeholder[];
	places: ShortcutPlace[];
	/** What each of the picked component's rules matches for the chosen target, by the rule's `from`. */
	matches: Record<string, SourceMatches>;
	/** For a rule with `{target}`: what it matches on each target the component applies to, by `from`. */
	perTarget: Record<string, SourceMatches[]>;
	/** Where each component's files land on the chosen target (the components that apply to it), by id. */
	landings: Record<string, ComponentLanding>;
	staged: StagedList | null;
	stage: StageProgress | null;
	notice: Notice | null;
	loaded: boolean;
	loading: boolean;
	busy: boolean;
	error: string | null;
	/** Counts changes, so a thumbnail replaced under the same name is loaded again. */
	revision: number;
}

export const initialComponentsState: ComponentsState = {
	items: [],
	targets: [],
	selected: null,
	matchTarget: '',
	placeholders: [],
	places: [],
	matches: {},
	perTarget: {},
	landings: {},
	staged: null,
	stage: null,
	notice: null,
	loaded: false,
	loading: false,
	busy: false,
	error: null,
	revision: 0,
};

export type ComponentsStore = StoreApi<ComponentsState>;

export interface Components {
	readonly store: ComponentsStore;
	load(): Promise<void>;
	/** Reads again when read before, as a change from elsewhere (an undo) needs. */
	refresh(): Promise<void>;
	select(id: string): Promise<void>;
	setMatchTarget(target: string): Promise<void>;
	/** Adds a component with a fresh id and a placeholder name, and picks it. True when it worked. */
	add(): Promise<boolean>;
	/** Changes the fields `patch` names; `label` names the history entry. True when it worked. */
	patch(id: string, patch: ComponentPatch, label: string): Promise<boolean>;
	move(id: string, to: number): Promise<boolean>;
	rename(id: string, newId: string): Promise<boolean>;
	/** Gives `target` a copy of component `id` that applies to it alone, and picks the copy. True when it worked. */
	splitForTarget(id: string, target: string): Promise<boolean>;
	/** Removes a component; the caller has asked the person. */
	remove(id: string): Promise<boolean>;
	/** Copies the picked files into the project for a rule, and waits for the copy. */
	stageFiles(rule: number, paths: string[]): Promise<StageResult | null>;
	/** Copies the staged files again from where they came from. */
	refreshStaged(paths?: string[]): Promise<boolean>;
	/** Removes staged files; the caller has asked the person. Answers what was removed and what was kept. */
	unstage(paths: string[]): Promise<UnstageResult | null>;
	dismissNotice(): void;
	/** The address a staged bitmap loads from, after the backend lets that file through. */
	thumbnail(path: string): Promise<string | null>;
	/** Stops polling and forgets everything, as closing the project or opening another does. */
	clear(): void;
}

const POLL_MS = 150;

export function createComponents(api: Api): Components {
	const store = createStore<ComponentsState>(() => ({ ...initialComponentsState }));
	let generation = 0;
	let disposed = 0;
	const timers = new Set<ReturnType<typeof setTimeout>>();
	/** A rename in flight: a read that still asks for the old id finds the new one. */
	let renamed: { from: string; to: string } | null = null;
	const placeholdersByTarget = new Map<string, Placeholder[]>();
	const placesByTarget = new Map<string, ShortcutPlace[]>();

	const wait = (ms: number) =>
		new Promise<void>((resolve) => {
			const timer = setTimeout(() => {
				timers.delete(timer);
				resolve();
			}, ms);
			timers.add(timer);
		});

	const get = () => store.getState();
	const picked = (state = get()): ComponentView | undefined =>
		state.items.find((c) => c.component.id === state.selected);

	/** The id a new component starts with: `component`, then `component-2` and on. */
	const freshId = (items: ComponentView[]): string => {
		const taken = new Set(items.map((c) => c.component.id));
		if (!taken.has('component')) return 'component';
		for (let n = 2; ; n++) if (!taken.has(`component-${n}`)) return `component-${n}`;
	};

	/** The targets a component applies to, as full ids. */
	const appliesTo = (c: ComponentData, targets: TargetView[]): TargetView[] =>
		targets.filter((x) => c.targets.length === 0 || c.targets.includes(x.target.id));

	/** The target to show matches for: `wanted` when the component gets it, else the first it gets (the backend says which). */
	const targetFor = (id: string | null, targets: TargetView[], wanted: string): string => {
		const gets = targets.filter((x) => id !== null && x.components.includes(id));
		const pool = gets.length > 0 ? gets : targets;
		return pool.some((x) => x.full_id === wanted) ? wanted : (pool[0]?.full_id ?? '');
	};

	/** Reads what the picked component's files need: the target's folders, each rule's matches and what lands where. */
	async function readDetail(mine: number): Promise<void> {
		const state = get();
		const view = picked(state);
		const target = state.matchTarget;
		if (!view || !target) {
			if (mine === generation)
				store.setState({ matches: {}, perTarget: {}, landings: {}, placeholders: [], places: [] });
			return;
		}
		const c = view.component;
		const [placeholders, places] = await Promise.all([
			placeholdersByTarget.get(target) ??
				api.listDestPlaceholders(target).then((v) => (placeholdersByTarget.set(target, v), v)),
			placesByTarget.get(target) ??
				api.listShortcutPlaces(target).then((v) => (placesByTarget.set(target, v), v)),
		]);
		const forTarget = await Promise.all(c.files.map((rule) => api.matchSources(rule.from, target)));
		const perTarget: Record<string, SourceMatches[]> = {};
		await Promise.all(
			c.files
				.filter((rule) => rule.from.includes('{target}'))
				.map(async (rule) => {
					perTarget[rule.from] = await Promise.all(
						appliesTo(c, state.targets).map((x) => api.matchSources(rule.from, x.full_id)),
					);
				}),
		);
		const landed = await Promise.all(
			state.items
				.filter((x) => appliesTo(x.component, state.targets).some((y) => y.full_id === target))
				.map(
					async (x) => [x.component.id, await api.expandComponent(x.component.id, target)] as const,
				),
		);
		if (mine !== generation) return;
		store.setState({
			placeholders,
			places,
			matches: Object.fromEntries(forTarget.map((m, i) => [c.files[i]!.from, m])),
			perTarget,
			landings: Object.fromEntries(landed),
		});
	}

	async function readAll(wanted: string | null, wantedTarget: string): Promise<void> {
		const mine = ++generation;
		placeholdersByTarget.clear();
		placesByTarget.clear();
		const [items, targets, staged] = await Promise.all([
			api.getComponents(),
			api.getTargets(),
			api.listStaged(),
		]);
		const wantedNow = renamed && wanted === renamed.from ? renamed.to : wanted;
		const selected = items.some((c) => c.component.id === wantedNow)
			? wantedNow
			: (items[0]?.component.id ?? null);
		const matchTarget = targetFor(selected, targets, wantedTarget);
		if (mine !== generation) return;
		store.setState((s) => ({
			items,
			targets,
			staged,
			selected,
			matchTarget,
			loaded: true,
			loading: false,
			error: null,
			revision: s.revision + 1,
		}));
		await readDetail(mine);
	}

	async function load(): Promise<void> {
		store.setState({ loading: true });
		try {
			await readAll(get().selected, get().matchTarget);
		} catch (e) {
			store.setState({ loading: false, error: errorMessage(e) });
		}
	}

	/** Runs a change, then reads everything again so the screen shows what the backend now has. */
	async function change<T>(
		action: () => Promise<T>,
		then: (result: T) => { selected?: string | null; notice?: Notice | null } = () => ({}),
	): Promise<T | null> {
		store.setState({ busy: true, error: null });
		try {
			const result = await action();
			const next = then(result);
			await readAll(
				next.selected === undefined ? get().selected : next.selected,
				get().matchTarget,
			);
			store.setState({
				busy: false,
				...(next.notice !== undefined ? { notice: next.notice } : {}),
			});
			return result;
		} catch (e) {
			store.setState({ busy: false, error: errorMessage(e) });
			return null;
		}
	}

	const stageProgress = (job: JobProgress, base: Partial<StageProgress>): StageProgress => ({
		job: job.id,
		running: job.state === 'running',
		done: job.done,
		total: job.total ?? null,
		item: job.item,
		change: null,
		warnings: [],
		error: job.state === 'failed' ? (job.error ?? t('components.stage.failed')) : null,
		written: 0,
		...base,
	});

	/** Polls a copy until it ends, showing its progress; cancelled when the store is cleared. */
	async function follow(job: string, base: Partial<StageProgress>): Promise<JobProgress | null> {
		const epoch = disposed;
		for (;;) {
			const status = await api.stageStatus(job);
			if (epoch !== disposed) return null;
			const written = (status.result as StageResult | undefined)?.written.length ?? 0;
			store.setState({ stage: stageProgress(status, { ...base, written }) });
			if (status.state !== 'running') return status;
			await wait(POLL_MS);
			if (epoch !== disposed) return null;
		}
	}

	return {
		store,
		load,
		async refresh() {
			if (!get().loaded) return;
			try {
				await readAll(get().selected, get().matchTarget);
			} catch (e) {
				store.setState({ error: errorMessage(e) });
			}
		},
		async select(id) {
			if (id === get().selected) return;
			store.setState({
				selected: id,
				notice: null,
				error: null,
				matchTarget: targetFor(id, get().targets, get().matchTarget),
			});
			const mine = ++generation;
			try {
				await readDetail(mine);
			} catch (e) {
				store.setState({ error: errorMessage(e) });
			}
		},
		async setMatchTarget(target) {
			store.setState({ matchTarget: target });
			const mine = ++generation;
			try {
				await readDetail(mine);
			} catch (e) {
				store.setState({ error: errorMessage(e) });
			}
		},
		async add() {
			const id = freshId(get().items);
			const data: ComponentData = {
				id,
				name: t('components.newName'),
				required: false,
				default: true,
				targets: [],
				files: [],
				shortcut: [],
				file_types: [],
				url_schemes: [],
				path: [],
			};
			const added = await change(
				() => api.addComponent(data, t('history.componentAdd', { name: data.name })),
				() => ({ selected: id, notice: null }),
			);
			return added !== null;
		},
		async patch(id, patch, label) {
			return (await change(() => api.updateComponent(id, patch, label))) !== null;
		},
		async move(id, to) {
			const name = get().items.find((c) => c.component.id === id)?.component.name ?? id;
			return (
				(await change(() => api.moveComponent(id, to, t('history.componentMove', { name })))) !==
				null
			);
		},
		async rename(id, newId) {
			renamed = { from: id, to: newId };
			const done = await change(
				() => api.renameComponent(id, newId, t('history.componentRename', { id, new: newId })),
				(report) => ({
					selected: newId,
					notice:
						report.references.length > 0 || report.rewritten.length > 0
							? { kind: 'rename', was: id, report }
							: null,
				}),
			);
			renamed = null;
			return done !== null;
		},
		async splitForTarget(id, target) {
			const name = get().items.find((c) => c.component.id === id)?.component.name ?? id;
			return (
				(await change(
					() =>
						api.splitComponentForTarget(id, target, t('history.componentSplit', { name, target })),
					(copy) => ({ selected: copy.component.id, notice: null }),
				)) !== null
			);
		},
		async remove(id) {
			const name = get().items.find((c) => c.component.id === id)?.component.name ?? id;
			return (
				(await change(
					() => api.removeComponent(id, t('history.componentRemove', { name })),
					(report) => ({
						selected: null,
						notice: { kind: 'remove', was: id, report },
					}),
				)) !== null
			);
		},
		async stageFiles(rule, paths) {
			const view = picked();
			const { matchTarget } = get();
			if (!view || !matchTarget) return null;
			store.setState({ busy: true, error: null, stage: null });
			try {
				const label = t('history.componentStage', { name: view.component.name });
				const started = await api.stageFiles(view.component.id, rule, matchTarget, paths, label);
				const change = started.rule_change
					? t('components.stage.ruleChanged', {
							before: started.rule_change.from_before,
							after: started.rule_change.from_after,
						})
					: null;
				const finished = await follow(started.job, { change, warnings: started.warnings });
				await readAll(get().selected, get().matchTarget);
				store.setState({ busy: false });
				return finished && finished.state === 'done'
					? ((finished.result as StageResult | undefined) ?? null)
					: null;
			} catch (e) {
				store.setState({ busy: false, error: errorMessage(e) });
				return null;
			}
		},
		async refreshStaged(paths) {
			store.setState({ busy: true, error: null, stage: null });
			try {
				const started = await api.refreshStaged(paths);
				await follow(started.job, { warnings: started.warnings });
				await readAll(get().selected, get().matchTarget);
				store.setState({ busy: false });
				return true;
			} catch (e) {
				store.setState({ busy: false, error: errorMessage(e) });
				return false;
			}
		},
		async unstage(paths) {
			return change(() => api.unstageFiles(paths));
		},
		dismissNotice: () => store.setState({ notice: null }),
		async thumbnail(path) {
			try {
				return api.stagedAssetUrl(await api.grantStagedAsset(path));
			} catch {
				return null;
			}
		},
		clear() {
			generation++;
			disposed++;
			for (const timer of timers) clearTimeout(timer);
			timers.clear();
			placeholdersByTarget.clear();
			placesByTarget.clear();
			store.setState({ ...initialComponentsState });
		},
	};
}
