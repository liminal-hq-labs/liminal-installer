// The project store: the open project and the documents and selections tied to it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createStore, type StoreApi } from 'zustand/vanilla';
import type { Scope } from '@liminal-hq/installer-renderer';
import type {
	NodeSchema,
	FlowView,
	HistoryView,
	Layout,
	McpInfo,
	Problem,
	ProjectSummary,
} from '../lib/types';

export interface ProjectState {
	summary: ProjectSummary | null;
	history: HistoryView;
	mcp: McpInfo | null;
	/** Why the agent server is off although it is switched on. */
	mcpError: string | null;
	problems: Problem[];
	flowId: string;
	flow: FlowView | null;
	selectedStep: string | null;
	connectFrom: string | null;
	layoutId: string;
	layout: Layout | null;
	/** The stage layout of the open layout's theme, when it has one. */
	stageLayout: Layout | null;
	/** Whether the selected node is in the page's layout or in the theme's stage. */
	layoutScope: Scope;
	layoutPath: number[];
	overrideRenderer: string | null;
	/** The renderer the Layouts screen previews with; empty until chosen, when the first target's renderer is used. */
	layoutRenderer: string;
	/** The layout node schema from the backend, read once at start. */
	nodeSchema: NodeSchema | null;
	/** Why the schema could not be read. */
	nodeSchemaError: string | null;
	showHistory: boolean;
	/** Counts requests to bring the Overview's checks list into view. */
	checksRequest: number;
}

export const initialProjectState: ProjectState = {
	summary: null,
	history: { entries: [], can_undo: false, can_redo: false },
	mcp: null,
	mcpError: null,
	problems: [],
	flowId: 'install',
	flow: null,
	selectedStep: null,
	connectFrom: null,
	layoutId: 'welcome',
	layout: null,
	stageLayout: null,
	layoutScope: 'page',
	layoutPath: [],
	overrideRenderer: null,
	layoutRenderer: '',
	nodeSchema: null,
	nodeSchemaError: null,
	showHistory: false,
	checksRequest: 0,
};

export type ProjectStore = StoreApi<ProjectState>;

export const createProjectStore = (): ProjectStore =>
	createStore<ProjectState>(() => ({ ...initialProjectState }));
