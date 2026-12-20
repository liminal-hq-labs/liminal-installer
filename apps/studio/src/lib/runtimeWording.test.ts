// Tests the wording of the runtime codes and numbers: sizes, reach and the names of options and values.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { describe, expect, it } from 'vitest';
import { FAKE_OPTIONS } from './fakeRuntime';
import { refusalOf } from '../stores/runtime';
import { StudioError } from './api';
import {
	byteText,
	needsText,
	optionName,
	reachText,
	runtimeName,
	sizeText,
	valueText,
} from './runtimeWording';

describe('sizes', () => {
	it('say KB under a million bytes and MB above, and whether the number was measured', () => {
		expect(byteText(500)).toBe('500 bytes');
		expect(byteText(221 * 1024)).toBe('221 KB');
		expect(byteText(14_100_000)).toBe('14.1 MB');
		expect(byteText(68_000_000)).toBe('68 MB');
		const size = { bytes: 221 * 1024, files: null, compressed_bytes: null, source: '' };
		expect(sizeText({ ...size, kind: 'measured' })).toBe('221 KB, measured');
		expect(sizeText({ ...size, kind: 'estimate' })).toBe('About 221 KB, an estimate');
		expect(sizeText({ ...size, bytes: null, kind: 'unknown' })).toBe('Not measured yet');
	});

	it('say every option of the backend’s table in words', () => {
		for (const option of FAKE_OPTIONS) {
			expect(optionName(option.id)).not.toBe(option.id);
			expect(sizeText(option.size)).not.toBe('');
			expect(reachText(option.reach)).not.toBe('');
		}
		expect(reachText({ name: 'windows95', build: null, x64_only: false })).toBe(
			'Windows 95 and later',
		);
		expect(reachText({ name: 'windows10', build: 17763, x64_only: true })).toBe(
			'Windows 10, build 17763 and later, 64-bit only',
		);
		expect(needsText([])).toBe('Nothing');
		expect(needsText(['webview2'])).toContain('WebView2');
	});

	it('show a name or value this build does not know as it is', () => {
		expect(optionName('future')).toBe('future');
		expect(valueText('glass')).toBe('glass');
		expect(runtimeName(null, 'tui')).toBe('Other: tui');
	});
});

describe('a refusal', () => {
	it('is split from the code a failed command puts first', () => {
		expect(refusalOf(new StudioError('invalid_input', 'theme-cannot-draw: theme `a` no'))).toEqual({
			code: 'theme-cannot-draw',
			message: 'theme `a` no',
		});
		expect(refusalOf(new StudioError('backend', 'something broke: badly'))).toEqual({
			code: '',
			message: 'something broke: badly',
		});
	});
});
