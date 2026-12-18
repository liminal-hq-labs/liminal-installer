// @vitest-environment happy-dom
// The medium's pill says what the planner says, and "Cannot plan" is not "Does not fit".
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { planFromFixture, quillFloppy } from '../../lib/mediaFixture';
import type { MediaFit, MediaPlan } from '../../lib/types';
import { MediaList } from './MediaList';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => document.body.replaceChildren());

async function pillOf(fit: MediaFit, because: MediaPlan['fit_because']): Promise<string> {
	const info = quillFloppy();
	const plan: MediaPlan = { ...planFromFixture(info), fit, fit_because: because };
	const host = document.createElement('div');
	document.body.append(host);
	await act(async () =>
		createRoot(host).render(
			<MediaList
				items={[info]}
				plans={{ [info.id]: plan }}
				selected={info.id}
				onSelect={() => undefined}
				onRemove={() => undefined}
			/>,
		),
	);
	return host.textContent ?? '';
}

describe('the medium pill', () => {
	it('reads the fit the backend worked out, whatever the warnings say', async () => {
		expect(await pillOf('fits', [])).toContain('Fits');
		expect(await pillOf('tight', ['below_reserve'])).toContain('Tight');
		expect(await pillOf('does_not_fit', ['does_not_fit'])).toContain('Does not fit');
	});

	it('says why a medium cannot be planned, and shows the free space as without what is missing', async () => {
		const text = await pillOf('cannot_plan', ['runtime_estimated']);
		expect(text).toContain('Cannot plan: programs not built');
		expect(text).not.toContain('Does not fit');
		expect(text).toContain('bytes free without the missing programs');
		expect(await pillOf('cannot_plan', ['file_missing'])).toContain('Cannot plan: files missing');
	});
});
