// Tests the preview renderer: which look each target gets, interpolation, art, meters and the controls.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { Layout, LayoutNode } from './types';
import { STAGE, fill, lookFor, runtimeStep, type RenderOptions } from './model';
import { ArtSvg, LayoutPreview, PreviewTree } from './PreviewTree';

const renderTreeHtml = (root: LayoutNode, options: RenderOptions): string =>
	renderToStaticMarkup(<PreviewTree root={root} options={options} />);
const renderLayoutHtml = (layout: Layout, renderer: string): string =>
	renderToStaticMarkup(<LayoutPreview layout={layout} renderer={renderer} />);
const artSvg = (art: unknown, label?: string): string =>
	renderToStaticMarkup(<ArtSvg art={art} label={label} />);

const art = {
	width: 6,
	height: 10,
	scale: 4,
	rects: [
		[0, 0, 6, 1, '#aa0000'],
		[1, 4, 2, 2, '#ffffff'],
	],
};

const classic: LayoutNode = {
	kind: 'backdrop',
	props: {
		style: 'classic',
		title: 'Lieutenant Fizz',
		subtitle: 'Episode One',
		credit: 'Setup powered by Liminal Installer',
		taskbar: '{product.name} Setup',
	},
	children: [
		{
			kind: 'dialog',
			props: { title: 'Choose Destination Location', style: 'win32-classic' },
			children: [
				{
					kind: 'stack',
					props: { region: 'side' },
					children: [{ kind: 'image', props: { label: 'Fizz', art, panel: '#008080' } }],
				},
				{
					kind: 'stack',
					children: [
						{
							kind: 'text',
							props: { text: 'Version {product.version} on {target.id}', role: 'body' },
						},
						{
							kind: 'path',
							bind: 'install.path',
							props: { label: 'Destination Folder', browse: 'Browse…', hotkey: 'r' },
						},
						{
							kind: 'checklist',
							bind: 'components.selected',
							props: { label: 'Components', items: 'components', sunken: true },
						},
						{
							kind: 'billboard',
							props: {
								label: 'Highlights',
								captions: [
									{ title: 'Meet Ben', text: 'Ten years old.' },
									{ title: 'Two', text: 'Second.' },
								],
							},
						},
					],
				},
				{
					kind: 'stack',
					props: { region: 'footer', direction: 'row' },
					children: [
						{ kind: 'button', props: { label: 'Back', action: 'back', hotkey: 'B' } },
						{
							kind: 'button',
							props: { label: 'Next', action: 'next', default: true, hotkey: 'N' },
						},
						{ kind: 'button', props: { label: 'Cancel', action: 'cancel' } },
					],
				},
			],
		},
		{ kind: 'meter', bind: 'm.file', props: { label: 'Current file', source: 'file' } },
		{ kind: 'meter', bind: 'm.total', props: { label: 'Overall', source: 'total' } },
		{
			kind: 'meter',
			bind: 'm.free',
			props: { label: 'Free space', source: 'free_space', low_below: 0.05 },
		},
	],
};

const opts = {
	renderer: 'win32-classic',
	theme: 'fizz-win95',
	vars: { 'product.version': '2.3.4', 'product.name': 'Fizz', 'target.id': 'windows-x86_64' },
	state: {
		'components.selected': ['game'],
		'install.path': 'C:\\FIZZ',
		'm.file': 0.5,
		'm.total': 0.25,
		'm.free': 0.02,
	},
	components: [
		{ id: 'game', name: 'Game program', required: true },
		{ id: 'levels', name: 'Levels' },
	],
};

