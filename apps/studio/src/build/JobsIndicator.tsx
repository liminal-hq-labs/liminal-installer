// The status bar's Jobs indicator: shows the build that is running or just finished, and opens its panel.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { useBuild, useStudio } from '../app/StudioContext';
import { t } from '../i18n/messages';
import { isRunning } from '../stores/build';

const FINISHED = {
	done: 'build.jobs.done',
	failed: 'build.jobs.failed',
	refused: 'build.jobs.refused',
	cancelled: 'build.jobs.cancelled',
} as const;

/** A button for the build on show, or nothing when none ran. */
export function JobsIndicator({ className }: { className?: string }) {
	const studio = useStudio();
	const status = useBuild((s) => s.status);
	const open = useBuild((s) => s.open);
	if (!status) return null;
	const label = isRunning(status)
		? status.kind === 'build_all'
			? t('build.jobs.all')
			: t('build.jobs.running', { target: status.current ?? '' })
		: status.state in FINISHED
			? t(FINISHED[status.state as keyof typeof FINISHED])
			: t('build.title');
	return (
		<button
			type="button"
			className={className}
			id="status-jobs"
			title={t('build.jobs.show')}
			aria-expanded={open}
			onClick={() => {
				studio.builds.show();
				if (studio.nav.current() !== 'project') studio.go('project');
			}}
		>
			{label}
		</button>
	);
}
