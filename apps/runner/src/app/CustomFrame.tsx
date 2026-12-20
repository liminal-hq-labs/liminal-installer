// The runner's own title bar for a window with no frame: the shared Liminal window chrome, in its Windows 11 style.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { ArtSvg, fill, type LayoutNode } from '@liminal-hq/installer-renderer';
import { TitleBar } from '@liminal-hq/studio-chrome/TitleBar';
import { TitleBarTitle } from '@liminal-hq/studio-chrome/TitleBar/TitleBarTitle';
import { createTauriWindowControls } from '@liminal-hq/studio-chrome/TitleBar/tauriWindowControls';
import { WindowChromeProvider } from '@liminal-hq/studio-chrome/WindowChromeProvider/WindowChromeProvider';
import { WindowFrame } from '@liminal-hq/studio-chrome/WindowFrame';
import type { ReactNode } from 'react';
import { t } from '../i18n/messages';
import styles from './CustomFrame.module.css';

const controls = createTauriWindowControls();

/** The first `window` node's props: its title and icon. */
function windowProps(root: LayoutNode): Record<string, unknown> {
	const stack = [root];
	while (stack.length > 0) {
		const node = stack.shift()!;
		if (node.kind === 'window' || node.kind === 'dialog') return node.props ?? {};
		stack.push(...(node.children ?? []));
	}
	return {};
}

export function CustomFrame({
	tree,
	vars,
	children,
}: {
	tree: LayoutNode;
	vars: Record<string, string>;
	children: ReactNode;
}) {
	const p = windowProps(tree);
	const title = typeof p.title === 'string' ? fill(p.title, vars) : '';
	return (
		<WindowChromeProvider controls={controls}>
			<WindowFrame className={styles.surface}>
				<TitleBar
					controlsStyle="win11"
					buttonLayout={{ start: [], end: ['minimise', 'close'] }}
					titlebarActions={{ doubleClick: 'none', middleClick: 'none', rightClick: 'none' }}
					titleAlign="start"
					transparent
					labels={{
						minimise: t('runner.chrome.minimise'),
						close: t('runner.chrome.close'),
						windowMenu: t('runner.chrome.windowMenu'),
						windowControls: t('runner.chrome.windowControls'),
					}}
					className={styles.bar}
					start={
						p.icon ? (
							<span className={styles.icon}>
								<ArtSvg art={p.icon as never} />
							</span>
						) : undefined
					}
					center={<TitleBarTitle>{title}</TitleBarTitle>}
				/>
				{children}
			</WindowFrame>
		</WindowChromeProvider>
	);
}
