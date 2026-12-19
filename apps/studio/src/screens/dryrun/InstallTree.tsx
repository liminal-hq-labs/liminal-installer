// The Dry run's "What lands where" tab: the install tree of the target, drawn from what the backend answers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useRef } from 'react';
import { useInstallTree, usePreview, useStudio } from '../../app/StudioContext';
import { t, tn, type MessageId } from '../../i18n/messages';
import { formatBytes } from '../../lib/media';
import type {
	InstallTree as Tree,
	TreeChange,
	TreeComponent,
	TreeEntry,
	TreeRegKind,
	TreeRegistration,
	TreeRoot,
} from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import styles from './InstallTree.module.css';

export const KIND_MESSAGE: Record<TreeRegKind, MessageId> = {
	shortcut: 'tree.kind.shortcut',
	file_type: 'tree.kind.file_type',
	url_scheme: 'tree.kind.url_scheme',
	registry: 'tree.kind.registry',
	path: 'tree.kind.path',
	service: 'tree.kind.service',
	uninstall_pre: 'tree.kind.uninstall_pre',
	ini: 'tree.kind.ini',
	json: 'tree.kind.json',
	file: 'tree.kind.file',
	group: 'tree.kind.group',
	register: 'tree.kind.register',
	prerequisite: 'tree.kind.prerequisite',
	wrapper: 'tree.kind.wrapper',
	receipt: 'tree.kind.receipt',
};

const SWATCHES = [styles.c0, styles.c1, styles.c2, styles.c3, styles.c4, styles.c5];

/** A component's colour, by its place in the target's list. */
const swatchOf = (tree: Tree, id: string | null): string | undefined => {
	const at = tree.components.findIndex((c) => c.id === id);
	return at < 0 ? undefined : SWATCHES[at % SWATCHES.length];
};

const changeClass = (change: TreeChange | null): string | undefined =>
	change === 'added' ? styles.added : change === 'removed' ? styles.removed : undefined;

const changeWord = (change: TreeChange | null): string | null =>
	change ? t(change === 'added' ? 'tree.change.added' : 'tree.change.removed') : null;

function Components({ tree, busy }: { tree: Tree; busy: boolean }) {
	const studio = useStudio();
	return (
		<section className={ui.card} aria-label={t('tree.components.label')}>
			<h2>{t('tree.components.title')}</h2>
			<ul className={styles.components}>
				{tree.components.map((c: TreeComponent) => (
					<li key={c.id} className={styles.component}>
						<label>
							<input
								type="checkbox"
								checked={c.on}
								disabled={c.required || busy}
								onChange={() => void studio.run(() => studio.installTree.toggle(c.id))}
							/>
							<span>
								<span className={cx(styles.swatch, swatchOf(tree, c.id))} aria-hidden="true" />
								<strong>{c.name}</strong>
								{c.required ? (
									<span
										className={cx(text.dim, text.small)}
									>{` · ${t('tree.components.required')}`}</span>
								) : null}
								<br />
								<span className={cx(text.dim, text.small)}>
									{tn('tree.components.size', c.files, { size: formatBytes(c.bytes) })}
									{c.unknown > 0 ? ` · ${tn('tree.components.unknown', c.unknown)}` : ''}
								</span>
							</span>
						</label>
					</li>
				))}
			</ul>
		</section>
	);
}

