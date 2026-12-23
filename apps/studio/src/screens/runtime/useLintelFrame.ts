// The Lintel card's real frame: the canvas runner's own picture of the page, or the reason the card draws an approximation.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The backend decides everything (D275): whether this machine has a canvas runner (`real_render_tools`), the picture
// and its cache key (`real_render_start` with `lintel`), and why a run failed. This hook only asks and waits.

import { useEffect, useState } from 'react';
import type { LookApi } from '../../lib/api';
import type { RealRenderImage, RealRenderJob, Scheme } from '../../lib/types';

export type LintelFrame =
	{ state: 'drawing' } | { state: 'frame'; image: RealRenderImage } | { state: 'approximate' };

const ACTIVE = new Set(['queued', 'running']);

/** Light or dark, as the Studio itself is drawn now; follows a change of the Studio's theme. */
export function useStudioScheme(): Scheme {
	const read = (): Scheme =>
		typeof document !== 'undefined' &&
		document.documentElement.dataset['theme'] === 'afterglow-light'
			? 'light'
			: 'dark';
	const [scheme, setScheme] = useState<Scheme>(read);
	useEffect(() => {
		if (typeof MutationObserver === 'undefined') return;
		const observer = new MutationObserver(() => setScheme(read()));
		observer.observe(document.documentElement, {
			attributes: true,
			attributeFilter: ['data-theme'],
		});
		return () => observer.disconnect();
	}, []);
	return scheme;
}

/**
 * Asks for the Lintel frame of `step` on `target` in `scheme`. A cached frame comes back at once; an uncached one
 * runs as a job that is polled until it ends. No canvas runner, a failed run or no step means the approximate look.
 */
export function useLintelFrame(
	api: LookApi,
	target: string,
	step: string | null,
	scheme: Scheme,
	pollMs = 150,
): LintelFrame {
	const [frame, setFrame] = useState<LintelFrame>({ state: 'drawing' });
	useEffect(() => {
		if (!step) {
			setFrame({ state: 'approximate' });
			return;
		}
		let live = true;
		let timer: ReturnType<typeof setTimeout> | undefined;
		setFrame({ state: 'drawing' });
		const take = (job: RealRenderJob) => {
			if (!live) return;
			if (job.state === 'done' && job.image) setFrame({ state: 'frame', image: job.image });
			else if (ACTIVE.has(job.state))
				timer = setTimeout(
					() =>
						api
							.realRenderStatus(job.job)
							.then(take, () => live && setFrame({ state: 'approximate' })),
					pollMs,
				);
			else setFrame({ state: 'approximate' });
		};
		api
			.realRenderTools()
			.then((tools) => {
				if (!live) return;
				if (!tools.some((tool) => tool.runtime === 'canvas' && tool.ready)) {
					setFrame({ state: 'approximate' });
					return;
				}
				return api.realRenderStart(target, step, {}, { lintel: true, scheme }).then(take);
			})
			.catch(() => live && setFrame({ state: 'approximate' }));
		return () => {
			live = false;
			if (timer) clearTimeout(timer);
		};
	}, [api, target, step, scheme, pollMs]);
	return frame;
}
