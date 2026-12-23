// The Studio backend as the UI sees it: Tauri commands, or an in-browser demo in development.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { convertFileSrc } from '@tauri-apps/api/core';
import { t } from '../i18n/messages';
import { tauriAuthoring, type AuthoringApi } from './authoringApi';
import type {
	AssetResult,
	BindSuggestion,
	BuildPlan,
	BuildStatus,
	RuntimeKind,
	RuntimeStatus,
	ConditionCheck,
	CompiledPage,
	ArtPreset,
	FileKind,
	PickableFile,
	PlaceholderInfo,
	PropCheck,
	Swatch,
	NodeEdit,
	NodeSchema,
	Placement,
	ChangeEvent,
	PreviewEvent,
	ErrorKind,
	Flow,
	FlowCompare,
	FlowView,
	FlowWalk,
	HistoryView,
	InstallTree,
	Layout,
	LayoutNode,
	LayoutChoice,
	LayoutEntry,
	MediaEdit,
	MediaInfo,
	MediaKind,
	MediaPlan,
	McpInfo,
	NewTheme,
	Preview,
	Problem,
	ProjectSummary,
	RealRenderImage,
	RealRenderJob,
	RealRenderKey,
	RealRenderTool,
	RenderOptions,
	Scenario,
	ScriptDiagnostic,
	ScriptReport,
	ScriptStep,
	TargetInfo,
	TauriImportResult,
	TauriSettingsChange,
	TauriView,
	TemplateInfo,
	TemplatePlan,
	TemplatePreview,
	TemplateProblem,
	TemplateRequest,
	ThemeEdit,
	ThemeSummary,
	ThemeView,
	TuiFrame,
	TuiKey,
	TuiKeyResult,
	TuiOpened,
} from './types';

/** Live terminal sessions: the real `tui` screen, which the backend draws and the UI only shows. */
export interface TuiApi {
	/** Opens a session on a `tui` target's install-flow step or layout id, at `size` cells. */
	tuiSessionOpen(
		target: string,
		stepId: string,
		state?: Record<string, unknown>,
		size?: { cols: number; rows: number },
	): Promise<TuiOpened>;
	tuiSessionKey(session: string, key: TuiKey): Promise<TuiKeyResult>;
	tuiSessionResize(session: string, cols: number, rows: number): Promise<TuiFrame>;
	tuiSessionClose(session: string): Promise<void>;
}

/** Pickers that offer nothing, for test fakes that draw no inspector fields. A check accepts every value. */
export const noInspector: Pick<
	Api,
	'listPickableFiles' | 'listArtPresets' | 'listSwatches' | 'listPlaceholders' | 'checkProp'
> = {
	listPickableFiles: async () => [],
	listArtPresets: async () => [],
	listSwatches: async () => [],
	listPlaceholders: async () => [],
	checkProp: async () => ({ ok: true, notes: [] }),
};

/** A terminal API for backends with no renderer to run, such as the browser demo and test fakes. */
export const noTerminal: TuiApi = {
	tuiSessionOpen: async () => {
		throw new StudioError('backend', t('terminal.demoUnavailable'));
	},
	tuiSessionKey: async () => {
		throw new StudioError('backend', t('terminal.demoUnavailable'));
	},
	tuiSessionResize: async () => {
		throw new StudioError('backend', t('terminal.demoUnavailable'));
	},
	tuiSessionClose: async () => undefined,
};

/**
 * The compiled look of a page and its real render (D146, D147). The backend compiles, runs the real
 * flow on the host and runs the real runtime headless; the UI asks, polls and shows the picture it is
 * given. A picture is a file the backend allows for the asset protocol, so it is shown by address and
 * never sent through a command as base64.
 */
