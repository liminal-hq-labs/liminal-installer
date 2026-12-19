// "What SETUP.EXE will show": the Explorer icon, the title bar, the Version tab, the Add or Remove Programs row and the Start menu, for one target.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Every value is the backend's identity for the target (`li_build::identity`, D212). Nothing here derives a name, a default or a title.

import { t } from '../../i18n/messages';
import type { IconView, IdentityView, NamedValue } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import { IconShowcase } from './IconShowcase';
import styles from './Product.module.css';

export interface IdentityPanelProps {
	targets: string[];
	selected: string;
	identity: IdentityView | null;
	loading: boolean;
	error: string | null;
	onSelect(target: string): void;
}

const valueOf = (rows: NamedValue[], name: string) => rows.find((r) => r.name === name)?.value;

function Badge({ shown }: { shown: boolean }) {
	return shown ? <span className={styles.badge}>{t('product.default')}</span> : null;
}

/** A 16 pixel icon beside a line of text, as a shell draws a row. */
function SmallIcon({ icon, name }: { icon: IconView | undefined; name: string }) {
	const small = icon?.previews.find((p) => p.size === 16) ?? icon?.sixteen_colour;
	if (!small) return <span className={styles.noIcon} aria-hidden="true" />;
	return (
		<img
			className={styles.pixels}
			src={small.data_url}
			width={16}
			height={16}
			alt={t('product.icon.alt', { name, size: 16, ground: t('product.ground.light') })}
		/>
	);
}

function Block({ id, title, children }: { id: string; title: string; children: React.ReactNode }) {
	return (
		<section className={styles.block} aria-labelledby={id}>
			<h3 id={id} className={styles.blockTitle}>
				{title}
			</h3>
			{children}
		</section>
	);
}

