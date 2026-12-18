// A template's first page drawn by the shared renderer, in the look of the target its preview.json names,
// scaled whole into its box from the stage size the look declares.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { PreviewTree } from '@liminal-hq/installer-renderer';
import { t } from '../i18n/messages';
import type { TemplatePreview } from '../lib/types';
import styles from './Templates.module.css';

/** The page, or a plain note when it could not be drawn. It only shows; nothing in it takes a click or a key. */
export function Thumbnail({
	shown,
	failed,
	label,
}: {
	shown: TemplatePreview | undefined;
	failed?: boolean;
	label: string;
}) {
	const step = shown?.preview.steps[0];
	if (!shown || !step?.layout_tree) {
		return (
			<div className={styles.thumb} role="img" aria-label={label}>
				<span className={styles.thumbNote}>
					{failed ? t('newProject.noThumbnail') : t('newProject.loadingTemplates')}
				</span>
			</div>
		);
	}
	return (
		<div className={styles.thumb} role="img" aria-label={label}>
			<div className={styles.thumbInner} aria-hidden="true" inert>
				<PreviewTree
					root={step.layout_tree}
					options={{
						renderer: shown.preview.renderer,
						theme: shown.preview.theme,
						vars: shown.preview.vars,
						state: step.state ?? {},
						fit: 'contain',
						badge: false,
					}}
				/>
			</div>
		</div>
	);
}
