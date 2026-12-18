// A condition: the flow editor's condition box, which asks the backend's `check_condition`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { PropSpec } from '../../../lib/types';
import { ConditionBox } from '../../flow/ConditionBox';
import { FieldShell } from './FieldShell';
import type { FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	differs: boolean;
	onReset: () => void;
}

export function ConditionField({ spec, ctx, differs, onReset }: Props) {
	const value = typeof ctx.value === 'string' ? ctx.value : undefined;
	return (
		<FieldShell spec={spec} differs={differs} onReset={onReset} look={ctx.look} ownLabel>
			{() => (
				<ConditionBox
					value={value}
					label={spec.name}
					onCommit={(next) => ctx.commit(next === '' ? undefined : next)}
				/>
			)}
		</FieldShell>
	);
}
