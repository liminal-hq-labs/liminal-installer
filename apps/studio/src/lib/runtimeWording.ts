// Words the codes and numbers of the runtime commands. The rules are the backend's (D241); this holds none.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t, tn, type MessageId } from '../i18n/messages';
import { formatLocale } from '../i18n/active';
import type {
	BelowReach,
	Certainty,
	NeedCode,
	NoteCode,
	OptionStatus,
	OsFloor,
	OsRowId,
	Outcome,
	PreviewKind,
	RuntimeOption,
	Size,
} from './types';

const OPTION_NAME: Record<string, MessageId> = {
	'dos-text': 'runtime.option.dos-text',
	win16: 'runtime.option.win16',
	'win32-classic': 'runtime.option.win32-classic',
	'win32-modern': 'runtime.option.win32-modern',
	'web-native': 'runtime.option.web-native',
	winui3: 'runtime.option.winui3',
	lintel: 'runtime.option.lintel',
};

/** The plain name of an option id; an id this build does not know is shown as it is. */
export function optionName(id: string): string {
	const known = OPTION_NAME[id];
	return known ? t(known) : id;
}

/** The name a target's runtime goes by: its option's, or, for a renderer that has none, the renderer. */
export function runtimeName(option: string | null, renderer: string): string {
	return option ? optionName(option) : t('runtime.option.none', { renderer });
}

const STATUS: Record<OptionStatus, MessageId> = {
	ready: 'runtime.status.ready',
	experimental: 'runtime.status.experimental',
	placeholder: 'runtime.status.placeholder',
};
export const statusText = (status: OptionStatus): string => t(STATUS[status]);

const NEED: Record<NeedCode, MessageId> = {
	webview2: 'runtime.needs.webview2',
	unknown: 'runtime.needs.unknown',
};
/** What an option needs on the machine, one phrase for each code, or "Nothing". */
export const needsText = (needs: NeedCode[]): string =>
	needs.length === 0 ? t('runtime.needs.none') : needs.map((n) => t(NEED[n])).join('; ');

const NOTE: Record<NoteCode, MessageId> = {
	'ships-windows-app-sdk': 'runtime.note.ships-windows-app-sdk',
	'runtime-may-outweigh-product': 'runtime.note.runtime-may-outweigh-product',
	'size-measured-at-build': 'runtime.note.size-measured-at-build',
	'older-windows-keeps-classic': 'runtime.note.older-windows-keeps-classic',
	'draws-own-title-bar': 'runtime.note.draws-own-title-bar',
	'no-backdrop': 'runtime.note.no-backdrop',
	'linux-window-not-built': 'runtime.note.linux-window-not-built',
};
export const noteText = (note: NoteCode): string => t(NOTE[note]);

const BELOW: Record<BelowReach, MessageId> = {
	'not-applicable': 'runtime.below.not-applicable',
	'classic-look': 'runtime.below.classic-look',
	'fallback-or-message': 'runtime.below.fallback-or-message',
	unknown: 'runtime.below.unknown',
};
export const belowText = (below: BelowReach): string => t(BELOW[below]);

/** "Windows 95 and later", "Windows 10, build 17763 and later, 64-bit only", "Linux, 64-bit only". */
export function reachText(floor: OsFloor): string {
	const base =
		floor.name === 'dos'
			? t('runtime.reach.dos')
			: floor.name === 'windows31'
				? t('runtime.reach.windows31')
				: floor.name === 'windows95'
					? t('runtime.reach.windows95')
					: floor.name === 'windows10'
						? floor.build === null
							? t('runtime.reach.windows10any')
							: t('runtime.reach.windows10', { build: floor.build })
						: floor.name === 'linux'
							? t('runtime.reach.linux')
							: t('runtime.reach.unknown');
	return floor.x64_only ? `${base}, ${t('runtime.reach.x64')}` : base;
}

const KB = 1024;
const MB = 1_000_000;

/** A byte count as the Studio says it: KB under a million bytes, MB above, with at most one decimal. */
export function byteText(bytes: number): string {
	const number = (value: number) =>
		new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 1 }).format(value);
	if (bytes >= MB) return t('runtime.size.mb', { count: number(bytes / MB) });
	if (bytes >= KB) return t('runtime.size.kb', { count: number(Math.round(bytes / KB)) });
	return t('runtime.size.bytes', { count: number(bytes) });
}