describe('lookFor', () => {
	const table: [string, string | null | undefined, string | undefined, string][] = [
		['tui-retro', undefined, undefined, 'dos'],
		['tui', undefined, undefined, 'dos'],
		['win16', undefined, undefined, 'win31'],
		['win16', 'fizz-modern', 'neutral', 'win31'],
		['win32-classic', undefined, undefined, 'win95'],
		['win32-classic', 'fizz-modern', undefined, 'win95'],
		['canvas', 'afterglow', undefined, 'afterglow'],
		['web', undefined, undefined, 'afterglow'],
		['canvas', 'neutral', undefined, 'neutral'],
		['canvas', null, 'neutral', 'neutral'],
		['web', 'fizz-modern', undefined, 'win11'],
		['canvas', null, 'win11', 'win11'],
		['tui', 'fizz-modern', undefined, 'dos'],
	];
	it.each(table)('%s with theme %s and style %s draws %s', (renderer, theme, style, look) => {
		expect(lookFor(renderer, theme, style)).toBe(look);
	});
	it('gives every look a stage size', () => {
		expect(STAGE.win31).toEqual({ w: 800, h: 600 });
		expect(Object.keys(STAGE).sort()).toEqual(
			['afterglow', 'dos', 'neutral', 'win11', 'win31', 'win32-modern', 'win95', 'winui3'].sort(),
		);
	});
});

describe('fill', () => {
	it('fills known placeholders only', () => {
		expect(fill('v{product.version} {unknown.thing}')).toBe('v1.0.0 {unknown.thing}');
		expect(fill('{target.id}', { 'target.id': 'dos-x86' })).toBe('dos-x86');
	});
});

describe('artSvg', () => {
	it('draws pixel rects and shapes as crisp inline SVG and rejects odd colours', () => {
		const svg = artSvg(art, 'Lt. Fizz');
		expect(svg).toContain('viewBox="0 0 6 10"');
		expect(svg).toContain('width="24" height="40"');
		expect(svg).toContain('shape-rendering="crispEdges"');
		expect(svg).toContain('<rect x="1" y="4" width="2" height="2" fill="#ffffff"></rect>');
		expect(svg).toContain('aria-label="Lt. Fizz"');
		expect(artSvg({ width: 2, height: 2, rects: [[0, 0, 1, 1, 'red" onload="x']] })).not.toContain(
			'onload',
		);
		expect(artSvg({ viewBox: [4, 4], shapes: [{ path: 'M0 0h4', stroke: '#fff' }] })).toContain(
			'<path d="M0 0h4"',
		);
		expect(artSvg(undefined)).toBe('');
	});
});

