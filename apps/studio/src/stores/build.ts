// The Build panel's store: what a build needs, the build as it moves, and the ways to start and stop one.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The backend owns every rule (D157, D170): this store asks for a plan, starts a job, follows it by the
// `studio://job` event with polling as a fallback, and keeps what the person typed (a version) until it is sent.

import { createStore, type StoreApi } from 'zustand/vanilla';
import { errorMessage, type Api } from '../lib/api';
import type { BuildPlan, BuildStatus, RuntimeKind } from '../lib/types';

/** What the panel waits on before it starts a build. `target` is null for Build all. */
export interface PendingBuild {
	target: string | null;
	plan: BuildPlan;
}

export interface BuildState {
	/** Whether the panel is showing. */
	open: boolean;
	/** The plan is being read. */
	planning: boolean;
	/** The target a plan is being read for, or null for Build all, while `planning` or `pending`. */
	asking: { target: string | null } | null;
	/** A build that cannot start yet: its plan with what is missing. */
	pending: PendingBuild | null;
	/** The build on show: running, or the last to finish. */
	status: BuildStatus | null;
	/** This session's builds, newest first; the Targets table reads the last result of each target from it. */
	recent: BuildStatus[];
	/** The version the person typed, and whether to keep it as the project's. */
	version: string;
	saveVersion: boolean;
	/** The last thing that went wrong in the panel itself (a failed call), not in a build. */
	error: string | null;
	/** A runtime the person chose that the backend refused, with its reason, by kind. */
	runtimeError: { kind: RuntimeKind; message: string } | null;
	/** Whether Cancel was pressed and the job has not yet stopped. */
	cancelling: boolean;
	/** Set when a finished build's folder could not be shown. */
	revealError: string | null;
}

export const initialBuildState: BuildState = {
	open: false,
	planning: false,
	asking: null,
	pending: null,
	status: null,
	recent: [],
	version: '',
	saveVersion: false,
	error: null,
	runtimeError: null,
	cancelling: false,
	revealError: null,
};

export type BuildStore = StoreApi<BuildState>;

export interface Builds {
	readonly store: BuildStore;
	/** Follows the backend's job event and reads the session's builds. Call once. */
	init(): Promise<void>;
	/** Opens the panel for one target (a full `os-arch:renderer` id), or for all with null and the first target to read the plan from. */
	request(target: string | null, planTarget?: string): Promise<void>;
	setVersion(version: string): void;
	setSaveVersion(save: boolean): void;
	/** Starts the pending build with the version typed. */
	confirmVersion(): Promise<void>;
	/** Names a file for a runtime and reads the plan again; builds when nothing else is missing. */
	chooseRuntime(kind: RuntimeKind): Promise<void>;
	cancel(): Promise<void>;
	/** Shows the panel on the build that is on show, as the status bar's indicator asks. */
	show(): void;
	close(): void;
	/** Shows a file a build wrote, or its folder, in the file manager. */
	reveal(path: string): Promise<void>;
	/** Stops following and forgets everything, as closing the project does. */
	clear(): void;
	dispose(): void;
}

/** Whether a build still has work to do. */
export const isRunning = (status: BuildStatus | null) =>
	status !== null && (status.state === 'running' || status.state === 'pending');

/** How often a running build is asked about when no event arrives. */
export const POLL_MS = 1000;