/** The Size line: the number, whether it was measured or an estimate, and how much smaller it is compressed. */
export function sizeText(size: Size): string {
	if (size.kind === 'unknown' || size.bytes === null) return t('runtime.size.unknown');
	const head = t(size.kind === 'measured' ? 'runtime.size.measured' : 'runtime.size.estimate', {
		size: byteText(size.bytes),
	});
	const parts = [head];
	if (size.files !== null && size.files > 1) parts.push(tn('runtime.size.files', size.files));
	if (size.compressed_bytes !== null)
		parts.push(t('runtime.size.compressed', { size: byteText(size.compressed_bytes) }));
	return parts.join(', ');
}

const OS: Record<OsRowId, MessageId> = {
	windows9x: 'runtime.os.windows9x',
	'nt4-and2000': 'runtime.os.nt4-and2000',
	xp: 'runtime.os.xp',
	'vista-to81': 'runtime.os.vista-to81',
	'windows10-before1809': 'runtime.os.windows10-before1809',
	'windows10-from1809': 'runtime.os.windows10-from1809',
	windows11: 'runtime.os.windows11',
	'windows10-and11-x86': 'runtime.os.windows10-and11-x86',
	'windows11-arm64': 'runtime.os.windows11-arm64',
};
export const osText = (id: OsRowId): string => t(OS[id]);

const OUTCOME: Record<Outcome, MessageId> = {
	'classic-look': 'runtime.outcome.classic-look',
	'themed-controls-classic-layout': 'runtime.outcome.themed-controls-classic-layout',
	'modern-look': 'runtime.outcome.modern-look',
	'web-window': 'runtime.outcome.web-window',
	'winui-window': 'runtime.outcome.winui-window',
	'canvas-window': 'runtime.outcome.canvas-window',
	'runs-fallback': 'runtime.outcome.runs-fallback',
	message: 'runtime.outcome.message',
	'not-built': 'runtime.outcome.not-built',
};
export const outcomeText = (outcome: Outcome): string => t(OUTCOME[outcome]);

const CERTAINTY: Record<Certainty, MessageId> = {
	verified: 'runtime.certainty.verified',
	'by-reading': 'runtime.certainty.by-reading',
	'not-verified': 'runtime.certainty.not-verified',
};
export const certaintyText = (certainty: Certainty): string => t(CERTAINTY[certainty]);

const FIELD_LABEL: Record<string, MessageId> = {
	'win32.look': 'runtime.field.win32.look',
	'win32.accent': 'runtime.field.win32.accent',
	'window.titlebar': 'runtime.field.window.titlebar',
	'window.backdrop': 'runtime.field.window.backdrop',
	'window.solid_when_unfocused': 'runtime.field.window.solid_when_unfocused',
	'window.accent': 'runtime.field.window.accent',
	'window.webview2': 'runtime.field.window.webview2',
};
const FIELD_NOTE: Record<string, MessageId> = {
	'win32.look': 'runtime.field.note.win32.look',
	'window.solid_when_unfocused': 'runtime.field.note.window.solid_when_unfocused',
};
export const fieldLabel = (key: string): string => {
	const known = FIELD_LABEL[key];
	return known ? t(known) : key;
};
export const fieldNote = (key: string): string | null => {
	const known = FIELD_NOTE[key];
	return known ? t(known) : null;
};

const VALUE: Record<string, MessageId> = {
	auto: 'runtime.value.auto',
	classic: 'runtime.value.classic',
	modern: 'runtime.value.modern',
	system: 'runtime.value.system',
	theme: 'runtime.value.theme',
	native: 'runtime.value.native',
	custom: 'runtime.value.custom',
	mica: 'runtime.value.mica',
	acrylic: 'runtime.value.acrylic',
	none: 'runtime.value.none',
	fallback: 'runtime.value.fallback',
	bootstrap: 'runtime.value.bootstrap',
	require: 'runtime.value.require',
	true: 'runtime.value.true',
	false: 'runtime.value.false',
};
/** A setting's value in words; a value this build does not know is shown as it is. */
export const valueText = (value: string): string => {
	const known = VALUE[value];
	return known ? t(known) : value;
};