export interface LookApi {
	/** The layout a target draws for page `name` and the stage around it: its theme's own, the fallback chain, then shared. */
	getLayoutChoice(target: string, name: string): Promise<LayoutChoice>;
	/** What the real runtime of a retro target puts on a step's page, with no emulator. */
	getCompiledPage(
		target: string,
		step: string,
		state?: Record<string, unknown>,
	): Promise<CompiledPage>;
	/** Per runtime, whether a real render can run here and what to install when it cannot. */
	realRenderTools(): Promise<RealRenderTool[]>;
	/** The key a render of the page has now, and whether its picture is already cached. */
	realRenderKey(
		target: string,
		step: string,
		state?: Record<string, unknown>,
		options?: RenderOptions,
	): Promise<RealRenderKey>;
	/** Starts a job (or answers at once from the cache). `options.lintel` draws the page as the Lintel window would. */
	realRenderStart(
		target: string,
		step: string,
		state?: Record<string, unknown>,
		options?: RenderOptions,
	): Promise<RealRenderJob>;
	realRenderStatus(job: string): Promise<RealRenderJob>;
	realRenderCancel(job: string): Promise<RealRenderJob>;
	/** The address a finished render's picture is shown from. */
	realRenderImageSrc(image: RealRenderImage): string;
}

const noLookError = () => new StudioError('backend', t('look.unavailable'));

/** A look API for a backend with none, such as a test double: every call fails with a message. */
export const noLook: LookApi = {
	getLayoutChoice: async () => {
		throw noLookError();
	},
	getCompiledPage: async () => {
		throw noLookError();
	},
	realRenderTools: async () => {
		throw noLookError();
	},
	realRenderKey: async () => {
		throw noLookError();
	},
	realRenderStart: async () => {
		throw noLookError();
	},
	realRenderStatus: async () => {
		throw noLookError();
	},
	realRenderCancel: async () => {
		throw noLookError();
	},
	realRenderImageSrc: () => '',
};

/**
 * Building a target (D157, D158). The backend owns the checks, the version rule, the runtimes and the
 * job; the UI asks for a plan, starts a build, polls `buildStatus` or listens to `studio://job`, and
 * cancels. A build the checks refuse comes back with `state: 'refused'` and its causes, never as an error.
 */
export interface BuildApi {
	/** What a build of the target needs: its version, outputs, runtimes and the errors that would refuse it. */
	getBuildPlan(target: string): Promise<BuildPlan>;
	/** Starts a build; `saveVersion` keeps `version` as the project's. */
	buildTarget(
		target: string,
		options?: { version?: string; saveVersion?: boolean; outputs?: string[] },
	): Promise<BuildStatus>;
	/** Builds every target in turn, carrying on after a failure. */
	buildAll(options?: { version?: string; saveVersion?: boolean }): Promise<BuildStatus>;
	buildStatus(job: string): Promise<BuildStatus>;
	buildCancel(job: string): Promise<BuildStatus>;
	/** This session's builds, newest first. */
	listBuilds(): Promise<BuildStatus[]>;
	/** Each runtime a build can carry and whether it was found. */
	getBuildRuntimes(): Promise<RuntimeStatus[]>;
	/** Names (or with `null` clears) the file a build carries; it is kept in Preferences. */
	setBuildRuntime(runtime: RuntimeKind, path: string | null): Promise<RuntimeStatus[]>;
	/** Calls `handler` with a build as it moves (the `studio://job` event); resolves to an unsubscribe function. */
	onJob(handler: (status: BuildStatus) => void): Promise<() => void>;
	/** Asks the person for the file a runtime is: a window of the system's. Null when cancelled. */
	pickRuntime(runtime: RuntimeKind, startIn?: string): Promise<string | null>;
	/** Shows a file a build wrote, or its folder, in the file manager (the desktop shell only). */
	revealBuildOutput(path: string): Promise<void>;
}

const noBuildError = () => new StudioError('backend', t('build.unavailable'));

/** A build API for a backend with none, such as the browser demo and test doubles: every call fails with a message. */
export const noBuild: BuildApi = {
	getBuildPlan: async () => {
		throw noBuildError();
	},
	buildTarget: async () => {
		throw noBuildError();
	},
	buildAll: async () => {
		throw noBuildError();
	},
	buildStatus: async () => {
		throw noBuildError();
	},
	buildCancel: async () => {
		throw noBuildError();
	},
	listBuilds: async () => [],
	getBuildRuntimes: async () => [],
	setBuildRuntime: async () => {
		throw noBuildError();
	},
	onJob: async () => () => undefined,
	pickRuntime: async () => null,
	revealBuildOutput: async () => {
		throw noBuildError();
	},
};

