// What the preview renderer knows: which look a target gets, sample values and the values a node reads.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { HTMLAttributes } from 'react';
import type { LayoutNode } from './types';

/**
 * The eight looks the Studio draws. The renderer and theme pick one. `win32-modern` is what the
 * Win32 setup program draws with `look = modern` and `winui3` is an approximation of the WinUI 3
 * shell: the Windows 11 look at WinUI's metrics.
 */
export type Look =
	'dos' | 'win31' | 'win95' | 'afterglow' | 'neutral' | 'win11' | 'win32-modern' | 'winui3';

/** The classic Windows looks (3.1 and 95), which share one set of control rules. */
export const isClassicWindows = (look: Look): boolean => look === 'win31' || look === 'win95';

/** The modern looks share one set of design tokens (`.pvModern`) and one window structure. */
export const isModern = (look: Look): boolean =>
	look === 'afterglow' || look === 'neutral' || look === 'win11' || look === 'winui3';

/** The Windows 11 (Fluent) structure, which the real Windows 11 look and the WinUI approximation share. */
export const isFluent = (look: Look): boolean => look === 'win11' || look === 'winui3';

/** The colour scheme of a look that has a light and a dark variant: the system's, or one of them. */
export type Scheme = 'system' | 'light' | 'dark';
export const SCHEMES: readonly Scheme[] = ['system', 'light', 'dark'];

/** Whether a look has a light and a dark variant, which the preview toggle switches. */
export const hasSchemes = (look: Look): boolean =>
	look === 'win11' || look === 'win32-modern' || look === 'winui3';

/** Stage sizes, in CSS pixels, that each look is composed at. A host scales the stage to fit. */
export const STAGE: Record<Look, { w: number; h: number }> = {
	dos: { w: 960, h: 600 },
	win31: { w: 800, h: 600 },
	win95: { w: 1024, h: 768 },
	afterglow: { w: 1024, h: 720 },
	neutral: { w: 1024, h: 720 },
	win11: { w: 1100, h: 720 },
	// The Win32 wizard's client with its plain banner (D211); `stageSize` adds a side picture and a frame.
	'win32-modern': { w: 514, h: 502 },
	winui3: { w: 1100, h: 720 },
};

/** The Win32 setup program's wizard geometry, in pixels (`win32/setup/src/gui.rs`, D211). */
export const WIZARD = {
	/** The plain banner's width, when the theme has no side picture. */
	banner: 150,
	/** The client width with the plain banner. */
	plain: 514,
	/** The page's width beside a side picture: 336 makes a 500-pixel client for a 164-pixel picture. */
	sidePage: 336,
	/** The page area's height with the plain banner; with a side picture it is the picture's height. */
	page: 450,
	/** The button row under the page. */
	bar: 52,
	/** The margin round the page. */
	pad: 14,
} as const;

/** The wizard's client size: the plain banner's, or a side picture's width and height plus the bar. */
export function wizardClient(side?: { width: number; height: number } | null): {
	w: number;
	h: number;
} {
	return side
		? { w: side.width + WIZARD.sidePage, h: side.height + WIZARD.bar }
		: { w: WIZARD.plain, h: WIZARD.page + WIZARD.bar };
}

/**
 * The window frames a preview may draw round a page that is only a client area. A runner never
 * passes one (D229, tested): the window's own title bar is Windows' or the shared chrome as the real
 * title bar, so only the Studio, which has no window to show, draws it, and says so.
 *
 * - `win11`: Windows 11's rounded window, Mica title bar and caption buttons.
 * - `win10`: Windows 10's square window with a flat title bar.
 * - `classic`: Windows 95 to 2000's bevelled frame and navy title bar.
 * - `chrome`: the shared Liminal window chrome used as a custom title bar.
 * - `none`: the page alone, marked as a preview frame that draws nothing.
 */
export type Frame = 'win11' | 'win10' | 'classic' | 'chrome' | 'none';
export const FRAMES: readonly Frame[] = ['win11', 'win10', 'classic', 'chrome', 'none'];

/**
 * A frame's width of border on each side and height of title bar, in pixels at 100 percent. Windows
 * 11's are measured from the real Win32 window (`runtime-options/WP-RTO-2`); the others are read
 * from each system's metrics.
 */
