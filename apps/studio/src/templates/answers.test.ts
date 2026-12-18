// Tests how a form's answers become a template request.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { describe, expect, it } from 'vitest';
import type { TemplateInfo, TemplateParam } from '../lib/types';
import { defaultTargets, folderName, joinPath, requestFor, suggestId, valueOf } from './answers';

const param = (over: Partial<TemplateParam>): TemplateParam => ({
	id: 'x',
	label: 'X',
	kind: 'text',
	multi: false,
	choices: [],
	...over,
});

describe('requestFor', () => {
	it('leaves an empty text answer out so the backend reports it as missing, and keeps the rest as typed', () => {
		const request = requestFor(
			{ kind: 'project', id: 'neutral' },
			{ 'product.name': '  ', 'product.id': 'hq.a.b', targets: ['x'], flag: false },
			'/p/a',
		);
		expect(request).toEqual({
			kind: 'project',
			id: 'neutral',
			params: { 'product.id': 'hq.a.b', targets: ['x'], flag: false },
			dest: '/p/a',
		});
		expect(requestFor({ kind: 'project', id: 'neutral' }, {})).not.toHaveProperty('dest');
	});
});

describe('valueOf', () => {
	it('shows the answer, then the default, then an empty value of the right shape', () => {
		expect(valueOf(param({}), { x: 'a' })).toBe('a');
		expect(valueOf(param({ default: 'd' }), {})).toBe('d');
		expect(valueOf(param({}), {})).toBe('');
		expect(valueOf(param({ kind: 'bool' }), {})).toBe(false);
		expect(valueOf(param({ kind: 'choice', multi: true }), {})).toEqual([]);
	});
});

describe('names', () => {
	it('makes a folder name and a first id from a product name', () => {
		expect(folderName(' Fizz — Level 2! ')).toBe('fizz-level-2');
		expect(suggestId('Fizz Level')).toBe('example.fizzlevel');
		expect(suggestId('!!!')).toBe('');
		expect(joinPath('/home/me/', 'a')).toBe('/home/me/a');
		expect(joinPath('C:\\Projects', 'a')).toBe('C:\\Projects\\a');
	});

	it('reads the default targets from the targets choice', () => {
		const info = {
			params: [param({ id: 'targets', kind: 'choice', multi: true, default: ['a', 'b'] })],
		} as TemplateInfo;
		expect(defaultTargets(info)).toEqual(['a', 'b']);
		expect(defaultTargets({ params: [] } as unknown as TemplateInfo)).toEqual([]);
	});
});