/**
 * What lands where (D171): the install tree of a target, which the backend works out (the engine's plan for a
 * modern target, the real `li-retro` install run on the host for a retro one). The screen only draws it.
 */
export interface InstallTreeApi {
	/**
	 * The tree of `target` with `components` ticked (required ones are always on; null is the default choice).
	 * `against` is another choice to compare with, so the rows that came or went carry `change`.
	 */
	getInstallTree(
		target: string,
		components?: string[] | null,
		against?: string[] | null,
	): Promise<InstallTree>;
}

/** The project's media (`[[media]]`): the disks and discs it ships on, and what is on each. */
export interface MediaApi extends InstallTreeApi {
	listMedia(): Promise<MediaInfo[]>;
	/** The plan of one medium; `overrides` plans it with unsaved edits applied and writes nothing. */
	getMediaPlan(id: string, overrides?: MediaEdit): Promise<MediaPlan>;
	/** Adds a medium of `kind` with every retro target; `label` names the history entry. */
	addMedia(kind: MediaKind, label: string): Promise<MediaInfo>;
	/** Changes one medium; a field of `edit` left out is not touched. `label` names the history entry. */
	setMedia(id: string, edit: MediaEdit, label: string): Promise<MediaInfo>;
	removeMedia(id: string, label: string): Promise<void>;
	/** Asks the person for a file to use as the medium's `README.TXT`; null if cancelled. */
	pickReadme(startIn?: string): Promise<string | null>;
}

/**
 * A media API for a backend that cannot plan a medium. The desktop shell and the browser demo both can
 * (D84, D137), so it is for test doubles and any future backend without a planner. Every call fails with a
 * message the screen shows.
 */
export const noMedia: MediaApi = {
	getInstallTree: async () => {
		throw new StudioError('backend', t('tree.unavailable'));
	},
	listMedia: async () => {
		throw new StudioError('backend', t('media.unavailable'));
	},
	getMediaPlan: async () => {
		throw new StudioError('backend', t('media.unavailable'));
	},
	addMedia: async () => {
		throw new StudioError('backend', t('media.unavailable'));
	},
	setMedia: async () => {
		throw new StudioError('backend', t('media.unavailable'));
	},
	removeMedia: async () => {
		throw new StudioError('backend', t('media.unavailable'));
	},
	pickReadme: async () => null,
};

/**
 * The project templates, which the backend owns: the list and its order, each one's parameters, the
 * checks on the answers, the first page drawn for a thumbnail and the call that makes the project. None
 * of them needs an open project.
 */
export interface TemplatesApi {
	/** The project templates in the gallery's order. */
	listTemplates(): Promise<TemplateInfo[]>;
	/** The answers that do not fit their parameters, one per parameter; empty when the project can be made. */
	checkTemplate(request: TemplateRequest): Promise<TemplateProblem[]>;
	/** The template's first page, run for the target its `preview.json` names, with samples for missing answers. */
	previewTemplate(request: TemplateRequest): Promise<TemplatePreview>;
	/** The files a project made from the template would hold, without writing them. */
	planTemplate(request: TemplateRequest): Promise<TemplatePlan>;
	/** Makes the project in `request.dest`. */
	applyTemplate(request: TemplateRequest): Promise<TemplatePlan>;
}

/** The templates API of the desktop shell: Tauri commands. */
export function tauriTemplates(): TemplatesApi {
	return {
		listTemplates: () => invokeCommand('list_templates', { kind: 'project' }),
		checkTemplate: (request) => invokeCommand('check_template', { request }),
		previewTemplate: (request) => invokeCommand('preview_template', { request }),
		planTemplate: (request) => invokeCommand('plan_template', { request }),
		applyTemplate: (request) => invokeCommand('apply_template', { request, label: null }),
	};
}

