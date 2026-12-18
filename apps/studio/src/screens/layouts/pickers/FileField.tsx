// A file of the project's installer folder: a list of what is there, or a path typed by hand.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useEffect, useState } from 'react';
import { useStudio } from '../../../app/StudioContext';
import { t } from '../../../i18n/messages';
import type { FileKind, PickableFile, PropSpec } from '../../../lib/types';
import text from '../../../ui/text.module.css';
import { FieldShell } from './FieldShell';
import styles from './pickers.module.css';
import { lineKeys, textOf, useDraft } from './useDraft';
import { useChecked, type FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	differs: boolean;
	onReset: () => void;
}

/** An image names a picture; every other node with a `source` names a text file. */
const fileKindOf = (nodeKind: string): FileKind => (nodeKind === 'image' ? 'picture' : 'text');

export function FileField({ spec, ctx, differs, onReset }: Props) {
	const studio = useStudio();
	const [files, setFiles] = useState<PickableFile[]>([]);
	const fileKind = fileKindOf(ctx.kind);
	useEffect(() => {
		let current = true;
		void Promise.resolve()
			.then(() => studio.api.listPickableFiles(fileKind))
			.then((list) => current && setFiles(list))
			.catch(() => current && setFiles([]));
		return () => {
			current = false;
		};
	}, [studio, fileKind]);
	const [draft, setDraft, shown] = useDraft(ctx.value, textOf);
	const { check, save } = useChecked(ctx, draft.trim() === '' ? undefined : draft.trim());
	const known = files.some((f) => f.path === shown);
	return (
		<FieldShell
			spec={spec}
			notes={check?.notes}
			differs={differs}
			onReset={onReset}
			look={ctx.look}
		>
			{({ id, describedBy }) => (
				<div className={styles.row}>
					<select
						aria-label={t('layouts.field.projectFiles')}
						value={known ? shown : ''}
						onChange={(e) => void save(e.target.value === '' ? undefined : e.target.value)}
					>
						<option value="">{t('layouts.field.noFile')}</option>
						{files.map((f) => (
							<option key={f.path} value={f.path}>
								{f.path}
							</option>
						))}
					</select>
					<input
						id={id}
						type="text"
						aria-describedby={describedBy}
						className={text.mono}
						value={draft}
						spellCheck={false}
						onChange={(e) => setDraft(e.target.value)}
						onBlur={(e) => {
							if (e.target.value.trim() !== shown)
								void save(e.target.value.trim() === '' ? undefined : e.target.value.trim());
						}}
						onKeyDown={lineKeys(shown, setDraft)}
					/>
				</div>
			)}
		</FieldShell>
	);
}
