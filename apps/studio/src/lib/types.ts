// The types the UI shares with the Rust side, re-exported from the generated protocol package.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// Everything here comes from `@liminal-hq/installer-protocol`, which ts-rs writes from the Rust
// types (`bash scripts/generate-protocol-bindings.sh`). Edit the Rust type, not a copy of it.
// A few names keep the spelling the UI already used.
export type { Branch } from '@liminal-hq/installer-protocol/generated/Branch';
export type { CellGrid } from '@liminal-hq/installer-protocol/generated/CellGrid';
export type { Cell } from '@liminal-hq/installer-protocol/generated/Cell';
export type { ChangeEvent } from '@liminal-hq/installer-protocol/generated/ChangeEvent';
export type { ComponentInfo } from '@liminal-hq/installer-protocol/generated/ComponentInfo';
export type { DocKey } from '@liminal-hq/installer-protocol/generated/DocKey';
export type { ErrorKind } from '@liminal-hq/installer-protocol/generated/ErrorKind';
export type { ErrorPayload } from '@liminal-hq/installer-protocol/generated/ErrorPayload';
export type { Flow } from '@liminal-hq/installer-protocol/generated/Flow';
export type { FlowInfo } from '@liminal-hq/installer-protocol/generated/FlowInfo';
export type { ConditionCheck } from '@liminal-hq/installer-protocol/generated/ConditionCheck';
export type { ConditionCompletion } from '@liminal-hq/installer-protocol/generated/ConditionCompletion';
export type { ConditionSpan } from '@liminal-hq/installer-protocol/generated/ConditionSpan';
export type { FlowRow } from '@liminal-hq/installer-protocol/generated/FlowRow';
export type { FlowView } from '@liminal-hq/installer-protocol/generated/FlowView';
export type { HistoryView } from '@liminal-hq/installer-protocol/generated/HistoryView';
export type { HookInfo } from '@liminal-hq/installer-protocol/generated/HookInfo';
export type { HookRun } from '@liminal-hq/installer-protocol/generated/HookRun';
export type { BindOrigin } from '@liminal-hq/installer-protocol/generated/BindOrigin';
export type { NodeSchema } from '@liminal-hq/installer-protocol/generated/NodeSchema';
export type { NodeKindSpec } from '@liminal-hq/installer-protocol/generated/NodeKindSpec';
export type { PropSpec } from '@liminal-hq/installer-protocol/generated/PropSpec';
export type { PropType } from '@liminal-hq/installer-protocol/generated/PropType';
export type { BindSuggestion } from '@liminal-hq/installer-protocol/generated/BindSuggestion';
export type { LayoutEntry } from '@liminal-hq/installer-protocol/generated/LayoutEntry';
export type { Layout } from '@liminal-hq/installer-protocol/generated/Layout';
export type { McpInfo } from '@liminal-hq/installer-protocol/generated/McpInfo';
export type { Operation } from '@liminal-hq/installer-protocol/generated/Operation';
export type { Plan } from '@liminal-hq/installer-protocol/generated/Plan';
export type { Preview } from '@liminal-hq/installer-protocol/generated/Preview';
export type { PreviewProduct } from '@liminal-hq/installer-protocol/generated/PreviewProduct';
export type { PreviewStep } from '@liminal-hq/installer-protocol/generated/PreviewStep';
export type { Problem } from '@liminal-hq/installer-protocol/generated/Problem';
export type { ProjectSummary } from '@liminal-hq/installer-protocol/generated/ProjectSummary';
export type { Screenshot } from '@liminal-hq/installer-protocol/generated/Screenshot';
export type { ScriptDiagnostic } from '@liminal-hq/installer-protocol/generated/ScriptDiagnostic';
export type { ScriptReport } from '@liminal-hq/installer-protocol/generated/ScriptReport';
export type { Severity } from '@liminal-hq/installer-protocol/generated/Severity';
export type { Source } from '@liminal-hq/installer-protocol/generated/Source';
export type { Step } from '@liminal-hq/installer-protocol/generated/Step';
export type { StepType } from '@liminal-hq/installer-protocol/generated/StepType';
export type { TargetInfo } from '@liminal-hq/installer-protocol/generated/TargetInfo';
export type { ThemeInfo } from '@liminal-hq/installer-protocol/generated/ThemeInfo';
export type { InstallMode } from '@liminal-hq/installer-protocol/generated/InstallMode';
export type { TauriDrift } from '@liminal-hq/installer-protocol/generated/TauriDrift';
export type { TauriFieldChange } from '@liminal-hq/installer-protocol/generated/TauriFieldChange';
export type { TauriIdentityRow } from '@liminal-hq/installer-protocol/generated/TauriIdentityRow';
export type { TauriImportResult } from '@liminal-hq/installer-protocol/generated/TauriImportResult';
export type { TauriModeInfo } from '@liminal-hq/installer-protocol/generated/TauriModeInfo';
export type { TauriSettingsChange } from '@liminal-hq/installer-protocol/generated/TauriSettingsChange';
export type { TauriUpdates } from '@liminal-hq/installer-protocol/generated/TauriUpdates';
export type { TauriView } from '@liminal-hq/installer-protocol/generated/TauriView';
export type { TauriWebview2 } from '@liminal-hq/installer-protocol/generated/TauriWebview2';
export type { UpdateMode } from '@liminal-hq/installer-protocol/generated/UpdateMode';
export type { Updates } from '@liminal-hq/installer-protocol/generated/Updates';
export type { Webview2Mode } from '@liminal-hq/installer-protocol/generated/Webview2Mode';
export type { Webview2Override } from '@liminal-hq/installer-protocol/generated/Webview2Override';
export type { Webview2Setting } from '@liminal-hq/installer-protocol/generated/Webview2Setting';
export type { TuiFrame } from '@liminal-hq/installer-protocol/generated/TuiFrame';
export type { TuiKey } from '@liminal-hq/installer-protocol/generated/TuiKey';
export type { TuiKeyResult } from '@liminal-hq/installer-protocol/generated/TuiKeyResult';
export type { TuiOpened } from '@liminal-hq/installer-protocol/generated/TuiOpened';
export type { TuiOutcome } from '@liminal-hq/installer-protocol/generated/TuiOutcome';
export type { Node as LayoutNode } from '@liminal-hq/installer-protocol/generated/Node';
export type { EntrySummary as HistoryEntry } from '@liminal-hq/installer-protocol/generated/EntrySummary';
export type { CommonMode } from '@liminal-hq/installer-protocol/generated/CommonMode';
export type { ComponentSize } from '@liminal-hq/installer-protocol/generated/ComponentSize';
export type { DiskEntry } from '@liminal-hq/installer-protocol/generated/DiskEntry';
export type { EntryDest } from '@liminal-hq/installer-protocol/generated/EntryDest';
export type { EntryRole } from '@liminal-hq/installer-protocol/generated/EntryRole';
export type { FileSize } from '@liminal-hq/installer-protocol/generated/FileSize';
export type { MediaEdit } from '@liminal-hq/installer-protocol/generated/MediaEdit';
export type { MediaInfo } from '@liminal-hq/installer-protocol/generated/MediaInfo';
export type { MediaKind } from '@liminal-hq/installer-protocol/generated/MediaKind';
export type { MediaFit } from '@liminal-hq/installer-protocol/generated/MediaFit';
export type { MediaPlan } from '@liminal-hq/installer-protocol/generated/MediaPlan';
export type { MediaSeverity } from '@liminal-hq/installer-protocol/generated/MediaSeverity';
export type { MediaTarget } from '@liminal-hq/installer-protocol/generated/MediaTarget';
export type { MediaTargetPlan } from '@liminal-hq/installer-protocol/generated/MediaTargetPlan';
export type { MediaWarning } from '@liminal-hq/installer-protocol/generated/MediaWarning';
export type { MediaWarningCode } from '@liminal-hq/installer-protocol/generated/MediaWarningCode';
export type { Overflow } from '@liminal-hq/installer-protocol/generated/Overflow';
export type { PackEntryPlan } from '@liminal-hq/installer-protocol/generated/PackEntryPlan';
export type { PackSummary } from '@liminal-hq/installer-protocol/generated/PackSummary';
export type { PackWhich } from '@liminal-hq/installer-protocol/generated/PackWhich';
export type { ReadmePlan } from '@liminal-hq/installer-protocol/generated/ReadmePlan';
export type { VolumePlan } from '@liminal-hq/installer-protocol/generated/VolumePlan';
export type { TemplateInfo } from '@liminal-hq/installer-protocol/generated/TemplateInfo';
export type { TemplateKind } from '@liminal-hq/installer-protocol/generated/TemplateKind';
export type { TemplateParam } from '@liminal-hq/installer-protocol/generated/TemplateParam';
export type { TemplatePlan } from '@liminal-hq/installer-protocol/generated/TemplatePlan';
export type { TemplatePreview } from '@liminal-hq/installer-protocol/generated/TemplatePreview';
export type { TemplateProblem } from '@liminal-hq/installer-protocol/generated/TemplateProblem';
export type { TemplateRequest } from '@liminal-hq/installer-protocol/generated/TemplateRequest';
export type { TemplateValue } from '@liminal-hq/installer-protocol/generated/TemplateValue';
export type { TemplateWrite } from '@liminal-hq/installer-protocol/generated/TemplateWrite';

