// A badge saying how close a preview is to what the installer will draw, with a way into the checks below it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../i18n/messages';
import type { Runtime } from '../lib/types';
import { runtimeFor } from './useRealRender';
import styles from './look.module.css';

/** How the preview compares with the installer: its own screen, its own renderer, or an approximation of what a setup program draws. */
export type Fidelity = 'real' | 'same' | 'approximate';

/**
 * The tier of a renderer's preview (D146). The real terminal is the `tui` renderer's own output.
 * `web` and `canvas` are drawn by the same code the web runner uses. The Windows and DOS setup
 * programs lay their own pages out, so the HTML looks are approximate for them.
 */
export function fidelityOf(renderer: string, terminal = false): Fidelity {
	if (renderer.startsWith('tui') && terminal) return 'real';
	if (renderer === 'web' || renderer === 'canvas') return 'same';
	return 'approximate';
}

const RUNTIME_NAMES: Record<Runtime, Parameters<typeof t>[0]> = {
	win32: 'runtime.win32',
	win16: 'runtime.win16',
	dos: 'runtime.dos',
	canvas: 'runtime.canvas',
};

/** The name of the setup program that draws a retro renderer's pages, or an empty string for any other renderer. */
export const runtimeName = (renderer: string): string => {
	const runtime = runtimeFor(renderer);
	return runtime ? t(RUNTIME_NAMES[runtime]) : '';
};

export function FidelityBadge({
	renderer,
	terminal = false,
	onOpen,
}: {
	renderer: string;
	/** Whether the real terminal view of a `tui` renderer is on show. */
	terminal?: boolean;
	/** Goes to the compiled content and real render, when the renderer has them. */
	onOpen?: () => void;
}) {
	const tier = fidelityOf(renderer, terminal);
	const label =
		tier === 'real'
			? t('fidelity.real')
			: tier === 'same'
				? t('fidelity.same')
				: t('fidelity.approximate', { runtime: runtimeName(renderer) || renderer });
	const common = { 'data-fidelity': tier, 'aria-label': `${t('fidelity.label')}: ${label}` };
	return onOpen && tier === 'approximate' ? (
		<button
			type="button"
			className={styles.badge}
			title={t('fidelity.open')}
			onClick={onOpen}
			{...common}
		>
			{label}
		</button>
	) : (
		<span className={styles.badge} {...common}>
			{label}
		</span>
	);
}