/** A templates API for a backend with none, such as a test double: every call fails with a message. */
export const noTemplates: TemplatesApi = {
	listTemplates: async () => {
		throw new StudioError('backend', t('newProject.templatesUnavailable'));
	},
	checkTemplate: async () => {
		throw new StudioError('backend', t('newProject.templatesUnavailable'));
	},
	previewTemplate: async () => {
		throw new StudioError('backend', t('newProject.templatesUnavailable'));
	},
	planTemplate: async () => {
		throw new StudioError('backend', t('newProject.templatesUnavailable'));
	},
	applyTemplate: async () => {
		throw new StudioError('backend', t('newProject.templatesUnavailable'));
	},
};

/** Editing a flow where the backend owns the rules: moving a step and checking a condition. */
export interface FlowEditApi {
	/** Moves `step` just before or after `anchor`, rewiring `next`; refused with the reason across a branch or the commit step. */
	moveStep(
		flow: string,
		step: string,
		anchor: string,
		after: boolean,
		label: string,
	): Promise<FlowView>;
	/** Parses a condition with the engine's parser: the error and its span, unknown components, and what could be typed next. */
	checkCondition(text: string, flow?: string): Promise<ConditionCheck>;
	/** Walks the flow for a scenario with the engine's walker (`walk_flow`): the steps taken, what skipped the rest and how each branch went. */
	walkFlow(flow: string, scenario: Scenario): Promise<FlowWalk>;
	/** Walks the flow for every target with its default scenario (`compare_flow_targets`). */
	compareFlowTargets(flow: string): Promise<FlowCompare>;
	/** The page templates (`list_templates` with kind `page`). */
	listPageTemplates(): Promise<TemplateInfo[]>;
	/** What adding the page `request` (kind `page`) would write, without writing it; refused with the reason when the flow cannot take it. */
	planPage(request: TemplateRequest): Promise<TemplatePlan>;
	/** Adds the page as one history entry named `label` (`apply_template`). */
	addPage(request: TemplateRequest, label: string): Promise<TemplatePlan>;
}

/** Flow editing for a backend with no rules to ask, such as a test double. Moves and templates fail with a message; a condition is read as fine. */
export const noFlowEdit: FlowEditApi = {
	moveStep: async () => {
		throw new StudioError('backend', t('flow.backendUnavailable'));
	},
	checkCondition: async () => ({ ok: true, unknown_components: [], completions: [] }),
	walkFlow: async () => {
		throw new StudioError('backend', t('flow.backendUnavailable'));
	},
	compareFlowTargets: async () => {
		throw new StudioError('backend', t('flow.backendUnavailable'));
	},
	listPageTemplates: async () => [],
	planPage: async () => {
		throw new StudioError('backend', t('flow.backendUnavailable'));
	},
	addPage: async () => {
		throw new StudioError('backend', t('flow.backendUnavailable'));
	},
};

/**
 * The project's themes: `theme.toml` read and edited by the backend, the asset list, the side picture's
 * findings and New theme. The rules (what `bad-side-image` is, how light a foot may be) are the backend's;
 * the screen only shows what these answer.
 */
export interface ThemesApi {
	listThemes(): Promise<ThemeSummary[]>;
	/** One theme. The shell also lets the web view load each of its files (see `assetUrl`). */
	getTheme(id: string): Promise<ThemeView>;
	/** Changes `theme.toml` in place, keeping its comments and order; `label` names the history entry. */
	updateTheme(id: string, edit: ThemeEdit, label: string): Promise<ThemeView>;
	/** Copies the file at `source` into the theme as `name` (default `assets/<file name>`), replacing one of that name. */
	importAsset(
		theme: string,
		source: string,
		name: string | null,
		label: string,
	): Promise<AssetResult>;
	removeAsset(theme: string, name: string, label: string): Promise<AssetResult>;
	/** Asks the person for a file to import; null if cancelled or unsupported. */
	pickAsset(startIn?: string): Promise<string | null>;
	/** The theme templates New theme offers. */
	listThemeTemplates(): Promise<TemplateInfo[]>;
	/** Makes a theme from a template, and may switch targets to it, as one undoable change. */
	newTheme(theme: NewTheme, label: string): Promise<TemplatePlan>;
	/** The URL the page loads a theme file from: Tauri's asset protocol in the shell. `version` busts the cache after a replacement. */
	assetUrl(path: string, version?: string): string;
}