export function createBuilds(api: Api): Builds {
	const store = createStore<BuildState>(() => ({ ...initialBuildState }));
	let timer: ReturnType<typeof setTimeout> | null = null;
	let off: (() => void) | null = null;
	let followed: string | null = null;
	let disposed = false;
	let revealed = new Set<string>();

	const set = (patch: Partial<BuildState>) => store.setState(patch);

	function stopPolling() {
		if (timer !== null) clearTimeout(timer);
		timer = null;
	}

	function remember(status: BuildStatus) {
		const recent = store.getState().recent;
		const at = recent.findIndex((b) => b.job === status.job);
		const next = at < 0 ? [status, ...recent] : recent.map((b, i) => (i === at ? status : b));
		set({ recent: next });
	}

	/** Takes a status from an event, a poll or a call: shows it when it is the build on show. */
	function receive(status: BuildStatus) {
		if (disposed) return;
		remember(status);
		const shown = store.getState().status;
		if (shown === null || shown.job === status.job || followed === status.job) set({ status });
		if (!isRunning(status)) {
			if (followed === status.job) followed = null;
			stopPolling();
			set({ cancelling: false });
			finished(status);
		}
	}

	async function reveal(path: string): Promise<void> {
		try {
			await api.revealBuildOutput(path);
			set({ revealError: null });
		} catch (e) {
			set({ revealError: errorMessage(e) });
		}
	}

	function finished(status: BuildStatus) {
		if (revealed.has(status.job)) return;
		revealed.add(status.job);
		// A build that wrote something shows its folder, as the person expects when a build ends.
		const done = [...status.results].reverse().find((r) => r.state === 'done' && r.report);
		if (status.state === 'done' && done?.report) void reveal(done.report.out_dir);
	}

	function poll(job: string) {
		stopPolling();
		timer = setTimeout(async () => {
			timer = null;
			if (disposed || followed !== job) return;
			try {
				receive(await api.buildStatus(job));
			} catch (e) {
				set({ error: errorMessage(e) });
				return;
			}
			if (followed === job) poll(job);
		}, POLL_MS);
	}

	function follow(status: BuildStatus) {
		followed = isRunning(status) ? status.job : null;
		set({ status, cancelling: false, pending: null, asking: null, planning: false, open: true });
		remember(status);
		if (isRunning(status)) poll(status.job);
		else {
			stopPolling();
			finished(status);
		}
	}

	async function start(pending: PendingBuild): Promise<void> {
		const { version, saveVersion } = store.getState();
		const typed = pending.plan.needs_version ? version.trim() : '';
		const options = {
			...(typed ? { version: typed } : {}),
			...(typed && saveVersion ? { saveVersion: true } : {}),
		};
		try {
			const status =
				pending.target === null
					? await api.buildAll(options)
					: await api.buildTarget(pending.target, options);
			follow(status);
		} catch (e) {
			set({ error: errorMessage(e), planning: false });
		}
	}

	/** Whether a plan says go: no errors to fix, no missing runtime, a version known. */
	function ready(plan: BuildPlan, all: boolean): boolean {
		if (plan.needs_version) return false;
		if (all) return true;
		return plan.blocking.length === 0 && plan.runtimes.every((r) => !r.required || r.found);
	}

	async function ask(target: string | null, planTarget: string): Promise<void> {
		set({
			open: true,
			planning: true,
			asking: { target },
			pending: null,
			error: null,
			runtimeError: null,
			revealError: null,
		});
		try {
			const plan = await api.getBuildPlan(planTarget);
			if (disposed) return;
			const pending = { target, plan };
			if (ready(plan, target === null)) {
				await start(pending);
			} else {
				set({ pending, planning: false, status: null });
			}
		} catch (e) {
			if (!disposed) set({ planning: false, error: errorMessage(e) });
		}
	}

	return {
		store,
		async init() {
			off = await api.onJob((status) => receive(status));
			try {
				const recent = await api.listBuilds();
				if (disposed) return;
				set({ recent });
				const running = recent.find(isRunning);
				if (running) {
					followed = running.job;
					set({ status: running });
					poll(running.job);
				}
			} catch {
				// A backend without builds answers nothing; the panel stays empty.
			}
		},
		request: (target, planTarget) => ask(target, planTarget ?? target ?? ''),
		setVersion: (version) => set({ version }),
		setSaveVersion: (saveVersion) => set({ saveVersion }),
		async confirmVersion() {
			const { pending, version } = store.getState();
			if (!pending || !version.trim()) return;
			await start(pending);
		},
		async chooseRuntime(kind) {
			const { pending } = store.getState();
			if (!pending) return;
			try {
				const current = pending.plan.runtimes.find((r) => r.kind === kind);
				const picked = await api.pickRuntime(kind, current?.configured ?? current?.path);
				if (!picked || disposed) return;
				await api.setBuildRuntime(kind, picked);
				set({ runtimeError: null });
				await ask(pending.target, pending.plan.target);
			} catch (e) {
				set({ runtimeError: { kind, message: errorMessage(e) } });
			}
		},
		async cancel() {
			const shown = store.getState().status;
			if (!shown || !isRunning(shown)) return;
			set({ cancelling: true });
			try {
				receive(await api.buildCancel(shown.job));
			} catch (e) {
				set({ cancelling: false, error: errorMessage(e) });
			}
		},
		show: () => set({ open: true }),
		close: () => set({ open: false }),
		reveal,
		clear() {
			stopPolling();
			followed = null;
			revealed = new Set();
			store.setState({ ...initialBuildState });
		},
		dispose() {
			disposed = true;
			stopPolling();
			off?.();
			off = null;
		},
	};
}
