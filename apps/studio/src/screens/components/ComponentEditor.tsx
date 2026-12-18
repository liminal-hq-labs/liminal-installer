// The editor for the picked component: its sections, or the read-only view of one the Tauri import made.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents, useStudio } from '../../app/StudioContext';
import { t, type MessageId } from '../../i18n/messages';
import type { ComponentPatch, ComponentView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from '../ComponentsScreen.module.css';
import { FileTypesSection, PathSection, UrlSchemesSection } from './AssociationSections';
import { FilesSection } from './FilesSection';
import { IdentitySection } from './IdentitySection';
import { LandingSection } from './LandingSection';
import { ShortcutsSection } from './ShortcutsSection';

export function ComponentEditor({ view }: { view: ComponentView }) {
	const studio = useStudio();
	const busy = useComponents((s) => s.busy);
	const c = view.component;
	const disabled = view.generated || busy;
	const commit = (patch: ComponentPatch, label: MessageId) =>
		void studio.run(() => studio.components.patch(c.id, patch, t(label, { name: c.name })));
	const props = { view, disabled, commit };
	return (
		<div className={styles.editor} aria-labelledby="component-detail-h" role="region">
			<div className={styles.detailHead}>
				<div className={styles.headText}>
					<h2 id="component-detail-h">{c.name}</h2>
					<p className={cx(text.small, text.dim, text.mono)}>{c.id}</p>
				</div>
			</div>
			{view.generated ? (
				<div className={cx(ui.card, styles.generated)} role="note">
					<p>{t('components.generated.note')}</p>
					<button type="button" className={ui.btn} onClick={() => studio.go('tauri')}>
						{t('components.generated.link')}
					</button>
				</div>
			) : null}
			<IdentitySection {...props} />
			<FilesSection {...props} />
			<ShortcutsSection {...props} />
			<FileTypesSection {...props} />
			<UrlSchemesSection {...props} />
			<PathSection {...props} />
			<LandingSection view={view} />
		</div>
	);
}