/** A themes API for a backend that has none, such as test doubles. */
export const noThemes: ThemesApi = {
	listThemes: async () => {
		throw new StudioError('backend', t('themes.unavailable'));
	},
	getTheme: async () => {
		throw new StudioError('backend', t('themes.unavailable'));
	},
	updateTheme: async () => {
		throw new StudioError('backend', t('themes.unavailable'));
	},
	importAsset: async () => {
		throw new StudioError('backend', t('themes.unavailable'));
	},
	removeAsset: async () => {
		throw new StudioError('backend', t('themes.unavailable'));
	},
	pickAsset: async () => null,
	listThemeTemplates: async () => [],
	newTheme: async () => {
		throw new StudioError('backend', t('themes.unavailable'));
	},
	assetUrl: (path) => path,
};

export interface Api
	extends TuiApi, MediaApi, FlowEditApi, ThemesApi, LookApi, BuildApi, AuthoringApi {
	openProject(path: string): Promise<ProjectSummary>;
	projectSummary(): Promise<ProjectSummary>;
	listTargets(): Promise<TargetInfo[]>;
	getFlow(id: string): Promise<FlowView>;
	setFlow(id: string, flow: Flow, label: string): Promise<FlowView>;
	/** Every layout in the order `flow` (default `install`) shows them, with its file and the other groups that define it. */
	listLayouts(flow?: string): Promise<LayoutEntry[]>;
	/** The binds a node of `kind` can take, from the engine's own state names and the project's layouts. */
	listBinds(kind: string): Promise<BindSuggestion[]>;
	/** The step a script file serves, found from the steps' `on_enter` by the backend, or null when none does. */
	getScriptStep(script: string): Promise<ScriptStep | null>;
	/** The layout node schema from the backend: each kind, what it reads and what it accepts. Needs no open project. */
	getNodeSchema(): Promise<NodeSchema>;
	/** The project's pictures or text files below `installer/`, for a node's `source`. */
	listPickableFiles(kind: FileKind): Promise<PickableFile[]>;
	/** The pixel art an image can start from. */
	listArtPresets(): Promise<ArtPreset[]>;
	/** The colours a look offers: the 16 VGA colours on a DOS renderer. */
	listSwatches(renderer?: string): Promise<Swatch[]>;
	/** The `{placeholders}` a text may hold. */
	listPlaceholders(): Promise<PlaceholderInfo[]>;
	/** Whether `value` suits the property `name` of a node of `kind` drawn in `renderer`, with the notes to show. */
	checkProp(kind: string, name: string, value: unknown, renderer?: string): Promise<PropCheck>;
	getLayout(id: string, renderer?: string): Promise<Layout>;
	setLayout(id: string, layout: Layout, label: string): Promise<Layout>;
	/**
	 * Moves the node at `path` of layout `id` to `target` by `placement`, as one undo entry. The backend checks the
	 * drop against the node schema and refuses with a reason (`{ kind, message }`), changing nothing.
	 */
	moveNode(
		id: string,
		path: number[],
		target: number[],
		placement: Placement,
		label: string,
	): Promise<NodeEdit>;
	/** Inserts `nodes` at `target` by `placement` (`auto`: inside when the target takes them, else after), checked and recorded like `moveNode`. */
	insertNode(
		id: string,
		target: number[],
		placement: Placement,
		nodes: LayoutNode[],
		label: string,
	): Promise<NodeEdit>;
	readScript(path: string): Promise<string>;
	writeScript(path: string, source: string, label: string): Promise<void>;
	/** Runs the script's hooks against a sample; `target` (`os-arch:renderer`) builds the sample from that target. */
	testScript(path: string, source?: string, target?: string): Promise<ScriptReport>;
	/** Checks Lua source without running it: syntax errors and warnings, with lines and columns. */
	checkScriptSyntax(source: string): Promise<ScriptDiagnostic[]>;
	runPreview(target: string): Promise<Preview>;
	getPreview(): Promise<Preview | null>;
	checkProject(): Promise<Problem[]>;
	history(): Promise<HistoryView>;
	undo(): Promise<HistoryView>;
	redo(): Promise<HistoryView>;
	mcpInfo(): Promise<McpInfo | null>;
	/** Why the agent server is not running although it is switched on, or null. */
	mcpError(): Promise<string | null>;
	/** The project's Tauri state: the import, its drift, the install and update settings and the checks. */
	getTauri(): Promise<TauriView>;
	/** Imports a `tauri.conf.json` (a path, absolute or in the project); null imports the project's `[tauri]` config again. */
	importTauri(config: string | null, label: string): Promise<TauriImportResult>;
	/** Changes the project's Tauri settings; a field of `change` left out is not touched. */
	setTauriSettings(change: TauriSettingsChange, label: string): Promise<TauriView>;
	/** Calls `handler` after every change from any source; resolves to an unsubscribe function. */
	onChange(handler: (e: ChangeEvent) => void): Promise<() => void>;
	/** Calls `handler` when the backend's rerun of the dry run ends (the `studio://preview` event, D166). */
	onPreview(handler: (e: PreviewEvent) => void): Promise<() => void>;
	/** Asks the person for a project folder; null if cancelled or unsupported. */
	pickProject(startIn?: string): Promise<string | null>;
	/** Asks the person for a `tauri.conf.json`; null if cancelled or unsupported. */
	pickTauriConfig(startIn?: string): Promise<string | null>;
}

