// Tests the add-node palette: every node kind is offered, grouped and described, and the meter presets are right.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { NODE_KINDS } from './layoutEdit';
import {
	GROUPS,
	PALETTE,
	acceptsChild,
	isContainer,
	kindSpec,
	meterNode,
	paletteFits,
	paletteItem,
} from './palette';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';

describe('the palette', () => {
	it('offers every node kind of the spec', () => {
		const offered = new Set(
			PALETTE.flatMap((p) =>
				p.build().flatMap(function kinds(n): string[] {
					return [n.kind, ...(n.children ?? []).flatMap(kinds)];
				}),
			),
		);
		for (const kind of NODE_KINDS) expect(offered, kind).toContain(kind);
		const spec = readFileSync(new URL('../../../../SPEC.md', import.meta.url), 'utf8');
		for (const kind of NODE_KINDS.filter((k) => k !== 'slot'))
			expect(spec).toContain(`\`${kind}\``);
	});

	it('groups every item and gives each a label and a hint', () => {
		const groups = new Set(GROUPS.map((g) => g.id));
		expect(new Set(PALETTE.map((p) => p.id)).size).toBe(PALETTE.length);
		for (const p of PALETTE) {
			expect(groups.has(p.group), p.id).toBe(true);
			expect(p.label().length, p.id).toBeGreaterThan(0);
			expect(p.hint().length, p.id).toBeGreaterThan(0);
			expect(
				p.build().map((n) => n.kind),
				p.id,
			).toEqual(expect.arrayContaining([p.kinds[0]!]));
		}
	});

	it('names the presets the spec describes: button row, side art, billboard, checklist, radio, field, path, progress', () => {
		for (const id of [
			'button-row',
			'side-art',
			'billboard',
			'checklist',
			'radio',
			'field',
			'path',
			'steps',
		])
			expect(paletteItem(id), id).toBeDefined();
		const row = paletteItem('button-row')!.build()[0]!;
		expect(row.props?.region).toBe('footer');
		expect(row.children?.map((b) => b.props?.action)).toEqual(['back', 'next', 'cancel']);
		expect(paletteItem('side-art')!.build()[0]!.props?.region).toBe('side');
	});

	it('builds fresh nodes each time', () => {
		const a = paletteItem('side-art')!.build()[0]!;
		const b = paletteItem('side-art')!.build()[0]!;
		expect(a).not.toBe(b);
		expect(a.children![0]!.props!.art).not.toBe(b.children![0]!.props!.art);
	});
});

describe('the meters', () => {
	it('has a meter node for each source, with a warning level on free space', () => {
		const free = meterNode('free_space');
		expect(free).toMatchObject({
			kind: 'meter',
			bind: 'engine.meter.free_space',
			props: { source: 'free_space', low_below: 0.05, place: 'backdrop', region: 'status' },
		});
		expect(meterNode('file').props).not.toHaveProperty('low_below');
		expect(meterNode('total', 'dialog').props).not.toHaveProperty('region');
	});

	it('adds the three classic gauges together as the Status meters preset, hidden on the last page', () => {
		const nodes = paletteItem('status-meters')!.build();
		expect(nodes.map((n) => n.props?.source)).toEqual(['file', 'total', 'free_space']);
		for (const n of nodes) expect(n.props?.hide_on).toEqual(['finish']);
		expect(paletteItem('status-meters')!.scope).toBe('stage');
	});
});

describe('the node schema in the palette', () => {
	it('names the same kinds as the editor and reads containers from what each accepts', () => {
		expect(NODE_SCHEMA.kinds.map((k) => k.kind).sort()).toEqual([...NODE_KINDS].sort());
		for (const kind of NODE_KINDS)
			expect(isContainer(NODE_SCHEMA, kind), kind).toBe(
				kindSpec(NODE_SCHEMA, kind)!.accepts.length > 0,
			);
	});

	it('accepts what the spec lets a container hold', () => {
		expect(acceptsChild(NODE_SCHEMA, 'backdrop', 'dialog')).toBe(true);
		expect(acceptsChild(NODE_SCHEMA, 'dialog', 'backdrop')).toBe(false);
		expect(acceptsChild(NODE_SCHEMA, 'button', 'text')).toBe(false);
		expect(kindSpec(NODE_SCHEMA, 'nope')).toBeUndefined();
	});

	it('lets every palette item but the backdrop sit in a dialog, or on a backdrop for the screen-level pieces', () => {
		for (const p of PALETTE.filter((x) => x.id !== 'backdrop'))
			expect(
				paletteFits(NODE_SCHEMA, p.id, 'dialog') || paletteFits(NODE_SCHEMA, p.id, 'backdrop'),
				p.id,
			).toBe(true);
		expect(paletteFits(NODE_SCHEMA, 'button', 'dialog')).toBe(true);
		expect(paletteFits(NODE_SCHEMA, 'dialog', 'dialog')).toBe(false);
		expect(paletteFits(NODE_SCHEMA, 'missing', 'dialog')).toBe(false);
	});
});
