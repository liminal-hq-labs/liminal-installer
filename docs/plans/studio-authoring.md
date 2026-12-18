# Plan: authoring components, targets and files, and building from the Studio

The owner built the Studio from `main` and tried to whip up an installer with it. The templates, the layout and media views and the New project gallery work, but the run stopped at the first real step: a new Windows wizard project starts with two missing-file errors, and nothing on screen adds a component, edits a target, points a rule at the product's files or builds anything. This plan closes that gap. It covers editing components and targets, getting the product's files into the project, a Build action that runs the code `liminst build` runs, and the polish findings from the same session that no package covers yet.

It builds on the Studio editor plan ([studio-editor.md](studio-editor.md)) and does not redo it. The install tree and the disk cross-links stay **WP-STU-17**, the real render view stays **WP-STU-16**, and the live view rails stay **WP-STU-18**. This plan carries on the numbering from **WP-STU-19**.

**Markers.** [M] measured; [V] checked in the code or files at the path given, on `origin/main` at `0898888` (2026-12-18), or in the in-flight worktrees under `~/source/worktrees/liminal-installer/` where said; [E] an estimate, not measured; [U] not checked, and the implementer must check it. Nothing was built or run for this plan, and no emulator was started.

## Table of contents

- [1. Bottom line](#1-bottom-line)
- [2. What exists today](#2-what-exists-today)
- [3. Design rules](#3-design-rules)
- [4. Editing components](#4-editing-components)
- [5. Editing targets](#5-editing-targets)
- [6. Getting the product's files in](#6-getting-the-products-files-in)
- [7. Building from the Studio](#7-building-from-the-studio)
- [8. The polish findings](#8-the-polish-findings)
- [9. Wire types, commands and MCP tools](#9-wire-types-commands-and-mcp-tools)
- [10. Decisions reserved](#10-decisions-reserved)
- [11. Decisions for the owner](#11-decisions-for-the-owner)
- [12. Risks](#12-risks)
- [13. Work packages](#13-work-packages)
- [14. Sonnet briefs](#14-sonnet-briefs)

## 1. Bottom line

- **One build library.** `liminst build` lives in `li-cli` (`build.rs`, `dos.rs`, `web.rs`), and `li-cli` depends on `li-studio`, so the Studio cannot call it [V]. A new crate, `li-build`, takes the build code, the CLI's checks and a small job table; `li-cli` and `li-studio` both call it, and `liminst build` prints exactly what it prints today. There is no second build (D156).
- **Builds are jobs.** A build reports phases, can be cancelled, writes into a partial folder that is moved into place only when it succeeds, and is read by polling, as D85 set for media. The Studio never builds a runtime behind the person's back: it names what is missing and offers to pick a `SETUP.EXE` (D157, D158).
- **A Components screen** (the ninth, `Ctrl+9`) adds, edits, removes and reorders components and their files, shortcuts, file types, URL schemes and `PATH` entries. Each file rule shows, as it is typed, what it matches for each target, the sizes, and where each file lands. Targets are edited on the Overview, where the Targets table becomes editable and each row gets a Build button.
- **Every rule is the backend's.** The lists (renderers, target ids, outputs, placeholders, shortcut places), the checks, the matching and the "where it lands" rows are Tauri commands with matching MCP tools. The TypeScript holds no catalogue and no rule; only the browser demo makes up data (D159).
- **Files come in by copying.** A source must be under `installer/`: the payload walker skips anything else and skips symbolic links [V: `li-engine/src/payload.rs` lines 30 to 55]. So a file picker, a folder picker or a drop copies the product's files into `installer/dist/`, and the rule is pointed at them. The rule edit is one undo entry; the copied bytes are not kept in the history (D162).
- **A new project starts with a guided step.** The missing-source errors become a "Point these at your files" card on the Overview, one row per rule and target, each with Choose file, Choose folder and a drop zone. Create opens the new project on the Overview, so this card is the first thing seen.
- **Errors land on the item.** A problem gains a structured location (component, file rule, shortcut, target, step), so the editor marks the row at fault, and a build failure points at the same place (D161). The Studio's own checks and `liminst check` become one set: today they are two implementations that word the same error differently [V: the owner's screenshot shows the Studio's "nothing matches" where the engine says "no file matches"].
- **Media builds** reuse the job table once `li_media::build` exists (WP-INS-7, not merged [V: no `build.rs` in `crates/li-media/src`]); that package is WP-INS-18's build part, narrowed (D167).
- **Nine packages, WP-STU-19 to WP-STU-27**, in four waves of at most three builders; decisions **D156 to D167**; eighteen owner questions, each with a default so no builder waits.

## 2. What exists today

### 2.1 The model

- **Components [V].** `li_model::Component` (`crates/li-model/src/project.rs` lines 128 to 154): `id`, `name`, `required`, `default` (starts ticked; `check` reports `required-default-off` for a required component that starts unticked), `targets` (empty means all), `files: Vec<FileRule { from, to }>`, `shortcut: Vec<ShortcutRule { name, target, in, args }>`, `file_types: Vec<FileTypeRule { extension, name, open_with }>`, `url_schemes`, `path` and `origin` (`tauri` for a generated component). SPEC §4 also names `services` and `registrations`, which the struct does not have; the editor covers what the struct has and SPEC is corrected in WP-STU-20 [V].
- **No component conditions.** A component's only condition is its `targets` list. There is no `when` on a component; optional parts are chosen on the components page [V]. Owner question 10 keeps it that way.
- **Targets [V].** `Target { id, renderer, theme, outputs }` (lines 98 to 105). A target does not list its components: a component lists its targets. The Overview's "Components" column is derived [V: `ProjectScreen.tsx` line 131].
- **Sources [V].** A rule's `from` is relative to `installer/`, with `{target}` replaced, `*` and `?` in the last segment, or a trailing `/` for a whole tree (`expand_sources`, `payload.rs` lines 179 to 221). `DirPayload` walks `installer/` and keeps only regular files, so a path outside `installer/` or a symbolic link never matches.
- **Two expanders and two check sets [V].** The Studio has its own `Project::expand_source` and its own missing-source check (`crates/li-studio/src/checks.rs` line 189, which does not substitute `{target}` in its message), beside the engine's (`li-engine/src/check.rs` line 348) and the CLI's (`li-cli/src/check.rs` line 234).

### 2.2 The build

- **`liminst build` [V].** `Command::Build` (`crates/li-cli/src/cli.rs` lines 441 to 478) loads the project, runs `check_project` with the CLI's checkers and refuses on an error, resolves the version (`resolve_version`: literal, or `git describe`, else an error asking for `--version`), and calls `NativeBuilder.build(&BuildRequest)`. Outputs go to `<root>/build/<target id>/` unless `--out`.
- **Per renderer [V].** `win32-classic` on `windows-x86`, `win16` and `tui-retro` go through `dos::build_for`: compile with `li-retro-build`, pack `SETUP.LPK`, find the runtime, write `SETUP.EXE`, `SETUP.LPK` and `README.TXT` loose, then `zip` and `floppy-1440` (a clear note when it does not fit). `web` goes through `web::build` (the runner bundle, optionally building the runner with Tauri). Everything else goes through `li-package` (`run`, `deb`, `rpm`, `arch`, `msi`, `msix`, `pkg`); an unknown output is "not available yet; skipped".
- **Runtimes [V].** `dos::runtime` takes `--<flavour>-runtime`, `LIMINST_<FLAVOUR>_RUNTIME`, or a checkout's `dos/dist/SETUP.EXE` or `win32/dist/SETUP.EXE`, and **runs `bash <dir>/build.sh`** when the checkout has the sources but no build (lines 92 to 109). Windows 3.1 looks for `retro/win16/out/SETUP.EXE` and builds without it, with a warning. `li-studio`'s `media` and `realrender` modules each have their own discovery of the same files [V].
- **No progress and no cancel.** `Builder::build` returns a list at the end. Child tools (`build.sh`, `bun`, `dpkg-deb`) run with `Command::status` [V].
- **Media builds** do not exist: SPEC §12 marks `build --media` as planned [V]; WP-INS-7 adds `li_media::build` and WP-INS-18 the Studio's part.

### 2.3 The Studio

- **Overview [V].** `ProjectScreen.tsx` (227 lines) shows four stat cards, a read-only Targets table, components, themes and flows as lists, the checks and the agent endpoint. The checks print `scope` and `message` as text, so backticks show [V: screenshot `studio-10-problems.png`].
- **Documents [V].** `DocKey` (`crates/li-studio/src/project.rs` line 19) is `Flow`, `Layout`, `Script`, `Tauri`, `Media` and `Theme`. Nothing edits `components.toml` on its own, and nothing edits targets. `Tauri` and `Media` both write `installer.toml` and keep its whole text per entry, with `toml_edit` so comments survive.
- **Jobs [V].** Real render (`realrender.rs`) runs one job at a time on a thread, answers `real_render_status` by id and ends only its own process group on cancel. Its picture travels as base64 in `RealRenderImage.png_base64`.
- **Asset protocol [V, in flight].** `main` has none. The Themes screen worktree (`themes-screen`) turns on `protocol-asset` with an empty scope and lets each file in from `get_theme`, one at a time. This plan reuses that and waits for it to merge.
- **Dialogs and drops [V].** `tauri-plugin-dialog` is a dependency, and the main window does not set `dragDropEnabled`, so Tauri's file-drop event is on by default [U: confirm on Linux that a drop reaches the webview as Tauri's drag-drop event with paths].
- **The media pill [V].** `fitOf` in `apps/studio/src/lib/media.ts` (line 102) turns any warning of severity `error` into "Does not fit", so a missing program shows "Does not fit" while the meter shows free space. That is a rule in the TypeScript and breaks D159 as well.
- **New project [V].** `NewProjectForm.tsx` line 307 shows `newProject.sameFiles` ("Writes the same starting files as `liminst init`.") for every template until a folder is chosen; `openPath` in `stores/studio.ts` (line 404) keeps the current screen.

### 2.4 In flight

| Package | State | Files this plan must leave alone until it merges |
|---|---|---|
| WP-STU-9 flow editor | Pull request 92 open | `FlowScreen.tsx`, `src/screens/flow/**`, `checks.rs`, `flowEdit.ts` |
| WP-STU-11 typed inspector | Worktree `typed-inspector`, uncommitted | `src/screens/layouts/Inspector.tsx`, `li-render-tui` artboard |
| WP-STU-13 Themes screen | Worktree `themes-screen`, uncommitted | `router.tsx`, `menuModel.ts`, `screens.ts`, `Shell.tsx`, `stores/studio.ts`, `tauri.conf.json`, src-tauri `Cargo.toml`, `project.rs` (`DocKey`) |
| WP-STU-16 real render view | Worktree `real-render-ui`, no changes yet | `src/screens/layouts/PreviewPane.tsx`, `PreviewScreen.tsx` stage area, `src/preview/**` |

Table 1. Packages in flight [V, 2026-12-18].

## 3. Design rules

These are the owner's rules of 2026-12-18 as this plan applies them.

1. **The backend is the source of truth; the web view is the interface.** Every list, rule, check and action is a Tauri command in `apps/studio/src-tauri/src/lib.rs` and an MCP tool in `crates/li-studio/src/mcp.rs` with the same name and the same `li-studio` function behind both. The TypeScript may sort and filter what it was given for display, never decide what is valid.
2. **Files the UI only displays load through the asset protocol.** A staged bitmap's thumbnail, a built image's preview and (once WP-STU-16 is changed to it) a real render's picture are `asset:` URLs that a command lets in one file at a time, as the Themes screen does. No file bytes travel as base64 in a command's answer.
3. **Only the browser demo makes up data.** `demoApi.ts` answers from fixtures; the desktop never falls back to them.
4. **Packages that touch the same files do not run in the same wave.** The shared registries (`messages.ts`, `api.ts`, `demoApi.ts`, `lib/types.ts`, src-tauri `lib.rs`, `api_contract.rs`, `studio.rs`, `mcp.rs`, `SPEC.md` §13, `docs/decisions.md`) are the one exception: a package appends its own block there and rebases, never merges `main` in (owner question 18).

## 4. Editing components

### 4.1 The Components screen

A ninth screen (`/components`, `Ctrl+9`, View > Components, icon `components`), in two panes:

- **The list** on the left: each component in file order with its name, id, Required or Optional (and "Starts unticked"), the targets it applies to as chips (or "All targets"), its files' total size, and a red dot when a problem points at it. Add component, Remove, Move up and Move down (and Alt+Up and Alt+Down) sit above it. The list is a `listbox` with arrow keys, Home, End and type-ahead.
- **The editor** on the right, in sections:
  - **Identity.** Id (checked live: unique, the id rules `check` uses), name, Required, Starts ticked (disabled and explained when Required), Applies to (a checkbox per target, with "All targets" as the empty list).
  - **Files.** One row per rule: **Source** (`from`), **Install to** (`to`), and under the row the matches for the target chosen at the top of the screen (Show matches for: target), each with size, or "Nothing matches" in red with Choose file, Choose folder and a drop zone (section 6). A rule with `{target}` shows a small table of matches per target. Add rule, remove and reorder.
  - **Install to** is a combo box: the placeholders the backend lists for the chosen target (`{install}/`, `{windows}/`, `{system}/`, `{user_data}/` and the rest), with a sub-folder after it. A placeholder that a target cannot take is listed and disabled with the reason, from the same codes `check` uses (`system-folder-unsupported`, `system-folder-subfolder`).
  - **Shortcuts.** Name, Target (a combo box of the install paths of this component's own files, from `expand_component`, plus free text), Place (`start_menu`, `desktop`, `startup` with support per target: `startup-unsupported` on DOS and Windows 3.1), Arguments (with `shortcut-args-unsupported` shown when a retro target applies).
  - **File types, URL schemes, `PATH`.** Small tables with add and remove; the open-with field takes a program from the component's own install paths.
  - **What lands where.** For the chosen target, every file this component installs: source, resolved destination with the target's sample value beside the placeholder (`{install}` is `C:\Program Files\Sparrow Notes` on `windows-x86_64`, `C:\SPARROW` on `dos-x86`), size, and Not staged where the source is missing. Totals at the foot. This is `expand_component`, the same rows WP-STU-17's install tree is built from (D163).
- **Generated components.** A component with `origin = "tauri"` is shown read-only with "Made by the Tauri import; change it on the Tauri screen" and a link there, because the next import replaces it [V: SPEC §4].

Every edit is one undo entry through `DocKey::Components` with a format-keeping `toml_edit` write, labelled ("Add component docs", "Change the source of a file in app"). A text field commits on blur or Enter, as WP-STU-11 does in the inspector.

### 4.2 Rename and remove

- **Rename.** `rename_component(old, new)` writes the id and returns what else names it: flow conditions (`components.app`), layouts whose items name it, and the media entries' `exclude` lists [U: confirm the media field names in `li-media`]. Lists it can rewrite safely (media `exclude`) change in the same grouped entry (D141). Conditions are listed with a link to each step and are not rewritten (owner question 11).
- **Remove.** A confirmation child window (no overlay, per the Studio chrome rule) lists the references as rename does and the staged files the component alone used. Removing does not delete staged files; the Staged files view (section 6.4) does.

### 4.3 Overview

The Overview keeps its Components list as a summary, each row a link to the component in the Components screen, with an "Edit components" link in the section head. The editor plan's WP-STU-18 later adds sizes there.

## 5. Editing targets

### 5.1 On the Overview

The Targets table becomes the target editor, because a target is a short row and the Overview is where a person reads them:

- **Columns.** Target id (a combo box over the backend's catalogue of `os-arch` ids, with free text allowed and checked), Renderer (a select limited to what suits that id: `win32-classic` only on `windows-x86` [V: `build.rs` line 116], `win16` on `win16-x86`, `tui-retro` on `dos-x86`), Theme (a select over the project's themes that list the renderer, plus "Project default"), Outputs (a multi-select over `outputs_for(target)`, each with a one-line description and "needs `dpkg-deb`" style notes), Components (a summary; the cell opens a checklist), Status, and Build.
- **Add target** opens a row with the catalogue's suggestions; the new target takes the first theme that lists its renderer.
- **Components per target.** The checklist writes the components' `targets` lists. Unticking one target of a component that applied to all makes its list explicit (every other target), and ticking every target makes it empty again (D160).
- **Rename** rewrites the target id in components' and media entries' `targets` in one grouped entry and lists conditions that name it (`target.id == "dos-x86"`).
- **Remove** asks, as for a component, and lists the media entries that would be left with no target.
- **Reorder** with Move up, Move down and Alt+Up and Alt+Down: the first target is the default for the dry run and the preview, so order matters.

Every edit is one undo entry through `DocKey::Targets`, whose document is `installer.toml` as for `Media` (whole text, format kept).

### 5.2 What lands where, per target

Each target row opens a summary from `expand_target`: files and bytes per root, staged and not staged, and the media that carry the target (from the existing media plan). The full tree is WP-STU-17's "What lands where" on Dry run; the summary links to it once that merges and shows the summary alone until then.

## 6. Getting the product's files in

### 6.1 Why copy

A source has to be a regular file under `installer/` [V: section 2.1]. Pointing a rule at `../target/release/` would need the walker, the engine's plan, `li-retro-build` and the media planner to accept paths outside the project, and symbolic links would need the same change. So the Studio copies files into the project, and pointing at a folder means pointing at a folder already under `installer/` (owner question 2 keeps the model as it is).

### 6.2 Staging

- **Where.** A rule with an exact source gets its file at that path: `dist/{target}/APP.EXE` for `windows-x86` is `installer/dist/windows-x86/APP.EXE`. A pattern (`dist/sound/*.DRV`) gets the chosen files in its folder. A tree (`dist/help/`) gets the chosen folder's contents.
- **Names.** When the picked file's name differs from an exact source (the template says `APP.EXE`, the product is `SPARROW.EXE`), the default keeps the product's name: the rule becomes `dist/{target}/SPARROW.EXE`, and shortcuts and file types that named `{install}/APP.EXE` follow, in one grouped entry. A retro target gets a warning when the name is not 8.3 (owner question 3).
- **How.** `stage_files(component, rule, target, paths, mode)` copies on a job (D157) with progress for large trees, refuses to overwrite a different file without `replace`, and returns what it wrote with sizes and SHA-256. The `from` edit is the undo entry; the copied bytes are not (owner question 5).
- **Where they came from.** The source paths are remembered per machine in the Studio's settings, keyed by project root, so "Refresh staged files" copies again after the product is rebuilt (owner question 4). They never go into the project, because they are paths on one person's disk.
- **Git.** `installer/dist/` is usually build output. When the project is in a git checkout and `git check-ignore` says the staged folder is not ignored, the card says so once with the line to add; the Studio does not write `.gitignore` (owner question 13).

### 6.3 The guided step

- `list_unstaged()` returns, from the unified checks (D161), one row per rule and target that matches nothing: component, rule index, the source with `{target}` filled, the target, and what kind of pick suits it (one file, several, a folder).
- The Overview shows **Point these at your files** above the stats when there are rows: each row reads "Sparrow Notes for windows-x86 needs `dist/windows-x86/APP.EXE`" with Choose file, Choose folder (where it fits) and a drop zone. Dropping several files at once onto the card matches them by name to rows where it can and asks for the rest.
- When the last row is staged the card says "All files are in" with Build and Dry run buttons, and goes away on the next visit.
- New project lands on the Overview (section 8), so a new Windows wizard project opens on this card.

### 6.4 Staged files

A **Staged files** section at the foot of the Components screen lists every file under `installer/dist/` with its size, the rules that use it, and its origin; files no rule uses are marked Unused, with Remove (a confirmation window) and Refresh from origin. A bitmap or icon shows a thumbnail through the asset protocol.

## 7. Building from the Studio

### 7.1 One build (D156)

`li-build` holds what `liminst build` runs today, moved, not copied: `BuildRequest`, `Builder`, `NativeBuilder`, `resolve_version`, `default_outputs`, `dos.rs`, `web.rs`, and the CLI's checks (`check.rs`, `diag.rs`) because the build refuses on them. `li-cli` re-exports them and its `build` arm calls the same function. A golden test runs `liminst build` on every example target with stand-in runtimes before and after the move and compares the printed lines and the output files' bytes.

New in `li-build`, all used by the CLI too:

- **`BuildReport`** with each artefact's kind, path, size, SHA-256 and note, the warnings, and the diagnostics with locations. `liminst build --json` prints it.
- **Progress and cancel.** `Builder::build` takes a `&dyn Progress` (phase, item, done and total bytes where known) and a `Cancel` token checked between phases and between files; child tools run in their own process group and are ended on cancel. Outputs are written to `<out>/.partial-<job>/` and renamed into place only on success, so a cancelled or failed build leaves the last good outputs alone (D157).
- **Runtimes.** One `runtimes::find(flavour, hints) -> RuntimeFound { path, source, build_id }` used by the build, `li-studio`'s media planner and real render (D158). `BuildRequest` gains `allow_runtime_build`: the CLI sets it (today's behaviour, `build.sh` runs), the Studio does not, and a missing runtime is an error naming the three ways to supply one.
- **Catalogues.** `target_catalogue()` (the `os-arch` ids with their OS family, which renderers suit each, which are verified and which are placeholders such as macOS [V: no macOS CI yet]) and `outputs_for(target)` (name, description, tools needed and whether each is present, whether it is built or only described). `build_one`'s "not available yet" and `check`'s output checks read the same table (D159).
- **A job table.** `JobTable` (ids, one worker thread per job, state, progress, cancel, the last N log lines, results kept until read twice or the project closes) that `li-studio` uses for builds and staging. Real render keeps its own runner for now; moving it onto the table is a later refactor, not in this plan.

### 7.2 In the Studio

- **Build per target.** The Build button on each Overview target row, and Build all in the Targets head. Build all runs one target at a time in table order, carries on after a failure and ends with a summary (owner question 8).
- **Before it starts.** The backend runs the build gate (the unified checks for that target). With errors it does not start: the panel lists them with links to the rows at fault (D161), as `liminst build` refuses. A version is asked for when the project reads it from a git tag and there is none, with "Save as the project's version" writing a literal `version` as one undo entry (owner question 16).
- **While it runs.** A Build panel (a bottom drawer on the Overview, also reachable from a status-bar Jobs indicator) shows the phases (check, compile, pack, runtime, write, package), a progress bar, the log tail in an `aria-live="polite"` region, throttled, and Cancel.
- **When it ends.** One row per artefact: kind, file name, size, SHA-256 (copy), and Reveal in the file manager (`tools::reveal`, Tauri only). Skipped outputs show their note ("wrote WiX source; compile with `wix build …`"). Warnings from the compiler appear as rows with links where they carry a location.
- **Errors against the item.** `BuildError` gains structured causes: a missing source names the component and rule (`EngineError::MissingSource` carries the pattern; `li-build` maps it back to the rule), a compile error names the step or layout when `li-retro-build` reports one [U: which `li-retro-build` errors carry a step id], a floppy that does not fit names the output. The panel links each to its row, and the row shows the error until the next successful build.
- **Where outputs go.** `<root>/build/<target id>/`, as the CLI (owner question 7).
- **After a retro build.** Each `win32-classic`, `win16` and `tui-retro` result row has "Real render of the first page", which opens WP-STU-16's view for that target. The real render compiles the project itself and keys its cache by the compiled pack, so a build and a render of the same project share the key [V: D147]; the build does not feed the render a file.
- **MCP.** `build_target(target, outputs?, version?)` returns a job; `build_status(job)` and `build_cancel(job)` as real render does; `list_builds()` lists recent jobs. An agent cannot reveal; it gets paths.

### 7.3 Media

Once WP-INS-7 merges `li_media::build`, WP-STU-26 adds Build to the Media screen's detail: the same job table, panel and result rows, with `build_media` and `get_media_build` as the media screen plan named them [V: `studio-media-screen-plan.md` section 5], and outputs in `<root>/build/media-<id>/` as the CLI. Writing a physical floppy and starting an emulator stay with WP-INS-18 and the media screen plan's S8.

## 8. The polish findings

| # | Finding | Where it is fixed |
|---|---|---|
| 1 | No way to author components, targets or files | WP-STU-20, WP-STU-22, WP-STU-23, WP-STU-24 |
| 2 | No Build or Export | WP-STU-19, WP-STU-21, WP-STU-23; media WP-STU-26 |
| 3 | Create lands on the page you were on | WP-STU-25: `openPath` goes to the Overview when the answer is `created:`; opening an existing project keeps today's behaviour |
| 4 | Preview shows "Sample Product" | Set aside: WP-STU-16 |
| 5 | Preview-as uses the shared layout | Set aside: WP-STU-16 |
| 6 | Preview-as defaults to `canvas` and keeps a stale target | Set aside: WP-STU-16 |
| 7 | Media "Does not fit" with free space showing | WP-STU-25: the media plan carries its own `fit` (D164), with `cannot_plan` and the codes behind it, so the pill reads "Cannot plan: programs not built" and links to the guided step; `fitOf` is removed from the TypeScript |
| 8 | Raw backticks in messages | WP-STU-25: a `MessageText` component draws a backtick span from the backend as inline code (display only), used for problems, media warnings, toasts and build notes; catalogue strings stop using backticks (D165). The Flow screen's problems follow when WP-STU-9 merges (a one-line swap noted for its owner) |
| 9 | Neutral's help text under every template | WP-STU-25: the line before a folder is chosen reads "Choose a folder; the files go in its `installer` folder" for every template, and the file count comes from `plan_template` |
| 10 | Cropped New project preview and thumbnails | WP-STU-25: `Thumbnail.tsx` and the form's preview scale the look's stage to fit its box (contain, centred) from the stage size the look declares, measured with `ResizeObserver` |
| 11 | Flow graph runs off the right with no scroll hint | Folded into **WP-STU-9** (pull request 92) as a review fix: a fade at the scrolling edge and the graph scrolled to keep the selected step in view |
| 12 | Dry run needs a click and clears on edit | WP-STU-27: the backend reruns the preview for the chosen target after every change and the screen shows it, with Run preview kept as Run again (D166) |

Table 2. The owner's findings and their packages.

## 9. Wire types, commands and MCP tools

All derive `ts_rs::TS` and are generated into `packages/protocol`; failures are `StudioError`.

| Type | Crate | Fields (outline) |
|---|---|---|
| `BuildReport`, `Artefact`, `BuildCause` | `li-build` | target, version, artefacts (kind, path, bytes, sha256, note), warnings, causes (code, message, `at`) |
| `TargetKind`, `OutputSpec` | `li-build` | id, family, renderers, verified; name, description, tools, present, built or described |
| `JobState`, `JobProgress` | `li-build` | id, kind, phase, done, total, log tail, state (running, done, failed, cancelled), result |
| `ProblemAt` | `li-studio` | component, rule, shortcut, file type, target, step, layout (each optional) |
| `ComponentView`, `ComponentPatch` | `li-studio` | the component's fields, generated or not, problems; a patch per section |
| `TargetView`, `TargetPatch` | `li-studio` | the target's fields, applicable components, problems |
| `SourceMatch`, `LandingRow` | `li-studio` | path, bytes, staged; source, destination with placeholder and sample, bytes, component |
| `UnstagedRow`, `StageResult`, `StagedFile` | `li-studio` | component, rule, target, source, pick kind; written files with bytes and sha256; path, bytes, users, origin |
| `Placeholder`, `ShortcutPlace` | `li-studio` | name, sample per target, allowed per target with the code when not |
| `RenameReport` | `li-studio` | rewritten lists, references left (step, layout, text) |
| `MediaFit` | `li-media` | `fits`, `tight`, `does_not_fit`, `cannot_plan`, with the warning codes behind it |

Table 3. New wire types.

| Command and MCP tool | Does |
|---|---|
| `target_catalogue`, `outputs_for` | The lists the target editor offers |
| `list_placeholders`, `list_shortcut_places` | What a destination and a shortcut may name, per target, with reasons |
| `get_components`, `add_component`, `update_component`, `move_component`, `rename_component`, `remove_component` | Components, each change one undo entry |
| `get_targets`, `add_target`, `update_target`, `move_target`, `rename_target`, `remove_target`, `set_target_components` | Targets, each change one undo entry |
| `match_sources` | What a source matches for a target, with sizes |
| `expand_component`, `expand_target` | Where each file lands, with sizes |
| `list_unstaged`, `stage_files`, `list_staged`, `unstage_files`, `refresh_staged` | Getting files in and keeping them fresh |
| `build_target`, `build_status`, `build_cancel`, `list_builds` | Builds as jobs |
| `build_media`, `get_media_build` | Media builds (WP-STU-26) |
| `reveal` (Tauri only, exists) | Shows an output in the file manager |
| `grant_asset` (Tauri only) [U: or the Themes screen's mechanism, whichever it merges as] | Lets one staged or built file through the asset protocol |

Table 4. New commands and tools. `api_contract.rs` checks the names.

## 10. Decisions reserved

D151 to D155 are taken; D144, D145 and D148 to D150 stay reserved by the editor plan. Each package pastes its rows (four cells: id, decision, choice, why); a merge may renumber them.

| # | Decision | Choice | Why |
|---|---|---|---|
| D156 | One build library | `li-build` holds `liminst build`'s code and the CLI's checks; `li-cli`, `li-studio` and the MCP server call it; `liminst build` prints the same lines and writes the same bytes, checked by a golden | `li-cli` depends on `li-studio`, so the Studio could only build by copying the code, and two builds would drift |
| D157 | Builds are jobs | A build reports phases and progress, is cancelled between phases and files and by ending its own process group, writes to a partial folder renamed on success, and is read by polling (`build_status`) and a `studio://job` event | A long build must not block the window or leave half an output, and polling needs no MCP change (D85) |
| D158 | Runtimes are found, not built, by the Studio | One `runtimes::find` serves the build, the media planner and real render; only the CLI may run a checkout's `build.sh` | Three discoveries had grown apart, and a silent multi-minute runtime build behind a button is a surprise |
| D159 | The backend owns the catalogues | Target ids, renderers per id, outputs per target, placeholders and shortcut places are commands; the UI holds no list or rule; `check` and the build read the same tables | The owner's rule that the web view is only the interface, and one table means the editor never offers what the build refuses |
| D160 | Components and targets are edited as documents | `DocKey::Components` (`components.toml`) and `DocKey::Targets` (`installer.toml`, whole text) with `toml_edit`; a target's components are written to the components' `targets` lists, empty meaning all; rename rewrites lists and reports conditions; generated Tauri components are read-only | Format-keeping edits are how `[tauri]` and media already change, and the model has no per-target component list to edit |
| D161 | Problems carry a location, and the checks are one set | `Problem` gains `at: ProblemAt`; the Studio's `check_project` is `li-build`'s checks plus the engine's plus the Studio-only layout checks, deduplicated by code and location; `build` refuses on the same set | The editor can mark the row at fault, and the Studio and `liminst check` stop disagreeing |
| D162 | Files come in by copying into `installer/dist/` | Sources stay under `installer/`; staging copies, the `from` edit is the undo entry, the bytes are not in the history, and origins are remembered per machine | The payload walker reads only regular files under `installer/`, and changing that touches the engine, the compiler and the planner |
| D163 | One expansion of sources | `expand_component` and `expand_target` replace `li-studio`'s own `expand_source` with the engine's `expand_sources`, and WP-STU-17's install tree builds on them | Three expanders gave three answers to "what does this rule match" |
| D164 | A medium's fit is the planner's | `MediaPlan.fit` is `fits`, `tight`, `does_not_fit` or `cannot_plan` with the codes behind it; the UI draws it | "Does not fit" while free space shows was the TypeScript guessing from severities |
| D165 | Messages keep their backticks and the UI draws them | Backend messages pass through unchanged; `MessageText` draws a backtick span as inline code; catalogue strings use no backticks | The CLI prints the same messages, and a display rule needs no second wording |
| D166 | The dry run follows edits | The backend keeps the chosen preview target and reruns the preview after each change, coalesced; the screen shows the latest | The owner expects the dry run to be a live view, and the backend already sees every change |
| D167 | Media builds from the Studio | `build_media` runs `li_media::build` on the job table with the build panel; outputs where the CLI writes them | One job table and one panel for every build |

Table 5. Decisions.

## 11. Decisions for the owner

Each has a default the packages build on; the swap point says where to change it.

| # | Question | Default taken | Where to swap |
|---|---|---|---|
| 1 | Where are components and targets edited? | A ninth screen, Components (`Ctrl+9`); targets on the Overview's Targets table | `menuModel.ts`, `router.tsx` (WP-STU-22); a Targets screen would move WP-STU-23's table into its own route |
| 2 | May a source live outside `installer/`? | No; files are copied in | A `[payload] roots` key would change `li-model`, `li-engine` `DirPayload`, `li-retro-build` and `li-media` |
| 3 | A picked file's name differs from the template's (`APP.EXE`) | Keep the product's name and update the rule, shortcuts and file types; warn when not 8.3 on a retro target | `stage_files` `mode` default (WP-STU-20) |
| 4 | Remember where staged files came from? | Yes, per machine in the Studio's settings, keyed by project root | `settings.rs` (WP-STU-20); a project file would be `installer/.studio/staging.toml` |
| 5 | Is staging undoable? | The rule change is; the copied bytes stay and are listed, with Remove in Staged files | `stage_files` (WP-STU-20); keeping bytes would use D145's 1 MiB rule |
| 6 | May the Studio build a runtime it cannot find? | No: it names what is missing and offers to choose a `SETUP.EXE`, kept in Preferences | `BuildRequest.allow_runtime_build` in `build_jobs.rs` (WP-STU-21) |
| 7 | Where do Studio builds go? | `<root>/build/<target id>/`, as the CLI | `build_jobs.rs` (WP-STU-21) |
| 8 | Build all after a failure | Carry on with the rest and summarize | `build_jobs.rs` (WP-STU-21) |
| 9 | Build when checks have errors? | Refused, as `liminst build`; no "build anyway" | `li-build` gate (WP-STU-19) |
| 10 | Conditions on a component (`when`) | Not added; `targets` only | SPEC §4 and `li-model` first |
| 11 | Rename an id named in conditions | Rewrite component and media lists; list conditions without rewriting them | `rename_component`, `rename_target` (WP-STU-20); rewriting would use the engine's `cond` parser |
| 12 | Edit a Tauri-generated component? | Read-only, with a link to the Tauri screen | `ComponentView.generated` handling (WP-STU-22) |
| 13 | `installer/dist/` not git-ignored | Say so once, with the line to add; never write `.gitignore` | `list_staged` note (WP-STU-20) |
| 14 | One check set for the Studio and the CLI | Yes, in WP-STU-20 | `checks.rs`; keeping two means the build panel shows the CLI's wording only |
| 15 | Build the web runner from the Studio (`--build-web-runner`) | Off; a found or chosen runner is carried, else the bundle holds the placeholder and the note says so | Build panel option (WP-STU-23) |
| 16 | Version for a project that reads a git tag and has none | Ask in the Build panel, with "Save as the project's version" | `build_target` `version` (WP-STU-21) |
| 17 | Media pill when a program is not built | "Cannot plan: programs not built", with free space shown as "without the missing programs" | `li-media` `fit` and `MediaList.tsx` (WP-STU-25) |
| 18 | Shared registry files in one wave | Allowed as appended blocks with a rebase; every other file has one owner per wave | Section 3 and Table 6 |

Table 6. Owner decisions.

## 12. Risks

- **The move into `li-build` is wide.** `li-cli`'s `build`, `dos`, `web`, `check` and `diag` modules move, the Tauri shells' own `Cargo.lock` files change [V: a missed lock broke CI once, commit `54546b2`], and every caller's imports change. Mitigation: the golden test first, re-exports so `li_cli::build::…` keeps working, and nothing else in the package.
- **Checks merge.** D161's union may change which problems the Studio shows and their wording. Mitigation: a test over every example listing the problems before and after, reviewed in the pull request.
- **Copying large trees.** A Tauri app's `dist/` can be hundreds of megabytes. Mitigation: staging is a job with progress and cancel, writes to a temporary name and renames, and checks free space first [E: a 10 percent margin].
- **Drops on Linux.** Tauri's drag-drop event on WebKitGTK and its interaction with the in-page pointer drags of WP-STU-12 are [U]. Mitigation: pickers always work; the drop zone is an extra.
- **Hot registries.** `studio.rs` (1,017 lines), `mcp.rs` (1,195) and src-tauri `lib.rs` (529) take a block from almost every package [V]. Mitigation: new modules for the logic (`components_edit.rs`, `targets_edit.rs`, `sources.rs`, `staging.rs`, `build_jobs.rs`), with only registrations in the registries.
- **The Overview has two owners over time.** WP-STU-23 builds the target editor in `ProjectScreen.tsx`, and WP-STU-18 later adds target cards there. WP-STU-18's builder extends WP-STU-23's rows rather than replacing them.
- **Cancel mid-write.** A cancelled `deb` or floppy write must not leave a broken file where the last good one was. Mitigation: the partial folder and rename (D157), and a test that cancels at each phase with a fake builder.
- **WP-INS-7 timing.** WP-STU-26 cannot start before `li_media::build` merges; nothing else waits for it.

## 13. Work packages

Every package: a worktree under `~/source/worktrees/liminal-installer/<topic>`, a topic branch from `origin/main`, one Sonnet builder, its decision rows and the SPEC, `docs/studio.md` and `docs/decisions.md` text in the same change, `make validate` green, a PR labelled at open and not merged by the builder. Evidence goes to `~/Documents/Liminal HQ/Liminal Installer/studio-authoring/WP-STU-<n>/` with a `notes.md` saying what each picture shows and does not verify; UI pictures come from the real window through the Tauri MCP server, or from the browser demo with `?chrome` in `en-CA`, `en-XA` and `ar-XB` when it does not connect (say which). UI and new tests run under `ulimit -v` and `timeout`.

### Build order

| Wave | Packages (at most three builders) | Waits for |
|---|---|---|
| A | WP-STU-19 one build library · WP-STU-25 Studio polish | A free slot (the editor plan's in-flight packages hold them); WP-STU-25 also WP-STU-13 (it touches `stores/studio.ts`) |
| B | WP-STU-20 components, targets and staging backend · WP-STU-21 build jobs backend | WP-STU-19; WP-STU-20 also WP-STU-9 (`checks.rs`) and WP-STU-13 (`DocKey`) |
| C | WP-STU-22 Components screen · WP-STU-23 target editor and Build panel · WP-STU-24 the guided step | WP-STU-20; WP-STU-23 also WP-STU-21; WP-STU-24 merges after WP-STU-22 and WP-STU-23 (it links to both) |
| D | WP-STU-26 media builds · WP-STU-27 dry run follows edits | WP-INS-7, WP-STU-21 and WP-STU-23; WP-STU-16 |

Table 7. Build order.

No two packages in a wave own the same file outside the shared registries: in wave C, WP-STU-22 owns the new screen and the routes, WP-STU-23 owns `ProjectScreen.tsx`'s Targets section and the Build panel, and WP-STU-24 owns the Overview's guided card in its own component file, placed by one line in `ProjectScreen.tsx` that it adds after WP-STU-23 merges.

### WP-STU-19 — One build library (`li-build`)

- **Branch:** `refactor/li-build`.
- **Finish line:** `crates/li-build` holds `build.rs`, `dos.rs`, `web.rs`, `check.rs` and `diag.rs` moved from `li-cli`, which re-exports them; a golden test of `liminst build` on every example target with stand-in runtimes, written before the move, passes unchanged; `BuildReport` and `liminst build --json`; `Progress`, `Cancel`, process groups for child tools, the partial folder and rename; `runtimes::find` with `allow_runtime_build` (the CLI keeps `true`), used by `li-studio`'s media planner and real render; `target_catalogue` and `outputs_for`, read by `build_one` and the output checks; `JobTable`; structured `at` on `Diagnostic`; SPEC §12, D156 to D159.
- **Files owned:** `crates/li-build/**`, `crates/li-cli/src/{build.rs,dos.rs,web.rs,check.rs,diag.rs,cli.rs,lib.rs}`, `crates/li-cli/Cargo.toml`, `crates/li-cli/tests/build_golden.rs` (new), `crates/li-studio/src/{realrender.rs,media.rs}` (runtime discovery only), `crates/li-studio/Cargo.toml`, `Cargo.toml`, `Cargo.lock`, both src-tauri `Cargo.lock` files, SPEC §12, `docs/decisions.md`.
- **Must not touch:** the Studio UI, `li-model`, `li-engine`, `li-package` beyond calling it, `li-retro-build`, `li-media`, the runtimes.
- **Tests:** the golden; cancel at each phase with a fake builder leaves the previous outputs; a missing runtime with `allow_runtime_build = false` names the three ways and runs nothing; the catalogue agrees with `build_one` for every renderer and id; `cargo nextest run -p li-build -p li-cli -p li-studio --locked`; both Tauri shells' `cargo check`.
- **Evidence:** `liminst build --json` for Lt. Fizz's `dos-x86` and `windows-x86` in `notes.md`, and the golden's list of files.

### WP-STU-20 — Components, targets and staging backend

- **Branch:** `feat/studio-components-backend`, on WP-STU-19 and after WP-STU-9 and WP-STU-13 merge.
- **Finish line:** `DocKey::Components` and `DocKey::Targets`; `components_edit.rs` and `targets_edit.rs` (format-keeping, generated components refused with a clear error); `sources.rs` (`match_sources`, `expand_component`, `expand_target` over the engine's `expand_sources`, replacing `Project::expand_source`); `staging.rs` (`list_unstaged`, `stage_files` on the job table, `list_staged`, `unstage_files`, `refresh_staged`, origins in settings, the git-ignore note); `list_placeholders`, `list_shortcut_places`; `ProblemAt` on `Problem` and the unified `check_project` (D161); Tauri commands and MCP tools of Table 4 except builds; SPEC §3, §4 (drop `services` and `registrations` until the model has them, or mark them planned) and §13; D160 to D163.
- **Files owned:** `crates/li-studio/src/{components_edit.rs,targets_edit.rs,sources.rs,staging.rs}` (new), `project.rs` (`DocKey`, `expand_source` removal), `backend.rs` (`Problem`), `checks.rs`, blocks in `studio.rs`, `mcp.rs`, src-tauri `lib.rs`, `api_contract.rs`, `settings.rs` (staging origins), `packages/protocol` (generated), SPEC §3, §4, §13, `docs/decisions.md`.
- **Must not touch:** the screens, `li-model` (no new fields), `li-engine` (call it), `li-build` internals (report a gap to WP-STU-19's owner), `realrender.rs`.
- **Tests:** format-keeping edits keep comments and order in Quill's and Lt. Fizz's files; undo and redo of add, patch, move, rename (grouped with media lists) and remove; target components written as lists and back to empty; a generated component refused; `match_sources` and `expand_component` equal the engine's plan for every example target; staging an exact file, a pattern and a tree, a rename to the product's name with shortcuts following, refusal to overwrite, cancel mid-copy; problems before and after the unification over every example, listed in the pull request; bindings drift.
- **Evidence:** MCP output for `get_components`, `stage_files` on the Sparrow Notes project and `history` in `notes.md`.

### WP-STU-21 — Build jobs backend

- **Branch:** `feat/studio-build-jobs`, on WP-STU-19.
- **Finish line:** `crates/li-studio/src/build_jobs.rs`: `build_target` (gate, version, `allow_runtime_build = false`, runtime paths from Preferences), `build_status`, `build_cancel`, `list_builds`, Build all ordering; `BuildCause` mapped to `ProblemAt` (missing sources to their rule, compile errors to their step where reported, floppy fit to the output); a `studio://job` event from the shell; Preferences entries for the three runtime paths and the web runner; Tauri commands and MCP tools; SPEC §13 and `docs/studio.md`; D157's Studio half.
- **Files owned:** `crates/li-studio/src/build_jobs.rs` (new), blocks in `studio.rs`, `mcp.rs`, src-tauri `lib.rs`, `api_contract.rs`, src-tauri `settings.rs` (runtime paths block) and `src/lib/settings.ts` (same block), `packages/protocol` (generated), SPEC §13, `docs/studio.md`.
- **Must not touch:** the screens, `li-build` (call it), `checks.rs` and `project.rs` (WP-STU-20's in the same wave; read `Problem` as it is and map `at` once WP-STU-20 merges, or carry the mapping as a follow-up commit after rebase).
- **Tests:** a build of Lt. Fizz's `dos-x86` with stand-in runtimes through the job equals the CLI's bytes; cancel; a missing runtime error; a git-tag project with no tag asks for a version; Build all carries on after a failure; MCP `build_target` then `build_status` until done.
- **Evidence:** the MCP transcript of a build and a cancel in `notes.md`.

### WP-STU-22 — The Components screen

- **Branch:** `feat/studio-components-screen`, after WP-STU-20 merges.
- **Finish line:** section 4: the ninth screen with list and editor, live matches per target, Install to combo box, shortcuts, file types, URL schemes, `PATH`, What lands where, rename and remove windows, generated components read-only, Staged files with asset-protocol thumbnails, and the shared `src/staging/{StagePicker,DropZone}.tsx` that WP-STU-24 reuses; keyboard access throughout; the browser demo answers from fixtures.
- **Files owned:** `src/screens/ComponentsScreen.tsx` and `src/screens/components/**` (new), `src/staging/**` (new), `src/app/router.tsx`, `src/app/screens.ts`, `src/chrome/menuModel.ts` (one entry), `src/ui/iconPaths.ts` (one icon), blocks in `messages.ts`, `api.ts`, `demoApi.ts`, `lib/types.ts`, `docs/studio.md` (a section).
- **Must not touch:** `ProjectScreen.tsx`, the backend beyond calling commands, `packages/renderer`, `packages/chrome`.
- **Tests:** UI tests against the fake API for add, edit, reorder by keys, rename with references, remove, a disabled placeholder with its reason, a generated component; `check:i18n`; `ar-XB` mirrored layout.
- **Evidence:** the screen on Sparrow Notes before and after staging, a rule with `{target}` and its per-target matches, What lands where for `windows-x86`, in three locales.

### WP-STU-23 — The target editor and the Build panel

- **Branch:** `feat/studio-targets-build`, after WP-STU-20 and WP-STU-21 merge.
- **Finish line:** section 5 and 7.2: the editable Targets table with catalogue-driven selects, components checklist, add, rename, remove and reorder; per-target summary from `expand_target`; Build per row and Build all; the Build panel with phases, progress, log, cancel, result rows with size, SHA-256 copy and Reveal, causes linking to rows, the version prompt, "Real render of the first page" for retro targets; a status-bar Jobs indicator.
- **Files owned:** `src/screens/ProjectScreen.tsx` (the Targets section and the panel's mount), `src/screens/project/**` (new), `src/build/**` (new: `BuildPanel.tsx`, `JobsIndicator.tsx`), the status bar's jobs slot [U: the status bar file], blocks in `messages.ts`, `api.ts`, `demoApi.ts`, `lib/types.ts`.
- **Must not touch:** the Components screen, `PreviewPane.tsx`, the router (navigate to existing routes only), the backend.
- **Tests:** UI tests over a fake job: progress, cancel, a failure with a cause linking to its row, Build all summary, the version prompt, keyboard through the table; `check:i18n`.
- **Evidence:** a target added and built from the Studio for Lt. Fizz `dos-x86` with the output rows, a refused build listing its errors, in three locales; a picture of Reveal is not possible from the MCP server, so the notes say what was clicked.

### WP-STU-24 — The guided step: point these at your files

- **Branch:** `feat/studio-guided-staging`, after WP-STU-20 merges; it merges after WP-STU-22 and WP-STU-23.
- **Finish line:** section 6.3: the Overview card from `list_unstaged` with Choose file, Choose folder and drops (reusing `src/staging/`), matching a multi-file drop by name, "All files are in" with Build and Dry run, the git-ignore note; a UI test that a new Windows wizard project goes from two errors to none by staging two fixture files.
- **Files owned:** `src/screens/project/GuidedStaging.tsx` (new) and its CSS Module, one placement line in `ProjectScreen.tsx` after WP-STU-23 merges, blocks in `messages.ts`, `demoApi.ts`.
- **Must not touch:** `src/staging/**` beyond using it (report gaps to WP-STU-22's owner), the backend.
- **Tests:** the new-project path above; a drop that matches one row and asks for another; `check:i18n`.
- **Evidence:** the card on a fresh Sparrow Notes project, mid-way, and done, in the real window.

### WP-STU-25 — Studio polish

- **Branch:** `fix/studio-polish`, after WP-STU-13 merges.
- **Finish line:** findings 3, 7, 8, 9 and 10 of Table 2: Create opens the Overview; `MediaPlan.fit` in `li-media` (D164) drawn by the media list and detail, with "Cannot plan: programs not built" linking to the Overview; `fitOf` removed; `src/ui/MessageText.tsx` used for the Overview checks, media warnings, toasts; catalogue strings without backticks; the template-neutral help line and file count; thumbnails and the form preview scaled to fit.
- **Files owned:** `crates/li-media/src/{types.rs,planner.rs}` (the `fit` field), `crates/li-studio/src/media.rs` (passing it on only), `packages/protocol` (generated), `src/lib/media.ts`, `src/screens/media/{MediaList.tsx,MediaDetail.tsx}`, `src/ui/MessageText.tsx` (new), `src/stores/studio.ts` (`openPath`), `src/templates/{NewProjectForm.tsx,Thumbnail.tsx,TemplateGallery.tsx}`, `src/screens/ProjectScreen.tsx` (the checks list only), the toast component [U: its file], blocks in `messages.ts`, `docs/decisions.md`.
- **Must not touch:** Flow, Layouts, `PreviewScreen.tsx`, `packages/renderer`, `li-build`.
- **Tests:** `li-media` fit cases (missing program is `cannot_plan`, over capacity is `does_not_fit`, under reserve is `tight`); UI tests for Create landing, a backtick message, a thumbnail at three box sizes; `check:i18n`.
- **Evidence:** before and after pictures of each finding in the real window.

### WP-STU-26 — Media builds from the Studio

- **Branch:** `feat/studio-media-build`, after WP-INS-7, WP-STU-21 and WP-STU-23 merge.
- **Finish line:** section 7.3: `build_media` and `get_media_build` over `li_media::build` on the job table; Build on the Media screen's detail with the Build panel and result rows; outputs in `<root>/build/media-<id>/`; a too-large payload shows `does_not_fit` against the medium; D167.
- **Files owned:** `crates/li-studio/src/build_jobs.rs` (media block), `src/screens/media/BuildCard.tsx` (new), `src/screens/media/MediaDetail.tsx` (one mount line), blocks in the registries.
- **Must not touch:** `li-media` (call it), the Build panel beyond props (report gaps).
- **Tests:** the image built from the Studio is byte-equal to `liminst build --media`; cancel; `does_not_fit`.
- **Evidence:** Quill's per-OS floppy built from the Studio with its SHA-256 beside the CLI's.

### WP-STU-27 — The dry run follows edits

- **Branch:** `feat/studio-live-dry-run`, after WP-STU-16 merges.
- **Finish line:** the backend keeps the chosen preview target and reruns the preview after each change, coalescing a burst into one run [E: 300 ms], and says so in the change event; the Dry run screen shows the latest preview without a click, with Run again; the first visit runs it; D166.
- **Files owned:** blocks in `studio.rs` and src-tauri `lib.rs`, `PreviewScreen.tsx` (the toolbar only), `src/stores/preview.ts`, blocks in `messages.ts`.
- **Must not touch:** the stage area (WP-STU-16's) and the tab strip (WP-STU-17's).
- **Tests:** an edit reruns once for a burst of five; a failing preview keeps the last good one with the error shown; the measured time of a rerun for Lt. Fizz's install flow recorded [M in the PR].
- **Evidence:** a short recording of editing a layout title and the dry run following.

## 14. Sonnet briefs

Paste one brief per builder. Each assumes `AGENTS.md` and `CLAUDE.md`, the PR house format (`## Summary` with bold lead-ins, `## Test plan` ending with a "Not verified:" line), a label at open, and `Co-Authored-By` with the builder's own model.

### Brief: WP-STU-19 (in full)

> You are a Sonnet builder on Liminal Installer (`~/source/liminal-hq-labs/liminal-installer`). The main checkout belongs to the orchestrator: make a worktree at `~/source/worktrees/liminal-installer/li-build` on a new branch `refactor/li-build` from `origin/main`, and work only there. Read `AGENTS.md`, `SPEC.md` §12, `crates/li-cli/src/{build.rs,dos.rs,web.rs,check.rs,diag.rs,cli.rs,lib.rs}`, the runtime discovery in `crates/li-studio/src/{media.rs,realrender.rs}`, and `docs/plans/studio-authoring.md` sections 2.2, 7.1 and 13 (WP-STU-19), which are your specification.
>
> **Goal.** One build library that `liminst build`, the Studio and the MCP server share, with no change to what `liminst build` prints or writes.
>
> **Do this.**
>
> 1. Before moving anything, add `crates/li-cli/tests/build_golden.rs`: for every target of every project under `examples/`, run `liminst build` with stand-in runtimes (small fixed files passed with `--dos-runtime`, `--win32-runtime` and `--win16-runtime`, and a fixed `--version`) into a temporary folder, and compare the printed lines (with the temporary path replaced) and each output's SHA-256 with a golden under `crates/li-cli/tests/golden/build/` (`LI_UPDATE_GOLDEN=1` writes it). Commit it alone first.
> 2. New crate `crates/li-build` (SPDX headers, workspace member, `ts` feature like `li-model`). Move `build.rs`, `dos.rs`, `web.rs`, `check.rs` and `diag.rs` into it with `git mv` so history follows; `li-cli` re-exports them so `li_cli::build::…` still resolves. `li-cli` keeps only the argument parsing and printing.
> 3. Add `BuildReport` (artefacts with kind, path, bytes, SHA-256 and note; warnings; diagnostics) and `liminst build --json`. Add `Progress` and `Cancel` to `Builder::build`, check the token between phases and between files, run child tools in their own process group and end that group on cancel (never a process by name), and write outputs into `<out>/.partial-<id>/`, renamed into place on success.
> 4. Add `runtimes::find(flavour, hints)` returning the path, where it came from and a build id (the file's SHA-256), and `BuildRequest.allow_runtime_build`; the CLI sets it to `true`, so `build.sh` still runs as today. Make `li-studio`'s media planner and real render call `runtimes::find` instead of their own discovery; change nothing else in those files.
> 5. Add `target_catalogue()` and `outputs_for(target)` as data, make `build_one`'s "not available yet" and the output checks read them, and give `Diagnostic` an optional structured location.
> 6. Add `JobTable` (ids, a worker thread per job, state, progress, cancel, the last 200 log lines, results kept until read twice or dropped).
> 7. Docs in the same change: SPEC §12 (`--json`, where the build code lives) and D156 to D159 from section 10 in `docs/decisions.md` (the next free numbers if `main` has moved on).
>
> **Must not touch.** `apps/studio/src`, `li-model`, `li-engine`, `li-package` beyond calling it, `li-retro-build`, `li-media`, the runtimes. If you need one, stop and report why.
>
> **Check before you commit.** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo nextest run -p li-build -p li-cli -p li-studio --locked` under `ulimit -v` and `timeout`, `(cd apps/studio/src-tauri && cargo check && cargo clippy -- -D warnings)`, the same for `apps/runner/src-tauri`, `bash scripts/check-headers.sh`, markdownlint in Docker on the docs you changed, then `make validate`. Commit both Tauri shells' `Cargo.lock` if they change. Report the commands and results exactly.
>
> **Git.** Stage explicit paths, never `git add -A`. Two commits: `test(cli): a golden of liminst build on every example target`, then `refactor(build): move liminst build into li-build, with progress, cancel and runtime discovery`. Bodies in markdown with bold labels, hard-wrapped at about 72, written to a file and committed with `git commit -F`, ending with your model's `Co-Authored-By` trailer. Push the branch, open a PR labelled `chore` and `studio` at open, in the house format. Do not merge.
>
> **Evidence.** `liminst build --json` for Lt. Fizz's `dos-x86` and `windows-x86` in `~/Documents/Liminal HQ/Liminal Installer/studio-authoring/WP-STU-19/notes.md`.
>
> **Report.** The PR URL, the tests run, anything in the plan you changed and why, and any `OWNER DECISION: question | default taken | where to swap` lines.

### Brief: WP-STU-20

> Sonnet builder, Liminal Installer. Worktree `~/source/worktrees/liminal-installer/studio-components-backend`, branch `feat/studio-components-backend` from `origin/main` after WP-STU-19, WP-STU-9 and WP-STU-13 merged. Specification: `docs/plans/studio-authoring.md` sections 4, 5, 6, 9 and 13 (WP-STU-20). Add `DocKey::Components` and `DocKey::Targets`, `components_edit.rs` and `targets_edit.rs` with `toml_edit` (as `tauri.rs` and `li-media` edit), `sources.rs` over the engine's `expand_sources` (remove `Project::expand_source`), `staging.rs` on `li-build`'s `JobTable` with origins in the shell's settings, `list_placeholders` and `list_shortcut_places`, `ProblemAt` on `Problem`, and the unified `check_project` (D161). Register the Tauri commands and MCP tools of Table 4 except builds in your own blocks. List the problems over every example before and after the unification in the PR. Paste SPEC §3, §4, §13 and D160 to D163. Do not touch screens, `li-model`, `li-engine` or `realrender.rs`. Run `cargo nextest run -p li-studio --locked`, bindings drift and `make validate`. Commit `feat(studio): edit components and targets, and stage the product's files`; PR labelled `enhancement`, `studio`; do not merge. Report as usual.

### Brief: WP-STU-21

> Sonnet builder, Liminal Installer. Worktree `.../studio-build-jobs`, branch `feat/studio-build-jobs` after WP-STU-19 merged. Specification: sections 7.1, 7.2 and 13 (WP-STU-21). Add `li-studio/src/build_jobs.rs` over `li-build`: `build_target` (the gate, the version prompt, `allow_runtime_build = false`, runtime paths from Preferences), `build_status`, `build_cancel`, `list_builds`, Build all; causes mapped to locations; a `studio://job` event from the shell; Preferences entries for the three runtimes and the web runner in both `settings.rs` and `settings.ts`. Register commands and MCP tools in your own blocks. Prove a Studio build of Lt. Fizz `dos-x86` with stand-in runtimes is byte-equal to the CLI's. Do not touch screens, `checks.rs` or `project.rs`. Commit `feat(studio): build a target as a cancellable job`; PR labelled `enhancement`, `studio`; do not merge. Report as usual.

### Brief: WP-STU-22

> Sonnet builder, Studio UI. Worktree `.../studio-components-screen`, branch `feat/studio-components-screen` after WP-STU-20 merged. Specification: sections 4, 6.4 and 13 (WP-STU-22). Add the Components screen (`/components`, `Ctrl+9`, one menu entry, one icon) with the list and the editor, live matches, the Install to combo box from `list_placeholders`, shortcuts, file types, URL schemes, `PATH`, What lands where, rename and remove child windows, generated components read-only, Staged files with asset-protocol thumbnails, and `src/staging/{StagePicker,DropZone}.tsx` for WP-STU-24 to reuse. Every string through `t()`; no list or rule in the TypeScript. The browser demo answers from fixtures. Do not touch `ProjectScreen.tsx` or the backend. Run the UI checks under `ulimit -v` and `timeout`. Commit `feat(studio): a Components screen`; PR labelled `enhancement`, `studio`; do not merge. Evidence in three locales from the real window where the Tauri MCP server connects. Report as usual.

### Brief: WP-STU-23

> Sonnet builder, Studio UI. Worktree `.../studio-targets-build`, branch `feat/studio-targets-build` after WP-STU-20 and WP-STU-21 merged. Specification: sections 5, 7.2 and 13 (WP-STU-23). Make the Overview's Targets table the target editor (catalogue-driven selects, components checklist, add, rename, remove, reorder, per-target summary), add Build per row and Build all, the Build panel (phases, progress, throttled `aria-live` log, cancel, result rows with size, SHA-256 copy and Reveal, causes linking to rows, the version prompt, "Real render of the first page" for retro targets) and a Jobs indicator in the status bar. Do not touch the Components screen, the router or the backend. Commit `feat(studio): edit targets and build them from the Overview`; PR labelled `enhancement`, `studio`; do not merge. Report as usual.

### Brief: WP-STU-24

> Sonnet builder, Studio UI. Worktree `.../studio-guided-staging`, branch `feat/studio-guided-staging` after WP-STU-20 merged; rebase and merge after WP-STU-22 and WP-STU-23. Specification: section 6.3 and 13 (WP-STU-24). Add `GuidedStaging.tsx` on the Overview from `list_unstaged`, reusing `src/staging/`, with multi-file drops matched by name, "All files are in" with Build and Dry run, and the git-ignore note; add the one placement line in `ProjectScreen.tsx`. Write the UI test that takes a new Windows wizard project from two errors to none. Commit `feat(studio): point a new project at its files`; PR labelled `enhancement`, `studio`; do not merge. Evidence from the real window. Report as usual.

### Brief: WP-STU-25

> Sonnet builder, Studio. Worktree `.../studio-polish`, branch `fix/studio-polish` after WP-STU-13 merged. Specification: section 8 and 13 (WP-STU-25), and the owner's findings in `~/Documents/Liminal HQ/Liminal Installer/studio-polish/play-2026-12-18/findings.md` (items 3, 7, 8, 9, 10). Make Create open the Overview; add `MediaPlan.fit` in `li-media` and draw it, removing `fitOf`; add `MessageText` and use it for checks, media warnings and toasts, and take backticks out of the catalogue; replace the Neutral-only help line; make thumbnails and the form preview scale to fit. Do not touch Flow, Layouts, `PreviewScreen.tsx` or `packages/renderer`. Run `cargo nextest run -p li-media -p li-studio`, bindings drift and the UI checks. Commit `fix(studio): land on the Overview, say why a medium cannot be planned, and draw messages and previews properly`; PR labelled `bug`, `studio`; do not merge. Before and after pictures in the real window. Report as usual.

### Brief: WP-STU-26

> Sonnet builder, Studio. Worktree `.../studio-media-build`, branch `feat/studio-media-build` after WP-INS-7, WP-STU-21 and WP-STU-23 merged. Specification: section 7.3 and 13 (WP-STU-26), and `docs/plans/studio-media-screen-plan.md` section 3. Add `build_media` and `get_media_build` over `li_media::build` in `build_jobs.rs`, and a Build card on the Media detail reusing the Build panel. Prove the image is byte-equal to `liminst build --media`. Commit `feat(studio): build a medium from the Studio`; PR labelled `enhancement`, `studio`; do not merge. Report as usual.

### Brief: WP-STU-27

> Sonnet builder, Studio. Worktree `.../studio-live-dry-run`, branch `feat/studio-live-dry-run` after WP-STU-16 merged. Specification: section 8 (finding 12) and 13 (WP-STU-27). Make the backend keep the chosen preview target and rerun the preview after each change, coalescing bursts, and make the Dry run screen show the latest without a click (toolbar only; the stage area is WP-STU-16's). Measure a rerun on Lt. Fizz's install flow and record it in the PR. Commit `feat(studio): the dry run follows edits`; PR labelled `enhancement`, `studio`; do not merge. Report as usual.
