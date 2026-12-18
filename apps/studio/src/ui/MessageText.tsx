// A message from the backend with its backtick spans drawn as inline code.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { ReactNode } from 'react';
import text from './text.module.css';

/**
 * Splits a message into plain runs and code runs. A code run sits between a pair of backticks; a
 * backtick with no partner stays as it is. The text is only displayed, never changed in the
 * backend, so the CLI and the MCP tools print the same message.
 */
export function messageParts(message: string): { text: string; code: boolean }[] {
	const parts: { text: string; code: boolean }[] = [];
	let at = 0;
	while (at < message.length) {
		const open = message.indexOf('`', at);
		const close = open < 0 ? -1 : message.indexOf('`', open + 1);
		if (close < 0) {
			parts.push({ text: message.slice(at), code: false });
			break;
		}
		if (open > at) parts.push({ text: message.slice(at, open), code: false });
		parts.push({ text: message.slice(open + 1, close), code: true });
		at = close + 1;
	}
	return parts.filter((p) => p.text !== '');
}

/** Draws a backend message, with each backtick span as code. */
export function MessageText({ message }: { message: string }): ReactNode {
	const parts = messageParts(message);
	if (!parts.some((p) => p.code)) return message;
	return (
		<>
			{parts.map((p, i) =>
				p.code ? (
					<code key={i} className={text.mono}>
						{p.text}
					</code>
				) : (
					p.text
				),
			)}
		</>
	);
}