// The Themes screen's wire types.
export type { AssetInfo } from '@liminal-hq/installer-protocol/generated/AssetInfo';
export type { AssetKind } from '@liminal-hq/installer-protocol/generated/AssetKind';
export type { AssetResult } from '@liminal-hq/installer-protocol/generated/AssetResult';
export type { NewTheme } from '@liminal-hq/installer-protocol/generated/NewTheme';
export type { PageRow } from '@liminal-hq/installer-protocol/generated/PageRow';
export type { SideImageInfo } from '@liminal-hq/installer-protocol/generated/SideImageInfo';
export type { SideLimits } from '@liminal-hq/installer-protocol/generated/SideLimits';
export type { ThemeEdit } from '@liminal-hq/installer-protocol/generated/ThemeEdit';
export type { ThemeProblem } from '@liminal-hq/installer-protocol/generated/ThemeProblem';
export type { ThemeSummary } from '@liminal-hq/installer-protocol/generated/ThemeSummary';
export type { ThemeView } from '@liminal-hq/installer-protocol/generated/ThemeView';
export type { CompiledPage } from '@liminal-hq/installer-protocol/generated/CompiledPage';
export type { CompiledDifference } from '@liminal-hq/installer-protocol/generated/CompiledDifference';
export type { CompiledWidget } from '@liminal-hq/installer-protocol/generated/CompiledWidget';
export type { LayoutChoice } from '@liminal-hq/installer-protocol/generated/LayoutChoice';
export type { RealRenderImage } from '@liminal-hq/installer-protocol/generated/RealRenderImage';
export type { RealRenderJob } from '@liminal-hq/installer-protocol/generated/RealRenderJob';
export type { RealRenderKey } from '@liminal-hq/installer-protocol/generated/RealRenderKey';
export type { RealRenderTool } from '@liminal-hq/installer-protocol/generated/RealRenderTool';
export type { RenderState } from '@liminal-hq/installer-protocol/generated/RenderState';
export type { Runtime } from '@liminal-hq/installer-protocol/generated/Runtime';