function Row({ tree, entry, focused }: { tree: Tree; entry: TreeEntry; focused: boolean }) {
	const studio = useStudio();
	const ref = useRef<HTMLLIElement>(null);
	useEffect(() => {
		if (focused) ref.current?.scrollIntoView?.({ block: 'nearest' });
	}, [focused]);
	const depth = entry.path.split('/').length - 1;
	const name = entry.path.split('/').pop() ?? entry.path;
	const isFolder = entry.kind === 'folder';
	const word = changeWord(entry.change);
	return (
		<li
			ref={ref}
			className={cx(styles.row, changeClass(entry.change), focused && styles.focused)}
			style={{ paddingInlineStart: `${depth * 18 + 6}px` }}
			data-dest={entry.dest ?? undefined}
			data-path={entry.path}
			aria-current={focused ? 'true' : undefined}
		>
			{word ? <span className={styles.sr}>{word}: </span> : null}
			{entry.component ? (
				<span className={cx(styles.swatch, swatchOf(tree, entry.component))} aria-hidden="true" />
			) : null}
			<span className={cx(styles.name, isFolder && styles.folder)}>
				{isFolder ? `${name}/` : name}
			</span>
			<span className={styles.meta}>
				{entry.component ? <span>{entry.component}</span> : null}
				{entry.from_script ? <span>{t('tree.fromScript')}</span> : null}
				{entry.backup ? <span>{t('tree.backup', { path: entry.backup })}</span> : null}
				{entry.disks.map((d) => (
					<button
						key={`${d.medium}/${d.volume}/${d.pack}`}
						type="button"
						className={ui.linklike}
						aria-label={t('tree.disk.show', { name, medium: d.medium })}
						onClick={() => void studio.run(() => studio.showOnDisk(d))}
					>
						{t('tree.disk', { medium: d.medium, volume: d.volume, pack: d.pack })}
					</button>
				))}
			</span>
			{isFolder ? null : entry.staged ? (
				entry.size === null ? null : (
					<span className={styles.size}>
						{formatBytes(entry.size)}
						{entry.estimate ? (
							<>
								{' '}
								<span className={styles.estimate} title={t('tree.estimate.hint')}>
									{t('tree.estimate')}
								</span>
							</>
						) : null}
					</span>
				)
			) : (
				<span className={cx(styles.size, styles.notStaged)} title={t('tree.notStaged.hint')}>
					{t('tree.notStaged')}
				</span>
			)}
		</li>
	);
}

function Root({ tree, root, focus }: { tree: Tree; root: TreeRoot; focus: string | null }) {
	return (
		<section className={styles.root} aria-label={root.placeholder}>
			<div className={styles.rootHead}>
				<h3>{root.placeholder === '(other)' ? t('tree.root.other') : root.placeholder}</h3>
				{root.sample ? (
					<span className={cx(text.dim, text.small)}>
						{t('tree.root.sample', { path: root.sample })}
					</span>
				) : null}
				<span className={cx(text.dim, text.small)}>
					{t('tree.root.bytes', { size: formatBytes(root.bytes) })}
				</span>
			</div>
			<ul className={styles.rows}>
				{root.entries.map((entry) => (
					<Row
						key={`${entry.kind}:${entry.path}:${entry.change ?? ''}`}
						tree={tree}
						entry={entry}
						focused={
							focus !== null &&
							entry.dest !== null &&
							entry.dest.toLowerCase() === focus.toLowerCase()
						}
					/>
				))}
			</ul>
		</section>
	);
}

function Registration({ tree, reg }: { tree: Tree; reg: TreeRegistration }) {
	const whole = reg.dropped?.whole === true;
	const word = changeWord(reg.change);
	return (
		<li className={cx(styles.reg, changeClass(reg.change))} title={reg.dropped?.reason}>
			{word ? <span className={styles.sr}>{word}: </span> : null}
			<span className={styles.kind}>{t(KIND_MESSAGE[reg.kind])}</span>
			{reg.component ? (
				<span className={cx(styles.swatch, swatchOf(tree, reg.component))} aria-hidden="true" />
			) : null}
			<span className={cx(styles.name, whole && styles.dropped)}>
				{whole ? <del>{reg.label}</del> : reg.label}
			</span>
			{reg.detail ? (
				<span className={cx(text.mono, text.small, text.dim, reg.dropped && styles.dropped)}>
					{whole || reg.dropped ? <del>{reg.detail}</del> : reg.detail}
				</span>
			) : null}
			{reg.place ? <span className={cx(text.small, text.dim)}>{reg.place}</span> : null}
			{reg.from_script ? (
				<span className={cx(text.small, text.dim)}>{t('tree.fromScript')}</span>
			) : null}
			{reg.dropped ? (
				<span className={styles.code}>
					{t(reg.dropped.whole ? 'tree.dropped.whole' : 'tree.dropped.args', {
						code: reg.dropped.code,
					})}
				</span>
			) : null}
		</li>
	);
}

