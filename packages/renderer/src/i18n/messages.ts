// The renderer's own messages, in the same catalogue pattern as the apps that host it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

/**
 * English (`en-CA`), the source. A host spreads these into its own `enMessages`, so its pseudo-locales
 * and parity checks cover them, and hands its active catalogue to {@link setRendererCatalogue}.
 * Keys are `renderer.thing`; a value is plain text with `{name}` tokens.
 */
export const rendererMessages = {
	// translator: Marks a meter that is nearly full or nearly empty, such as free disk space. Drawn in capitals in the text look.
	'renderer.low': 'Low',
	// translator: Sample caption of a step progress bar. {value} is the current step, {max} the number of steps.
	'renderer.stepOf': 'Step {value} of {max}',
	'renderer.required': 'required',
	'renderer.image': 'image',
	// translator: Placeholder for a custom node in a web preview.
	'renderer.customWeb': 'Web content',
	// translator: Placeholder for a custom node in a canvas preview: the theme draws it itself.
	'renderer.customCanvas': 'Drawn by the theme on a canvas',
	// translator: Small badge on a web preview, naming the renderer.
	'renderer.badgeWeb': 'Web renderer',
	// translator: Small badge on a canvas preview, naming the renderer.
	'renderer.badgeCanvas': 'Canvas renderer',
	'renderer.slot': 'The page’s layout is drawn here',
	// translator: Default credit line on the classic backdrop.
	'renderer.credit': 'Liminal Installer',
	// translator: Accessible name of the group of status meters in the Windows 11 look.
	'renderer.setupStatus': 'Setup status',
	// translator: Accessible name of the close button in a drawn window title bar.
	'renderer.close': 'Close',
	// translator: Title bar of the drawn Windows 95 setup window, as the setup program writes it. {product} is the product's name.
	'renderer.wizardTitle': '{product} Setup',
	// translator: Accessible name of the minimise button in a drawn window title bar.
	'renderer.minimise': 'Minimise',
	// translator: Accessible name of the maximise button in a drawn window title bar.
	'renderer.maximise': 'Maximise',
	// translator: Caption shown over a preview's window frame (title bar, border, caption buttons) to say Windows draws it, not the installer.
	'renderer.frameWindows': 'Drawn by Windows',
	// translator: Caption shown over a preview's custom title bar to say the shared window chrome draws it, not the page.
	'renderer.frameChrome': 'Drawn by the window chrome',
	// translator: Badge on the WinUI 3 preview. WinUI draws its own controls, so the preview only approximates them.
	'renderer.badgeWinui3': 'Approximate: WinUI draws its own controls',
	// translator: Title of the card that stands for the Lintel canvas option, which is not built yet.
	'renderer.lintelTitle': 'Lintel canvas',
	// translator: Note on the Lintel card: the option is a spike that has no setup program yet.
	'renderer.lintelNote': 'Spike in progress; not built yet',
	// <end of renderer messages>
} as const;

export type RendererMessageId = keyof typeof rendererMessages;

let active: Partial<Record<string, string>> = {};

/** The messages `t` reads before it falls back to English: the host's active catalogue. */
export function setRendererCatalogue(catalogue: Partial<Record<string, string>>): void {
	active = catalogue;
}

/** The message for `id` in the host's catalogue, or English when it lacks it. */
export function t(id: RendererMessageId, values?: Record<string, string | number>): string {
	const message = active[id] ?? rendererMessages[id];
	if (!values) return message;
	return message.replace(/\{(\w+)\}/g, (token, name: string) =>
		name in values ? String(values[name]) : token,
	);
}