export const CHANGE_EVENT = 'studio://changed';
/** The event a rerun of the dry run ends on. */
export const PREVIEW_EVENT = 'studio://preview';
/** The event a build's progress arrives on. */
export const JOB_EVENT = 'studio://job';

const ERROR_KINDS: readonly ErrorKind[] = [
	'not_found',
	'invalid_input',
	'io',
	'project',
	'script',
	'backend',
	'agent',
	'internal',
];

/**
 * What a failed command rejects with: the `kind` to branch on and a `message` to show. The shell
 * sends it as `{ kind, message }` (`ErrorPayload`); anything else that fails on the way, such as
 * the page not being in the shell, becomes `internal`.
 */
export class StudioError extends Error {
	readonly kind: ErrorKind;

	constructor(kind: ErrorKind, message: string) {
		super(message);
		this.name = 'StudioError';
		this.kind = kind;
	}
}

/** Turns whatever a command rejected with into a `StudioError`. */
export function toStudioError(raw: unknown): StudioError {
	if (raw instanceof StudioError) return raw;
	if (raw && typeof raw === 'object' && !(raw instanceof Error)) {
		const { kind, message } = raw as { kind?: unknown; message?: unknown };
		if (typeof message === 'string') {
			const known = ERROR_KINDS.find((k) => k === kind);
			return new StudioError(known ?? 'internal', message);
		}
	}
	if (raw instanceof Error) return new StudioError('internal', raw.message);
	return new StudioError('internal', typeof raw === 'string' ? raw : String(raw));
}

/** True when `e` is a `StudioError`, of `kind` when one is named. */
export function isStudioError(e: unknown, kind?: ErrorKind): e is StudioError {
	return e instanceof StudioError && (kind === undefined || e.kind === kind);
}

/** The text to show for any failure. */
export const errorMessage = (e: unknown): string => toStudioError(e).message;

/** Calls a Tauri command; a rejection arrives as a `StudioError`. */
export async function invokeCommand<T>(
	command: string,
	args?: Record<string, unknown>,
): Promise<T> {
	const { invoke } = await import('@tauri-apps/api/core');
	try {
		return await invoke<T>(command, args);
	} catch (e) {
		throw toStudioError(e);
	}
}