function Totals({ tree }: { tree: Tree }) {
	const x = tree.totals;
	return (
		<section className={ui.card} aria-label={t('tree.totals.title')}>
			<h2>{t('tree.totals.title')}</h2>
			<div className={styles.totals} data-testid="tree-totals">
				<span>{tn('tree.totals.files', x.files)}</span>
				<span>{tn('tree.totals.folders', x.folders)}</span>
				<span>{t('tree.totals.bytes', { size: formatBytes(x.bytes) })}</span>
				<span>{tn('tree.totals.registrations', x.registrations)}</span>
				{x.dropped > 0 ? <span>{tn('tree.totals.dropped', x.dropped)}</span> : null}
			</div>
			{x.unknown > 0 ? (
				<p className={cx(text.small, styles.notStaged)}>{tn('tree.totals.unknown', x.unknown)}</p>
			) : null}
			<p className={cx(text.small, x.fits ? text.ok : text.err)}>
				{t('tree.totals.free', { size: formatBytes(x.free_sample) })}{' '}
				{t(x.fits ? 'tree.totals.fits' : 'tree.totals.noFit')}
			</p>
		</section>
	);
}

export function InstallTree() {
	const studio = useStudio();
	const target = usePreview((s) => s.previewTarget);
	const tree = useInstallTree((s) => s.tree);
	const loadedTarget = useInstallTree((s) => s.target);
	const ticked = useInstallTree((s) => s.ticked);
	const loading = useInstallTree((s) => s.loading);
	const error = useInstallTree((s) => s.error);
	const focus = useInstallTree((s) => s.focus);
	useEffect(() => {
		if (target && target !== loadedTarget) void studio.installTree.load(target);
	}, [studio, target, loadedTarget]);

	if (!target) return <p className={text.muted}>{t('tree.pickTarget')}</p>;
	return (
		<div className={styles.wrap}>
			<p className={text.muted}>{t('tree.intro')}</p>
			<div className={ui.toolbar}>
				<button
					type="button"
					className={ui.btn}
					disabled={loading}
					onClick={() => void studio.run(() => studio.installTree.refresh())}
				>
					{t('tree.reload')}
				</button>
				{ticked ? (
					<button
						type="button"
						className={ui.btn}
						disabled={loading}
						onClick={() => void studio.run(() => studio.installTree.reset())}
					>
						{t('tree.reset')}
					</button>
				) : null}
				{tree ? (
					<span className={cx(text.dim, text.small)}>
						{t(tree.source === 'plan' ? 'tree.source.plan' : 'tree.source.compiled')}
					</span>
				) : null}
			</div>
			{error ? (
				<p className={text.err} role="alert">
					{error}
				</p>
			) : null}
			{!tree ? (
				loading ? (
					<p className={text.muted}>{t('tree.loading')}</p>
				) : null
			) : (
				<div className={styles.layout} aria-busy={loading}>
					<div className={styles.side}>
						<Components tree={tree} busy={loading} />
						<Totals tree={tree} />
					</div>
					<div className={styles.side}>
						<section className={ui.card} aria-label={t('tree.tree.label', { target: tree.target })}>
							{tree.roots.map((root) => (
								<Root key={root.placeholder} tree={tree} root={root} focus={focus} />
							))}
						</section>
						<section className={ui.card} aria-label={t('tree.registrations.title')}>
							<h2>{t('tree.registrations.title')}</h2>
							{tree.registrations.length === 0 ? (
								<p className={text.muted}>{t('tree.registrations.empty')}</p>
							) : (
								<ul className={styles.regs}>
									{tree.registrations.map((reg, i) => (
										<Registration
											key={`${reg.kind}:${reg.label}:${reg.change ?? ''}:${i}`}
											tree={tree}
											reg={reg}
										/>
									))}
								</ul>
							)}
						</section>
						{tree.notes.length > 0 ? (
							<section className={ui.card} aria-label={t('tree.notes.title')}>
								<h2>{t('tree.notes.title')}</h2>
								<ul>
									{tree.notes.map((n) => (
										<li key={n}>{n}</li>
									))}
								</ul>
							</section>
						) : null}
					</div>
				</div>
			)}
		</div>
	);
}
