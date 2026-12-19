// The browser demo's stand-in for the product backend: the fields, the icons and the identity, from fixtures.
//
// The desktop never uses this. The identity is `li_build::identity::for_target` in Rust (D212); here a small copy of its
// answer lets the Product card and the "What SETUP.EXE will show" panel be seen and tested in a browser. The icon pictures
// are the art in `assets/icons/dist`, with the document icon standing in for a file the person chose.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { StudioError } from './api';
import type { ProductApi } from './productApi';
import type {
	FieldProblem,
	IconPreview,
	IconView,
	IdentityView,
	NamedValue,
	ProductData,
	ProductView,
} from './types';

const art = import.meta.glob(
	'../../../../assets/icons/dist/{installer,uninstaller,document}-{16,32,48}.png',
	{ query: '?url', import: 'default', eager: true },
) as Record<string, string>;

const picture = (name: string, size: number) =>
	Object.entries(art).find(([path]) => path.endsWith(`/${name}-${size}.png`))?.[1] ?? '';

const previewsOf = (name: string, bits: number): IconPreview[] =>
	[16, 32, 48].map((size) => ({ size, bits, data_url: picture(name, size) }));

const RANK = ['win32', 'win16', 'dos'];

const FIELDS = [
	'name',
	'publisher',
	'description',
	'homepage',
	'support',
	'copyright',
	'licence',
	'licence_id',
	'readme',
] as const;

export interface DemoProductInit {
	/** The text of `installer.toml`, for the first values. */
	installer: string;
	/** The targets, as the demo's table has them. */
	targets: () => { full_id: string; id: string; renderer: string }[];
	/** The path the demo's picker answers, since a browser has no native dialog. */
	picked?: string;
}

export interface DemoProduct extends ProductApi {
	snapshot(): string;
	restore(text: string | undefined): void;
}

