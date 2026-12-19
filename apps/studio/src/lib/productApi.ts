// The calls for the product's identity: its fields, its icons and what a built setup program will show.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../i18n/messages';
import { StudioError, invokeCommand } from './api';
import type { IdentityView, ProductView } from './types';

/**
 * The Overview's Product card and "What SETUP.EXE will show" panel. The backend owns the fields, the
 * checks about them and every value a build will show (`li_build::identity`, D212); the screens draw
 * what these return and send each edit as one undoable command.
 */
export interface ProductApi {
	/** The `[product]` fields, both icons, the checks that name a field and the targets that get an identity. */
	getProduct(): Promise<ProductView>;
	/** Sets one text field; an empty value takes the key out. One undo entry. */
	setProductField(field: string, value: string, label: string): Promise<ProductView>;
	/** Chooses an `.ico` for `icon` or `uninstall_icon` (copied beside `installer.toml`), or clears it when `path` is null. One undo entry. */
	setProductIcon(field: string, path: string | null, label: string): Promise<ProductView>;
	/** What a build of `target` will show. */
	installerIdentity(target: string): Promise<IdentityView>;
	/** Asks the person for an `.ico` file; null when cancelled or unsupported. */
	pickIconFile(startIn?: string): Promise<string | null>;
}

/** The desktop shell's product calls: Tauri commands and the native file dialog. */
export function tauriProduct(): ProductApi {
	const invoke = invokeCommand;
	return {
		getProduct: () => invoke('get_product'),
		setProductField: (field, value, label) => invoke('set_product_field', { field, value, label }),
		setProductIcon: (field, path, label) => invoke('set_product_icon', { field, path, label }),
		installerIdentity: (target) => invoke('installer_identity', { target }),
		pickIconFile: async (startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: false,
				multiple: false,
				title: t('product.pickIconTitle'),
				filters: [{ name: t('product.iconFilter'), extensions: ['ico'] }],
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
	};
}

const unavailable = () => new StudioError('backend', t('authoring.unavailable'));

/** Product calls for a backend with none, such as a test double: every call fails with a message. */
export const noProduct: ProductApi = {
	getProduct: async () => {
		throw unavailable();
	},
	setProductField: async () => {
		throw unavailable();
	},
	setProductIcon: async () => {
		throw unavailable();
	},
	installerIdentity: async () => {
		throw unavailable();
	},
	pickIconFile: async () => null,
};