/** What a card draws to show an option: the renderer and settings the preview takes, and the frame Windows would add. */
export interface PreviewSpec {
	renderer: string;
	win32Look?: 'classic' | 'modern' | 'auto';
	/** A frame the preview draws round a page that is only a client area (D229); never passed by a runner. */
	frame?: 'win11' | 'win10' | 'classic' | 'none';
	/** A host of this natural size, scaled down to fit, for a page the renderer draws at the window's size. */
	natural?: { w: number; h: number };
	placeholder?: 'lintel';
	/** The renderer's own badge says something the card relies on (WinUI 3 draws its own controls). */
	badge?: boolean;
	/**
	 * The page is the Lintel runner's own frame when the backend can draw one (D275); the rest of the spec is the
	 * approximate look drawn otherwise, badged as such.
	 */
	lintel?: boolean;
}

/** The size of the window a native-fit page is drawn in for a preview, as the runner's default. */
export const NATURAL_WINDOW = { w: 760, h: 500 } as const;

const SPEC: Record<PreviewKind, PreviewSpec> = {
	'dos-text': { renderer: 'tui-retro' },
	win31: { renderer: 'win16' },
	win95: { renderer: 'win32-classic', win32Look: 'classic' },
	'win32-modern': { renderer: 'win32-classic', win32Look: 'modern', frame: 'win11' },
	'native-fit': {
		renderer: 'web',
		frame: 'win11',
		natural: NATURAL_WINDOW,
		badge: false,
	},
	'winui-approximate': {
		renderer: 'winui3',
		frame: 'win11',
		natural: NATURAL_WINDOW,
		badge: true,
	},
	'lintel-frame': {
		renderer: 'web',
		frame: 'win11',
		natural: NATURAL_WINDOW,
		badge: false,
		lintel: true,
	},
	placeholder: { renderer: 'canvas', placeholder: 'lintel' },
};

/**
 * How an option's card draws the project's first page: the option's own `preview` kind says which look. A window
 * on Linux (the option reaches Linux) has no Windows frame round it.
 */
export function previewForOption(option: Pick<RuntimeOption, 'preview' | 'reach'>): PreviewSpec {
	const spec = SPEC[option.preview];
	return option.reach.name === 'linux' && spec.frame ? { ...spec, frame: 'none' } : spec;
}

/**
 * How a row of the matrix draws the page, from what the matrix says a person sees there; null when no
 * window shows. `fallbackRenderer` is the renderer of the target that runs in the fallback's place.
 */
export function previewForOutcome(
	outcome: Outcome,
	row: OsRowId,
	fallbackRenderer: string | null,
): PreviewSpec | null {
	const frame: PreviewSpec['frame'] =
		row === 'windows11' || row === 'windows11-arm64'
			? 'win11'
			: row === 'windows10-from1809' ||
				  row === 'windows10-before1809' ||
				  row === 'windows10-and11-x86'
				? 'win10'
				: 'classic';
	switch (outcome) {
		case 'classic-look':
		case 'themed-controls-classic-layout':
			return { renderer: 'win32-classic', win32Look: 'classic' };
		case 'modern-look':
			return { renderer: 'win32-classic', win32Look: 'modern', frame };
		case 'web-window':
			return { renderer: 'web', frame, natural: NATURAL_WINDOW, badge: false };
		case 'winui-window':
			return { renderer: 'winui3', frame, natural: NATURAL_WINDOW, badge: true };
		case 'runs-fallback':
			return fallbackRenderer ? previewForRenderer(fallbackRenderer) : null;
		case 'canvas-window':
			return { renderer: 'web', frame, natural: NATURAL_WINDOW, badge: false, lintel: true };
		case 'message':
		case 'not-built':
			return null;
	}
}

/** A renderer's own look, with no settings: what a fallback target draws. */
export function previewForRenderer(renderer: string): PreviewSpec {
	return renderer === 'win32-classic' ? { renderer, win32Look: 'classic' } : { renderer };
}
