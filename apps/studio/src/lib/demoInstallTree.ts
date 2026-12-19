// The browser demo's install tree: a stand-in for the backend's, laid out from the Quill fixture and the demo's media.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// The desktop Studio gets its tree from the backend (`get_install_tree`): the engine's plan for a modern target and the
// real `li-retro` install for a retro one. The demo has neither, so this makes a tree of the same shape from the sample
// payload the media demo plans, so the screen, its links to the disk map and its tests have something to draw. It is the
// demo's own data and holds no rule of the engine. `Dicts-more` is left unstaged, to show what an unstaged file looks like.

import { FIXTURE_COMPONENTS, FIXTURE_PRODUCT, FIXTURE_TARGETS } from './mediaFixture';
import type { DemoMedia } from './demoMedia';
import type {
	DiskEntry,
	InstallTree,
	TreeChange,
	TreeDiskLink,
	TreeEntry,
	TreeRegistration,
	TreeRoot,
} from './types';

const FREE = 12_400_000_000;
/** The components of the sample payload that are not in `dist` yet. */
const UNSTAGED = new Set(['dicts-more']);

const upper = (s: string) => s.toUpperCase();
const nameOn = (target: string, file: string): string => {
	if (target !== 'windows-x86') return upper(file);
	const [stem = '', ext = ''] = file.split('.');
	return `${stem.charAt(0)}${stem.slice(1).toLowerCase()}${ext ? `.${ext.toLowerCase()}` : ''}`;
};

function links(media: DemoMedia, short: string): Map<string, TreeDiskLink[]> {
	const out = new Map<string, TreeDiskLink[]>();
	const walk = (
		info: { id: string; label: string },
		volume: number,
		folder: string,
		e: DiskEntry,
	) => {
		for (const p of e.entries)
			for (const d of p.dest.filter((x) => x.target === short)) {
				const key = d.path.toLowerCase();
				out.set(key, [
					...(out.get(key) ?? []),
					{
						medium: info.id,
						label: info.label,
						volume,
						folder,
						pack: e.name,
						stored: p.stored,
					},
				]);
			}
		for (const c of e.children) walk(info, volume, folder ? `${folder}/${e.name}` : e.name, c);
	};
	for (const m of media.list().filter((x) => x.targets.some((t) => t.target === short))) {
		const plan = media.plan(m.id);
		for (const v of plan.volumes) for (const e of v.root) walk(m, v.number, '', e);
	}
	return out;
}

interface Built {
	roots: TreeRoot[];
	registrations: TreeRegistration[];
}

function build(short: string, retro: boolean, on: Set<string>, media: DemoMedia): Built {
	const meta = FIXTURE_TARGETS[short];
	const disk = retro ? links(media, short) : new Map<string, TreeDiskLink[]>();
	const entry = (
		path: string,
		size: number | null,
		component: string | null,
		dest: string | null,
	): TreeEntry => ({
		path,
		kind: 'file',
		size,
		staged: size !== null,
		component,
		source: null,
		backup: null,
		dest,
		from_script: false,
		change: null,
		disks: (dest && disk.get(dest.toLowerCase())) || [],
		estimate: false,
	});
	const files: TreeEntry[] = [];
	const exe = meta?.exe.name ?? 'QUILL';
	files.push(entry(exe, meta?.exe.raw ?? 361_472, 'program', exe));
	for (const c of FIXTURE_COMPONENTS.filter((x) => x.required || on.has(x.id)))
		for (const f of c.files)
			files.push(
				entry(
					nameOn(short, f.name),
					UNSTAGED.has(c.id) ? null : f.raw,
					c.id,
					nameOn(short, f.name),
				),
			);
	if (retro && short === 'dos-x86') files.push(entry('QUILL.BAT', 48, null, null));
	// The uninstaller a retro install keeps is written by the dry run's own sample.
	if (retro) files.push({ ...entry('UNINST.EXE', 7, null, null), estimate: true });
	const folder = (path: string): TreeEntry => ({
		...entry(path, null, null, null),
		kind: 'folder',
		staged: true,
	});
	const sample =
		short === 'windows-x86'
			? 'C:\\Program Files\\Quill'
			: retro
				? 'C:\\QUILL'
				: '~/.local/share/quill';
	const roots: TreeRoot[] = [
		{ placeholder: '{install}', sample, bytes: 0, unknown: 0, entries: [folder('DOCS'), ...files] },
	];
	const regs: TreeRegistration[] = [];
	const reg = (r: Partial<TreeRegistration> & Pick<TreeRegistration, 'kind' | 'label'>) =>
		regs.push({
			detail: '',
			place: null,
			component: null,
			dropped: null,
			from_script: false,
			change: null,
			...r,
		});
	const place =
		short === 'win16-x86'
			? 'Program Manager · Quill'
			: short === 'dos-x86'
				? 'launcher {install}/QUILL.BAT'
				: '{start_menu}';
	reg({
		kind: 'shortcut',
		label: 'Quill',
		detail: `{install}/${exe}`,
		place,
		component: 'program',
	});
	if (short !== 'windows-x86' && retro)
		reg({
			kind: 'shortcut',
			label: 'Quill at login',
			detail: `{install}/${exe}`,
			place: '{startup}',
			component: 'program',
			dropped: {
				code: 'startup-unsupported',
				whole: true,
				reason: 'This runtime has no Startup folder, so the shortcut is left out of the build.',
			},
		});
	if (short === 'win16-x86')
		reg({
			kind: 'shortcut',
			label: 'Quill, new document',
			detail: `{install}/${exe} /new`,
			place,
			component: 'program',
			dropped: {
				code: 'shortcut-args-unsupported',
				whole: false,
				reason: 'This launcher takes no fixed command line, so the arguments are left out.',
			},
		});
	if (short === 'dos-x86')
		reg({
			kind: 'uninstall_pre',
			label: '{install}/STOP.EXE',
			detail: '/quit',
			dropped: {
				code: 'uninstall-pre-unsupported',
				whole: true,
				reason: 'This runtime cannot start a program, so the entry is left out of the build.',
			},
		});
	if (short !== 'dos-x86')
		reg({
			kind: 'file_type',
			label: '.qld',
			detail: `Quill document · {install}/${exe}`,
			component: 'program',
		});
	if (short === 'windows-x86') {
		roots.push({
			placeholder: '{start_menu}',
			sample: 'C:\\WINDOWS\\Start Menu\\Programs',
			bytes: 0,
			unknown: 0,
			entries: [folder('Quill'), entry('Quill/Quill.lnk', 154, null, null)],
		});
		reg({ kind: 'registry', label: 'hq.liminal.quill', detail: 'Add/Remove Programs' });
	}
	reg({ kind: 'receipt', label: 'INSTALL.LIR', detail: `${sample}\\INSTALL.LIR` });
	for (const r of roots) {
		r.bytes = r.entries.reduce((n, e) => n + (e.staged && e.size ? e.size : 0), 0);
		r.unknown = r.entries.filter((e) => e.kind === 'file' && !e.staged).length;
	}
	return { roots, registrations: regs };
}

