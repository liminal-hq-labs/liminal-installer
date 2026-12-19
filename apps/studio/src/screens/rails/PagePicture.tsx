// A page drawn small by the shared renderer, in the look of the target it is drawn for.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { LayoutPreview } from '@liminal-hq/installer-renderer';
import { t } from '../../i18n/messages';
import type { ProjectSummary, TargetInfo } from '../../lib/types';
import { productVars } from '../../preview/previewTarget';
import { wizardFor, useSidePicture } from '../../preview/useWizard';
import { useStudio } from '../../app/StudioContext';
import { RailNote } from '../../ui/LiveRail';
import type { Loaded, RailPage } from '../../ui/useRailData';
import styles from './Rails.module.css';

/** The page, or a note while it loads or when the backend could not give it. It only shows; nothing in it takes a click. */
export function PagePicture({
	page,
	target,
	summary,
	label,
	state,
}: {
	page: Loaded<RailPage | null>;
	target: TargetInfo;
	summary: ProjectSummary;
	label: string;
	/** The page's state, such as the fields a script's `detect` set. */
	state?: Record<string, unknown>;
}) {
	const studio = useStudio();
	const side = useSidePicture(studio.api, target.theme, target.renderer);
	const shown = page.data;
	if (!shown) {
		return (
			<div className={styles.thumb} role="img" aria-label={label}>
				{page.error ? (
					<RailNote error>{page.error}</RailNote>
				) : (
					<RailNote>{page.loading ? t('rail.loading') : t('rail.page.none')}</RailNote>
				)}
			</div>
		);
	}
	return (
		<div className={styles.thumb} role="img" aria-label={label}>
			<div className={styles.thumbInner} aria-hidden="true" inert>
				<LayoutPreview
					layout={shown.layout}
					stage={shown.stage}
					step={shown.step}
					renderer={target.renderer}
					options={{
						theme: target.theme,
						components: summary.components,
						vars: productVars(summary),
						wizard: wizardFor(side, shown.steps ?? [], shown.step.id),
						fit: 'contain',
						badge: false,
						...(state ? { state } : {}),
					}}
				/>
			</div>
		</div>
	);
}