export const FRAME_METRICS: Record<Frame, { border: number; title: number }> = {
	win11: { border: 1, title: 25 },
	win10: { border: 1, title: 30 },
	classic: { border: 3, title: 19 },
	chrome: { border: 1, title: 32 },
	none: { border: 0, title: 0 },
};

/** A look's stage size with the wizard's side picture (Win32) and the frame drawn round it. */
export function stageSize(
	look: Look,
	o: Pick<RenderOptions, 'wizard' | 'frame'> = {},
): { w: number; h: number } {
	if (look !== 'win32-modern') return STAGE[look];
	const client = wizardClient(o.wizard?.side);
	const m = FRAME_METRICS[o.frame ?? 'none'];
	return { w: client.w + 2 * m.border, h: client.h + m.title + 2 * m.border };
}

/**
 * Picks the look for a target. Text-mode and Windows renderers have one look each: `win16` draws
 * Windows 3.1, `win32-classic` draws Windows 95 (or, with `look = "modern"` or `"auto"`, which a
 * preview draws for Windows 11, the modern wizard) and `winui3` draws the WinUI approximation. The canvas and
 * web renderers draw Neutral for the Neutral theme (or a layout that says `style: "neutral"`),
 * Windows 11 for the `fizz-modern` theme (or `style: "win11"`) and Afterglow otherwise.
 */
export function lookFor(
	renderer: string,
	theme?: string | null,
	rootStyle?: string,
	win32Look?: Win32Look,
): Look {
	if (renderer === 'tui-retro' || renderer === 'tui') return 'dos';
	if (renderer === 'win16') return 'win31';
	if (renderer === 'win32-classic')
		return win32Look === 'modern' || win32Look === 'auto' ? 'win32-modern' : 'win95';
	if (renderer === 'winui3') return 'winui3';
	if (theme === 'neutral' || rootStyle === 'neutral') return 'neutral';
	return theme === 'fizz-modern' || rootStyle === 'win11' ? 'win11' : 'afterglow';
}

/** `[target.win32] look`: `auto` is modern on Windows 10 and later, which is what a preview shows. */
export type Win32Look = 'classic' | 'modern' | 'auto';

/** Whether a renderer draws `custom` nodes, which only the canvas and web renderers do. */
export const drawsCustom = (renderer: string): boolean =>
	renderer === 'canvas' || renderer === 'web';

/** Stand-in values for the `{placeholders}` a running engine would fill. */
export const SAMPLE: Record<string, string> = {
	'product.name': 'Sample Product',
	'product.version': '1.0.0',
	'product.publisher': 'Liminal HQ',
	'target.id': 'linux-x86_64',
	'install.path': '/home/you/Sample',
	'install.size': '48 MB',
	'system.free_space': '12.4 GB',
	'system.free_space_after': '12.3 GB',
	'progress.file': 'data/level-03.lvl',
	'progress.percent': '55',
	'plan.summary': '3 components · 41 files · 48 MB',
	'sound.detected': 'Sound Blaster',
	'feed.latest': '1.1.0',
	'receipt.installed': '1.0.0',
	'feed.notes': 'Fixes and new levels.',
	'validate.problems': '',
};

/** Lists a layout may name as a string, such as `options = "sound.cards"`, for when no run supplied them. */
const SAMPLE_LISTS: Record<string, Option[]> = {
	'sound.cards': [
		{ id: 'none', label: 'No sound' },
		{ id: 'speaker', label: 'PC speaker' },
		{ id: 'sbpro', label: 'Sound Blaster / Pro / 16' },
	],
};

/** What the edit layer (`editLayer.tsx`, used only by editors) adds to the preview: handlers for the stage and attributes for each node. */
export interface EditHooks {
	rootProps?: HTMLAttributes<HTMLDivElement>;
	nodeProps?: (key: string) => Record<string, string>;
}

