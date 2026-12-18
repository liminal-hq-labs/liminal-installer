// The problems the checks found at a place, as a short list.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import type { Problem } from '../../lib/types';
import { MessageText } from '../../ui/MessageText';
import { cx } from '../../ui/cx';
import text from '../../ui/text.module.css';
import styles from '../ComponentsScreen.module.css';

export function Problems({ problems }: { problems: Problem[] }) {
	if (problems.length === 0) return null;
	return (
		<ul className={styles.problems}>
			{problems.map((p, i) => (
				<li key={i} className={cx(text.small, p.severity === 'error' ? text.err : styles.warn)}>
					<MessageText message={p.message} />
					{p.code ? <code className={cx(text.mono, text.dim)}> {p.code}</code> : null}
				</li>
			))}
		</ul>
	);
}
