// A condition box: the expression as text, parsed by the engine's own parser through the backend.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t } from '../../../i18n/messages';
import type { PropSpec } from '../../../lib/types';
import { cx } from '../../../ui/cx';
import text from '../../../ui/text.module.css';
import { FieldShell } from './FieldShell';
import { lineKeys, textOf, useDraft } from './useDraft';
import { useChecked, type FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	differs: boolean;
	onReset: () => void;
}

export function ConditionField({ spec, ctx, differs, onReset }: Props) {
	const [draft, setDraft, shown] = useDraft(ctx.value, textOf);
	const { check, save } = useChecked(ctx, draft.trim() === '' ? undefined : draft);
	return (
		<FieldShell
			spec={spec}
			notes={check?.notes}
			differs={differs}
			onReset={onReset}
			look={ctx.look}
		>
			{({ id, describedBy }) => (
				<input
					id={id}
					type="text"
					aria-describedby={describedBy}
					aria-invalid={check?.ok === false}
					className={cx(text.mono)}
					value={draft}
					placeholder={t('layouts.field.conditionExample')}
					spellCheck={false}
					onChange={(e) => setDraft(e.target.value)}
					onBlur={(e) => {
						if (e.target.value !== shown)
							void save(e.target.value.trim() === '' ? undefined : e.target.value);
					}}
					onKeyDown={lineKeys(shown, setDraft)}
				/>
			)}
		</FieldShell>
	);
}
