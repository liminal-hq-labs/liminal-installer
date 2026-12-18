// The hook that owns one real render: the tools it needs, the key the page has now, the job, and the picture held.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useCallback, useEffect, useRef, useState } from 'react';
import { errorMessage } from '../lib/api';
import type { LookApi } from '../lib/api';
import type {
	RealRenderImage,
	RealRenderJob,
	RealRenderKey,
	RealRenderTool,
	Runtime,
} from '../lib/types';

/** The runtime that draws a renderer's pages, or null for a renderer that has none (web, canvas, tui). */
export function runtimeFor(renderer: string): Runtime | null {
	if (renderer === 'win32-classic') return 'win32';
	if (renderer === 'win16') return 'win16';
	if (renderer === 'tui-retro') return 'dos';
	return null;
}

export interface RealRenderOptions {
	/** The `os-arch:renderer` target of a retro runtime. */
	target: string;
	/** The flow step to render. */
	step: string;
	/** The page state; the key and the run use it. */
	state?: Record<string, unknown>;
	/** Changes when an edit could change the picture, so the key is read again. */
	refreshKey?: unknown;
	/** The off-by-default switch: render again after an edit that made the held picture stale. */
	auto?: boolean;
	/** How often a running job is asked for its status, in milliseconds. */
	pollMs?: number;
}

export interface RealRender {
	/** What is missing for this runtime, or null when it can run (or the tools are not known yet). */
	missing: RealRenderTool | null;
	/** The picture held, with the key it was made for. */
	image: RealRenderImage | null;
	/** The held picture's key is not the key the page has now. */
	stale: boolean;
	/** The job in flight, queued or running. */
	job: RealRenderJob | null;
	running: boolean;
	/** The last job's outcome when it ended without a picture. */
	outcome: 'cancelled' | 'failed' | null;
	error: string | null;
	start: () => void;
	cancel: () => void;
}

const ACTIVE = new Set(['queued', 'running']);

/**
 * Reads the render's key for the page, keeps the last picture, and runs jobs. A cached picture is
 * taken at once (the backend answers a start from its cache without running anything). A held
 * picture whose key no longer matches the page is stale and never shown as current.
 */
export function useRealRender(api: LookApi, options: RealRenderOptions): RealRender {
	const { target, step, refreshKey, auto = false, pollMs = 500 } = options;
	const stateKey = JSON.stringify(options.state ?? {});
	const [tools, setTools] = useState<RealRenderTool[] | null>(null);
	const [key, setKey] = useState<RealRenderKey | null>(null);
	const [held, setHeld] = useState<{ image: RealRenderImage; page: string } | null>(null);
	const [job, setJob] = useState<RealRenderJob | null>(null);
	const [outcome, setOutcome] = useState<RealRender['outcome']>(null);
	const [error, setError] = useState<string | null>(null);
	const page = `${target}|${step}|${stateKey}`;
	const pageRef = useRef(page);
	pageRef.current = page;
	const jobRef = useRef<RealRenderJob | null>(null);
	jobRef.current = job;

	// What this machine can run, asked once.
	useEffect(() => {
		let live = true;
		api
			.realRenderTools()
			.then((list) => live && setTools(list))
			.catch((e) => live && setError(errorMessage(e)));
		return () => {
			live = false;
		};
	}, [api]);

	// Another target or step is another picture: nothing from the last page stays on show.
	useEffect(() => {
		setHeld(null);
		setJob(null);
		setOutcome(null);
		setError(null);
		setKey(null);
	}, [target, step, stateKey]);

	// The key the page has now, read again when an edit might have changed it.
	useEffect(() => {
		let live = true;
		api
			.realRenderKey(target, step, JSON.parse(stateKey) as Record<string, unknown>)
			.then((k) => live && setKey(k))
			.catch((e) => live && setError(errorMessage(e)));
		return () => {
			live = false;
		};
	}, [api, target, step, stateKey, refreshKey]);

	const finish = useCallback((next: RealRenderJob, forPage: string) => {
		if (forPage !== pageRef.current) return;
		setJob(next);
		if (next.state === 'done' && next.image) {
			setHeld({ image: next.image, page: forPage });
			setOutcome(null);
			setJob(null);
		} else if (next.state === 'failed') {
			setOutcome('failed');
			setError(next.error?.message ?? '');
			setJob(null);
		} else if (next.state === 'cancelled') {
			setOutcome('cancelled');
			setJob(null);
		}
	}, []);

	const start = useCallback(() => {
		const forPage = pageRef.current;
		setError(null);
		setOutcome(null);
		api
			.realRenderStart(target, step, JSON.parse(stateKey) as Record<string, unknown>)
			.then((next) => finish(next, forPage))
			.catch((e) => {
				if (forPage === pageRef.current) setError(errorMessage(e));
			});
	}, [api, target, step, stateKey, finish]);

	// A running job is asked for its status until it ends.
	const jobId = job && ACTIVE.has(job.state) ? job.job : null;
	useEffect(() => {
		if (!jobId) return;
		const forPage = pageRef.current;
		let live = true;
		let timer: ReturnType<typeof setTimeout>;
		const poll = () => {
			api
				.realRenderStatus(jobId)
				.then((next) => {
					if (!live) return;
					if (ACTIVE.has(next.state)) {
						setJob(next);
						timer = setTimeout(poll, pollMs);
					} else finish(next, forPage);
				})
				.catch((e) => {
					if (!live) return;
					setJob(null);
					setError(errorMessage(e));
				});
		};
		timer = setTimeout(poll, pollMs);
		return () => {
			live = false;
			clearTimeout(timer);
		};
	}, [api, jobId, pollMs, finish]);

	const cancel = useCallback(() => {
		const current = jobRef.current;
		if (!current) return;
		const forPage = pageRef.current;
		api
			.realRenderCancel(current.job)
			.then((next) => finish(next, forPage))
			.catch((e) => setError(errorMessage(e)));
	}, [api, finish]);

	const image = held && held.page === page ? held.image : null;
	const stale = Boolean(image && key && image.key !== key.key);
	const running = job !== null && ACTIVE.has(job.state);
	const runtime = runtimeFor(target.split(':')[1] ?? '');
	const missing = tools?.find((tool) => tool.runtime === runtime && !tool.ready) ?? null;

	// A cached picture is shown at once; with the switch on, a stale one is made again.
	const automatic = Boolean(
		key &&
		!running &&
		!missing &&
		!error &&
		outcome === null &&
		(!image || image.key !== key.key) &&
		(key.cached || (auto && image)),
	);
	useEffect(() => {
		if (automatic) start();
	}, [automatic, key?.key, start]);

	return { missing, image, stale, job, running, outcome, error, start, cancel };
}