// The Layouts inspector's pickers and the check of one property value.
export type { ArtPreset } from '@liminal-hq/installer-protocol/generated/ArtPreset';
export type { FileKind } from '@liminal-hq/installer-protocol/generated/FileKind';
export type { NoteSeverity } from '@liminal-hq/installer-protocol/generated/NoteSeverity';
export type { PickableFile } from '@liminal-hq/installer-protocol/generated/PickableFile';
export type { PlaceholderInfo } from '@liminal-hq/installer-protocol/generated/PlaceholderInfo';
export type { PropCheck } from '@liminal-hq/installer-protocol/generated/PropCheck';
export type { PropNote } from '@liminal-hq/installer-protocol/generated/PropNote';
export type { Swatch } from '@liminal-hq/installer-protocol/generated/Swatch';

// The Flow screen's walk-through.
export type { BranchTaken } from '@liminal-hq/installer-protocol/generated/BranchTaken';
export type { CompareCell } from '@liminal-hq/installer-protocol/generated/CompareCell';
export type { CompareColumn } from '@liminal-hq/installer-protocol/generated/CompareColumn';
export type { CompareStatus } from '@liminal-hq/installer-protocol/generated/CompareStatus';
export type { FlowCompare } from '@liminal-hq/installer-protocol/generated/FlowCompare';
export type { FlowWalk } from '@liminal-hq/installer-protocol/generated/FlowWalk';
export type { Scenario } from '@liminal-hq/installer-protocol/generated/Scenario';
export type { WalkStep } from '@liminal-hq/installer-protocol/generated/WalkStep';