function readFields(text: string): ProductData {
	const section = /^\[product\]\n([\s\S]*?)(?=^\[|$(?![\s\S]))/m.exec(text)?.[1] ?? '';
	const get = (key: string) =>
		new RegExp(`^${key}\\s*=\\s*"([^"]*)"`, 'm').exec(section)?.[1] ?? '';
	return {
		id: get('id'),
		name: get('name'),
		publisher: get('publisher'),
		version: '1.0.0',
		description: get('description'),
		homepage: get('homepage'),
		support: get('support'),
		copyright: get('copyright'),
		licence: get('licence'),
		licence_id: get('licence_id'),
		readme: get('readme'),
		icon: get('icon'),
		uninstall_icon: get('uninstall_icon'),
	};
}

/** The pictures a demo icon shows: the bundled art, or the document icon for a file the person chose. */
function iconView(field: 'icon' | 'uninstall_icon', path: string): IconView {
	const bundled = field === 'icon' ? 'installer' : 'uninstaller';
	const own = path !== '';
	const readable = !path.includes('broken');
	const name = own ? 'document' : bundled;
	return {
		field,
		...(own ? { path } : {}),
		is_default: !own,
		readable: !own || readable,
		images: readable
			? [16, 32, 48].flatMap((size) => [
					{ width: size, height: size, bits: 8, png: false, bytes: size * size },
					{ width: size, height: size, bits: 32, png: false, bytes: size * size * 4 },
				])
			: [],
		previews: own && !readable ? [] : previewsOf(name, 32),
		...(own && !readable
			? {}
			: { sixteen_colour: { size: 32, bits: 4, data_url: picture(name, 32) } }),
	};
}

/** The checks about a product the backend would report for what is typed and picked. */
function problemsOf(
	product: ProductData,
	targets: { id: string; renderer: string }[],
): FieldProblem[] {
	const out: FieldProblem[] = [];
	const error = (field: string, code: string, message: string) =>
		out.push({
			field,
			problem: { severity: 'error', scope: 'file:installer.toml', message, code },
		});
	for (const key of ['homepage', 'support'] as const) {
		const url = product[key];
		if (url && !/^https?:\/\/[^\s/]+/.test(url))
			error(
				key,
				'bad-url',
				`product.${key} \`${url}\` is not usable: it must start with http:// or https://`,
			);
	}
	for (const key of ['icon', 'uninstall_icon'] as const) {
		const path = product[key];
		if (!path) continue;
		if (path.includes('broken'))
			error(key, 'bad-icon', `product.${key} \`${path}\`: not an icon file`);
		if (path.includes('modern'))
			for (const t of targets.filter((x) => x.renderer === 'win32-classic'))
				error(
					key,
					'icon-no-classic',
					`product.${key} \`${path}\` has no 32 by 32 image at 8 bits or fewer, which Windows 95 needs (target \`${t.id}\`)`,
				);
	}
	return out;
}

export function demoProduct(
	init: DemoProductInit,
	changed: (label: string, snapshotBefore: string) => void,
): DemoProduct {
	let product = readFields(init.installer);
	const kindOf = (renderer: string, id = 'windows-x86') =>
		renderer === 'win32-classic' && id === 'windows-x86'
			? 'win32'
			: renderer === 'win16'
				? 'win16'
				: renderer === 'tui-retro'
					? 'dos'
					: 'package';
	const view = (): ProductView => ({
		product,
		setup_icon: iconView('icon', product.icon),
		uninstall_icon: iconView('uninstall_icon', product.uninstall_icon),
		problems: problemsOf(product, init.targets()),
		// The backend puts the targets with the most to show first: Windows 95 and later, Windows 3.1, then DOS.
		identity_targets: init
			.targets()
			.filter((x) => kindOf(x.renderer, x.id) !== 'package')
			.sort(
				(a, b) => RANK.indexOf(kindOf(a.renderer, a.id)) - RANK.indexOf(kindOf(b.renderer, b.id)),
			)
			.map((x) => x.full_id),
	});
	const snapshot = () => JSON.stringify(product);
	const edit = async <T>(label: string, work: () => T): Promise<T> => {
		const before = snapshot();
		const result = work();
		changed(label, before);
		return result;
	};
	const identity = (target: string): IdentityView => {
		const t = init.targets().find((x) => x.full_id === target || x.id === target);
		if (!t) throw new StudioError('not_found', `target \`${target}\``);
		const kind = kindOf(t.renderer, t.id);
		const retro = kind === 'win32' || kind === 'win16';
		const p = product;
		const copyright = p.copyright || `© ${p.publisher}`;
		const setup = retro ? iconView('icon', p.icon) : undefined;
		const uninstall = retro ? iconView('uninstall_icon', p.uninstall_icon) : undefined;
		const pairs = (rows: [string, string][]): NamedValue[] =>
			rows.map(([name, value]) => ({ name, value }));
		const arp: [string, string][] = [
			['DisplayName', p.name],
			['DisplayVersion', '1.0.0'],
			['Publisher', p.publisher],
			...(p.homepage ? [['URLInfoAbout', p.homepage] as [string, string]] : []),
			...(p.support ? [['HelpLink', p.support] as [string, string]] : []),
			...(p.readme ? [['Readme', p.readme] as [string, string]] : []),
		];
		return {
			target: t.full_id,
			kind,
			name: p.name,
			publisher: p.publisher,
			version: '1.0.0',
			version_known: true,
			description: p.description || p.name,
			copyright,
			from_default: [
				...(p.description ? [] : ['description']),
				...(p.copyright ? [] : ['copyright']),
				...(retro && !p.icon ? ['icon'] : []),
				...(retro && !p.uninstall_icon ? ['uninstall_icon'] : []),
			],
			...(kind === 'win32'
				? {
						version_tab: {
							strings: pairs([
								['CompanyName', p.publisher],
								['FileDescription', `${p.name} Setup`],
								['FileVersion', '1.0.0'],
								['InternalName', 'SETUP'],
								['LegalCopyright', copyright],
								['OriginalFilename', 'SETUP.EXE'],
								['ProductName', p.name],
								['ProductVersion', '1.0.0'],
								['Comments', 'Made with Liminal Installer'],
							]),
							fixed_version: '1.0.0.0',
							execution_level: 'RequireAdministrator',
						},
					}
				: {}),
			...(setup ? { setup_icon: setup } : {}),
			...(uninstall ? { uninstall_icon: uninstall } : {}),
			...(retro
				? { title_install: `${p.name} Setup`, title_uninstall: `${p.name} Uninstall` }
				: {}),
			arp: kind === 'win32' ? pairs(arp) : [],
			start_menu: retro
				? [
						{ name: `Uninstall ${p.name}`, target: 'UNINST.EXE /U', from: 'runtime' },
						...(p.readme ? [{ name: 'Read me', target: p.readme, from: 'readme' }] : []),
					]
				: [],
			names: {
				zip: `fizz-1.0.0-${t.id}.zip`,
				floppy: `fizz-1.0.0-${t.id}-1440.img`,
				readme: 'README.TXT',
				setup: retro || kind === 'dos' ? 'SETUP.EXE' : '',
			},
			warnings: [],
			errors: [],
		};
	};
	return {
		snapshot,
		restore: (text) => {
			if (text) product = JSON.parse(text) as ProductData;
		},
		getProduct: async () => view(),
		setProductField: (field, value, label) =>
			edit(label, () => {
				if (!(FIELDS as readonly string[]).includes(field))
					throw new StudioError('invalid_input', `\`${field}\` is not one the Studio edits`);
				if (/[\r\n]/.test(value))
					throw new StudioError('invalid_input', `invalid ${field}: it is one line`);
				const text = value.trim();
				if (text === '' && (field === 'name' || field === 'publisher'))
					throw new StudioError('invalid_input', `invalid ${field}: a product needs one`);
				product = { ...product, [field]: text };
				return view();
			}),
		setProductIcon: (field, path, label) =>
			edit(label, () => {
				if (field !== 'icon' && field !== 'uninstall_icon')
					throw new StudioError('invalid_input', `\`${field}\` is not an icon field`);
				if (path !== null && !path.toLowerCase().endsWith('.ico'))
					throw new StudioError('invalid_input', 'invalid icon: it must be an .ico file');
				// The backend copies the file beside `installer.toml` and names it there.
				const name = path === null ? '' : (path.split(/[\\/]/).pop() ?? '');
				product = { ...product, [field]: name };
				return view();
			}),
		installerIdentity: async (target) => identity(target),
		pickIconFile: async () => init.picked ?? '/home/you/art/fizz.ico',
	};
}
