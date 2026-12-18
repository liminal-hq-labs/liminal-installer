// How the inspector groups a node's properties: by what the property is for.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { PropSpec } from '../../../lib/types';

export type PropGroup = 'content' | 'layout' | 'behaviour' | 'renderer';

export const PROP_GROUPS: PropGroup[] = ['content', 'layout', 'behaviour', 'renderer'];

/** A property read by only some renderers is per-renderer; the rest are grouped by the kind of value they hold. */
export function groupOf(spec: PropSpec): PropGroup {
	if (spec.renderers.length > 0) return 'renderer';
	switch (spec.type) {
		case 'number':
		case 'enum':
		case 'colour':
			return 'layout';
		case 'condition':
		case 'bind':
		case 'list':
		case 'bool':
			return 'behaviour';
		default:
			return 'content';
	}
}
