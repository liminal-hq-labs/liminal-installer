// @vitest-environment happy-dom
// The serial warning says what to do and takes the person to where the version is set.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { createStore } from 'zustand/vanilla';
import { StudioProvider } from '../../app/StudioContext';
import { planFromFixture, quillFloppy } from '../../lib/mediaFixture';
import type { MediaPlan } from '../../lib/types';
import type { Studio } from '../../stores/studio';
import { MediaDetail } from './MediaDetail';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => document.body.replaceChildren());

it('links the serial warning to the Build panel, which asks for the version', async () => {
	const info = quillFloppy();
	const plan: MediaPlan = {
		...planFromFixture(info),
		warnings: [
			{
				code: 'label',
				severity: 'warning',
				subject: 'serial',
				message: 'the project has no version that fits a serial; set the version to follow it',
			},
		],
	};
	const go = vi.fn();
	const request = vi.fn(async () => undefined);
	const studio = {
		go,
		builds: { request },
		project: createStore(() => ({ summary: { targets: [{ full_id: 'dos-x86:tui-retro' }] } })),
		media: { store: createStore(() => ({ reveal: null })), clearReveal: vi.fn() },
	} as unknown as Studio;
	const host = document.createElement('div');
	document.body.append(host);
	await act(async () =>
		createRoot(host).render(
			<StudioProvider value={studio}>
				<MediaDetail
					info={info}
					plan={plan}
					tab="sizes"
					busy={false}
					onTab={() => undefined}
					onRemove={() => undefined}
					onChange={() => undefined}
					onPickReadme={() => undefined}
					onOpenOverview={() => undefined}
				/>
			</StudioProvider>,
		),
	);
	const link = [...host.querySelectorAll('button')].find(
		(b) => b.textContent === 'Set the version',
	);
	expect(link).toBeDefined();
	await act(async () => link!.click());
	expect(go).toHaveBeenCalledWith('project');
	expect(request).toHaveBeenCalledWith(null, 'dos-x86:tui-retro');
});
