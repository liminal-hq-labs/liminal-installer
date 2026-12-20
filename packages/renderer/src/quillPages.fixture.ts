// The Quill setup pages the real Win32 renders show (runtime-options/WP-RTO-2), as layouts a preview draws.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { LayoutNode } from './types';
import type { RenderOptions } from './model';

const text = (value: string): LayoutNode => ({
	kind: 'text',
	props: { role: 'body', text: value },
});
const bar = (): LayoutNode => ({
	kind: 'stack',
	props: { region: 'footer', direction: 'row' },
	children: [
		{ kind: 'button', props: { label: 'Back', action: 'back', hotkey: 'B' } },
		{ kind: 'button', props: { label: 'Next', action: 'next', default: true, hotkey: 'N' } },
		{ kind: 'button', props: { label: 'Cancel', action: 'cancel' } },
	],
});
const page = (title: string, body: LayoutNode[], footer = bar()): LayoutNode => ({
	kind: 'dialog',
	props: { title },
	children: [{ kind: 'stack', children: body }, footer],
});

/** The seven pages of Quill's flow, keyed as the evidence files name them. */
export const QUILL_PAGES: Record<string, { root: LayoutNode; step: number; commit?: boolean }> = {
	'1-welcome': {
		step: 1,
		root: page(
			'Welcome',
			[
				text(
					'Welcome to the {product.name} Setup program. This program will install {product.name} on your computer.\n\n',
				),
				text(
					'It is strongly recommended that you exit all other programs before running this Setup program.',
				),
				text(
					'Click Cancel to quit Setup and close any programs you have running. Click Next to continue with the Setup program.',
				),
				text('Version {product.version}'),
			],
			{
				...bar(),
				children: [
					{ kind: 'button', props: { label: 'Next', action: 'next', default: true, hotkey: 'N' } },
					{ kind: 'button', props: { label: 'Cancel', action: 'cancel' } },
				],
			},
		),
	},
	'2-licence': {
		step: 2,
		root: page('Software License Agreement', [
			text(
				'Please read the following license agreement. Press the PAGE DOWN key to see the rest of the agreement.',
			),
			{
				kind: 'text',
				props: {
					role: 'document',
					text: 'QUILL LICENCE\n\nQuill is licensed under either of these, at your option:\n  * The Apache License, Version 2.0\n  * The MIT licence\n(c) Copyright 2026 Liminal HQ, Scott Morris\n\nThe full texts are in LICENCE.TXT in the install folder.',
				},
			},
			{
				kind: 'radio',
				bind: 'licence',
				props: {
					label: 'Licence acceptance',
					options: [
						{ id: 'accept', label: 'I accept the agreement' },
						{ id: 'decline', label: 'I do not accept the agreement' },
					],
					default: 'accept',
				},
			},
		]),
	},
	'3-folder': {
		step: 3,
		root: page('Choose Destination Location', [
			text('Setup will install {product.name} in the following folder.\n\n'),
			text(
				'To install to this folder, click Next. To install to a different folder, click Browse and choose another folder.',
			),
			text('You can choose not to install {product.name} by clicking Cancel to exit Setup.'),
			{
				kind: 'path',
				bind: 'install.path',
				props: { label: 'Destination Folder', browse: 'Browse…', hotkey: 'r' },
			},
		]),
	},
	'4-components': {
		step: 4,
		root: page('Select Components', [
			text(
				'Select the components you want to install, and clear the components you do not want to install.',
			),
			{
				kind: 'checklist',
				bind: 'components.selected',
				props: {
					label: 'Components',
					items: [
						{ id: 'app', label: 'Quill', required: true },
						{ id: 'pdf', label: 'Print to PDF', checked: true },
						{ id: 'pics', label: 'Pictures', checked: true },
						{ id: 'help', label: 'Quill Help', checked: true },
						{ id: 'readme', label: 'Read Me, licence and notices', required: true },
						{ id: 'dict', label: 'Spelling dictionaries (English: Canada, US, UK)', checked: true },
						{ id: 'samples', label: 'Sample documents', checked: true },
						{ id: 'rtf', label: 'Open .RTF files with Quill' },
						{ id: 'txt', label: 'Open .TXT files with Quill' },
					],
				},
			},
			text('Space required: 415 KB\n\n'),
			text('Space available: 45002.1 MB'),
		]),
	},
	'4b-ready': {
		step: 5,
		root: page('Start Copying Files', [
			text(
				'Setup has enough information to start copying the program files. If you want to review or change any settings, click Back. If you are satisfied with the settings, click Next to begin copying files.',
			),
			text('12 files, 415 KB in 7 components\n\n'),
			text('Destination: C:\\Program Files (x86)\\Quill'),
		]),
	},
	'5-installing': {
		step: 0,
		commit: true,
		root: page(
			'Setup Status',
			[
				{ kind: 'meter', bind: 'm.file', props: { label: 'Current file', source: 'file' } },
				{ kind: 'meter', bind: 'm.total', props: { label: 'Overall progress', source: 'total' } },
				{
					kind: 'meter',
					bind: 'm.free',
					props: { label: 'Free space after install', source: 'free_space' },
				},
				text('{product.name} Setup is performing the requested operations. Copying EN.DIC'),
				{
					kind: 'billboard',
					props: {
						captions: [
							{
								text: 'Welcome to {product.name} — A few moments while Setup copies everything into place.',
							},
						],
					},
				},
			],
			{
				...bar(),
				children: [{ kind: 'button', props: { label: 'Cancel', action: 'cancel' } }],
			},
		),
	},
	'6-finish': {
		step: 6,
		root: page(
			'Setup Complete',
			[
				text('Setup has finished installing {product.name} on your computer.\n\n'),
				{
					kind: 'checklist',
					bind: 'after',
					props: { label: 'After setup', items: [{ id: 'launch', label: 'Launch Quill' }] },
				},
			],
			{
				...bar(),
				children: [
					{
						kind: 'button',
						props: { label: 'Finish', action: 'finish', default: true, hotkey: 'F' },
					},
				],
			},
		),
	},
};

/** One of Quill's pages. */
export function quillPage(name: string): { root: LayoutNode; step: number; commit?: boolean } {
	const found = QUILL_PAGES[name];
	if (!found) throw new Error(`no Quill page named ${name}`);
	return found;
}

/** The options that draw a Quill page: the modern Win32 wizard, with the run's sample values. */
export const quillOptions = (name: string, extra: Partial<RenderOptions> = {}): RenderOptions => {
	const { step, commit } = quillPage(name);
	return {
		renderer: 'win32-classic',
		win32Look: 'modern',
		theme: 'quill-classic',
		vars: {
			'product.name': 'Quill',
			'product.version': '1.0.0',
			'install.path': 'C:\\Program Files (x86)\\Quill',
		},
		state: {
			'install.path': 'C:\\Program Files (x86)\\Quill',
			'components.selected': ['app', 'pdf', 'pics', 'help', 'readme', 'dict', 'samples'],
			'm.file': 0.18,
			'm.total': 0.18,
			'm.free': 1,
		},
		wizard: { step: step ? { number: step, total: 6 } : null, commit: commit === true },
		...extra,
	};
};
