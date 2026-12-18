// The compiled content of a retro target's page: what its own setup program puts there, and what the layout has that it will not draw.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { t } from '../i18n/messages';
import { errorMessage } from '../lib/api';
import type { LookApi } from '../lib/api';
import type { CompiledPage, CompiledWidget } from '../lib/types';
import { cx } from '../ui/cx';
import text from '../ui/text.module.css';
import { runtimeName } from './FidelityBadge';
import styles from './look.module.css';

/** Compiles the page for `target` and `step` when `refreshKey` changes; null while it is not known. */
export function useCompiledPage(
	api: LookApi,
	target: string,
	step: string,
	refreshKey?: unknown,
): { page: CompiledPage | null; error: string | null } {
	const [state, setState] = useState<{ page: CompiledPage | null; error: string | null }>({
		page: null,
		error: null,
	});
	useEffect(() => {
		let live = true;
		api
			.getCompiledPage(target, step)
			.then((page) => live && setState({ page, error: null }))
			.catch((e) => live && setState({ page: null, error: errorMessage(e) }));
		return () => {
			live = false;
		};
	}, [api, target, step, refreshKey]);
	return state;
}

function Widget({ widget }: { widget: CompiledWidget }) {
	const lines =
		widget.items.length > 0
			? widget.items.map((item) => (
					<li key={item.label}>
						<span aria-hidden="true">
							{widget.kind === 'radio' ? (item.on ? '◉' : '○') : item.on ? '☑' : '☐'}
						</span>{' '}
						{item.label}{' '}
						<span className={cx(text.dim, text.small)}>
							{widget.kind === 'radio'
								? item.on
									? t('compiled.selected')
									: ''
								: item.on
									? t('compiled.checked')
									: t('compiled.unchecked')}
						</span>
					</li>
				))
			: null;
	return (
		<li className={styles.widget} data-kind={widget.kind}>
			<span className={styles.kind}>{widget.kind}</span>
			<span>
				{widget.text}
				{widget.value ? <code> {widget.value}</code> : null}
				{!widget.enabled ? (
					<span className={cx(text.dim, text.small)}> ({t('compiled.disabled')})</span>
				) : null}
				{lines ? <ul className={styles.items}>{lines}</ul> : null}
			</span>
		</li>
	);
}

/** The compiled page, its differences from the layout and the compiler's notes. */
export function CompiledPanel({
	api,
	target,
	step,
	renderer,
	refreshKey,
}: {
	api: LookApi;
	target: string;
	step: string;
	renderer: string;
	refreshKey?: unknown;
}) {
	const { page, error } = useCompiledPage(api, target, step, refreshKey);
	return (
		<section className={styles.panel} aria-label={t('compiled.title')} data-testid="compiled-panel">
			<h3>{t('compiled.title')}</h3>
			<p className={cx(text.muted, text.small)}>
				{t('compiled.intro', { runtime: runtimeName(renderer) })}
			</p>
			{error ? (
				<p className={text.err} role="alert">
					{t('compiled.failed', { message: error })}
				</p>
			) : !page ? (
				<p className={text.muted}>{t('compiled.loading')}</p>
			) : (
				<>
					<p>
						<strong>{page.title}</strong>{' '}
						<span className={cx(text.dim, text.small)}>
							{t('compiled.stepOf', { number: page.number, total: page.total })}
						</span>
					</p>
					<h4>{t('compiled.widgets')}</h4>
					{page.widgets.length === 0 ? (
						<p className={text.muted}>{t('compiled.noWidgets')}</p>
					) : (
						<ul className={styles.widgets}>
							{page.widgets.map((widget, i) => (
								<Widget key={i} widget={widget} />
							))}
						</ul>
					)}
					<h4>{t('compiled.differences')}</h4>
					{page.differences.length === 0 ? (
						<p className={text.ok} data-testid="compiled-no-differences">
							{t('compiled.noDifferences')}
						</p>
					) : (
						<ul className={styles.differences} data-testid="compiled-differences">
							{page.differences.map((d, i) => (
								<li key={i}>
									<code>{d.node}</code> <span className={text.muted}>{d.reason}</span>
								</li>
							))}
						</ul>
					)}
					{page.warnings.length > 0 ? (
						<>
							<h4>{t('compiled.warnings')}</h4>
							<ul className={styles.differences}>
								{page.warnings.map((w, i) => (
									<li key={i}>{w}</li>
								))}
							</ul>
						</>
					) : null}
					{page.cells && page.cells.length > 0 ? (
						<>
							<h4>{t('compiled.cells')}</h4>
							<pre className={styles.cells} data-testid="compiled-cells">
								{page.cells.join('\n')}
							</pre>
						</>
					) : null}
					<p className={cx(text.dim, text.small)}>
						{t('compiled.timing', { compile: page.compile_ms, run: page.run_ms })}
					</p>
				</>
			)}
		</section>
	);
}