// Builds from the Studio: plans, jobs and the runtimes a build carries.
export type { BuildCause } from '@liminal-hq/installer-protocol/generated/BuildCause';
export type { BuildKind } from '@liminal-hq/installer-protocol/generated/BuildKind';
export type { BuildPlan } from '@liminal-hq/installer-protocol/generated/BuildPlan';
export type { BuildReport } from '@liminal-hq/installer-protocol/generated/BuildReport';
export type { BuildRuntimes } from '@liminal-hq/installer-protocol/generated/BuildRuntimes';
export type { BuildState } from '@liminal-hq/installer-protocol/generated/BuildState';
export type { BuildStatus } from '@liminal-hq/installer-protocol/generated/BuildStatus';
export type { CauseKind } from '@liminal-hq/installer-protocol/generated/CauseKind';
export type { Phase } from '@liminal-hq/installer-protocol/generated/Phase';
export type { RuntimeKind } from '@liminal-hq/installer-protocol/generated/RuntimeKind';
export type { RuntimeStatus } from '@liminal-hq/installer-protocol/generated/RuntimeStatus';
export type { TargetBuild } from '@liminal-hq/installer-protocol/generated/TargetBuild';

// The Dry run's "What lands where" tab: the install tree (D171).
export type { InstallTree } from '@liminal-hq/installer-protocol/generated/InstallTree';
export type { TreeChange } from '@liminal-hq/installer-protocol/generated/TreeChange';
export type { TreeComponent } from '@liminal-hq/installer-protocol/generated/TreeComponent';
export type { TreeDiskLink } from '@liminal-hq/installer-protocol/generated/TreeDiskLink';
export type { TreeDropped } from '@liminal-hq/installer-protocol/generated/TreeDropped';
export type { TreeEntry } from '@liminal-hq/installer-protocol/generated/TreeEntry';
export type { TreeEntryKind } from '@liminal-hq/installer-protocol/generated/TreeEntryKind';
export type { TreeRegKind } from '@liminal-hq/installer-protocol/generated/TreeRegKind';
export type { TreeRegistration } from '@liminal-hq/installer-protocol/generated/TreeRegistration';
export type { TreeRoot } from '@liminal-hq/installer-protocol/generated/TreeRoot';
export type { TreeSource } from '@liminal-hq/installer-protocol/generated/TreeSource';
export type { TreeTotals } from '@liminal-hq/installer-protocol/generated/TreeTotals';
