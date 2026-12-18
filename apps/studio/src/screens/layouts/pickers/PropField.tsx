// One property field of the inspector, drawn by the property's type from the node schema.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { PropSpec } from '../../../lib/types';
import { ArtField } from './ArtField';
import { ColourField } from './ColourField';
import { ConditionField } from './ConditionField';
import { FileField } from './FileField';
import { ItemsField } from './ItemsField';
import { PlaceholderField } from './PlaceholderField';
import { ChoiceField, ScalarField } from './ScalarField';
import type { FieldContext } from './useChecked';

interface Props {
	spec: PropSpec;
	ctx: FieldContext;
	/** True when the edited renderer's override holds a value that differs from the base node's. */
	differs: boolean;
	onReset: () => void;
}

export function PropField({ spec, ctx, differs, onReset }: Props) {
	const props = { spec, ctx, differs, onReset };
	switch (spec.type) {
		case 'colour':
			return <ColourField {...props} />;
		case 'art':
			return <ArtField {...props} />;
		case 'items':
			return <ItemsField {...props} />;
		case 'condition':
			return <ConditionField {...props} />;
		case 'asset':
			return <FileField {...props} />;
		case 'placeholder-text':
			return <PlaceholderField {...props} />;
		case 'enum':
		case 'bool':
			return <ChoiceField {...props} />;
		default:
			return <ScalarField {...props} />;
	}
}
