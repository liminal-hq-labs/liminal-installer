// An icon drawn at 16, 32 and 48 pixels and in 16 colours, each on a light and on a dark ground.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../../i18n/messages';
import type { IconPreview, IconView } from '../../lib/types';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import styles from './Product.module.css';

const GROUNDS = [
	{ id: 'light', name: 'product.ground.light', style: styles.light },
	{ id: 'dark', name: 'product.ground.dark', style: styles.dark },
] as const;

/** The pictures the backend decoded, one cell for each size and ground; the pictures are PNGs, so any web view draws them. */
export function IconShowcase({ icon, name }: { icon: IconView; name: string }) {
	const cells: { preview: IconPreview; label: string; sixteen: boolean }[] = [
		...icon.previews.map((preview) => ({
			preview,
			label: t('product.icon.sizeLabel', { size: preview.size }),
			sixteen: false,
		})),
		...(icon.sixteen_colour
			? [{ preview: icon.sixteen_colour, label: t('product.icon.sixteenLabel'), sixteen: true }]
			: []),
	];
	if (cells.length === 0)
		return <p className={cx(text.dim, text.small)}>{t('product.icon.none')}</p>;
	return (
		<div className={styles.showcase}>
			{GROUNDS.map((ground) => (
				<div key={ground.id} className={cx(styles.ground, ground.style)}>
					{cells.map(({ preview, label, sixteen }) => (
						<figure key={label} className={styles.cell}>
							<img
								className={styles.pixels}
								src={preview.data_url}
								width={preview.size}
								height={preview.size}
								alt={
									sixteen
										? t('product.icon.sixteenAlt', { name, ground: t(ground.name) })
										: t('product.icon.alt', {
												name,
												size: preview.size,
												ground: t(ground.name),
											})
								}
							/>
							<figcaption>{label}</figcaption>
						</figure>
					))}
				</div>
			))}
		</div>
	);
}
