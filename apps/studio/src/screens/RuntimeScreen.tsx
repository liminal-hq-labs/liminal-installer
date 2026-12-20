// The Runtime screen: how each target's setup program is built, what it carries and how it looks on new and old Windows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Every rule, size, reach and check is the backend's (D241). The screen words its codes and numbers and holds none.

import { useId } from 'react';
import { useProject, useRuntime, useStudio } from '../app/StudioContext';
import { t } from '../i18n/messages';
import { cx } from '../ui/cx';
import { MessageText } from '../ui/MessageText';
import text from '../ui/text.module.css';
import ui from '../ui/ui.module.css';
import { useRailPage } from '../ui/useRailData';
import { firstStep, mainFlow } from './rails/pages';
import { FallbackSection } from './runtime/FallbackSection';
import { MatrixTable } from './runtime/MatrixTable';
import { OptionCards } from './runtime/OptionCards';
import { SettingsForm } from './runtime/SettingsForm';
import { SideBySide } from './runtime/SideBySide';
import styles from './runtime/Runtime.module.css';

export function RuntimeScreen() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary)!;
	const targets = useRuntime((s) => s.targets);
	const target = useRuntime((s) => s.target);
	const view = useRuntime((s) => s.view);
	const loaded = useRuntime((s) => s.loaded);
	const loading = useRuntime((s) => s.loading);
	const error = useRuntime((s) => s.error);
	const revision = useRuntime((s) => s.revision);
	const pickId = useId();
	const info = targets.find((x) => x.full_id === target) ?? null;
	// The first page the target draws; each card and picture draws it in another look.
	const page = useRailPage(
		studio.api,
		mainFlow(summary.flows),
		target ?? '',
		firstStep,
		'first',
		revision,
	);
	const chosen = view?.choices.find((c) => c.selected) ?? null;

	return (
		<div className={ui.screen}>
			<div className={ui.screenHead}>
				<div>
					<h1>{t('runtime.title')}</h1>
					<p className={text.muted}>{t('runtime.intro')}</p>
				</div>
				{targets.length > 0 ? (
					<div className={styles.targetPick}>
						<label htmlFor={pickId} className={text.dim}>
							{t('runtime.target.pick')}
						</label>
						<select
							id={pickId}
							value={target ?? ''}
							onChange={(e) => void studio.run(() => studio.runtime.select(e.target.value))}
						>
							{targets.map((x) => (
								<option key={x.full_id} value={x.full_id}>
									{x.full_id}
								</option>
							))}
						</select>
					</div>
				) : null}
			</div>
			{error ? (
				<p className={text.err} role="alert">
					{error}
				</p>
			) : null}
			{!loaded ? (
				loading ? (
					<p className={text.muted}>{t('runtime.loading')}</p>
				) : null
			) : targets.length === 0 || !view || !info ? (
				<section className={cx(ui.card, styles.section)} aria-labelledby="runtime-empty-h">
					<h2 id="runtime-empty-h">{t('runtime.empty.title')}</h2>
					<p className={text.muted}>{t('runtime.empty.help')}</p>
				</section>
			) : view.choices.length === 0 ? (
				<section className={cx(ui.card, styles.section)} aria-labelledby="runtime-none-h">
					<h2 id="runtime-none-h">{t('runtime.noOptions.title')}</h2>
					<p className={text.muted}>{t('runtime.noOptions.help')}</p>
				</section>
			) : (
				<>
					<OptionCards target={info} choices={view.choices} page={page} summary={summary} />
					{chosen ? <SettingsForm option={chosen.option} fields={view.fields} /> : null}
					{chosen?.option.below_reach === 'fallback-or-message' || view.fallback ? (
						<FallbackSection view={view} />
					) : null}
					{view.problems.length > 0 ? (
						<section className={cx(ui.card, styles.section)} aria-labelledby="runtime-checks-h">
							<h2 id="runtime-checks-h">{t('runtime.checks.title')}</h2>
							<ul className={styles.problems}>
								{view.problems.map((p, i) => (
									<li
										key={`${p.code}-${i}`}
										className={p.severity === 'error' ? styles.problemError : undefined}
									>
										<MessageText message={p.message} />
									</li>
								))}
							</ul>
						</section>
					) : null}
					<MatrixTable rows={view.matrix} />
					<SideBySide rows={view.matrix} target={info} summary={summary} page={page} />
				</>
			)}
		</div>
	);
}
