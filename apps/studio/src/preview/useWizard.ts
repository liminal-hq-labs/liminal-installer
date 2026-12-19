// What the Windows 95 setup program draws beside a page: the theme's side picture and the step caption.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { runtimeStep, type StepLike, type Wizard } from '@liminal-hq/installer-renderer';
import type { ThemesApi } from '../lib/api';

/**
 * The theme's side picture, loaded the way the Side picture tab loads it (`api.assetUrl` over the
 * theme's own file), or null while it loads, for a theme without one, and when no theme is given.
 * Only a `win32-classic` target draws it, so any other renderer asks for nothing.
 */
export function useSidePicture(
	api: Pick<ThemesApi, 'getTheme' | 'assetUrl'> | null,
	theme: string | null | undefined,
	renderer: string,
): Wizard['side'] {
	const [side, setSide] = useState<Wizard['side']>(null);
	const wanted = api && renderer === 'win32-classic' && theme ? theme : null;
	useEffect(() => {
		setSide(null);
		if (!api || !wanted) return;
		let live = true;
		Promise.resolve()
			.then(() => api.getTheme(wanted))
			.then(
				(view) => {
					const found = view.side;
					if (!live || !found?.path || !found.width || !found.height) return;
					setSide({
						src: api.assetUrl(found.path, String(found.bytes)),
						width: found.width,
						height: found.height,
					});
				},
				// A theme that cannot be read draws the plain banner, as one without a picture does.
				() => undefined,
			);
		return () => {
			live = false;
		};
	}, [api, wanted]);
	return side;
}

/** The `wizard` option for one step: the side picture and the runtime's own "Step N of M". */
export function wizardFor(
	side: Wizard['side'],
	steps: readonly StepLike[],
	stepId: string,
): Wizard {
	return { side: side ?? null, step: runtimeStep(steps, stepId) };
}

/** A flow's steps as {@link runtimeStep} reads them: the flow names a step's type where a dry run says its kind. */
export function stepsOf(
	steps: readonly { id: string; type: string; layout?: string | null }[],
): StepLike[] {
	return steps.map((s) => ({ id: s.id, kind: s.type, layout: s.layout ?? null }));
}