/** What the preview lets a person do. In `edit` a click selects a node; in `run` the controls work. */
export interface Interact {
	mode: 'edit' | 'run';
	/** The selected node's `data-node-path` key, outlined in the preview. */
	selected?: string | null;
	onSelect?: (key: string) => void;
	onChange?: (key: string, value: unknown) => void;
	onAction?: (action: string) => void;
	/** Whether a node is switched off, such as a Next whose `enabled_when` does not hold; only buttons read it. */
	isDisabled?: (node: LayoutNode) => boolean;
	/** Drag, drop and Alt+click in `edit` mode, from `createEditLayer`. */
	edit?: EditHooks;
}

/** Readings that override the page's meters and billboard while a preview plays. */
export interface Live {
	file?: number;
	total?: number;
	freeSpace?: number;
	slide?: number;
}

/** What the Windows 95 setup program draws beside each page, which the layout does not say (D211). */
export interface Wizard {
	/** The theme's `[win32] side_image`, as a URL the host can load, with its size in pixels. */
	side?: { src: string; width: number; height: number } | null;
	/** The "Step N of M" caption, counted as the runtime counts it ({@link runtimeStep}); none hides it. */
	step?: { number: number; total: number } | null;
	/** A commit (copying) page, which the compiler gives the stage's status meters, ahead of the page. */
	commit?: boolean;
}

/** A dry run's step, as far as {@link runtimeStep} needs it. */
export interface StepLike {
	id: string;
	kind: string;
	layout?: string | null;
}

/**
 * The "Step N of M" the Windows 95 and DOS setup programs give a step (`li-retro`'s `page_count`
 * and `position_in`): M counts the flow's steps that have a page, other than the finish step, and
 * the finish step is numbered M. A commit page (copying) has no caption, and neither has a step
 * without a page. Steps a condition skips still count, as the runtime cannot know in advance.
 */
export function runtimeStep(
	steps: readonly StepLike[],
	id: string,
): { number: number; total: number } | null {
	const step = steps.find((s) => s.id === id);
	if (!step || !step.layout || step.kind === 'commit') return null;
	const pages = steps.filter((s) => s.layout && s.kind !== 'finish');
	const total = Math.max(1, pages.length);
	if (step.kind === 'finish') return { number: total, total };
	const at = pages.findIndex((s) => s.id === id);
	return { number: at < 0 ? 1 : Math.min(at + 1, total), total };
}

/** What a preview knows about the run it draws. */
export interface RenderOptions {
	renderer: string;
	theme?: string | null;
	/** Sample strings for `{placeholders}`, over {@link SAMPLE}. */
	vars?: Record<string, string>;
	/** The page state: bound values, meter readings and lists a script filled in. */
	state?: Record<string, unknown>;
	/** The project's components, for `items = "components"` when the tree was not expanded. */
	components?: { id: string; name: string; required?: boolean }[];
	interact?: Interact;
	live?: Live;
	/** Light, dark or the system's colours, for a look that has both (Windows 11). Default `system`. */
	scheme?: Scheme;
	/** Whether a `web` or `canvas` preview carries its renderer badge. Default true; the web runner turns it off. */
	badge?: boolean;
	/**
	 * `contain` fills the parent and fits the whole stage in it; the default fits its width. `native`
	 * is for a host whose own window is the Windows 11 window (the web runner on Windows): the page
	 * fills the host at its natural size, with no wallpaper, caption bar or credit line, and its
	 * surfaces let the host's backdrop (Mica) show. Other looks treat it as `contain`.
	 */
	fit?: 'width' | 'contain' | 'native';
	/**
	 * For `fit: 'native'`: where the accent colour comes from. `system` (the default) is the
	 * window's own accent; `theme` keeps the look's brand colour.
	 */
	accent?: 'system' | 'theme';
	/** Where a node came from, as its `data-node-path` key, so a click can select it. */
	pathOf?: (node: LayoutNode) => string | undefined;
	/** For `win32-classic`: the side picture and step caption the setup program draws. */
	wizard?: Wizard;
	/** For `win32-classic`: the target's `[target.win32] look`. `modern` and `auto` draw the modern wizard. Default `classic`. */
	win32Look?: Win32Look;
	/**
	 * A window frame drawn round a page that is only a client area (`fit: 'native'`, the modern Win32
	 * wizard and the WinUI approximation), marked `data-frame`. Only the Studio's previews pass it:
	 * a runner is a real window and never does (D229).
	 */
	frame?: Frame;
	/** Draws a card for an option that is not built yet, instead of a page. */
	placeholder?: 'lintel';
}