const entryKey = (root: string, e: TreeEntry) => `${root}|${e.kind}|${e.path}`;
const regKey = (r: TreeRegistration) => `${r.kind}|${r.label}|${r.detail}`;

/** The demo's answer to `get_install_tree`. */
export function demoInstallTree(
	target: string,
	components: string[] | null | undefined,
	against: string[] | null | undefined,
	media: DemoMedia,
): InstallTree {
	const short = target.split(':')[0] ?? target;
	const renderer = target.split(':')[1] ?? '';
	const retro = short in FIXTURE_TARGETS && !renderer.startsWith('tui:') && renderer !== 'tui';
	const choice = (ticked: string[] | null | undefined) =>
		new Set(ticked ?? FIXTURE_COMPONENTS.filter((c) => c.defaultOn).map((c) => c.id));
	const now = build(short, retro, choice(components), media);
	if (against) {
		const before = build(short, retro, choice(against), media);
		const had = new Set(
			before.roots.flatMap((r) => r.entries.map((e) => entryKey(r.placeholder, e))),
		);
		const has = new Set(now.roots.flatMap((r) => r.entries.map((e) => entryKey(r.placeholder, e))));
		const mark = (c: TreeChange | null, e: TreeEntry): TreeEntry => ({ ...e, change: c });
		for (const r of now.roots)
			r.entries = r.entries.map((e) =>
				had.has(entryKey(r.placeholder, e)) ? e : mark('added', e),
			);
		for (const r of before.roots)
			for (const e of r.entries.filter((x) => !has.has(entryKey(r.placeholder, x))))
				now.roots.find((x) => x.placeholder === r.placeholder)?.entries.push(mark('removed', e));
		const knew = new Set(before.registrations.map(regKey));
		now.registrations = now.registrations.map((g) =>
			knew.has(regKey(g)) ? g : { ...g, change: 'added' },
		);
	}
	const live = now.roots.flatMap((r) => r.entries).filter((e) => e.change !== 'removed');
	const fileRows = live.filter((e) => e.kind === 'file');
	const bytes = fileRows.reduce((n, e) => n + (e.staged && e.size ? e.size : 0), 0);
	const on = choice(components);
	const sizes = (id: string) => {
		const fs = FIXTURE_COMPONENTS.find((c) => c.id === id)?.files ?? [];
		return {
			files: fs.length,
			bytes: UNSTAGED.has(id) ? 0 : fs.reduce((n, f) => n + f.raw, 0),
			unknown: UNSTAGED.has(id) ? fs.length : 0,
		};
	};
	return {
		target,
		renderer,
		product: FIXTURE_PRODUCT.slug === 'quill' ? 'Quill' : FIXTURE_PRODUCT.slug,
		source: retro ? 'compiled' : 'plan',
		components: [
			{
				id: 'program',
				name: 'Quill',
				required: true,
				on: true,
				default_on: true,
				files: 1,
				bytes: FIXTURE_TARGETS[short]?.exe.raw ?? 361_472,
				unknown: 0,
			},
			...FIXTURE_COMPONENTS.map((c) => ({
				id: c.id,
				name: c.name,
				required: c.required,
				on: c.required || on.has(c.id),
				default_on: c.required || c.defaultOn,
				...sizes(c.id),
			})),
		],
		roots: now.roots,
		registrations: now.registrations,
		totals: {
			files: fileRows.length,
			folders: live.length - fileRows.length,
			bytes,
			unknown: fileRows.filter((e) => !e.staged).length,
			free_sample: FREE,
			fits: bytes <= FREE,
			registrations: now.registrations.filter((g) => g.change !== 'removed').length,
			dropped: now.registrations.filter((g) => g.dropped).length,
		},
		notes: [],
		compared: Boolean(against),
	};
}