async function tauriApi(): Promise<Api> {
	const invoke = invokeCommand;
	const { listen } = await import('@tauri-apps/api/event');
	return {
		...tauriAuthoring(),
		openProject: (path) => invoke('open_project', { path }),
		projectSummary: () => invoke('project_summary'),
		listTargets: () => invoke('list_targets'),
		getFlow: (id) => invoke('get_flow', { id }),
		setFlow: (id, flow, label) => invoke('set_flow', { id, flow, label }),
		moveStep: (flow, step, anchor, after, label) =>
			invoke('move_step', { flow, step, anchor, after, label }),
		checkCondition: (text, flow) => invoke('check_condition', { text, flow: flow ?? null }),
		walkFlow: (flow, scenario) => invoke('walk_flow', { flow, scenario }),
		compareFlowTargets: (flow) => invoke('compare_flow_targets', { flow }),
		listPageTemplates: () => invoke('list_templates', { kind: 'page' }),
		planPage: (request) => invoke('plan_template', { request }),
		addPage: (request, label) => invoke('apply_template', { request, label }),
		listLayouts: (flow) => invoke('list_layouts', { flow: flow ?? null }),
		listBinds: (kind) => invoke('list_binds', { kind }),
		getScriptStep: (script) => invoke('get_script_step', { script }),
		getNodeSchema: () => invoke('get_node_schema'),
		listPickableFiles: (kind) => invoke('list_pickable_files', { kind }),
		listArtPresets: () => invoke('list_art_presets'),
		listSwatches: (renderer) => invoke('list_swatches', { renderer: renderer ?? null }),
		listPlaceholders: () => invoke('list_placeholders'),
		checkProp: (kind, name, value, renderer) =>
			invoke('check_prop', { kind, name, value, renderer: renderer ?? null }),
		getLayout: (id, renderer) => invoke('get_layout', { id, renderer: renderer ?? null }),
		setLayout: (id, layout, label) => invoke('set_layout', { id, layout, label }),
		moveNode: (id, path, target, placement, label) =>
			invoke('move_node', { id, path, target, placement, label }),
		insertNode: (id, target, placement, nodes, label) =>
			invoke('insert_node', { id, target, placement, nodes, label }),
		readScript: (path) => invoke('read_script', { path }),
		writeScript: (path, source, label) => invoke('write_script', { path, source, label }),
		testScript: (path, source, target) =>
			invoke('test_script', { path, source: source ?? null, target: target ?? null }),
		checkScriptSyntax: (source) => invoke('check_script_syntax', { source }),
		runPreview: (target) => invoke('run_preview', { target }),
		getPreview: () => invoke('get_preview'),
		tuiSessionOpen: (target, stepId, state, size) =>
			invoke('tui_session_open', {
				target,
				stepId,
				pageState: state ?? null,
				cols: size?.cols ?? null,
				rows: size?.rows ?? null,
			}),
		tuiSessionKey: (session, key) => invoke('tui_session_key', { session, key }),
		tuiSessionResize: (session, cols, rows) =>
			invoke('tui_session_resize', { session, cols, rows }),
		tuiSessionClose: (session) => invoke('tui_session_close', { session }),
		getLayoutChoice: (target, name) => invoke('get_layout_choice', { target, name }),
		getCompiledPage: (target, step, state) =>
			invoke('get_compiled_page', { target, stepId: step, pageState: state ?? null }),
		realRenderTools: () => invoke('real_render_tools'),
		realRenderKey: (target, step, state, options) =>
			invoke('real_render_key', {
				target,
				stepId: step,
				pageState: state ?? null,
				options: options ?? null,
			}),
		realRenderStart: (target, step, state, options) =>
			invoke('real_render_start', {
				target,
				stepId: step,
				pageState: state ?? null,
				options: options ?? null,
			}),
		realRenderStatus: (job) => invoke('real_render_status', { job }),
		realRenderCancel: (job) => invoke('real_render_cancel', { job }),
		// The backend allows each picture for the asset protocol as it hands the job over.
		realRenderImageSrc: (image) => convertFileSrc(image.path),
		getBuildPlan: (target) => invoke('get_build_plan', { target }),
		buildTarget: (target, options) =>
			invoke('build_target', {
				target,
				version: options?.version ?? null,
				saveVersion: options?.saveVersion ?? null,
				outputs: options?.outputs ?? null,
			}),
		buildAll: (options) =>
			invoke('build_all', {
				version: options?.version ?? null,
				saveVersion: options?.saveVersion ?? null,
			}),
		buildStatus: (job) => invoke('build_status', { job }),
		buildCancel: (job) => invoke('build_cancel', { job }),
		listBuilds: () => invoke('list_builds'),
		getBuildRuntimes: () => invoke('get_build_runtimes'),
		setBuildRuntime: (runtime, path) => invoke('set_build_runtime', { runtime, path }),
		onJob: async (handler) => listen<BuildStatus>(JOB_EVENT, (e) => handler(e.payload)),
		pickRuntime: async (runtime, startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: false,
				title: t('build.pickRuntimeTitle', { runtime }),
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
		revealBuildOutput: (path) => invoke('reveal_build_output', { path }),
		...tauriAuthoring(),
		getInstallTree: (target, components, against) =>
			invoke('get_install_tree', {
				target,
				components: components ?? null,
				against: against ?? null,
			}),
		listMedia: () => invoke('list_media'),
		getMediaPlan: (id, overrides) => invoke('get_media_plan', { id, overrides: overrides ?? null }),
		addMedia: (kind, label) => invoke('add_media', { kind, label }),
		setMedia: (id, edit, label) => invoke('set_media', { id, edit, label }),
		removeMedia: (id, label) => invoke('remove_media', { id, label }),
		pickReadme: async (startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: false,
				title: t('api.pickReadmeTitle'),
				filters: [{ name: t('api.readmeFilter'), extensions: ['txt'] }],
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
		listThemes: () => invoke('list_themes'),
		getTheme: (id) => invoke('get_theme', { id }),
		updateTheme: (id, edit, label) => invoke('update_theme', { id, edit, label }),
		importAsset: (theme, source, name, label) =>
			invoke('import_asset', { theme, source, name, label }),
		removeAsset: (theme, name, label) => invoke('remove_asset', { theme, name, label }),
		pickAsset: async (startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: false,
				title: t('api.pickAssetTitle'),
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
		listThemeTemplates: () => invoke('list_templates', { kind: 'theme' }),
		newTheme: (theme, label) => invoke('new_theme', { theme, label }),
		assetUrl: (path, version) => {
			const url = convertFileSrc(path);
			return version ? `${url}?v=${encodeURIComponent(version)}` : url;
		},
		checkProject: () => invoke('check_project'),
		history: () => invoke('history'),
		undo: () => invoke('undo'),
		redo: () => invoke('redo'),
		mcpInfo: () => invoke('mcp_info'),
		mcpError: () => invoke('mcp_error'),
		getTauri: () => invoke('get_tauri'),
		importTauri: (config, label) => invoke('import_tauri', { config, label }),
		setTauriSettings: (change, label) => invoke('set_tauri_settings', { change, label }),
		onChange: async (handler) => listen<ChangeEvent>(CHANGE_EVENT, (e) => handler(e.payload)),
		onPreview: async (handler) => listen<PreviewEvent>(PREVIEW_EVENT, (e) => handler(e.payload)),
		pickProject: async (startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: true,
				title: t('api.openProjectTitle'),
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
		pickTauriConfig: async (startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: false,
				title: t('api.pickTauriTitle'),
				filters: [{ name: t('api.tauriFilter'), extensions: ['json', 'json5'] }],
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return typeof picked === 'string' ? picked : null;
		},
	};
}

export async function createApi(): Promise<Api> {
	if ('__TAURI_INTERNALS__' in window) return tauriApi();
	if (import.meta.env.DEV) {
		const { demoApi } = await import('./demoApi');
		// `?demo=fresh` opens the demo as a new project, with some files still to stage.
		return demoApi({ fresh: new URLSearchParams(location.search).get('demo') === 'fresh' });
	}
	throw new Error(t('api.needsShell'));
}
