// Matches files dropped on the guided card to the rows that ask for them, by name. It decides only which dropped file goes to
// which row; what a row accepts is still the backend's to say when the files are staged.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { UnstagedRow } from '../../lib/types';

export interface RowDrop {
	row: UnstagedRow;
	paths: string[];
}

export interface DropMatch {
	/** Rows with the files that go to each. */
	matched: RowDrop[];
	/** Dropped files that more than one row could take and nothing in their path tells apart. */
	ambiguous: string[];
	/** Dropped files no row asks for. */
	unmatched: string[];
}

/** The last segment of a path, whichever separator it uses. */
export const baseName = (path: string): string =>
	path
		.replace(/[\\/]+$/, '')
		.split(/[\\/]/)
		.pop() ?? path;

/** The name a row asks for: the last segment of its source, which may hold `*` and `?`. */
const askedName = (row: UnstagedRow): string => baseName(row.source);

function globTest(pattern: string): (name: string) => boolean {
	const body = [...pattern]
		.map((ch) => (ch === '*' ? '.*' : ch === '?' ? '.' : ch.replace(/[.+^${}()|[\]\\]/g, '\\$&')))
		.join('');
	const re = new RegExp(`^${body}$`, 'i');
	return (name) => re.test(name);
}

/** Whether a dropped path names a row's target in one of its folders: `build/win16/` for `win16-x86`. */
function namesTarget(path: string, row: UnstagedRow): boolean {
	const id = row.target.split(':')[0]!.toLowerCase();
	const family = id.split('-')[0]!;
	const folders = path.toLowerCase().split(/[\\/]/).slice(0, -1);
	return folders.some((f) => f === id || f === family || f.startsWith(`${id}-`));
}

/** Which dropped path goes to which row. A row for a folder takes a dropped path of the same name; the others go by file name. */
export function matchDrop(rows: UnstagedRow[], paths: string[]): DropMatch {
	const found = new Map<UnstagedRow, string[]>();
	const ambiguous: string[] = [];
	const unmatched: string[] = [];
	for (const path of paths) {
		const name = baseName(path);
		const fits = rows.filter((row) =>
			row.pick === 'folder'
				? askedName(row).toLowerCase() === name.toLowerCase()
				: globTest(askedName(row))(name),
		);
		let chosen: UnstagedRow | null = null;
		if (fits.length === 1) chosen = fits[0]!;
		else if (fits.length > 1) {
			// A row that names the file outright beats a pattern that happens to take it; then the folder it came from decides.
			const exact = fits.filter((row) => !/[*?]/.test(askedName(row)));
			const named = fits.filter((row) => namesTarget(path, row));
			if (exact.length === 1) chosen = exact[0]!;
			else if (named.length === 1) chosen = named[0]!;
		}
		if (chosen) {
			// A row for one file takes one; a second file for it is asked about, not guessed.
			const have = found.get(chosen) ?? [];
			if (chosen.pick === 'file' && have.length > 0) ambiguous.push(path);
			else found.set(chosen, [...have, path]);
		} else if (fits.length > 1) ambiguous.push(path);
		else unmatched.push(path);
	}
	return {
		matched: rows.filter((row) => found.has(row)).map((row) => ({ row, paths: found.get(row)! })),
		ambiguous,
		unmatched,
	};
}
