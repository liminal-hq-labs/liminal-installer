// The Components screen: the project's components, an editor for the one picked, and the staged files.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useComponents, useStudio } from '../app/StudioContext';
import { t, tn } from '../i18n/messages';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import styles from './ComponentsScreen.module.css';
import { ComponentEditor } from './components/ComponentEditor';
import { ComponentList } from './components/ComponentList';
import { Notice } from './components/Notice';
import { StagedFiles } from './components/StagedFiles';

export function ComponentsScreen() {
	const studio = useStudio();
	const items = useComponents((s) => s.items);
	const selected = useComponents((s) => s.selected);
	const landings = useComponents((s) => s.landings);
	const loaded = useComponents((s) => s.loaded);
	const loading = useComponents((s) => s.loading);
	const busy = useComponents((s) => s.busy);
	const error = useComponents((s) => s.error);
	const view = items.find((c) => c.component.id === selected) ?? null;
	const at = view ? items.indexOf(view) : -1;
	const move = (id: string, to: number) => void studio.run(() => studio.components.move(id, to));

	return (
		<div className={cx(ui.screen, styles.fill)}>
			<div className={ui.screenHead}>
				<div>
					<h1>{t('components.title')}</h1>
					<p className={text.muted}>{t('components.intro')}</p>
				</div>
			</div>
			{error ? (
				<p className={text.err} role="alert">
					{error}
				</p>
			) : null}
			<Notice />
			{!loaded ? (
				loading ? (
					<p className={text.muted}>{t('components.loading')}</p>
				) : null
			) : (
				<>
					<div className={styles.body}>
						<div className={styles.listColumn}>
							<div className={ui.toolbar} role="toolbar" aria-label={t('components.toolbar')}>
								<button
									type="button"
									className={cx(ui.btn, ui.small, ui.primary)}
									disabled={busy}
									onClick={() => void studio.run(() => studio.components.add())}
								>
									{t('components.add')}
								</button>
								<button
									type="button"
									className={cx(ui.btn, ui.small)}
									disabled={busy || !view || view.generated}
									onClick={() =>
										view && void studio.run(() => studio.removeComponent(view.component.id))
									}
								>
									{t('components.remove')}
								</button>
								<button
									type="button"
									className={cx(ui.btn, ui.small)}
									disabled={busy || !view || view.generated || at <= 0}
									onClick={() => view && move(view.component.id, at - 1)}
								>
									{t('components.moveUp')}
								</button>
								<button
									type="button"
									className={cx(ui.btn, ui.small)}
									disabled={busy || !view || view.generated || at < 0 || at >= items.length - 1}
									onClick={() => view && move(view.component.id, at + 1)}
								>
									{t('components.moveDown')}
								</button>
							</div>
							{items.length === 0 ? (
								<section className={cx(ui.card, styles.empty)} aria-labelledby="components-empty-h">
									<h2 id="components-empty-h">{t('components.empty.title')}</h2>
									<p className={text.muted}>{t('components.empty.help')}</p>
								</section>
							) : (
								<ComponentList
									items={items}
									selected={selected}
									landings={landings}
									onSelect={(id) => void studio.run(() => studio.components.select(id))}
									onMove={move}
								/>
							)}
						</div>
						{view ? (
							<ComponentEditor key={view.component.id} view={view} />
						) : items.length > 0 ? (
							<p className={text.muted}>{t('components.pick')}</p>
						) : null}
					</div>
					<StagedFiles />
				</>
			)}
			<p className={cx(text.small, text.dim)} aria-live="polite">
				{loaded ? tn('components.count', items.length) : ''}
			</p>
		</div>
	);
}
