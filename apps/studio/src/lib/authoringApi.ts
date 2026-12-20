// The calls for components, targets and staged files: every list, rule and check is the backend's.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import { convertFileSrc } from '@tauri-apps/api/core';
import { t } from '../i18n/messages';
import { StudioError, invokeCommand } from './api';
import { noProduct, tauriProduct, type ProductApi } from './productApi';
import type {
	ComponentData,
	ComponentLanding,
	ComponentPatch,
	ComponentView,
	FieldCheck,
	JobProgress,
	OutputSpec,
	PickKind,
	Placeholder,
	RenameReport,
	RuntimeChoice,
	ShortcutPlace,
	SourceMatches,
	StageMode,
	StageStarted,
	StagedList,
	TargetData,
	TargetKind,
	TargetLanding,
	TargetPatch,
	TargetRuntime,
	TargetView,
	UnstageResult,
	UnstagedRow,
} from './types';

/**
 * Components, targets and the product's files (D159 to D163). The backend owns the catalogues, the
 * checks, the matching of a source and the staging; the screens draw what these return. A staged
 * bitmap's thumbnail is shown from the address `grantStagedAsset` returns, never as bytes in an answer.
 */
export interface AuthoringApi extends ProductApi {
	/** The `os-arch` ids a project may declare, with the renderers that suit each. */
	targetCatalogue(): Promise<TargetKind[]>;
	/** The outputs a build of `target` writes; `renderer` is for an id the project does not have. */
	outputsFor(target: string, renderer?: string): Promise<OutputSpec[]>;
	/** The folders a file rule's `to` may start with on `target`, with the reason when one is refused. */
	listDestPlaceholders(target: string): Promise<Placeholder[]>;
	listShortcutPlaces(target: string): Promise<ShortcutPlace[]>;
	getComponents(): Promise<ComponentView[]>;
	addComponent(component: ComponentData, label: string): Promise<ComponentView>;
	updateComponent(id: string, patch: ComponentPatch, label: string): Promise<ComponentView>;
	moveComponent(id: string, index: number, label: string): Promise<ComponentView[]>;
	renameComponent(id: string, newId: string, label: string): Promise<RenameReport>;
	/** Gives one target a copy of the component that applies to it alone, with its own rules; one undo entry. Answers the copy. */
	splitComponentForTarget(component: string, target: string, label: string): Promise<ComponentView>;
	removeComponent(id: string, label: string): Promise<RenameReport>;
	getTargets(): Promise<TargetView[]>;
	addTarget(target: TargetData, label: string): Promise<TargetView>;
	updateTarget(target: string, patch: TargetPatch, label: string): Promise<TargetView>;
	moveTarget(target: string, index: number, label: string): Promise<TargetView[]>;
	renameTarget(target: string, newId: string, label: string): Promise<RenameReport>;
	removeTarget(target: string, label: string): Promise<RenameReport>;
	setTargetComponents(target: string, components: string[], label: string): Promise<TargetView>;
	/** The runtime options a target may choose, with measured or estimated sizes and why one is refused now. */
	listRuntimeOptions(target: string): Promise<RuntimeChoice[]>;
	/** A target's runtime choice: option, settings, matrix, fallback candidates and checks. */
	getTargetRuntime(target: string): Promise<TargetRuntime>;
	/** Chooses an option: writes the renderer and look; `theme` and `outputs` suit a changed renderer. One undo entry. */
	setTargetRuntime(
		target: string,
		option: string,
		label: string,
		theme?: string,
		outputs?: string[],
	): Promise<TargetRuntime>;
	/** Writes one setting of the chosen option; an empty value takes the key out. One undo entry. */
	setTargetRuntimeField(
		target: string,
		key: string,
		value: string,
		label: string,
	): Promise<TargetRuntime>;
	/** Whether a value suits a setting, without writing it. */
	checkRuntimeField(target: string, key: string, value: string): Promise<FieldCheck>;
	/** Names the target's fallback (`os-arch:renderer`), or takes it out with `null`. One undo entry. */
	setTargetFallback(target: string, fallback: string | null, label: string): Promise<TargetRuntime>;
	/** Adds the project's classic target when it has none and links it as the fallback; one undo entry. */
	addClassicFallback(target: string, label: string): Promise<TargetRuntime>;
	/** What a rule's `from` matches for a target, with sizes. */
	matchSources(from: string, target: string): Promise<SourceMatches>;
	/** Where each file of a component lands on a target. */
	expandComponent(component: string, target: string): Promise<ComponentLanding>;
	/** Where every file a target gets lands, with the totals. */
	expandTarget(target: string): Promise<TargetLanding>;
	/** One row per rule and target that matches nothing yet. */
	listUnstaged(): Promise<UnstagedRow[]>;
	/** Copies the picked files into the project and points the rule at them; poll `stageStatus`. */
	stageFiles(
		component: string,
		rule: number,
		target: string,
		paths: string[],
		label: string,
		mode?: StageMode,
		replace?: boolean,
	): Promise<StageStarted>;
	stageStatus(job: string): Promise<JobProgress>;
	stageCancel(job: string): Promise<boolean>;
	listStaged(): Promise<StagedList>;
	unstageFiles(paths: string[], force?: boolean): Promise<UnstageResult>;
	refreshStaged(paths?: string[]): Promise<StageStarted>;
	/** Lets the web view load one staged file by address; answers the file's path for the asset protocol. */
	grantStagedAsset(path: string): Promise<string>;
	/** The address the page loads a granted file from (Tauri's asset protocol); the path `grantStagedAsset` answered. */
	stagedAssetUrl(absolute: string): string;
	/** Asks the person for the files a rule needs (one, several or a folder); an empty list when cancelled or unsupported. */
	pickStageFiles(kind: PickKind, startIn?: string, source?: string): Promise<string[]>;
	/**
	 * Hears files dropped on the window, as absolute paths with the point they were dropped at (CSS pixels).
	 * Answers a function that stops listening. The shell's drag-and-drop event carries the paths; a page's own
	 * `drop` event does not reach the web view while the shell has it switched on.
	 */
	onFilesDropped(
		handler: (paths: string[], at: { x: number; y: number }) => void,
	): Promise<() => void>;
}

