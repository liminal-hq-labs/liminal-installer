// The sections of Preferences, in the order they are listed.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { t, type MessageId } from '../i18n/messages';
import type { SettingsSectionDef } from '@liminal-hq/studio-chrome/SettingsShell/types';
import {
	AdvancedPage,
	AgentsPage,
	AppearancePage,
	EditorPage,
	GeneralPage,
	PreviewPage,
	ProjectsPage,
	RuntimesPage,
	type PageProps,
} from './pages';

export const SECTION_IDS = [
	'general',
	'appearance',
	'editor',
	'preview',
	'agents',
	'projects',
	'runtimes',
	'advanced',
] as const;
export type SectionId = (typeof SECTION_IDS)[number];

export const SECTION_LABELS: Record<SectionId, MessageId> = {
	general: 'prefs.section.general',
	appearance: 'prefs.section.appearance',
	editor: 'prefs.section.editor',
	preview: 'prefs.section.preview',
	agents: 'prefs.section.agents',
	projects: 'prefs.section.projects',
	runtimes: 'prefs.section.runtimes',
	advanced: 'prefs.section.advanced',
};

const PAGES: Record<SectionId, (props: PageProps) => React.JSX.Element> = {
	general: GeneralPage,
	appearance: AppearancePage,
	editor: EditorPage,
	preview: PreviewPage,
	agents: AgentsPage,
	projects: ProjectsPage,
	runtimes: RuntimesPage,
	advanced: AdvancedPage,
};

/** The sections for the shell, each drawing its page over `props`. */
export function preferenceSections(props: PageProps): SettingsSectionDef[] {
	return SECTION_IDS.map((id) => {
		const Page = PAGES[id];
		return { id, label: t(SECTION_LABELS[id]), render: () => <Page {...props} /> };
	});
}