describe('the Windows 95 look draws what the Win32 setup program draws (D211)', () => {
	const html = renderTreeHtml(classic, opts);
	it('draws one window titled with the product on a plain desktop: no backdrop, credit or taskbar', () => {
		expect(html).toContain('pvWin95');
		expect(html).toContain('data-look="win95"');
		expect(html).toContain('data-w="1024" data-h="768"');
		expect(html).toContain('aria-label="Fizz Setup"');
		expect(html).toContain('pvWzWindow');
		expect(html).not.toContain('Lieutenant Fizz');
		expect(html).not.toContain('Episode One');
		expect(html).not.toContain('Setup powered by Liminal Installer');
		expect(html).not.toContain('Start');
	});
	it('makes the dialog title the bold page heading', () => {
		expect(html).toContain('<div class="pvWzHeading">Choose Destination Location</div>');
	});
	it('draws the teal banner with the product name, not the layout\'s pixel art, without a side picture', () => {
		expect(html).toContain('pvWzPlain');
		expect(html).toContain('<span class="pvWzName">Fizz</span>');
		expect(html).toContain('data-wizard-client="514x502"');
		expect(html).not.toContain('data-kind="image"');
		expect(html).not.toContain('pvWzStep');
	});
	it('labels Back and Next without arrows, in their own places', () => {
		expect(html).toContain('<u>B</u>ack</button>');
		expect(html).toContain('<u>N</u>ext</button>');
		expect(html).not.toContain('&gt;</button>');
		expect(html.match(/class="pvWzSlot[^"]*"/g)).toHaveLength(3);
		expect(html).toContain('pvDefault');
		expect(html).toContain('<u>r</u>');
	});
	it('interpolates placeholders from the run and never leaves one raw', () => {
		expect(html).toContain('Version 2.3.4 on windows-x86_64');
		expect(html).not.toContain('{product.');
		expect(html).not.toContain('{target.');
	});
	it('expands the component list and checks what the state selects', () => {
		expect(html).toContain('Game program');
		expect(html).toContain('Levels');
		expect(html.match(/pvBox on/g)).toHaveLength(1);
		expect(html).toContain('pvSunken');
	});
	it('leaves the stage\'s status meters out of a page that does not copy', () => {
		expect(html).not.toContain('Current file');
		expect(html).not.toContain('aria-valuenow="50"');
	});
	it('draws them in the page, ahead of it, on a commit page, as the compiler does', () => {
		const copying = renderTreeHtml(classic, { ...opts, wizard: { commit: true } });
		const at = copying.indexOf('class="pvWzPage"');
		expect(copying.indexOf('Current file')).toBeGreaterThan(at);
		expect(copying.indexOf('Current file')).toBeLessThan(copying.indexOf('Version 2.3.4'));
		expect(copying).toContain('aria-valuenow="50"');
		expect(copying).toContain('<span class="pvPct">25%</span>');
	});
	it('shows the first billboard caption', () => {
		expect(html).toContain('Meet Ben');
		expect(html).not.toContain('Second.');
	});
});

describe('a win32-classic page with a side picture', () => {
	const wizard = {
		side: { src: 'side.bmp', width: 164, height: 328 },
		step: { number: 1, total: 6 },
	};
	const html = renderTreeHtml(classic, { ...opts, wizard });
	it('draws the picture at the top left with the step over its foot, and sizes the window to it', () => {
		expect(html).toContain('<img class="pvWzPicture" src="side.bmp" alt="" width="164" height="328"/>');
		expect(html).toContain('<span class="pvWzStep">Step 1 of 6</span>');
		expect(html).toContain('data-wizard-client="500x380"');
		expect(html).not.toContain('pvWzPlain');
		expect(html).not.toContain('pvWzName');
	});
	it('puts the page beside the picture', () => {
		expect(html).toContain('left:178px;width:308px;height:314px');
	});
	it('matches its golden markup', () => {
		expect(html).toMatchSnapshot();
	});
});

describe('runtimeStep', () => {
	const steps = [
		{ id: 'welcome', kind: 'page', layout: 'welcome' },
		{ id: 'licence', kind: 'page', layout: 'licence' },
		{ id: 'check', kind: 'action', layout: null },
		{ id: 'folder', kind: 'page', layout: 'folder' },
		{ id: 'components', kind: 'page', layout: 'components' },
		{ id: 'ready', kind: 'page', layout: 'ready' },
		{ id: 'copying', kind: 'commit', layout: 'copying' },
		{ id: 'done', kind: 'finish', layout: 'done' },
	];
	it('counts the pages other than the finish, as the runtime does', () => {
		expect(runtimeStep(steps, 'welcome')).toEqual({ number: 1, total: 6 });
		expect(runtimeStep(steps, 'folder')).toEqual({ number: 3, total: 6 });
		expect(runtimeStep(steps, 'ready')).toEqual({ number: 5, total: 6 });
	});
	it('numbers the finish step last and gives a commit page or a step without a page no caption', () => {
		expect(runtimeStep(steps, 'done')).toEqual({ number: 6, total: 6 });
		expect(runtimeStep(steps, 'copying')).toBeNull();
		expect(runtimeStep(steps, 'check')).toBeNull();
		expect(runtimeStep(steps, 'nowhere')).toBeNull();
	});
});

describe('the DOS text-mode look', () => {
	const dosTree: LayoutNode = {
		kind: 'backdrop',
		props: { style: 'text-mode', title: '{product.name}  Setup', credit: 'Liminal Installer' },
		children: [
			{
				kind: 'stack',
				props: { region: 'side' },
				children: [
					{ kind: 'text', props: { text: 'Lt. Fizz', role: 'title' } },
					{
						kind: 'progress',
						props: { label: 'Setup steps', role: 'steps', value: 5, max: 8, text: 'Step 5 of 8' },
					},
				],
			},
			{
				kind: 'dialog',
				props: { title: 'Sound Card', border: 'double' },
				children: [
					{
						kind: 'stack',
						children: [
							{
								kind: 'radio',
								bind: 'sound.card',
								props: {
									label: 'Sound card',
									options: [
										{ id: 'none', label: 'No sound' },
										{ id: 'sbpro', label: 'Sound Blaster / Pro / 16' },
									],
								},
							},
							{
								kind: 'stack',
								props: { direction: 'row', group: 'fields' },
								children: [
									{ kind: 'field', bind: 'sound.port', props: { label: 'Port', default: '220' } },
								],
							},
							{ kind: 'meter', bind: 'm', props: { label: 'Total', source: 'total' } },
						],
					},
					{
						kind: 'stack',
						props: { region: 'footer', direction: 'row' },
						children: [{ kind: 'button', props: { label: 'OK', default: true, hotkey: 'O' } }],
					},
				],
			},
			{
				kind: 'stack',
				props: { region: 'hints', direction: 'row' },
				children: [{ kind: 'text', props: { key: 'Enter', text: 'Accept' } }],
			},
		],
	};
	const html = renderTreeHtml(dosTree, {
		renderer: 'tui-retro',
		theme: 'fizz-dos',
		vars: { 'product.name': 'Lt. Fizz' },
		state: { 'sound.card': 'sbpro', m: 0.5 },
	});
	it('draws the title bar, ░ backdrop, double-border dialog with the title in the border and key hints', () => {
		expect(html).toContain('pvDos');
		expect(html).toContain('data-w="960" data-h="600"');
		expect(html).toContain('Lt. Fizz  Setup');
		expect(html).toContain('░░░░');
		expect(html).toContain('[ Sound Card ]');
		expect(html).toContain('pvDosHints');
		expect(html).toContain('<span class="pvKeycap">Enter</span> Accept');
	});
	it('draws step progress, text-mode controls and a block meter', () => {
		expect(html).toContain('Step 5 of 8');
		expect(html.match(/<i class="pvOn">/g)).toHaveLength(5);
		expect(html).toContain('(•)');
		expect(html).toContain('( )');
		expect(html).toContain('&lt; <span class="pvHot">O</span>K &gt;');
		expect(html).toContain('█'.repeat(12));
		expect(html).toContain('pvGFields');
		expect(html).toContain('>220</span>');
	});
	it('marks the chosen radio row', () => {
		expect(html).toMatch(
			/pvChoice pvSel"[^>]*><span class="pvGlyph">\(•\)<\/span><span class="pvChoiceBody"><span class="pvChoiceLabel">Sound Blaster/,
		);
	});
});

describe('a picture along the bar', () => {
	const bar = (props: Record<string, unknown>): string =>
		renderTreeHtml(
			{ kind: 'window', children: [{ kind: 'progress', props }] },
			{ renderer: 'web', total: 0.5 } as RenderOptions,
		);

	it('draws it under the bar, hidden from screen readers', () => {
		const html = bar({ label: 'Overall', source: 'total', art });
		expect(html).toContain('aria-hidden="true" data-along=');
		expect(html).toContain('translateX(-');
		expect(html).toContain('<svg');
	});
	it('draws nothing extra without one', () => {
		expect(bar({ label: 'Overall', source: 'total' })).not.toContain('data-along');
	});
});

describe('Afterglow and Neutral', () => {
	const modern: LayoutNode = {
		kind: 'window',
		props: {
			title: 'Planboard Setup',
			style: 'afterglow',
			icon: { viewBox: [20, 20], shapes: [{ rect: [1, 1, 5, 5], fill: '#ffaa40' }] },
		},
		children: [
			{
				kind: 'stack',
				props: { region: 'side' },
				children: [
					{ kind: 'text', props: { text: 'Welcome', role: 'step-item', state: 'done' } },
					{ kind: 'text', props: { text: 'Components', role: 'step-item', state: 'current' } },
					{ kind: 'text', props: { text: 'Done', role: 'step-item', state: 'todo' } },
				],
			},
			{
				kind: 'stack',
				children: [
					{
						kind: 'checklist',
						bind: 'c',
						props: {
							label: 'Components',
							cards: true,
							items: [
								{ id: 'a', label: 'App', description: 'The app.', required: true, checked: true },
								{
									id: 'b',
									label: 'CLI',
									description: 'A tool.',
									badges: [{ text: 'Adds to PATH' }],
								},
							],
						},
					},
					{
						kind: 'meter',
						bind: 'm',
						props: { label: 'Overall', source: 'total', caption: '{progress.percent}%' },
					},
				],
			},
			{
				kind: 'stack',
				props: { region: 'footer', direction: 'row' },
				children: [
					{ kind: 'text', props: { text: 'No administrator needed', role: 'note' } },
					{ kind: 'button', props: { label: 'Install', default: true } },
				],
			},
		],
	};
	it('draws the dark rounded Afterglow window with a step list, cards and an accent bar', () => {
		const html = renderTreeHtml(modern, {
			renderer: 'canvas',
			theme: 'afterglow',
			vars: { 'progress.percent': '62' },
			state: { m: 0.62 },
		});
		expect(html).toContain('pvAfterglow');
		expect(html).toContain('data-w="1024" data-h="720"');
		expect(html).toContain('aria-current="step"');
		expect(html.match(/pvStateDone/g)).toHaveLength(1);
		expect(html).toContain('pvCards');
		expect(html).toContain('· required');
		expect(html).toContain('Adds to PATH');
		expect(html).toContain('style="width:62%"');
		expect(html).toContain('62%</span>');
		expect(html).toContain('No administrator needed');
		expect(html).toContain('pvDefault');
	});
	it('draws the same tree as Neutral for the Neutral theme', () => {
		const html = renderTreeHtml(modern, { renderer: 'canvas', theme: 'neutral' });
		expect(html).toContain('pvNeutral');
		expect(html).not.toContain('pvAfterglow');
	});
	it('uses a renderer override where one exists and escapes content', () => {
		const layout: Layout = {
			version: 1,
			id: 'x',
			root: {
				kind: 'text',
				props: { text: '<script>x</script>' },
				overrides: { web: { kind: 'text', props: { text: 'WEB' } } },
			},
		};
		expect(renderLayoutHtml(layout, 'canvas')).not.toContain('<script>');
		expect(renderLayoutHtml(layout, 'web')).toContain('WEB');
	});
	it('skips custom nodes outside canvas and web', () => {
		const layout: Layout = {
			version: 1,
			id: 'x',
			root: { kind: 'window', props: { title: 'T' }, children: [{ kind: 'custom' }] },
		};
		expect(renderLayoutHtml(layout, 'tui-retro')).not.toContain('Web content');
		expect(renderLayoutHtml(layout, 'canvas')).toContain('Drawn by the theme on a canvas');
		expect(renderLayoutHtml(layout, 'web')).toContain('Web content');
	});
});

describe('the Windows 11 look', () => {
	const stage: LayoutNode = {
		kind: 'backdrop',
		props: { style: 'win11', title: 'Lieutenant Fizz', subtitle: 'Episode One', credit: 'Powered' },
		children: [
			{
				kind: 'meter',
				bind: 'engine.meter.free_space',
				props: { label: 'Free space', source: 'free_space', region: 'status', warn_label: 'Low' },
			},
			{ kind: 'slot' },
		],
	};
	const page: LayoutNode = {
		kind: 'window',
		props: { title: 'Lieutenant Fizz Setup', style: 'win11' },
		children: [
			{
				kind: 'stack',
				props: { region: 'side' },
				children: [
					{ kind: 'text', props: { text: 'Welcome', role: 'step-item', state: 'done' } },
					{ kind: 'text', props: { text: 'Components', role: 'step-item', state: 'current' } },
				],
			},
			{
				kind: 'stack',
				children: [
					{
						kind: 'checklist',
						bind: 'c',
						props: {
							label: 'Components',
							cards: true,
							control: 'toggle',
							items: [
								{ id: 'a', label: 'Game', required: true, checked: true },
								{ id: 'b', label: 'Levels' },
							],
						},
					},
					{
						kind: 'checklist',
						bind: 'f',
						props: { label: 'After setup', items: [{ id: 'launch', label: 'Launch' }] },
					},
					{ kind: 'button', props: { label: 'Open README', variant: 'link' } },
					{
						kind: 'image',
						props: { label: 'Hero', art, panel: '#101040', variant: 'hero' },
					},
				],
			},
			{
				kind: 'stack',
				props: { region: 'footer', direction: 'row' },
				children: [
					{ kind: 'text', props: { text: 'No administrator', role: 'note' } },
					{ kind: 'button', props: { label: 'Next', default: true } },
				],
			},
		],
	};
	const html = (extra: Partial<RenderOptions> = {}): string =>
		renderToStaticMarkup(
			<LayoutPreview
				layout={{ version: 1, id: 'fizz-modern/components', root: page }}
				stage={{ version: 1, id: 'fizz-modern/stage', root: stage }}
				renderer="web"
				options={{ theme: 'fizz-modern', ...extra }}
			/>,
		);

	it('draws a Mica window with caption buttons, a rail and the status band', () => {
		const out = html();
		expect(out).toContain('data-look="win11"');
		expect(out).toContain('pvModern');
		expect(out).toContain('pvKWindow');
		expect(out).toContain('pvKCaption');
		expect(out).toContain('pvKRail');
		expect(out).toContain('pvKStatus');
		expect(out).toContain('aria-current="step"');
		expect(out).toContain('Lieutenant Fizz · Episode One');
	});

	it('in native fit is only the client area: no wall, caption bar, credit line or frame', () => {
		const out = html({ fit: 'native' });
		expect(out).toContain('data-native="true"');
		expect(out).toContain('data-accent="system"');
		for (const drawn of ['pvKWall', 'pvKTitle', 'pvKCaption', 'pvKMark', 'pvKCredit', 'Powered']) {
			expect(out).not.toContain(drawn);
		}
		expect(out).not.toContain('data-frame');
		// The page itself is still there.
		expect(out).toContain('pvKRail');
		expect(out).toContain('pvKFooter');
		// The stage look keeps drawing its own window.
		expect(html()).toContain('pvKCaption');
		expect(html()).not.toContain('data-native');
	});

	it('in native fit takes the system accent unless the theme keeps its own', () => {
		expect(html({ fit: 'native', accent: 'theme' })).toContain('data-accent="theme"');
	});

	it('follows the system scheme unless one is pinned', () => {
		expect(html()).toContain('data-scheme="system"');
		expect(html({ scheme: 'dark' })).toContain('data-scheme="dark"');
		expect(html({ scheme: 'light' })).toContain('data-scheme="light"');
	});

	it('draws optional components as toggles and other checklists as checkboxes', () => {
		const out = html();
		expect(out.match(/pvSwitch/g)?.length).toBe(2);
		expect(out).toContain('pvToggles');
		expect(out).toContain('pvLocked');
		expect(out.match(/pvBox/g)?.length).toBe(1);
	});

	it('draws a link button and a hero image', () => {
		const out = html();
		expect(out).toContain('pvLink');
		expect(out).toContain('pvHero');
	});

	it('badges free space as Low when the drive is nearly full', () => {
		expect(html({ live: { freeSpace: 0.02 } })).toContain('pvLow');
		expect(html({ live: { freeSpace: 0.6 } })).not.toContain('pvLow');
	});
});

describe('a button the page switched off', () => {
	const tree: LayoutNode = {
		kind: 'dialog',
		props: { title: 'Page' },
		children: [
			{ kind: 'button', props: { label: 'Next', action: 'next' } },
			{ kind: 'button', props: { label: 'Back', action: 'back' } },
		],
	};
	it('is a disabled button only while the page runs and says so', () => {
		const html = renderTreeHtml(tree, {
			renderer: 'web',
			interact: { mode: 'run', isDisabled: (n) => n.props?.action === 'next' },
		});
		expect(html.match(/<button[^>]*disabled=""/g)).toHaveLength(1);
		expect(html).toContain('data-action="next"');
		const idle = renderTreeHtml(tree, {
			renderer: 'web',
			interact: { mode: 'edit', isDisabled: () => true },
		});
		expect(idle).not.toContain('disabled=""');
	});
});

describe('the Windows 3.1 look', () => {
	const html = renderTreeHtml(classic, { ...opts, renderer: 'win16', theme: 'fizz-win95' });
	it('draws the 3.1 frame: system-menu box, no close button, no taskbar, no side column', () => {
		expect(html).toContain('pvWin31');
		expect(html).toContain('data-look="win31"');
		expect(html).toContain('data-w="800" data-h="600"');
		expect(html).toContain('pvW31Sys');
		expect(html).toContain('pvW31Client');
		expect(html).toContain('Choose Destination Location');
		expect(html).not.toContain('pvWClose');
		expect(html).not.toContain('pvWzBanner');
		expect(html).not.toContain('Start');
	});
	it('draws buttons without the arrows of Windows 95 and meters as gauges with a percentage', () => {
		expect(html).toContain('<u>N</u>ext</button>');
		expect(html).toContain('<u>B</u>ack</button>');
		expect(html).not.toContain('&gt;</button>');
		expect(html).toContain('pvBarFill');
		expect(html).toContain('Current file 50%');
		expect(html).not.toContain('pvVmeter');
	});
	it('differs from the Windows 95 look the same page gets on win32-classic', () => {
		const win95 = renderTreeHtml(classic, opts);
		expect(win95).toContain('data-look="win95"');
		expect(win95).toContain('pvWzBanner');
		expect(win95).not.toContain('pvW31Sys');
	});
	it('matches its golden markup', () => {
		expect(html).toMatchSnapshot();
	});
});

describe('golden markup of each look', () => {
	const page: LayoutNode = {
		kind: 'window',
		props: { title: 'Welcome' },
		children: [
			{ kind: 'text', props: { text: 'Welcome to {product.name}', role: 'heading' } },
			{ kind: 'meter', props: { label: 'Overall progress', source: 'total' } },
			{ kind: 'button', props: { label: 'Next', action: 'next', default: true, hotkey: 'n' } },
		],
	};
	it.each([
		['tui-retro', 'fizz-dos'],
		['win16', 'fizz-win95'],
		['win32-classic', 'fizz-win95'],
		['canvas', 'afterglow'],
		['web', 'neutral'],
		['web', 'fizz-modern'],
	])('%s with %s', (renderer, theme) => {
		expect(renderTreeHtml(page, { renderer, theme })).toMatchSnapshot();
	});
});

describe('web and canvas previews', () => {
	const custom: LayoutNode = {
		kind: 'window',
		props: { title: 'Game' },
		children: [{ kind: 'custom', props: { id: 'game' } }],
	};
	it('carry a badge naming the renderer', () => {
		const canvas = renderTreeHtml(custom, { renderer: 'canvas', theme: 'afterglow' });
		const web = renderTreeHtml(custom, { renderer: 'web', theme: 'afterglow' });
		expect(canvas).toContain('data-renderer-badge="canvas"');
		expect(canvas).toContain('Canvas renderer');
		expect(web).toContain('data-renderer-badge="web"');
		expect(web).toContain('Web renderer');
	});
	it('draw a custom node by what hosts it', () => {
		expect(renderTreeHtml(custom, { renderer: 'canvas' })).toContain(
			'Drawn by the theme on a canvas',
		);
		expect(renderTreeHtml(custom, { renderer: 'web' })).toContain('Web content');
	});
	it('leave the badge off when asked, and never badge another renderer', () => {
		expect(renderTreeHtml(custom, { renderer: 'web', badge: false })).not.toContain(
			'data-renderer-badge',
		);
		expect(renderTreeHtml(custom, { renderer: 'win16' })).not.toContain('data-renderer-badge');
		expect(renderTreeHtml(custom, { renderer: 'tui' })).not.toContain('data-kind="custom"');
	});
});