/** The desktop shell's authoring calls: Tauri commands. */
export function tauriAuthoring(): AuthoringApi {
	const invoke = invokeCommand;
	return {
		...tauriProduct(),
		targetCatalogue: () => invoke('target_catalogue'),
		outputsFor: (target, renderer) => invoke('outputs_for', { target, renderer: renderer ?? null }),
		listDestPlaceholders: (target) => invoke('list_dest_placeholders', { target }),
		listShortcutPlaces: (target) => invoke('list_shortcut_places', { target }),
		getComponents: () => invoke('get_components'),
		addComponent: (component, label) => invoke('add_component', { component, label }),
		updateComponent: (id, patch, label) => invoke('update_component', { id, patch, label }),
		moveComponent: (id, index, label) => invoke('move_component', { id, index, label }),
		renameComponent: (id, newId, label) => invoke('rename_component', { id, newId, label }),
		splitComponentForTarget: (component, target, label) =>
			invoke('split_component_for_target', { component, target, label }),
		removeComponent: (id, label) => invoke('remove_component', { id, label }),
		getTargets: () => invoke('get_targets'),
		addTarget: (target, label) => invoke('add_target', { target, label }),
		updateTarget: (target, patch, label) => invoke('update_target', { target, patch, label }),
		moveTarget: (target, index, label) => invoke('move_target', { target, index, label }),
		renameTarget: (target, newId, label) => invoke('rename_target', { target, newId, label }),
		removeTarget: (target, label) => invoke('remove_target', { target, label }),
		setTargetComponents: (target, components, label) =>
			invoke('set_target_components', { target, components, label }),
		listRuntimeOptions: (target) => invoke('list_runtime_options', { target }),
		getTargetRuntime: (target) => invoke('get_target_runtime', { target }),
		setTargetRuntime: (target, option, label, theme, outputs) =>
			invoke('set_target_runtime', {
				target,
				option,
				label,
				theme: theme ?? null,
				outputs: outputs ?? null,
			}),
		setTargetRuntimeField: (target, key, value, label) =>
			invoke('set_target_runtime_field', { target, key, value, label }),
		checkRuntimeField: (target, key, value) =>
			invoke('check_runtime_field', { target, key, value }),
		setTargetFallback: (target, fallback, label) =>
			invoke('set_target_fallback', { target, fallback, label }),
		addClassicFallback: (target, label) => invoke('add_classic_fallback', { target, label }),
		matchSources: (from, target) => invoke('match_sources', { from, target }),
		expandComponent: (component, target) => invoke('expand_component', { component, target }),
		expandTarget: (target) => invoke('expand_target', { target }),
		listUnstaged: () => invoke('list_unstaged'),
		stageFiles: (component, rule, target, paths, label, mode, replace) =>
			invoke('stage_files', {
				component,
				rule,
				target,
				paths,
				mode: mode ?? null,
				replace: replace ?? null,
				label,
			}),
		stageStatus: (job) => invoke('stage_status', { job }),
		stageCancel: (job) => invoke('stage_cancel', { job }),
		listStaged: () => invoke('list_staged'),
		unstageFiles: (paths, force) => invoke('unstage_files', { paths, force: force ?? null }),
		refreshStaged: (paths) => invoke('refresh_staged', { paths: paths ?? null }),
		grantStagedAsset: (path) => invoke('grant_staged_asset', { path }),
		stagedAssetUrl: (absolute) => convertFileSrc(absolute),
		// `source` is for a stand-in that has to make up names; the shell's dialog lets the person choose any file.
		pickStageFiles: async (kind, startIn) => {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const picked = await open({
				directory: kind === 'folder',
				multiple: kind !== 'file',
				title: t(kind === 'folder' ? 'staging.pickFolderTitle' : 'staging.pickFilesTitle'),
				...(startIn ? { defaultPath: startIn } : {}),
			});
			return picked === null ? [] : Array.isArray(picked) ? picked : [picked];
		},
		onFilesDropped: async (handler) => {
			const { getCurrentWebview } = await import('@tauri-apps/api/webview');
			return getCurrentWebview().onDragDropEvent((event) => {
				if (event.payload.type !== 'drop') return;
				const ratio = window.devicePixelRatio || 1;
				handler(event.payload.paths, {
					x: event.payload.position.x / ratio,
					y: event.payload.position.y / ratio,
				});
			});
		},
	};
}