/** Replaces `{name}` with its sample value, leaving unknown names visible. */
export function fill(text: string, vars: Record<string, string> = SAMPLE): string {
	return text.replace(/\{([A-Za-z0-9_.-]+)\}/g, (m, key: string) => vars[key] ?? m);
}

export interface Option {
	id: string;
	label: string;
	description?: string;
	checked?: boolean;
	required?: boolean;
	badges?: { text: string; tone?: string }[];
}

export interface Ctx {
	look: Look;
	renderer: string;
	vars: Record<string, string>;
	state: Record<string, unknown>;
	components: NonNullable<RenderOptions['components']>;
	interact?: Interact;
	live?: Live;
	pathOf?: (node: LayoutNode) => string | undefined;
	/** Nodes the frame leaves out of the page: drawn in a place of its own, or not at all. */
	skip?: ReadonlySet<LayoutNode>;
}

export type Props = Record<string, unknown>;
export const props = (n: LayoutNode): Props => n.props ?? {};
export const str = (n: LayoutNode, key: string): string => {
	const v = props(n)[key];
	return typeof v === 'string' ? v : '';
};
export const num = (n: LayoutNode, key: string, dflt: number): number => {
	const v = props(n)[key];
	return typeof v === 'number' ? v : dflt;
};

// ---------------------------------------------------------------------------------------------
// Values

export function lookup(cx: Ctx, bind: string | undefined): unknown {
	if (!bind) return undefined;
	if (bind in cx.state) return cx.state[bind];
	return cx.vars[bind];
}

export function options(cx: Ctx, node: LayoutNode): Option[] {
	const p = props(node);
	const raw = p.items ?? p.options;
	if (typeof raw === 'string') {
		if (raw === 'components' && cx.components.length)
			return cx.components.map((c) => ({
				id: c.id,
				label: c.name,
				required: c.required,
				checked: true,
			}));
		const fromState = cx.state[raw];
		if (Array.isArray(fromState)) return fromState.map(toOption);
		return SAMPLE_LISTS[raw] ?? [];
	}
	return Array.isArray(raw) ? raw.map(toOption) : [];
}

function toOption(o: unknown, i: number): Option {
	if (typeof o === 'object' && o !== null) {
		const r = o as Record<string, unknown>;
		const id = String(r.id ?? i);
		return {
			id,
			label: String(r.label ?? r.name ?? id),
			description: typeof r.description === 'string' ? r.description : undefined,
			checked: r.checked === true,
			required: r.required === true,
			badges: Array.isArray(r.badges) ? (r.badges as Option['badges']) : undefined,
		};
	}
	return { id: String(o), label: String(o) };
}

const METER_SAMPLE: Record<string, number> = { file: 0.7, total: 0.55, free_space: 0.94 };

const LIVE_KEY = { file: 'file', total: 'total', free_space: 'freeSpace' } as const;

/** The meter's source: `file`, `total` or `free_space`. */
export const meterSource = (node: LayoutNode): keyof typeof LIVE_KEY => {
	const s = str(node, 'source') || str(node, 'meter') || 'total';
	return s in LIVE_KEY ? (s as keyof typeof LIVE_KEY) : 'total';
};

export function fraction(cx: Ctx, node: LayoutNode): number {
	const live = cx.live?.[LIVE_KEY[meterSource(node)]];
	if (typeof live === 'number') return Math.max(0, Math.min(1, live));
	const v = lookup(cx, node.bind);
	if (typeof v === 'number') return Math.max(0, Math.min(1, v > 1 ? v / 100 : v));
	return METER_SAMPLE[str(node, 'source') || str(node, 'meter') || 'total'] ?? 0.5;
}

export const isLow = (node: LayoutNode, pct: number): boolean =>
	str(node, 'source') === 'free_space' && pct / 100 < num(node, 'low_below', 0.05);

/** Whether a tree has a meter or a billboard, which a Play button can animate. */
export function hasMovingParts(node: LayoutNode): boolean {
	return (
		node.kind === 'meter' || node.kind === 'billboard' || (node.children ?? []).some(hasMovingParts)
	);
}
