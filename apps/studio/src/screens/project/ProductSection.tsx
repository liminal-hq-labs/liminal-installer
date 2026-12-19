// The Overview's Product card and "What SETUP.EXE will show" panel, with the one read of the backend that both draw.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// The backend owns the fields, the checks and the identity (D212). This reads them again whenever the project changes (an edit
// here, an undo, an agent's change), so the card and the panel show what is on disk.

import { useCallback, useEffect, useRef, useState } from 'react';
import { useProject, useStudio } from '../../app/StudioContext';
import { t } from '../../i18n/messages';
import { errorMessage } from '../../lib/api';
import text from '../../ui/text.module.css';
import ui from '../../ui/ui.module.css';
import type { IdentityView, ProductView } from '../../lib/types';
import { IdentityPanel } from './IdentityPanel';
import { ProductCard } from './ProductCard';

type IconField = 'icon' | 'uninstall_icon';
const FIELD_NAME = {
	name: 'product.field.name',
	publisher: 'product.field.publisher',
	description: 'product.field.description',
	homepage: 'product.field.homepage',
	support: 'product.field.support',
	copyright: 'product.field.copyright',
	licence: 'product.field.licence',
	licence_id: 'product.field.licenceId',
	readme: 'product.field.readme',
} as const;

export function ProductSection() {
	const studio = useStudio();
	const summary = useProject((s) => s.summary);
	const [view, setView] = useState<ProductView | null>(null);
	const [loadError, setLoadError] = useState<string | null>(null);
	const [target, setTarget] = useState('');
	const [identity, setIdentity] = useState<IdentityView | null>(null);
	const [identityError, setIdentityError] = useState<string | null>(null);
	const [loading, setLoading] = useState(false);
	const [busy, setBusy] = useState(false);
	// A newer read wins over one in flight.
	const generation = useRef(0);
	const chosen = useRef('');
	chosen.current = target;

	const load = useCallback(
		async (wanted?: string) => {
			const mine = ++generation.current;
			setLoading(true);
			try {
				const next = await studio.api.getProduct();
				const pick = [wanted, chosen.current].find((x) => x && next.identity_targets.includes(x));
				const use = pick ?? next.identity_targets[0] ?? '';
				let found: IdentityView | null = null;
				let failed: string | null = null;
				if (use) {
					try {
						found = await studio.api.installerIdentity(use);
					} catch (e) {
						failed = errorMessage(e);
					}
				}
				if (mine !== generation.current) return;
				setView(next);
				setLoadError(null);
				setTarget(use);
				setIdentity(found);
				setIdentityError(failed);
			} catch (e) {
				if (mine === generation.current) setLoadError(errorMessage(e));
			} finally {
				if (mine === generation.current) setLoading(false);
			}
		},
		[studio],
	);

	// The summary is read again after every change from any source, and so is the card.
	useEffect(() => {
		void load();
	}, [load, summary]);

	const edit = async (work: () => Promise<ProductView>) => {
		setBusy(true);
		try {
			await studio.run(async () => {
				setView(await work());
				await load();
			});
		} finally {
			setBusy(false);
		}
	};

	const onField = (field: keyof typeof FIELD_NAME, value: string) =>
		edit(() =>
			studio.api.setProductField(
				field,
				value,
				t('product.history.field', { field: t(FIELD_NAME[field]) }),
			),
		);

	const whichName = (field: IconField) =>
		t(field === 'icon' ? 'product.icon.setupLower' : 'product.icon.uninstallLower');

	const choose = (field: IconField, path: string) =>
		edit(() =>
			studio.api.setProductIcon(
				field,
				path,
				t('product.history.icon', { which: whichName(field) }),
			),
		);

	const onPickIcon = async (field: IconField) => {
		const path = await studio.api.pickIconFile();
		if (path) await choose(field, path);
	};

	const onDropIcon = async (field: IconField, paths: string[]) => {
		const ico = paths.find((p) => p.toLowerCase().endsWith('.ico'));
		if (ico) await choose(field, ico);
		else studio.toasts.show(t('product.dropFailed'), true, 6000);
	};

	if (!view) {
		return (
			<section className={ui.card} aria-labelledby="product-h">
				<h2 id="product-h">{t('product.title')}</h2>
				<p className={loadError ? text.err : text.muted}>{loadError ?? t('product.loading')}</p>
			</section>
		);
	}
	return (
		<>
			<ProductCard
				view={view}
				identity={identity}
				busy={busy}
				onField={(field, value) => void onField(field, value)}
				onPickIcon={(field) => void studio.run(() => onPickIcon(field))}
				onClearIcon={(field) =>
					void edit(() =>
						studio.api.setProductIcon(
							field,
							null,
							t('product.history.iconClear', { which: whichName(field) }),
						),
					)
				}
				onDropIcon={(field, paths) => void onDropIcon(field, paths)}
			/>
			<IdentityPanel
				targets={view.identity_targets}
				selected={target}
				identity={identity}
				loading={loading}
				error={identityError}
				onSelect={(next) => {
					setTarget(next);
					void load(next);
				}}
			/>
		</>
	);
}
