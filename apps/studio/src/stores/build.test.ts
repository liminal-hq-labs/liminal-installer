// Tests the build store on its own: what it asks the backend, how it follows a job and when it stops.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Api } from '../lib/api';
import type { BuildPlan, BuildStatus } from '../lib/types';
import { POLL_MS, createBuilds } from './build';

afterEach(() => {
	vi.useRealTimers();
});

const status = (over: Partial<BuildStatus> = {}): BuildStatus => ({
	job: 'job-1',
	kind: 'build',
	version: '1.0.0',
	state: 'running',
	item: '',
	done: 0,
	log: [],
	results: [],
	...over,
});
const plan = (over: Partial<BuildPlan> = {}): BuildPlan => ({
	target: 'dos-x86:tui-retro',
	version_source: 'literal',
	needs_version: false,
	out_dir: '/p/build/dos-x86',
	outputs: [],
	runtimes: [],
	blocking: [],
	...over,
});

function fakeApi(over: Partial<Record<keyof Api, unknown>> = {}) {
	let emit: (s: BuildStatus) => void = () => undefined;
	const api = {
		getBuildPlan: vi.fn(async () => plan()),
		buildTarget: vi.fn(async () => status()),
		buildAll: vi.fn(async () => status({ kind: 'build_all' })),
		buildStatus: vi.fn(async () => status()),
		buildCancel: vi.fn(async () => status({ state: 'cancelled' })),
		listBuilds: vi.fn(async () => [] as BuildStatus[]),
		setBuildRuntime: vi.fn(async () => []),
		pickRuntime: vi.fn(async () => '/rt/SETUP.EXE'),
		revealBuildOutput: vi.fn(async () => undefined),
		onJob: vi.fn(async (handler: (s: BuildStatus) => void) => {
			emit = handler;
			return () => undefined;
		}),
		...over,
	};
	return { api: api as unknown as Api, mocks: api, emit: (s: BuildStatus) => emit(s) };
}

describe('the build store', () => {
	it('asks for the plan, then starts the build when nothing is in the way', async () => {
		const { api, mocks } = fakeApi();
		const builds = createBuilds(api);
		await builds.request('dos-x86:tui-retro');
		expect(mocks.getBuildPlan).toHaveBeenCalledWith('dos-x86:tui-retro');
		expect(mocks.buildTarget).toHaveBeenCalledWith('dos-x86:tui-retro', {});
		expect(builds.store.getState().status?.job).toBe('job-1');
		builds.dispose();
	});

	it('polls a running job until it ends, then stops asking', async () => {
		vi.useFakeTimers();
		const answers = [status({ phase: 'pack' }), status({ state: 'done' })];
		const { api, mocks } = fakeApi({ buildStatus: vi.fn(async () => answers.shift()!) });
		const builds = createBuilds(api);
		await builds.request('dos-x86:tui-retro');
		await vi.advanceTimersByTimeAsync(POLL_MS);
		expect(builds.store.getState().status?.phase).toBe('pack');
		await vi.advanceTimersByTimeAsync(POLL_MS);
		expect(builds.store.getState().status?.state).toBe('done');
		await vi.advanceTimersByTimeAsync(POLL_MS * 5);
		expect(mocks.buildStatus).toHaveBeenCalledTimes(2);
		builds.dispose();
	});

	it('takes the job event over polling and does not follow another build', async () => {
		const { api, emit } = fakeApi();
		const builds = createBuilds(api);
		await builds.init();
		await builds.request('dos-x86:tui-retro');
		emit(status({ phase: 'write', done: 5, total: 10 }));
		expect(builds.store.getState().status).toMatchObject({ phase: 'write', done: 5 });
		emit(status({ job: 'job-9', state: 'done' }));
		expect(builds.store.getState().status?.job).toBe('job-1');
		expect(builds.store.getState().recent.map((b) => b.job)).toEqual(['job-9', 'job-1']);
		emit(status({ state: 'done' }));
		builds.dispose();
	});

	it('picks up a build that was already running when the window opened', async () => {
		vi.useFakeTimers();
		const { api, mocks } = fakeApi({ listBuilds: vi.fn(async () => [status({ job: 'job-4' })]) });
		const builds = createBuilds(api);
		await builds.init();
		expect(builds.store.getState().status?.job).toBe('job-4');
		await vi.advanceTimersByTimeAsync(POLL_MS);
		expect(mocks.buildStatus).toHaveBeenCalledWith('job-4');
		builds.dispose();
		await vi.advanceTimersByTimeAsync(POLL_MS * 3);
		expect(mocks.buildStatus).toHaveBeenCalledTimes(1);
	});

	it('waits for a version and sends it with the choice to keep it', async () => {
		const { api, mocks } = fakeApi({
			getBuildPlan: vi.fn(async () => plan({ needs_version: true })),
		});
		const builds = createBuilds(api);
		await builds.request('dos-x86:tui-retro');
		expect(mocks.buildTarget).not.toHaveBeenCalled();
		await builds.confirmVersion();
		expect(mocks.buildTarget).not.toHaveBeenCalled();
		builds.setVersion(' 2.0.0 ');
		builds.setSaveVersion(true);
		await builds.confirmVersion();
		expect(mocks.buildTarget).toHaveBeenCalledWith('dos-x86:tui-retro', {
			version: '2.0.0',
			saveVersion: true,
		});
		builds.dispose();
	});

	it('does not start for Build all with errors in one target, which the build reports itself', async () => {
		const { api, mocks } = fakeApi({
			getBuildPlan: vi.fn(async () => plan({ blocking: [{ kind: 'check_error', message: 'x' }] })),
		});
		const builds = createBuilds(api);
		await builds.request(null, 'dos-x86:tui-retro');
		expect(mocks.buildAll).toHaveBeenCalledWith({});
		builds.dispose();
	});

	it('shows the folder of a build that wrote something, once', async () => {
		const done = status({
			state: 'done',
			results: [
				{
					target: 'dos-x86:tui-retro',
					state: 'done',
					causes: [],
					report: {
						target: 'dos-x86:tui-retro',
						version: '1.0.0',
						out_dir: '/p/build/dos-x86',
						artefacts: [],
						warnings: [],
						diagnostics: [],
					},
				},
			],
		});
		const { api, mocks, emit } = fakeApi({ buildTarget: vi.fn(async () => status()) });
		const builds = createBuilds(api);
		await builds.init();
		await builds.request('dos-x86:tui-retro');
		emit(done);
		emit(done);
		await Promise.resolve();
		expect(mocks.revealBuildOutput).toHaveBeenCalledTimes(1);
		expect(mocks.revealBuildOutput).toHaveBeenCalledWith('/p/build/dos-x86');
		builds.dispose();
	});

	it('keeps a failed reveal as a note, not an error toast', async () => {
		const { api } = fakeApi({
			revealBuildOutput: vi.fn(async () => {
				throw new Error('no file manager');
			}),
		});
		const builds = createBuilds(api);
		await builds.reveal('/p/build/x');
		expect(builds.store.getState().revealError).toBe('no file manager');
		builds.dispose();
	});

	it('shows a refusal the backend sends back as a status', async () => {
		const refused = status({
			state: 'refused',
			results: [{ target: 'dos-x86:tui-retro', state: 'refused', causes: [] }],
		});
		const { api } = fakeApi({ buildTarget: vi.fn(async () => refused) });
		const builds = createBuilds(api);
		await builds.request('dos-x86:tui-retro');
		expect(builds.store.getState().status?.state).toBe('refused');
		builds.dispose();
	});
});
