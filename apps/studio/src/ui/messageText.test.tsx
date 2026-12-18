// @vitest-environment happy-dom
// MessageText: a backend message with its backtick spans drawn as inline code.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { MessageText, messageParts } from './MessageText';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

async function draw(message: string): Promise<HTMLElement> {
	const host = document.createElement('div');
	document.body.append(host);
	await act(async () => createRoot(host).render(<MessageText message={message} />));
	return host;
}

afterEach(() => document.body.replaceChildren());

describe('MessageText', () => {
	it('draws each backtick span as code and keeps the rest as text', async () => {
		const host = await draw('serial `auto` and `README.TXT` are fine');
		expect([...host.querySelectorAll('code')].map((c) => c.textContent)).toEqual([
			'auto',
			'README.TXT',
		]);
		expect(host.textContent).toBe('serial auto and README.TXT are fine');
		expect(host.textContent).not.toContain('`');
	});

	it('leaves a message with no backticks, or an unpaired one, as it is', async () => {
		expect((await draw('plain words')).querySelector('code')).toBeNull();
		const odd = await draw('one `open tick');
		expect(odd.textContent).toBe('one `open tick');
		expect(odd.querySelector('code')).toBeNull();
	});

	it('splits a message into runs', () => {
		expect(messageParts('a `b` c')).toEqual([
			{ text: 'a ', code: false },
			{ text: 'b', code: true },
			{ text: ' c', code: false },
		]);
	});
});
