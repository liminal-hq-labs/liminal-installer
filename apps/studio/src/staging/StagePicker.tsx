// The button that asks for the files a rule needs: one file, several files or a folder.
//
// The Components screen and the guided step on the Overview both use it, so a person points at files the same way in each.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useStudio } from '../app/StudioContext';
import { t } from '../i18n/messages';
import type { PickKind } from '../lib/types';
import { cx } from '../ui/cx';
import ui from '../ui/ui.module.css';

export interface StagePickerProps {
	kind: PickKind;
	/** Where the dialog starts, such as the folder the files came from last time. */
	startIn?: string;
	disabled?: boolean;
	/** Names the rule for a screen reader: "Choose file for dist/{target}/APP.EXE". */
	rule?: string;
	onPicked(paths: string[]): void;
}

const LABEL = {
	file: 'staging.chooseFile',
	files: 'staging.chooseFiles',
	folder: 'staging.chooseFolder',
} as const;

export function StagePicker({ kind, startIn, disabled, rule, onPicked }: StagePickerProps) {
	const studio = useStudio();
	const pick = async () => {
		const paths = await studio.api.pickStageFiles(kind, startIn, rule);
		if (paths.length > 0) onPicked(paths);
	};
	return (
		<button
			type="button"
			className={cx(ui.btn, ui.small)}
			disabled={disabled}
			aria-label={rule ? t('staging.chooseFor', { what: t(LABEL[kind]), rule }) : undefined}
			onClick={() => void studio.run(pick)}
		>
			{t(LABEL[kind])}
		</button>
	);
}