const unavailable = () => new StudioError('backend', t('authoring.unavailable'));

/** Authoring calls for a backend with none, such as a test double: every call fails with a message. */
export const noAuthoring: AuthoringApi = {
	...noProduct,
	targetCatalogue: async () => {
		throw unavailable();
	},
	outputsFor: async () => {
		throw unavailable();
	},
	listDestPlaceholders: async () => {
		throw unavailable();
	},
	listShortcutPlaces: async () => {
		throw unavailable();
	},
	getComponents: async () => {
		throw unavailable();
	},
	addComponent: async () => {
		throw unavailable();
	},
	updateComponent: async () => {
		throw unavailable();
	},
	moveComponent: async () => {
		throw unavailable();
	},
	renameComponent: async () => {
		throw unavailable();
	},
	splitComponentForTarget: async () => {
		throw unavailable();
	},
	removeComponent: async () => {
		throw unavailable();
	},
	getTargets: async () => {
		throw unavailable();
	},
	addTarget: async () => {
		throw unavailable();
	},
	updateTarget: async () => {
		throw unavailable();
	},
	moveTarget: async () => {
		throw unavailable();
	},
	renameTarget: async () => {
		throw unavailable();
	},
	removeTarget: async () => {
		throw unavailable();
	},
	setTargetComponents: async () => {
		throw unavailable();
	},
	listRuntimeOptions: async () => {
		throw unavailable();
	},
	getTargetRuntime: async () => {
		throw unavailable();
	},
	setTargetRuntime: async () => {
		throw unavailable();
	},
	setTargetRuntimeField: async () => {
		throw unavailable();
	},
	checkRuntimeField: async () => {
		throw unavailable();
	},
	setTargetFallback: async () => {
		throw unavailable();
	},
	addClassicFallback: async () => {
		throw unavailable();
	},
	matchSources: async () => {
		throw unavailable();
	},
	expandComponent: async () => {
		throw unavailable();
	},
	expandTarget: async () => {
		throw unavailable();
	},
	listUnstaged: async () => {
		throw unavailable();
	},
	stageFiles: async () => {
		throw unavailable();
	},
	stageStatus: async () => {
		throw unavailable();
	},
	stageCancel: async () => {
		throw unavailable();
	},
	listStaged: async () => {
		throw unavailable();
	},
	unstageFiles: async () => {
		throw unavailable();
	},
	refreshStaged: async () => {
		throw unavailable();
	},
	grantStagedAsset: async () => {
		throw unavailable();
	},
	stagedAssetUrl: (absolute) => absolute,
	pickStageFiles: async () => [],
	onFilesDropped: async () => () => undefined,
};
