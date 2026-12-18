// The browser demo's stand-ins for the inspector's picker commands. The Rust module `inspector.rs` is the source.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import {
	ART_PRESETS,
	GENERAL_SWATCHES,
	PLACEHOLDERS,
	VGA_SWATCHES,
} from '@liminal-hq/installer-protocol/generated/InspectorData';
import { NODE_SCHEMA } from '@liminal-hq/installer-protocol/generated/NodeSchemaData';
import type { PickableFile, PropCheck, PropNote, Swatch } from './types';

// The demo has no project folder, so it lists the files of the example it was built from.
const DEMO_FILES: PickableFile[] = [
	{ path: 'layouts/LICENCE.TXT', kind: 'text', bytes: 1200n },
	{ path: 'themes/fizz-dos/assets/billboard-1.txt', kind: 'text', bytes: 310n },
	{ path: 'themes/fizz-win95/assets/billboard-1.svg', kind: 'picture', bytes: 2048n },
	{ path: 'themes/fizz-win95/assets/billboard-2.svg', kind: 'picture', bytes: 1980n },
];

export const demoPickableFiles = (kind: string): PickableFile[] =>
	DEMO_FILES.filter((f) => f.kind === kind);
export const demoArtPresets = () => ART_PRESETS;
export const demoPlaceholders = () => PLACEHOLDERS;
const isDos = (renderer?: string) => renderer === 'tui-retro' || renderer === 'tui';
export const demoSwatches = (renderer?: string): Swatch[] =>
	isDos(renderer) ? VGA_SWATCHES : GENERAL_SWATCHES;

const rgb = (hex: string): [number, number, number] | null => {
	const m = /^#([0-9a-f]{6})$/i.exec(hex);
	if (!m) return null;
	const n = parseInt(m[1]!, 16);
	return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const luminance = (c: [number, number, number]) => {
	const [r, g, b] = c.map((v) => {
		const x = v / 255;
		return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
	}) as [number, number, number];
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** A cut-down `check_prop`: type, choice, colour (snap and contrast), art, items and condition shape. */
export function demoCheckProp(
	kind: string,
	name: string,
	value: unknown,
	renderer?: string,
): PropCheck {
	const notes: PropNote[] = [];
	const error = (code: string, message: string) => notes.push({ severity: 'error', code, message });
	const spec = NODE_SCHEMA.kinds
		.find((k) => k.kind === kind)
		?.props.concat(NODE_SCHEMA.common)
		.find((p) => p.name === name);
	const out: PropCheck = { ok: true, notes };
	if (!spec) {
		notes.push({
			severity: 'warning',
			code: 'unknown-property',
			message: `\`${kind}\` does not read a property \`${name}\``,
		});
	} else if (spec.type === 'number' && typeof value !== 'number')
		error('bad-number', 'This is a number.');
	else if (spec.type === 'bool' && typeof value !== 'boolean')
		error('bad-bool', 'This is on or off.');
	else if (spec.type === 'enum' && !spec.values.includes(String(value)))
		error('bad-choice', `Choose one of: ${spec.values.join(', ')}.`);
	else if (spec.type === 'colour') {
		const hex = typeof value === 'string' ? value.trim().toLowerCase() : '';
		const c = rgb(hex);
		if (!c) error('bad-colour', `\`${String(value)}\` is not a colour; write it as #rrggbb.`);
		else {
			if (hex !== value) out.value = hex;
			let drawn = c;
			if (isDos(renderer)) {
				const near = VGA_SWATCHES.map((s) => ({ s, c: rgb(s.hex)! })).sort(
					(a, b) =>
						a.c.reduce((t, v, i) => t + (v - c[i]!) ** 2, 0) -
						b.c.reduce((t, v, i) => t + (v - c[i]!) ** 2, 0),
				)[0]!;
				if (near.s.hex !== hex) {
					out.snapped = near.s.hex;
					drawn = near.c;
					notes.push({
						severity: 'info',
						code: 'vga-snap',
						message: `The DOS look draws ${hex} as the nearest VGA colour, ${near.s.hex}.`,
					});
				}
			}
			const panel = rgb(isDos(renderer) ? '#aaaaaa' : '#f3f3f3')!;
			const [hi, lo] = [luminance(drawn), luminance(panel)].sort((a, b) => b - a) as [
				number,
				number,
			];
			const ratio = (hi + 0.05) / (lo + 0.05);
			out.contrast = Math.round(ratio * 10) / 10;
			if (ratio < 3)
				notes.push({
					severity: 'warning',
					code: 'low-contrast',
					message: `The contrast against the panel is ${ratio.toFixed(1)}:1, under 3:1.`,
				});
		}
	} else if (spec.type === 'art') {
		const art = value as Record<string, unknown> | null;
		if (!art || typeof art !== 'object' || !('rects' in art || 'shapes' in art))
			error('bad-art', 'Art needs `rects` (pixel) or `shapes` (vector).');
	} else if (spec.type === 'items' && Array.isArray(value)) {
		const ids = new Set<string>();
		for (const item of value as { id?: string }[]) {
			if (!item?.id)
				return {
					ok: false,
					notes: [{ severity: 'error', code: 'bad-items', message: 'Every entry needs an `id`.' }],
				};
			if (ids.has(item.id)) error('duplicate-item-id', `The id \`${item.id}\` is used twice.`);
			ids.add(item.id);
		}
	} else if (
		spec.type === 'condition' &&
		typeof value === 'string' &&
		/(==|!=|and|or|not|in)\s*$/.test(value.trim())
	)
		error('bad-condition', 'unexpected end of expression');
	out.ok = !notes.some((n) => n.severity === 'error');
	return out;
}