export function IdentityPanel({
	targets,
	selected,
	identity,
	loading,
	error,
	onSelect,
}: IdentityPanelProps) {
	const tab = identity?.version_tab;
	const nothingToStamp = identity && !identity.setup_icon && !identity.version_tab;
	return (
		<section className={ui.card} aria-labelledby="identity-h">
			<div className={styles.identityHead}>
				<h2 id="identity-h">{t('product.identity.title')}</h2>
				{targets.length > 1 ? (
					<label className={styles.targetPick}>
						<span className={ui.fieldLabel}>{t('product.identity.target')}</span>
						<select value={selected} onChange={(e) => onSelect(e.target.value)}>
							{targets.map((target) => (
								<option key={target} value={target}>
									{target}
								</option>
							))}
						</select>
					</label>
				) : null}
			</div>
			<p className={cx(text.dim, text.small, styles.help)}>{t('product.identity.help')}</p>
			{targets.length === 0 ? (
				<p className={text.muted}>{t('product.identity.none')}</p>
			) : error ? (
				<p className={text.err}>{error}</p>
			) : !identity ? (
				<p className={text.muted}>{loading ? t('product.identity.loading') : ''}</p>
			) : (
				<div className={styles.identity} aria-busy={loading || undefined}>
					{!identity.version_known ? (
						<p className={cx(text.small, styles.warn)}>{t('product.identity.versionUnknown')}</p>
					) : null}
					{nothingToStamp ? <p className={text.muted}>{t('product.identity.nothing')}</p> : null}
					{identity.setup_icon || identity.uninstall_icon ? (
						<Block id="identity-explorer" title={t('product.identity.explorer')}>
							{identity.setup_icon ? (
								<div className={styles.iconRow}>
									<span className={cx(text.small, text.muted)}>
										{t('product.identity.explorerSetup')}
										<Badge shown={identity.from_default.includes('icon')} />
									</span>
									<IconShowcase
										icon={identity.setup_icon}
										name={t('product.identity.explorerSetup')}
									/>
								</div>
							) : null}
							{identity.uninstall_icon ? (
								<div className={styles.iconRow}>
									<span className={cx(text.small, text.muted)}>
										{t('product.identity.explorerUninstall')}
										<Badge shown={identity.from_default.includes('uninstall_icon')} />
									</span>
									<IconShowcase
										icon={identity.uninstall_icon}
										name={t('product.identity.explorerUninstall')}
									/>
								</div>
							) : null}
						</Block>
					) : null}
					{identity.title_install || identity.title_uninstall ? (
						<Block id="identity-title" title={t('product.identity.titleBar')}>
							{[
								['product.identity.titleInstall', identity.title_install] as const,
								['product.identity.titleUninstall', identity.title_uninstall] as const,
							]
								.filter(([, title]) => title)
								.map(([label, title]) => (
									<div key={label} className={styles.titleRow}>
										<span className={cx(text.small, text.muted)}>{t(label)}</span>
										<div className={styles.titleBar}>
											<SmallIcon
												icon={
													label.endsWith('Install') ? identity.setup_icon : identity.uninstall_icon
												}
												name={t(
													label.endsWith('Install')
														? 'product.identity.explorerSetup'
														: 'product.identity.explorerUninstall',
												)}
											/>
											<span>{title}</span>
										</div>
									</div>
								))}
						</Block>
					) : null}
					{tab ? (
						<Block id="identity-version" title={t('product.identity.versionTab')}>
							<dl className={styles.pairs}>
								{tab.strings.map((s) => (
									<div key={s.name} className={styles.pair}>
										<dt className={cx(text.small, text.muted)}>{s.name}</dt>
										<dd>
											{s.value}
											<Badge
												shown={
													(s.name === 'LegalCopyright' &&
														identity.from_default.includes('copyright')) ||
													false
												}
											/>
										</dd>
									</div>
								))}
							</dl>
							<p className={cx(text.small, text.dim)}>
								{t('product.identity.fixedVersion', { version: tab.fixed_version })}
								{tab.execution_level
									? ` · ${t('product.identity.level', { level: tab.execution_level })}`
									: ''}
							</p>
						</Block>
					) : null}
					{identity.arp.length > 0 ? (
						<Block id="identity-arp" title={t('product.identity.arp')}>
							<div className={styles.arpRow}>
								<SmallIcon
									icon={identity.uninstall_icon}
									name={t('product.identity.explorerUninstall')}
								/>
								<strong>{valueOf(identity.arp, 'DisplayName')}</strong>
								<span className={text.muted}>{valueOf(identity.arp, 'Publisher')}</span>
								<span className={text.muted}>{valueOf(identity.arp, 'DisplayVersion')}</span>
							</div>
							<dl className={styles.pairs}>
								{identity.arp.map((f) => (
									<div key={f.name} className={styles.pair}>
										<dt className={cx(text.small, text.muted, text.mono)}>{f.name}</dt>
										<dd>{f.value}</dd>
									</div>
								))}
							</dl>
							<p className={cx(text.small, text.dim)}>{t('product.identity.arpIcon')}</p>
						</Block>
					) : null}
					{identity.setup_icon || identity.start_menu.length > 0 ? (
						<Block id="identity-start" title={t('product.identity.startMenu')}>
							{identity.start_menu.length === 0 ? (
								<p className={cx(text.small, text.dim)}>{t('product.identity.startNone')}</p>
							) : (
								<ul className={ui.plain}>
									{identity.start_menu.map((e, i) => (
										<li key={i} className={styles.startRow}>
											<strong>{e.name}</strong>
											<span className={cx(text.dim, text.small, text.mono)}>{e.target}</span>
										</li>
									))}
								</ul>
							)}
						</Block>
					) : null}
					<Block id="identity-outputs" title={t('product.identity.outputs')}>
						<dl className={styles.pairs}>
							{(
								[
									['product.identity.out.setup', identity.names.setup],
									['product.identity.out.zip', identity.names.zip],
									['product.identity.out.floppy', identity.names.floppy],
									['product.identity.out.readme', identity.names.readme],
								] as const
							)
								.filter(([, value]) => value)
								.map(([label, value]) => (
									<div key={label} className={styles.pair}>
										<dt className={cx(text.small, text.muted)}>{t(label)}</dt>
										<dd className={text.mono}>{value}</dd>
									</div>
								))}
						</dl>
					</Block>
					{identity.errors.length > 0 ? (
						<Block id="identity-errors" title={t('product.identity.errors')}>
							<ul className={cx(ui.problems, styles.problems)}>
								{identity.errors.map((n) => (
									<li key={n.code + n.message} className={ui.error}>
										<span className={cx(text.mono, text.small)}>{n.code}</span> {n.message}
									</li>
								))}
							</ul>
						</Block>
					) : null}
					{identity.warnings.length > 0 ? (
						<Block id="identity-warnings" title={t('product.identity.warnings')}>
							<ul className={cx(ui.problems, styles.problems)}>
								{identity.warnings.map((n) => (
									<li key={n.code + n.message}>
										<span className={cx(text.mono, text.small)}>{n.code}</span> {n.message}
									</li>
								))}
							</ul>
						</Block>
					) : null}
				</div>
			)}
		</section>
	);
}
