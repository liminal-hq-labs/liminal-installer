# Plan: the Studio editor — templates, direct editing and seeing what you make

The owner's goal is a Studio in which a person whips up a new installer from a template, or customizes an existing one, by hand and by sight, and sees at every step what they are making: the pages as each runtime will draw them, the walk through the flow, what lands where on each disk and in the install folders, and how big it all is. This plan covers templates (project, flow page and theme), the flow editor, the interactive layout editor, the theme editor, compiled-look fidelity, and a "see what you are making" pass over every screen, as one product with a build order.

It builds on four packages in flight and does not redo them: **WP-STU-1** (quick actions in the title bar, pull request 79), **WP-STU-2** (the Layouts screen in flow order, clearer groups and a bind picker over a backend `list_binds`), **WP-STU-3** (the Windows 3.1 look and renderer badges) and **WP-STU-4** (the Media screen wired to the real planner).

**Markers.** [V] checked in the code or files at the path given, on `origin/main` at `f454968` (2026-12-18), or in the in-flight worktrees under `~/source/worktrees/liminal-installer/` (`studio-layouts-binds`, `studio-win31-look`, `studio-quick-actions`) where said; [E] an estimate, not measured; [U] not checked, and the implementer must check it. Nothing was built or run for this plan, and no emulator was started.

## Table of contents

- [1. Bottom line](#1-bottom-line)
- [2. What exists today](#2-what-exists-today)
- [3. Templates](#3-templates)
- [4. Editing flows](#4-editing-flows)
- [5. The interactive layout editor](#5-the-interactive-layout-editor)
- [6. Themes](#6-themes)
- [7. Compiled-look fidelity](#7-compiled-look-fidelity)
- [8. See what you are making, screen by screen](#8-see-what-you-are-making-screen-by-screen)
- [9. Wire types, commands and MCP tools](#9-wire-types-commands-and-mcp-tools)
- [10. Decisions reserved](#10-decisions-reserved)
- [11. Decisions for the owner](#11-decisions-for-the-owner)
- [12. Risks](#12-risks)
- [13. Work packages](#13-work-packages)
- [14. Sonnet briefs](#14-sonnet-briefs)

## 1. Bottom line

- **Templates are folders.** A template is a folder with a `template.toml` (kind, id, name, version, parameters) and the files it writes, with `{{param}}` filled in text files only. Three kinds: a **project** template (a whole `installer/`), a **page** template (a flow step and the layouts it needs, inserted into an existing flow) and a **theme** template (a `themes/<id>/` folder). They live in the repository's `templates/` folder, are embedded in `li-studio`, and are applied by one Rust function that `liminst init --template`, the New project window and the MCP server all call. `liminst init` with no template keeps writing exactly what it writes today, because the hard-coded scaffold becomes the `neutral` template.
- **A starter set of five project templates**: neutral, Windows-style wizard, DOS, a game and a Tauri app wrap, each derived from an example and kept honest by a test that instantiates it, checks it, previews every target and compiles every retro target.
- **Flows** keep the existing graph and gain an ordered list view, "Add page from template", per-step live problems from the engine (not the TypeScript mirror), a condition box that checks as it is typed, and a walk-through that applies conditions to a chosen scenario and highlights the path.
- **Layouts** become directly editable: drag to reorder and to move between containers, in the tree and in the preview; an insert palette; a typed inspector driven by a node schema generated from Rust, with pickers for binds (WP-STU-2's `list_binds`), art, colours and assets; full keyboard access; every gesture one undo entry in the existing history.
- **Themes** get an eighth screen with New theme (from a theme template), a form over `theme.toml`, an asset list, and a side-image preview at the Win32 wizard's exact geometry.
- **Compiled look: a hybrid in three tiers, recommended.** (1) The HTML looks stay the instant live preview, each with a fidelity badge. (2) A **compiled content** check, under a second and with no emulator, compiles the step for a retro target and runs it through the real `li-retro` flow and the host `ScriptGui`, which lists exactly what the runtime will put on the page (text, controls, enabled buttons), and flags what the HTML look shows that the runtime will not. (3) **Real render** on demand runs the real `SETUP.EXE` headlessly (Win32 in Wine under Xvfb with its existing `/SHOT`, Windows 3.1 in Wine with an X capture, DOS in DOSBox with its `DUMP.TXT`) and shows the picture beside the HTML look, cached by content hash. `web` and `canvas` already draw with the same `packages/renderer` the web runner uses, and `tui` already has the real terminal.
- **See what you are making** on every screen: a card per target on the Overview, a filmstrip and walk-through on Flow, compiled checks and real render on Layouts, the page a hook serves on Scripts, a "What lands where" install tree with sizes (from the engine plan for modern targets and from the real `li-retro` install on the host for retro targets) on Dry run, what a Tauri setting produces on Tauri, and cross-links between the install tree and WP-STU-4's disk maps.
- **Fourteen packages, WP-STU-5 to WP-STU-18**, in six waves of at most three builders; decisions **D138 to D150**; fourteen owner questions, each with a default so no builder waits.

## 2. What exists today

### 2.1 Studio screens

- **Flow [V].** `apps/studio/src/screens/FlowScreen.tsx` draws the flow as an SVG graph (`Graph`, lines 30 to 143) laid out by `layoutGraph` in `src/lib/flowEdit.ts` (line 183), with labelled branch edges, a "conditional" tag for a step with `when`, flows as tabs with an error badge (385 to 404), one "+ type" button per step type inserting after the selection (372 to 411), "Connect to" then click (37 to 46), and a step editor (208 to 357: id, type, layout, `when`, `on_enter`, `next` or "otherwise go to", branch rows, remove). There is no reorder. Problems come from the backend's `view.errors`, falling back to `validateFlow` (`flowEdit.ts` line 123), a TypeScript mirror of `Flow::validate` (`crates/li-model/src/flow.rs` line 98) that also checks reachability of a finish step.
- **Layouts [V].** `LayoutsScreen.tsx` (665 lines) has a `role="tree"` list from `screenRows` (94 to 130) with click and Enter but no arrow keys; the palette is a grouped `<select>` over `PALETTE` (`src/lib/palette.ts`) with a page or stage choice (131 to 190); move up and down buttons (`moveNode`, 191 to 218); remove (219 to 231); an inspector (237 to 437) with the stage notice, "Edit for" renderer and override, kind, a plain text `bind` box, a typed form for meters, and generic key and value text rows parsed by `parsePropValue`. Click-to-select works through `interact: { mode: 'edit' }` (644 to 656) and `data-node-path` in `packages/renderer/src/PreviewTree.tsx` (line 53, click at 1085 and 1123). There is no drag and drop anywhere. Every edit is `studio.saveLayout(next, label)` → `api.setLayout` (`src/stores/studio.ts` 582 to 588), one history entry.
- **Dry run [V].** `PreviewScreen.tsx` lists the steps with skipped ones counted, draws each step in its look (`RunStage` with the playback bar) or the real terminal, lists the plan's operations with a summary line, and the problems.
- **Overview, Scripts, Tauri, Media [V].** Overview lists targets, components, themes, flows and checks. Scripts is the CodeMirror editor and the test console. Tauri imports `tauri.conf.json` and shows drift and settings. Media lists media, the capacity meter and the disk map, over demo data only: the desktop `noMedia` throws `media.unavailable` (`src/lib/api.ts` 76 to 92).
- **New project [V].** `NewProjectBody` (`src/chrome/DialogPages.tsx` 170 to 270) asks for name, id (derived), publisher and folder, and calls `new_project`. There is no template or theme choice.
- **Looks [V].** `lookFor` (`packages/renderer/src/model.ts` line 36) maps `tui` and `tui-retro` to `dos`, `win32-classic` and `win16` to `win95`, and `canvas` and `web` to `afterglow`, `neutral` or `win11` by theme. WP-STU-3 adds `win31` for `win16` and renderer badges for `web` and `canvas` (D136 in its worktree) [V, in flight].
- **Binds [V].** No `list_binds` on `main`; WP-STU-2 adds `Studio::list_binds(kind) -> Vec<BindSuggestion>` and `list_layouts(flow)` in `crates/li-studio/src/studio.rs` and a new `layouts.rs` [V, in flight, worktree `studio-layouts-binds`].

### 2.2 Backend

- **Scaffold [V].** `crates/li-studio/src/scaffold.rs` is shared by `liminst init` (`crates/li-cli/src/scaffold.rs` re-exports it) and New project. `InitOptions` is `id`, `name`, `publisher`, `force` (line 23); `files()` (line 58) hard-codes `installer.toml` (one `linux-x86_64` `tui` target), `components.toml`, `flows/install.flow.json` (welcome, location, copy, done) and `themes/neutral/` with four layouts.
- **CLI [V].** `crates/li-cli/src/cli.rs` lines 44 to 68: `init`, `check`, `preview` (`--show all|plan|screens`), `build`, `keygen`, `feed add`, `theme pack` (a reproducible `.litheme` archive, `theme_pack.rs`), `studio`, `lpk`, `import tauri`.
- **Preview [V].** `Preview` (`crates/li-studio/src/backend.rs` line 113) carries `target`, `renderer`, `theme`, `product`, `vars`, the whole `plan: Plan`, `problems` and `steps`; `PreviewStep` (line 77) carries `id`, `kind`, `layout`, `skipped`, a `tui` text `screenshot`, `layout_tree` and `state`. No sizes: the CLI's `install.size` sample is the literal "48 MB" (`crates/li-cli/src/preview.rs` line 89). `StudioBackend` has `check`, `run_preview`, `test_script` and `tui_page`.
- **Plan [V].** `Operation` (`crates/li-model/src/plan.rs` lines 17 to 145): `mkdir`, `copy {from, to, sha256}`, `write_file`, `write_ini`, `write_json`, `shortcut {name, target, place, args}`, `file_type`, `url_scheme`, `registry.set`, `path.add`, `service.install`, `os.register`, `prereq.webview2`, `tauri.wrap`, `uninstall.pre`, `receipt.write`. No operation carries a size, and nothing lists the install folder as a tree.
- **History [V].** `Studio::apply` (`studio.rs` 272 to 300) records an `Entry { label, source, key: DocKey, before, after }` (`history.rs` line 21), one whole document per entry. `DocKey` (`project.rs` line 19) is `Flow`, `Layout`, `Script` or `Tauri` (which already groups three files as one document). There is no theme, asset or multi-document entry.
- **Media [V].** `crates/li-media` holds types, validation and warnings only; `lib.rs` lines 10 and 11 say the planner comes later. `VolumePlan` carries capacity, used, free and `root: Vec<DiskEntry>`; `DiskEntry` carries `name`, `role`, `raw`, `on_disk`, `targets`, `component`, pack entries and `children`. WP-STU-4 wires the planner to the desktop; exactly which functions it delivers is [U] until it merges.
- **Retro host run [V].** `li_retro::gui::Gui` (`crates/li-retro/src/gui.rs` line 181) is the page, working and message seam. `ScriptGui` (`sim.rs` line 395) implements it on the host and records each page's step, title, widget text, `describe()`, step n of m and button state; `HostPlatform::tree()` (line 188) lists every file below a host root with its length after a simulated install. `crates/li-retro-build/tests/win32.rs` already runs compiled projects this way, and `tests/golden/win32/lt-fizz.pages.txt` is the text form (`== step | Title`, `button: Next [disabled]`, `check:` items, `field:` values).
- **Real runtimes headless [V].** `win32/tools/wine-e2e.sh` runs `SETUP.EXE /PLAY /DUMP` under `xvfb-run` and, with `--shots DIR`, `/SHOT` saves each page's client area as a 24-bit BMP (`win32/setup/src/main.rs` 92 to 95, `gui.rs` line 1166). `retro/win16/tools/e2e-wine.sh` runs `/PLAY /DUMP` under Wine and takes no pictures; `e2e-w31.sh` captures with `import -window` on real Windows 3.11 in DOSBox-X (needs `W31_TREE`). `dos/tools/e2e.sh` runs headless DOSBox with typed keys and compares the runtime's `DUMP.TXT` frames with `golden/*.txt`. `scripts/win95/run-win95.sh` takes a PNG every 5 seconds from DOSBox-X on Xvfb.
- **Web runner [V].** `apps/runner/src/app/App.tsx` draws pages with `PreviewTree` from `packages/renderer`, the component the Studio's `RunStage` uses, so a `web` page in the Studio is drawn by the runner's own code. The runner has no single-step entry point.
- **Themes [V].** `ThemeFile { theme, pages, audio, win32 }` (`crates/li-model/src/theme.rs` 12 to 32). Every example uses `[theme]` only, plus `[pages]` and `[audio]` in `fizz-win95`; no example or Quill theme sets `side_image` yet. There is no New theme code anywhere.
- **Examples [V].** `lt-fizz` (DOS, Windows 3.1, Windows 95, web, `tui`; three Fizz themes), `neutral` (canvas, `tui`, Win32 with `installshield-classic`), `planboard` (every renderer, `afterglow`), `startup-helper` (canvas and Win32, a Startup helper), `tauri-notes` (canvas on three systems, `tauri.json`), each with five flows. Quill's `installer/` has DOS, Windows 3.1 and Windows 95 targets, `quill-dos` and `quill-classic` themes, install and uninstall flows and a `budgets.toml`. `crates/li-examples-test` tests the examples.

## 3. Templates

### 3.1 What a template is

A template is a folder:

```text
templates/
	project/<id>/
		template.toml
		preview.json            optional: which flow step and target the gallery thumbnail draws
		files/                  copied below installer/, with {{param}} filled in text files
	page/<id>/
		template.toml
		step.json               the step to insert, ids relative
		layouts/<id>.layout.json  one per layout the step needs; `@renderer` overrides as usual
		themes/<family>/<id>.layout.json  optional: a theme family's own version
	theme/<id>/
		template.toml
		files/                  copied to themes/<theme id>/
```

```toml
[template]
format      = 1                     # the template file format; a newer one is refused
kind        = "project"             # project | page | theme
id          = "windows-wizard"
version     = 1                     # the template's own revision, shown in the gallery
name        = "Windows-style wizard"
description = "A classic setup wizard for Windows 95 and later, with a side picture"
renderers   = ["win32-classic", "win16"]   # what it is made for, for the gallery filter

[[param]]
id      = "product.name"
label   = "Product name"
kind    = "text"                    # text | id | choice | bool | path
default = "My App"

[[param]]
id      = "targets"
kind    = "choice"
multi   = true
choices = ["windows-x86", "win16-x86", "dos-x86", "linux-x86_64"]
default = ["windows-x86"]
```

- **Parameters.** `text`, `id` (reverse-DNS, checked as `scaffold::validate` does today), `choice` (one or many), `bool` and `path` (a file picked by the person, such as `tauri.conf.json`). The project template's fixed parameters are `product.id`, `product.name` and `product.publisher`, so New project's three boxes keep working for every template. Derived values are given as `{{product.slug}}`, `{{year}}` and the like.
- **Filling.** `{{name}}` in a text file (`.toml`, `.json`, `.lua`, `.txt`, `.md`) is replaced; binary files (bitmaps, `.mod`) are copied byte for byte. A `choice` with `multi` may switch whole blocks: a file whose first line is `# template: when targets has "dos-x86"` is written only then, and a TOML `[[target]]` block is kept or dropped by a `# template: when …` comment above it. That is the only logic; templates are not a programming language (owner decision 2).
- **Applying.** `li_template::plan(template, params, dest) -> Vec<TemplateWrite>` lists every file and its text without touching the disk, so the Studio can show what will be written and a test can compare it; `apply` writes it. A project template refuses a folder that already holds `installer.toml` (as `init` does today) unless `force`. A page template is applied by `li-studio` to an open project: it inserts the step after the chosen one (rewiring `next` as `flowEdit.addStep` does), renames ids that clash (`licence` becomes `licence-2`, and the layout follows), and writes the layouts to the project's `layouts/` or the theme's folder, as one history entry (D141). A theme template writes `themes/<id>/` and, when asked, sets the target's or the project's `theme`.
- **Versioning.** `format` is the file format (1); a Studio refuses a newer one with a message. `version` is the template's revision. A project made from a template gets one comment line at the top of `installer.toml`: `# Made from the Studio template windows-wizard, version 1.` Nothing reads it; there is no "upgrade the template" path, because a project is the person's own from its first save (owner decision 3).
- **Where they live.** `templates/` at the repository root, embedded in `li-template` at build time (`include_dir`, or a `build.rs` that writes a table [U: pick the one with no new heavy dependency]). A second, optional source is a folder of the person's own (`templates/` under the app's data directory), listed after the bundled ones; "Save as template" is out of scope for this plan (owner decision 1).
- **Examples to templates.** The examples stay the showcase and the end-to-end fixtures. Each starter template is a copy of an example's files with the product parameterized and the art reduced to what the template needs, kept honest by a test (`crates/li-examples-test/tests/templates.rs`): instantiate every project template with its defaults and with every target choice into a temporary folder, run `check` (no errors), run the preview for every target, and compile every retro target with `li-retro-build`. A generator from examples was considered and not taken: the examples carry product-specific art, music and text that a template must not (D140).

### 3.2 The starter set

| Template | From | Targets (default first) | Themes | Flows | Notes |
|---|---|---|---|---|---|
| `neutral` | `li-studio` scaffold, `examples/neutral` | `linux-x86_64` `tui`; optional `canvas` on Linux and Windows | `neutral` | install, uninstall | Exactly today's `liminst init` output with defaults (a golden test) |
| `windows-wizard` | `examples/startup-helper`, `installshield-classic` | `windows-x86` `win32-classic`; optional `win16-x86` | `classic-wizard` (from `installshield-classic`, with a placeholder `side.bmp`) | install, modify, uninstall | The template that shows the side picture; product name drawn into the placeholder art is a parameter of the bitmap's caption only if cheap [U], else a plain gradient |
| `dos` | `examples/lt-fizz` `fizz-dos`, Quill `quill-dos` | `dos-x86` `tui-retro`; optional `win16-x86`, `windows-x86` | `dos-blue` | install, uninstall | Built-ins only (`check-disk-space`), no scripts (SPEC §5) |
| `game` | `examples/lt-fizz` | `dos-x86`, `win16-x86`, `windows-x86`; optional `web` | `dos-blue`, `classic-wizard`, `modern` | install (with the sound-card page on DOS and Windows 3.1), launch, uninstall | A retro game box by default (owner decision 4); the `detect-sound` built-in and a music asset slot left empty |
| `tauri-app` | `examples/tauri-notes` | `canvas` on Linux, macOS and Windows | `neutral` | install, update, launch, uninstall | A `path` parameter for `tauri.conf.json`; when given, `import_tauri` runs after creation (owner decision 5) |

Table 1. Starter project templates.

**Page templates** (the "Add page" set): welcome, licence, folder, components (checklist of `components`), ready (summary), copying (commit, meters), done (with a launch option), readme (scrolling text from a file), sound card (DOS and Windows 3.1 only, with `detect-sound`), update offer, and confirm uninstall. Each carries a base layout and, where the looks differ, a version for each theme family (`dos`, `classic`, `modern`), so "Add licence page" in a DOS project gets the DOS layout. The examples already hold all of these layouts [V: `examples/neutral/installer/layouts/` has nine of them].

**Theme templates**: `neutral`, `classic-wizard` (Windows 95, side image slot), `win31` (pairs with WP-STU-3's look), `dos-blue` (VGA text) and `modern` (the shared Afterglow, Neutral and Windows 11 token set, with a `style` choice).

### 3.3 Where templates are offered

- **New project window.** A gallery of the project templates (a card each: a thumbnail of the template's welcome page drawn live by `PreviewTree` in its look, never a stored picture, the name, the renderers as badges and the description), then the parameters as a form built from `[[param]]`, then a "Files to be written" list from `plan`. Create runs `apply` and opens the project, as `created:<folder>` does today.
- **`liminst init`.** `--template <id>` (default `neutral`), `--param key=value` (repeatable), `--list-templates`, and `--dry-run` printing the file list. `liminst template list|show <id>` for the three kinds.
- **Flow screen.** "Add page" opens the page templates filtered to what suits the flow's targets, inserting after the selected step.
- **Themes screen.** "New theme" opens the theme templates.
- **MCP.** `list_templates(kind)`, `apply_template(kind, id, params, at)` and `new_theme(template, id, params)`, each one undo entry.

## 4. Editing flows

- **Two views of one flow.** The graph stays (it shows branches best). An ordered **Steps list** beside it, toggled with the graph and remembered in settings (default graph, owner decision 7), lists steps in walk order from `start` (unreachable steps last, marked), each row with its type icon, id, layout, `when` as a chip, its branches indented below it, and its problems. Drag a row, or Alt+Up and Alt+Down, to reorder a linear run: the move rewires the `next` links of the run it leaves and the run it joins, and is refused with a message across a branch or the commit step's position rules (D142).
- **Add a page from a template.** As in section 3.3. "Add step" by type stays for `action`, `branch` and `finish`.
- **Conditions.** `when`, branch `when` and a button's `enabled_when` get a condition box: as the person types, the backend's new `check_condition(text, flow)` parses it with the engine's own `cond` parser and returns the error span, and completion offers `target.*` fields, component ids, `state.*` names known from the flow's layouts' binds (WP-STU-2's `list_binds`) and `system.*`. A condition that names an unknown component is a warning, as `check` reports it.
- **Live validation from the engine.** The flow view returns per-step problems: `Flow::validate`, plus the engine's checks (condition syntax, components named in conditions, hooks, built-ins, `script-on-retro` for a retro target) with the step id each concerns. The TypeScript `validateFlow` stays for the browser demo only. Each change already saves through `setFlow`, so the problems follow every edit; a step with an error shows a red edge on its node and row, and a problem row selects its step.
- **A filmstrip.** Under the graph, a row of thumbnails of each page step's screen for the chosen target (the same `PreviewTree` drawing, small), so a person sees the sequence of pages as they edit it; clicking one opens it in Layouts.
- **Walk-through.** Section 8.2.

## 5. The interactive layout editor

### 5.1 A node schema from Rust

One table of node kinds and the properties each reads, with each property's type (`text`, `number`, `bool`, `enum` with values, `art`, `colour`, `bind`, `items`, `condition`, `asset`, `placeholder-text`), which renderers read it, which children a container accepts, and the one-line help, lives in `li-model` (`node_schema.rs`) as data, derives `ts_rs::TS` and is generated into `packages/protocol`. SPEC §6 Tables 2 and 3 are its source; a test fails if a property named in SPEC's tables is missing from the schema [U: a doc test that greps SPEC is cheap; a hand list is the fallback]. The inspector, the palette, drop rules and a new `check` warning (`unknown-property`, for a typo such as `lable`) read it (D143).

### 5.2 Selecting

- Click in the preview selects (exists). Add: Alt+click selects the parent; a breadcrumb of the path above the inspector; the tree scrolls to and opens the selection; hover in the tree outlines the node in the preview and the reverse (exists for the preview).
- The tree becomes a real ARIA tree: Up and Down, Right and Left to open and close or go to the parent, Home and End, one row in the tab order, type-ahead by node label.

### 5.3 Moving and inserting

- **Drag.** Rows in the tree and nodes in the preview drag with the pointer. A drop indicator shows before, after or inside; only containers whose schema accepts the kind take a drop, and a stage node dragged into a page asks whether to copy it into the page (the existing detach rule). Each drop is one `saveLayout` with a label such as "Move button 'Next' into footer", so Undo reverses it.
- **Keyboard equivalents** (every drag has one, D144): Alt+Up and Alt+Down move among siblings; Alt+Right moves into the previous sibling container (indent); Alt+Left moves out to the parent (outdent); Ctrl+X, Ctrl+C and Ctrl+V cut, copy and paste nodes as JSON on the clipboard; Ctrl+D duplicates; Delete removes; Escape selects the parent.
- **Insert palette.** The grouped `<select>` becomes a panel: search box, groups and presets from `palette.ts` with their hints, each with a small live drawing in the current look. Insert puts the item inside the selected container or after the selected leaf; dragging an item from the panel to the preview or the tree inserts it there. `/` focuses the search.
- **The edit layer is separate.** Drag, drop indicators and outlines live in a new `packages/renderer/src/editLayer.tsx` used only when `interact.mode === 'edit'`, so the runner's run mode carries no editor code and `PreviewTree.tsx` gains only the hooks (`data-node-path` exists; add `data-accepts`).

### 5.4 The inspector and pickers

Fields are typed from the schema, grouped (content, layout, behaviour, per-renderer), with the property's help as the field's description:

- **Bind picker.** WP-STU-2's `list_binds(kind)` gives the suggestions; this plan adds only the typed field around it and the new-field case ("bind to a new state field" names it and adds nothing else).
- **Art.** A picker over the theme's and project's assets (bitmaps and SVG), the inline `art` presets the palette already has, and "Edit pixels", a small grid editor for pixel `art` `{width, height, scale, rects}` that writes rects (stretch; owner decision 12 keeps it out of the first cut).
- **Colours.** Swatches of the look's palette, a hex box and a contrast note against the panel colour. On a DOS look, a colour snaps to the nearest of the 16 VGA colours with a note saying so, because the DOS artboard does exactly that (SPEC §6).
- **Fonts.** No node or theme property names a font today [V: SPEC §6 Tables 2 and 3]. The picker is not built until one exists (owner decision 13).
- **Items.** A small table editor for inline `items` (`id`, `label`, `description`, `required`, `checked`, `badges`), or a choice of a named list (`components`, a state field).
- **Conditions** use the condition box from section 4; **assets** and **source** files a project file picker limited to `installer/`; **placeholders** in text offer `{product.version}` and the others by completion.
- **Per renderer.** "Edit for" and the override switch stay; a field that differs from the base shows a dot and "Reset to base".

### 5.5 Undo

Every gesture is one entry through the existing history, as today. Typing in a text field commits on blur or Enter, so typing a title is one entry, not one per key. A multi-document change (applying a page template, detaching a stage node into a page that then saves both) uses D141's grouped entry.

## 6. Themes

- **An eighth screen, Themes** (View > Themes, `Ctrl+8`, `/themes`; owner decision 6): the project's themes in a list (id, name, renderers, which targets use it, its stage if any), and for the one picked a form over `theme.toml` (`[theme]` id, name, renderers as toggles, fallback; `[pages]` as rows of `layout`, `before`, `skippable`; `[audio] music`; `[win32] side_image`), an asset list (name, kind, size, a thumbnail, used by which layouts or keys; Import, Replace, Remove with the confirmation window), and the theme's layouts as links into Layouts.
- **New theme** from a theme template, with an id, a name and "use for target …" choices; the targets' `theme` keys change in the same grouped entry.
- **Edits keep the file's formatting.** `theme.toml` is edited with `toml_edit`, the way `li-studio/src/tauri.rs` edits `installer.toml`, through a new `DocKey::Theme(id)`. An imported asset is a `DocKey::Asset(path)` whose `Doc` holds bytes, so Undo removes an import; files above 1 MiB are written without an undo entry and the toast says so (D145, owner decision 9).
- **Side image preview.** For a theme with `[win32] side_image`, a panel draws the wizard at its true size: the picture at its own pixels, the 336-pixel page beside it, the button row, "Step N of M" in white over the picture's foot, and a warning when the foot is light (mean luminance of the bottom 24 rows above a threshold [E]), when the picture breaks SPEC §6's limits (8 or 24 bit, bottom-up, at most 320 by 600 and 256 KiB) and `bad-side-image` from the engine's check live. The panel is the HTML `win95` look with the real geometry from D130; Real render (section 7) shows the real thing.

## 7. Compiled-look fidelity

### 7.1 What each renderer really draws, and what the Studio shows

| Renderer | The real installer draws it with | The Studio shows today | Fidelity today |
|---|---|---|---|
| `tui` | `li-render-tui` (ratatui) | The real cells in "Terminal (real)", and the DOS HTML look in Rich | Real (terminal view) |
| `tui-retro` | The DOS runtime (`dos/` over `li-retro`), from layouts flattened to cells by `li-retro-build/src/screens.rs` [V], dumped as `DUMP.TXT` | The DOS HTML look; Terminal (real) is the `tui` renderer, not the DOS runtime | Approximate. The DOS screens are computed on the host at build time, so an exact text render without DOSBox is possible [V, WP-STU-15: the cells of a host run equal the goldens the DOSBox run is checked against] |
| `win16` | The Windows 3.1 runtime's own GDI layout (`retro/win16/src/bin/lisetup/ui.rs`) | The `win95` look; `win31` after WP-STU-3 | Approximate: positions, fonts and dropped nodes are the runtime's |
| `win32-classic` | The Win32 runtime's GDI wizard (`win32/setup/src/gui.rs`), D130 and D131 geometry | The `win95` look | Approximate, the same way |
| `web` | `packages/renderer` in the web runner | The same `PreviewTree` | Same code; differs only by the webview's fonts and size |
| `canvas` | [U: confirm whether `canvas` targets run in the web runner today or have their own drawing] | The modern looks | Same code if the runner draws them |

Table 2. Renderers and fidelity.

### 7.2 The options

| Option | What it is | Cost to build | Speed per step | What it does not verify |
|---|---|---|---|---|
| A. Faithful HTML looks per renderer | Keep refining the looks (WP-STU-3's `win31` is one), checked against the runtimes' screenshots | Low per look, but never finished: every runtime layout change must be mirrored by hand | Instant | Anything the runtime decides: wrapping, truncation, dropped nodes, the D131 relayout, real fonts, the window growing |
| B. Embedded real-runtime render | Compile, run the real `SETUP.EXE` headless to the step, capture: Win32 in Wine with `/SHOT`; Windows 3.1 in Wine with an X capture of its window; DOS in DOSBox with `DUMP.TXT` | Medium: the e2e scripts already do every part; new is a play script that stops at step N, a job runner, a cache and the picture in the UI | 5 to 20 seconds cold, 2 to 5 warm with a kept Wine prefix and Xvfb [E] | Real Windows and real hardware (Wine's GDI and fonts are not Windows 95's; Windows 3.1 under Wine is not 3.1: `e2e-w31.sh` needs a real tree), only the pages `/PLAY` reaches, Linux hosts with Wine and DOSBox only |
| C. Hybrid with fidelity badges | A as the live view, a fast compiled content check, and B on demand, each labelled | A's and B's, plus the content check (small: `ScriptGui` exists) | Instant, under a second, then seconds | As each tier; the badges say which tier is showing |

Table 3. Options for showing the compiled look.

### 7.3 Recommendation: C, the hybrid in three tiers (D146, D147)

1. **Live look (instant).** The HTML look with a badge: "Real" for the terminal view, "Same renderer as the installer" for `web` (and `canvas` if confirmed), "Approximate — the Windows 95 setup program lays this out itself" for `win32-classic`, the same for `win16` and DOS. The badge links to tier 2 and 3. WP-STU-3's renderer badges are the place this extends; this plan adds the fidelity words and the link, not a second badge.
2. **Compiled content (milliseconds, measured: 4 ms to compile and 1 to 8 ms to run Lt. Fizz in a debug build; no emulator).** For a retro target, compile the project with `li-retro-build` (the code `liminst build` runs), run the real `li-retro` flow on `HostPlatform` with `ScriptGui` to the step, and show its record: title, every widget's text and kind, check and radio states, field values, which buttons are enabled, "Step n of m". Beside it, a diff against the HTML look: nodes in the layout that the runtime did not draw (an `image` with inline art on Win16, a `custom` node, a `hints` region), text the runtime cut, a page that will trigger the D131 closer rows or the one-time window growth (the geometry decision is in `win32/setup/src/gui.rs`, not `li-retro` [V, WP-STU-15], so the host cannot show it and only the real render does). For DOS, the cells from `screens.rs` drawn with the terminal painter the real terminal view already uses, labelled "Compiled (exact text)": the cells equal the DOS goldens [V, WP-STU-15].
3. **Real render (8 to 13 s with a kept Wine prefix, measured for Lt. Fizz's components page: Windows 95 8.2 s, Windows 3.1 12.7 s, DOS 11.2 s; 15 to 16 s more the first time a prefix is made; on demand).** A "Real render" button runs the real runtime headless for the step and target and shows the picture beside the live look, with a slider or toggle to compare. It is a job (progress, cancel), its result cached under `~/.cache/liminal-installer/realshots/<hash>.png` keyed by the compiled project bytes, the runtime's build id, the step and the page state, so a second look is instant and an edit makes it stale (a "Stale — render again" tag, never a silent old picture). It needs Wine, Xvfb and DOSBox on a Linux host; when any is missing the button says what to install and the Studio keeps working. Runtimes come from the same discovery `li-media` uses for `SETUP.EXE` (WP-STU-4) or the repo's own builds [V, WP-STU-15: `LIMINST_<DOS|WIN16|WIN32>_RUNTIME`, else the checkout's `dos/dist`, `retro/win16/out`, `win32/dist`, as `li-media` does]. Studio unit tests use a fake job runner and fixture pictures; the real run is a manual or `make`-level check, never in the UI test job.

**Why not A alone:** it is the status quo, and every runtime change (D130, D131 in the last two weeks) makes the looks drift silently. **Why not B alone:** seconds per edit is too slow for a live editor and it needs Wine. The hybrid keeps editing instant, catches most surprises in under a second with no tools, and gives the truth on demand.

**What the hybrid still does not verify:** real Windows 95, 98, Me, NT and 3.1 on real hardware or VMs (the owner's real-machine tests and the Windows dev VM stay the final word), screen DPI and font substitution on a person's machine, timing and animation, sound, and pages a `/PLAY` script cannot reach (an error dialog mid-copy). The real render of Windows 3.1 is Wine's, not 3.1's.

## 8. See what you are making, screen by screen

### 8.1 The pass

| Screen | Shows today [V] | Should show | Package |
|---|---|---|---|
| Overview | Targets, components, themes, flows, checks as text | A card per target: a thumbnail of its first page in its look with the fidelity badge, its install size, its media fit pill (from WP-STU-4) and its problem count; components with their size and where they land | WP-STU-18 |
| Flow | Graph, step editor, problems | Steps list, per-step engine problems, a filmstrip of the pages, and the walk-through (8.2) | WP-STU-9, WP-STU-14 |
| Layouts | Tree, text inspector, live look with click-select, real terminal for `tui` | Typed inspector, drag and keys, insert palette, compiled content and real render beside the live look | WP-STU-10, WP-STU-11, WP-STU-12, WP-STU-16 |
| Scripts | Editor and test console | The page the hook serves (the step whose `on_enter` names the script), drawn with the fields `detect` set in the last test run; the operations `on_commit` added, shown as additions in the install tree | WP-STU-18 |
| Dry run | Steps, stage (rich or terminal), operations as a list, problems | "What lands where" (8.3) with sizes, and Real render per step | WP-STU-17, WP-STU-16 |
| Tauri | Import, drift, settings | What the settings produce: the shortcuts, file types, URL schemes, WebView2 step and update feed as install-tree rows, and the first page in its look | WP-STU-18 |
| Media | List, capacity, disk map (demo data; real after WP-STU-4) | Each disk-map file links to its component and its install path, and each install-tree file says which medium and disk it ships on | WP-STU-4 (in flight), WP-STU-17 |
| Themes (new) | — | Section 6, with the side-image window at true size and real render | WP-STU-13 |

Table 4. What each screen shows.

A shared **live view rail** (a right-hand column component, collapsible, the same on every screen) holds the "what you are making" drawing for the screen's selection, so the person learns one place to look (D150).

### 8.2 Previewing the flow: the walk-through

- **A scenario** is a target, the chosen components, the state values that conditions read (for example `state.update.available`, `sound.card`), and the system facts (`system.os_version`, free space, an existing install). The Flow screen's walk-through panel edits one; the defaults are the target's sample, as Dry run uses (D149).
- **The walk** is the Dry run's own walker (`EngineBackend::run_preview` with `cond::eval_bool`, D19), returned per step as `WalkStep { id, taken, skipped_because, branch_taken, screen }`, so the Flow screen and Dry run cannot disagree. New is that the scenario's state and system values are inputs, not only the samples, and that a skipped step says which condition skipped it.
- **What the person sees:** the graph with the taken path drawn bold and numbered, skipped steps faded with their condition as a tooltip and in the list, the branch that was chosen and why, and the filmstrip showing only the pages this scenario shows. "Compare targets" runs the walk for every target and shows a table of steps by target (shown, skipped, missing layout), which makes a DOS-only page obvious.
- **Saving scenarios** is not in the first cut (owner decision 11).

### 8.3 What lands where: the install tree and the disks

**The install tree (new).** For a target and a scenario, a tree of what is on the machine after the install:

- **Roots** by placeholder: `{install}` (with the resolved sample beside it: `C:\Program Files\Quill`, `C:\QUILL`, `~/.local/opt/…`), `{start_menu}` or a Program Manager group on Windows 3.1, `{desktop}`, `{startup}`, `{windows}`, `{system}`, `{user_data}`, `{system_data}`.
- **Files** with size, component (coloured), and, when a medium is chosen, the disk they ship on.
- **Registrations**, a branch of their own: shortcuts (name, target, arguments, place), file types and URL schemes, registry values (`registry.set`), `path.add`, services, `uninstall.pre` programs, INI and JSON writes, and what the uninstall removes (the receipt).
- **Totals**: files, bytes per root and per component, and against the target's free-space sample.
- **Changes**: toggling a component in the panel updates the tree and highlights what came and went; a script's `on_commit` additions are marked.

**Where it comes from (D148):**

- **Modern targets:** the engine's `Plan` from the preview (already computed), unresolved to placeholders (`Resolver::unresolve` exists [V: system-folders plan §2.7]), with sizes from the `copy` sources on disk (the plan has `from`; nothing in `Operation` changes). A source that is not staged (no `dist/` yet) shows "not staged" and counts as unknown in the totals, never an estimate (owner decision 10).
- **Retro targets:** what actually installs is the compiled project, so the tree comes from running the real `li-retro` install of the compiled project on `HostPlatform` in a temporary folder with `with_windows()` [U: the builder from WP-SYS-1], listing `HostPlatform::tree()` and the receipt's records (groups, file types, shortcuts, `O` backups). Where the engine plan has an operation that the retro compile drops (a Startup shortcut on DOS, shortcut arguments on Windows 3.1, `uninstall.pre` on DOS), the row is shown struck through with the check's code (`startup-unsupported`, `shortcut-args-unsupported`, `uninstall-pre-unsupported`). Payload files that are not staged are stood in by empty files and shown as "not staged".
- **CLI:** `liminst preview --show tree` prints the same tree, so agents and scripts see what the screen shows; MCP `get_install_tree`.

**The disks (reuse).** WP-STU-4's planner already gives, per medium, the volumes, each volume's capacity, used and free, and a `DiskEntry` tree with `targets`, `component` and pack entries [V: types in `li-media/src/plan.rs`; the planner itself [U] until WP-STU-4 merges]. New here is only the cross-linking: the install tree's file row names its medium, disk and pack (from `DiskEntry.component` and the pack entries), the disk map's row links back to its install path, and the Overview's target card shows the fit pill. No second planner, no new media type.

## 9. Wire types, commands and MCP tools

All derive `ts_rs::TS` and are generated into `packages/protocol`; failures are `StudioError`.

| Type | Crate | Fields (outline) |
|---|---|---|
| `TemplateInfo`, `TemplateParam`, `TemplateWrite` | `li-template` | kind, id, version, name, description, renderers, params; param id, label, kind, default, choices; path, bytes or text |
| `NodeSchema`, `NodeKindSpec`, `PropSpec` | `li-model` | kinds with props, accepted children, renderers; prop type, enum values, help |
| `FlowProblem`, `ConditionCheck` | `li-studio` | step id, code, severity, message; ok, error span, message |
| `Scenario`, `FlowWalk`, `WalkStep` | `li-studio` | target, components, state, system; steps with taken, skipped_because, branch_taken |
| `InstallTree`, `InstallNode`, `Registration` | `li-studio` | roots; node path, kind, size, component, medium, dropped_by; registration kind and fields |
| `CompiledPage` | `li-studio` | step, title, widgets (kind, text, state), buttons, step n of m, differences from the layout |
| `RealRender`, `RealRenderJob` | `li-studio` | job id, phase, picture path or bytes, cache key, runtime build, stale |
| `ThemeInfo`, `ThemeEdit`, `AssetInfo` | `li-studio` | theme fields, targets using it, stage; patch; asset path, kind, size, users |

Table 5. New wire types.

Tauri commands and MCP tools (SPEC §13 Table 8 gains the tools): `list_templates`, `plan_template`, `apply_template`, `new_theme`, `get_theme`, `update_theme`, `import_asset`, `remove_asset`, `check_condition`, `walk_flow`, `get_install_tree`, `compile_page`, `real_render` (starts a job) and `get_real_render` (asks again, as D85's media builds do). `api_contract.rs` checks the names.

## 10. Decisions reserved

D134 to D137 are taken by the packages in flight. Each package pastes its decision rows; a merge may renumber them.

| Id | Decision | Package |
|---|---|---|
| D138 | Templates are folders with `template.toml`, of three kinds (project, page, theme), with typed parameters and `{{param}}` filled in text files only, plus `# template: when` blocks; bundled in `templates/` and embedded in `li-template`, applied by one function for the CLI, the Studio and MCP; `liminst init` with no template is the `neutral` template, byte for byte | WP-STU-5 |
| D139 | A template has a file `format` (refused when newer) and its own `version`; a project records its template in one comment line and nothing depends on it | WP-STU-5 |
| D140 | Starter templates are kept beside the examples, not generated from them, and a test instantiates, checks, previews and compiles every one | WP-STU-6 |
| D141 | A history entry may hold several documents, so a template, a new theme or a stage detach is one undo | WP-STU-7 |
| D142 | The flow view's problems come from the engine with step ids; the TypeScript mirror is for the browser demo only; reordering in the Steps list rewires linear runs and refuses across branches | WP-STU-9 |
| D143 | One node schema in `li-model`, generated to TypeScript, drives the inspector, palette, drop rules and an `unknown-property` warning | WP-STU-10 |
| D144 | Drag and drop in the tree and the preview, each drop one entry, only into containers the schema accepts, every drag with a keyboard equivalent; the edit layer lives outside the runner's code path | WP-STU-12 |
| D145 | Themes are edited on their own screen through `DocKey::Theme` with format-keeping TOML edits; assets are `DocKey::Asset` with bytes in the history up to 1 MiB | WP-STU-13 |
| D146 | The Studio shows the compiled look in three labelled tiers: live look, compiled content (host `li-retro` run with `ScriptGui`), real render | WP-STU-15, WP-STU-16 |
| D147 | Real render runs the real runtimes headless (Wine and Xvfb, DOSBox) on demand on a Linux host, as a cancellable job, cached by content hash under `~/.cache`, never in the UI test job | WP-STU-15 |
| D148 | The install tree comes from the engine plan for modern targets and from the real `li-retro` install on the host for retro targets, with sizes from staged files and dropped operations shown with their check codes | WP-STU-17 |
| D149 | The flow walk-through uses the Dry run's walker with a scenario (target, components, state, system) as input, and reports why each step was skipped | WP-STU-14 |
| D150 | Every screen has one live view rail for what the person is making | WP-STU-18 |

Table 6. Decisions.

## 11. Decisions for the owner

Each has a default the packages build on; the swap point says where to change it.

| # | Question | Default taken | Where to swap |
|---|---|---|---|
| 1 | Where do templates come from? | Bundled in the binary, plus an optional folder of the person's own under the app's data directory; no "Save as template" yet | `li-template` source list (WP-STU-5); "Save as template" is a later package |
| 2 | How much logic may a template hold? | Parameters, `{{param}}` and `# template: when` blocks only | `li-template` filler (WP-STU-5); a real template language (Tera or MiniJinja) is a dependency swap there |
| 3 | Does a project remember its template? | One comment line in `installer.toml`, read by nothing | `li-template::apply` (WP-STU-5); a `[studio] template` key would need `li-model` |
| 4 | What does "a game" template mean? | A retro game box after Lt. Fizz: DOS, Windows 3.1, Windows 95, sound-card page, launch flow | `templates/project/game` (WP-STU-6); a modern `canvas` game launcher is another template |
| 5 | The Tauri template without a `tauri.conf.json` | Creates the project and leaves the Tauri screen's import pending | `templates/project/tauri-app` and the New project window (WP-STU-6, WP-STU-8) |
| 6 | Themes: a screen of their own or part of Layouts? | An eighth screen, Themes, `Ctrl+8` | `menuModel.ts` and `router.tsx` (WP-STU-13); folding into Layouts is a tab there instead |
| 7 | Flow screen default view | The graph, with the Steps list a toggle remembered in settings | `settings.ts` and `settings.rs` default (WP-STU-9) |
| 8 | Real render: on demand or automatic? | On demand, with an off-by-default "Render again after edits" switch | `RealRender.tsx` (WP-STU-16) |
| 9 | Undo for big assets | Bytes kept in history up to 1 MiB; larger imports are not undoable and say so | `history.rs` cap (WP-STU-13) |
| 10 | Install sizes when payload is not staged | "Not staged", counted as unknown; no estimates and no `budgets.toml` figures | `install_tree.rs` (WP-STU-17); Quill's `budgets.toml` could fill gaps |
| 11 | Save scenarios for the walk-through? | Not saved; held for the session in the preview store | `stores/preview.ts` (WP-STU-14); saving means a project file such as `installer/.studio/scenarios.toml` |
| 12 | A pixel art editor in the inspector | Not in the first cut: pick assets and presets, edit rects as JSON | A later package after WP-STU-11 |
| 13 | A font picker | Not built until a node or theme property names a font; recommend a theme-level font for the modern looks later | SPEC §6 first, then the inspector |
| 14 | Real render on Windows and macOS hosts | Linux only; elsewhere the button explains | `realrender.rs` (WP-STU-15); on Windows the Win32 `SETUP.EXE /SHOT` can run natively later |

Table 7. Owner decisions.

## 12. Risks

- **Hot shared files.** `messages.ts`, `api.ts`, `demoApi.ts`, `src-tauri/src/lib.rs`, `li-studio/src/{studio.rs,mcp.rs}` and `SPEC.md` are touched by nearly every package, including WP-STU-2 to WP-STU-4. Packages that run together only append in their own blocks there, and rebase (never merge `main` in) when another merges. Screen files are owned by one package at a time (section 13).
- **`PreviewTree.tsx` is shared with the runner** (1,236 lines). Drag code inside it could reach the runner. Mitigation: the edit layer is its own file used only in edit mode, and a test fails if the runner's bundle imports it [E: a bundle-content test].
- **`LayoutsScreen.tsx` is 665 lines and three packages want it.** WP-STU-10 splits it into `layouts/{Tree,Inspector,PreviewPane}.tsx` with no behaviour change, after WP-STU-2 merges, so WP-STU-11, WP-STU-12 and WP-STU-16 each own one part.
- **Template rot.** Mitigated by D140's test over every template and target.
- **Real render flakiness and time.** Wine and Xvfb runs have 150 to 240 second timeouts in CI [V: `wine-e2e.sh`]; measured: 8 to 13 s warm and 23 to 29 s with a new prefix. Mitigation: a kept prefix and display per session, a job with cancel, the cache, and tier 2 so most questions never need tier 3.
- **Stopping at step N.** Resolved in WP-STU-15: `/PLAY` stops at a page with `<step> click cancel`, and `/SHOT` has already saved the page by then, so no `/STOPAT` switch was added. Windows 3.1 uses its existing `/PAUSE` and Wine's X capture, so its data segment gains nothing.
- **The schema drifting from SPEC.** A test ties them; SPEC stays the source.
- **History memory.** Grouped entries and asset bytes grow the in-memory history; the existing size limit [V: `history.rs` 55 to 65] counts entries, not bytes. WP-STU-7 makes it count bytes too [E: a 64 MiB cap].
- **The install tree for retro targets** runs real install code on the host in a temporary folder; it must never touch the person's files: the root is a fresh temporary directory and `HostPlatform` refuses paths outside it [U: confirm, else add the guard].
- **WP-STU-4's planner surface** is not known yet; WP-STU-17's cross-links wait for it and use only `DiskEntry`'s documented fields.

## 13. Work packages

Every package: a worktree under `~/source/worktrees/liminal-installer/<topic>`, a topic branch from `origin/main`, one builder, its decision rows and the SPEC, `docs/studio.md` and `docs/decisions.md` text in the same change, `make validate` green, a PR labelled at open and not merged by the builder. Evidence goes to `~/Documents/Liminal HQ/Liminal Installer/studio-editor/WP-STU-<n>/` with a `notes.md` that says what each picture shows and does not verify; UI pictures come from the browser demo with `?chrome` in `en-CA`, `en-XA` and `ar-XB`, or from the Tauri MCP when it connects. UI tests run under `ulimit -v` and `timeout` (memory note of 2026-12-01).

### Build order

| Wave | Packages (at most three builders) | Waits for |
|---|---|---|
| 0 | WP-STU-5 template engine and `liminst init --template` | A free builder slot (WP-STU-1 to WP-STU-4 hold three) |
| 1 | WP-STU-6 starter templates · WP-STU-7 page and theme templates, grouped undo · WP-STU-15 compiled content and real render backend | WP-STU-5 for WP-STU-6 and WP-STU-7; WP-STU-7 also WP-STU-2; WP-STU-15 nothing |
| 2 | WP-STU-8 New project gallery · WP-STU-9 flow editor · WP-STU-10 node schema and Layouts split | WP-STU-6 and WP-STU-7; WP-STU-7; WP-STU-2 |
| 3 | WP-STU-11 typed inspector and pickers · WP-STU-16 fidelity badges and real render UI · WP-STU-14 flow walk-through | WP-STU-10; WP-STU-15, WP-STU-10 and WP-STU-3; WP-STU-9 |
| 4 | WP-STU-12 direct manipulation · WP-STU-13 Themes screen · WP-STU-17 install tree | WP-STU-11 and WP-STU-3; WP-STU-7 and WP-STU-1; WP-STU-4, WP-STU-15 and WP-STU-16 |
| 5 | WP-STU-18 live view rails across screens | WP-STU-14, WP-STU-16, WP-STU-17 |

Table 8. Build order.

No two packages in one wave own the same screen or module: wave 3 splits the Layouts parts (Inspector, PreviewPane) and Flow; wave 4 owns Tree and the edit layer, the new Themes screen, and Dry run.

### WP-STU-5 — Template engine and `liminst init --template`

- **Branch:** `feat/templates-engine`.
- **Finish line:** a new `crates/li-template` (no UI dependency) parses `template.toml`, lists embedded templates, plans and applies a project template; `templates/project/neutral/` holds today's scaffold as files, and `liminst init` with defaults writes byte-identical output (a golden test against the current `scaffold::files`); `liminst init --template <id> --param k=v --dry-run`, `liminst template list|show`; `li-studio::scaffold` and `new_project` call `li-template`; SPEC §2 and §12, D138 and D139.
- **Files owned:** `crates/li-template/**`, `templates/project/neutral/**`, `crates/li-studio/src/scaffold.rs`, `crates/li-studio/Cargo.toml`, `crates/li-cli/src/{cli.rs,scaffold.rs}`, `Cargo.toml` (workspace member), SPEC §2 and §12, `docs/templates.md` (new: the format), `docs/decisions.md`.
- **Must not touch:** the Studio UI, `li-model`, `li-engine`, other `li-studio` modules, the examples.
- **Tests:** `cargo nextest run -p li-template -p li-studio -p li-cli --locked`; parse errors (unknown kind, newer format, a parameter with a bad id), `{{param}}` filling, `# template: when` blocks, binary files copied untouched, refusing an existing project without `force`, the golden.
- **Evidence:** `liminst template list` and `init --dry-run` output in `notes.md`.

### WP-STU-6 — Starter project templates

- **Branch:** `feat/templates-starter`, on WP-STU-5.
- **Finish line:** `templates/project/{windows-wizard,dos,game,tauri-app}` per Table 1 and `templates/theme/{neutral,classic-wizard,win31,dos-blue,modern}`; each project template's `preview.json`; `crates/li-examples-test/tests/templates.rs` instantiates every project template with defaults and with each target choice, runs `check` (no errors), previews every target, and compiles each retro target with `li-retro-build`; `docs/templates.md` lists the set.
- **Files owned:** `templates/project/*` except `neutral`, `templates/theme/**`, `crates/li-examples-test/tests/templates.rs`, `crates/li-examples-test/Cargo.toml`, `docs/templates.md` (the list section).
- **Must not touch:** `examples/`, `crates/li-template/src` (report a bug to WP-STU-5's owner), the Studio.
- **Tests:** the new test file; `make validate`; `make dos` and `make win16` build checks are not needed (host compile only).
- **Evidence:** `liminst preview --show screens` text for each template's first page, and one `win32` `/SHOT` picture per Windows template from `wine-e2e.sh`'s method if cheap, else none, said so.

### WP-STU-7 — Page and theme templates, grouped undo

- **Branch:** `feat/templates-apply`, on WP-STU-5 and after WP-STU-2 merges.
- **Finish line:** `history::Entry` holds one or more document changes (D141) and the size limit counts bytes; `DocKey::Theme(id)`; `Studio::list_templates`, `plan_template`, `apply_template` (page: insert after a step, rename clashing ids, write layouts by theme family) and `new_theme`, each one entry; Tauri commands and MCP tools for them; `templates/page/*` (section 3.2's set, from the examples' layouts).
- **Files owned:** `crates/li-studio/src/{history.rs,templates.rs (new)}`, the `DocKey` enum in `project.rs`, additions to `studio.rs`, `mcp.rs`, `apps/studio/src-tauri/src/lib.rs`, `packages/protocol` (generated), `templates/page/**`, SPEC §13, D141.
- **Must not touch:** screens, `li-template` internals, `li-media`.
- **Tests:** `cargo nextest run -p li-studio --locked`; undo and redo of a page template restores flow and layouts together; id clash renaming; a theme family match; bindings drift.
- **Evidence:** MCP `apply_template` and `history` output in `notes.md`.

### WP-STU-8 — New project gallery

- **Branch:** `feat/studio-new-project-templates`, on WP-STU-6 and WP-STU-7.
- **Finish line:** the New project window shows the template gallery with live thumbnails (`PreviewTree` of `preview.json`'s step), the parameter form from `[[param]]`, the "Files to be written" list from `plan_template`, and creates through `apply_template`; the browser demo answers from an embedded list; the window grows to fit [U: `windows.rs` size].
- **Files owned:** `apps/studio/src/chrome/DialogPages.tsx` (the New project body), `apps/studio/src/templates/**` (new), `src-tauri/src/windows.rs` (size only), `messages.ts`, `demoApi.ts` (templates block), `api.ts` (templates block).
- **Must not touch:** the screens, `packages/renderer`, `packages/chrome`.
- **Tests:** `bun run typecheck && bun run test:js && bun run check:i18n && bun run format:check`; a UI test creating a project from each template against the fake API; keyboard through the gallery (arrow keys, Enter).
- **Evidence:** the gallery, a filled form and the file list in three locales.

### WP-STU-9 — Flow editor: Steps list, engine problems, conditions, Add page

- **Branch:** `feat/studio-flow-editor`, on WP-STU-7.
- **Finish line:** the Steps list (walk order, reorder by drag and Alt+arrows per D142), "Add page" from page templates, the condition box with `check_condition` and completion, per-step engine problems in the flow view, the filmstrip, the view toggle setting.
- **Files owned:** `FlowScreen.tsx` and its CSS Module, `src/screens/flow/**` (new), `src/lib/flowEdit.ts`, `crates/li-studio/src/checks.rs` (flow problems with step ids), the flow view type, `check_condition` in `studio.rs` and `lib.rs`, settings (`flowView`) in `settings.ts` and `settings.rs`, `messages.ts`, SPEC §13 and the Studio window text, D142.
- **Must not touch:** Layouts, `packages/renderer` beyond using `PreviewTree` for thumbnails, `li-engine` (call its checks; report gaps).
- **Tests:** reorder rewiring and refusal cases in `flowEdit.test.ts`; `li-studio` tests for problems with step ids and condition spans; UI tests for the list's keys.
- **Evidence:** the list and graph with a problem, the condition box with an error span, the filmstrip.

### WP-STU-10 — Node schema and the Layouts split

- **Branch:** `feat/node-schema`, after WP-STU-2 merges.
- **Finish line:** `li-model/src/node_schema.rs` with every kind and property of SPEC §6, generated to `packages/protocol`, a test tying it to SPEC's tables; `unknown-property` warning in the Studio's checks; `LayoutsScreen.tsx` split into `src/screens/layouts/{Tree,Inspector,PreviewPane}.tsx` with no behaviour change (the existing UI tests pass untouched); the palette reads accepted children from the schema; D143.
- **Files owned:** `crates/li-model/src/{node_schema.rs,lib.rs (export)}`, `packages/protocol` (generated), the check in a new `crates/li-studio/src/layout_checks.rs` (never `checks.rs`, which WP-STU-9 owns in the same wave), `LayoutsScreen.tsx`, `src/screens/layouts/**`, `src/lib/palette.ts`, SPEC §6 (a sentence), D143.
- **Must not touch:** `packages/renderer`, inspector behaviour, the flow screen.
- **Tests:** `cargo nextest run -p li-model -p li-studio`; bindings drift; all existing Layouts UI tests unchanged.
- **Evidence:** none visual (no behaviour change); the schema's generated size and the check on a typo fixture in `notes.md`.

### WP-STU-11 — Typed inspector and pickers

- **Branch:** `feat/studio-inspector`, on WP-STU-10.
- **Finish line:** `Inspector.tsx` builds fields from the schema, grouped with help; the bind field wraps WP-STU-2's picker; art, colour (VGA snapping on DOS), items, condition, asset and placeholder pickers; per-renderer dots and Reset to base; commits on blur or Enter.
- **Files owned:** `src/screens/layouts/Inspector.tsx`, `src/screens/layouts/pickers/**` (new), `src/lib/layoutEdit.ts` (property helpers only), `messages.ts`.
- **Must not touch:** `Tree.tsx`, `PreviewPane.tsx`, `packages/renderer`, the backend beyond reading existing commands.
- **Tests:** a UI test per picker against the fake API; keyboard through the inspector; `?locale=ar-XB` mirrored fields.
- **Evidence:** the inspector for a button, an image (art picker), a checklist (items) and a DOS colour snap, in three locales.

### WP-STU-12 — Direct manipulation: drag, keys and the insert palette

- **Branch:** `feat/studio-layout-dnd`, on WP-STU-11 and after WP-STU-3 merges.
- **Finish line:** `packages/renderer/src/editLayer.tsx` (drop indicators, drag from the preview, `data-accepts`), drag in the tree, the keyboard equivalents of D144, the ARIA tree keys, the insert palette panel with search and live drawings; every gesture one history entry; a test that the runner does not import the edit layer.
- **Files owned:** `src/screens/layouts/Tree.tsx`, `src/screens/layouts/InsertPanel.tsx` (new), `packages/renderer/src/{editLayer.tsx,PreviewTree.tsx (hooks only),renderer.module.css (edit rules)}`, `src/lib/layoutEdit.ts` (`moveTo`, `duplicate`, clipboard), `messages.ts`, D144.
- **Must not touch:** `Inspector.tsx`, `PreviewPane.tsx` beyond passing the layer's callbacks, `apps/runner`.
- **Tests:** `layoutEdit` move and refusal cases; UI tests for drag (pointer events under happy-dom) and every key; the runner bundle test.
- **Evidence:** a short screen recording (webm) of dragging a button into the footer and undoing it, and pictures of the drop indicator and the palette.

### WP-STU-13 — Themes screen

- **Branch:** `feat/studio-themes`, on WP-STU-7 and after WP-STU-1 merges.
- **Finish line:** the eighth screen per section 6: list, `theme.toml` form with `toml_edit` through `DocKey::Theme`, assets with `DocKey::Asset` and the 1 MiB rule, New theme from templates, the side-image window at true size with the foot and limits warnings and live `bad-side-image`; Tauri commands and MCP `get_theme`, `update_theme`, `import_asset`, `remove_asset`; D145.
- **Files owned:** `src/screens/ThemesScreen.tsx` and `src/screens/themes/**` (new), `src/app/router.tsx`, `src/chrome/menuModel.ts` (one screen entry), `crates/li-studio/src/theme_edit.rs` (new), additions to `studio.rs`, `mcp.rs`, `lib.rs`, `messages.ts`, SPEC §6 and §13 Studio window text, `docs/studio.md`.
- **Must not touch:** Layouts, the renderer package, `li-retro` (read `side.rs` rules only).
- **Tests:** format-keeping edits keep comments and order; asset import and undo; a broken bitmap fixture shows `bad-side-image`; UI tests for the screen's keys.
- **Evidence:** the screen with a theme, the side-image panel for a 164 by 328 picture, a light-foot warning.

### WP-STU-14 — Flow walk-through

- **Branch:** `feat/studio-flow-walk`, on WP-STU-9.
- **Finish line:** `walk_flow(flow, scenario)` over the Dry run's walker with `skipped_because`; the scenario panel; the bold numbered path, faded skipped steps, chosen branches, the scenario-filtered filmstrip; Compare targets table; Tauri command and MCP tool; D149.
- **Files owned:** `crates/li-studio/src/walk.rs` (new; the walker shared with `engine.rs` by extracting it, not copying), `src/screens/flow/Walk*.tsx` (new), `src/stores/preview.ts` (scenario), `messages.ts`, SPEC §13.
- **Must not touch:** `PreviewScreen.tsx`, Layouts.
- **Tests:** walk results equal the Dry run's for every example target (one test over `examples/`); a branch on `state.update.available` both ways; a DOS-only step skipped on Win32.
- **Evidence:** lt-fizz's install flow walked for `dos-x86` and `windows-x86_64` side by side, and the Compare targets table.

### WP-STU-15 — Compiled content and real render backend

- **Branch:** `feat/studio-compiled-look`, from `origin/main`; it depends on no other package of this plan and waits only for a builder slot.
- **Finish line:** `li-studio/src/compiled.rs`: `compile_page(target, step, state)` compiles with `li-retro-build`, runs `li-retro` on `HostPlatform` with `ScriptGui` to the step and returns `CompiledPage` with differences from the layout; DOS cells from `screens.rs` (once confirmed exact); `realrender.rs`: a job runner that runs the Win32 `SETUP.EXE` under Wine and Xvfb with `/SHOT` (adding `/STOPAT=<step>` to the Win32 runtime only if `/PLAY` cannot stop), Windows 3.1 under Wine with an X capture, DOS in DOSBox with `DUMP.TXT`, caching under `~/.cache/liminal-installer/realshots/`; tool discovery with clear "not found" errors; a `scripts/realshot.sh` the job calls, so the same run works from a shell; D146 and D147.
- **Files owned:** `crates/li-studio/src/{compiled.rs,realrender.rs}` (new), `scripts/realshot.sh` (new), `win32/setup/src/main.rs` (only `/STOPAT`, if needed), additions to `studio.rs`, `mcp.rs`, `lib.rs`, SPEC §13, `docs/studio.md` (a section), D146, D147.
- **Must not touch:** the Studio UI, `li-retro` (call it), the Windows 3.1 runtime (no `/SHOT` there: data segment), `retro/win16/tools/*e2e*` (copy their method, do not change them).
- **Tests:** `compile_page` for lt-fizz's Win32 and Win16 pages matches `golden/win32/lt-fizz.pages.txt` and the Win16 golden; the job runner against a fake runtime; the cache key changes with the step, state and project bytes; one manual real run per runtime recorded in the PR (not in CI).
- **Evidence:** a real render of lt-fizz's components page for Win32 (Wine), Windows 3.1 (Wine) and DOS (DOSBox), with the run times.

### WP-STU-16 — Fidelity badges and the real render view

- **Branch:** `feat/studio-real-render-ui`, on WP-STU-15, WP-STU-10 and after WP-STU-3 merges.
- **Finish line:** the fidelity words on WP-STU-3's badges; the compiled content panel and its differences; the Real render button, job progress and cancel, side-by-side and toggle compare, Stale tag, the off-by-default auto switch; in Layouts (`PreviewPane.tsx`) and Dry run (`PreviewScreen.tsx`, per step); the browser demo answers with fixture pictures.
- **Files owned:** `src/preview/{RealRender.tsx,CompiledPanel.tsx,FidelityBadge.tsx}` (new), `src/screens/layouts/PreviewPane.tsx`, `PreviewScreen.tsx` (the stage area only), `api.ts`, `demoApi.ts` (their blocks), `messages.ts`.
- **Must not touch:** `Inspector.tsx`, `Tree.tsx`, `packages/renderer` (WP-STU-3's badge component is extended by props, or reported).
- **Tests:** UI tests over a fake job: progress, cancel, stale after an edit, compare toggle keys.
- **Evidence:** live look and real render side by side for a Win32 page, a compiled-content difference (a dropped art node on Win16), the Stale tag.

### WP-STU-17 — What lands where: the install tree

- **Branch:** `feat/studio-install-tree`, on WP-STU-15 and after WP-STU-4 merges.
- **Finish line:** `li-studio/src/install_tree.rs` per D148 (engine plan for modern targets, host `li-retro` install for retro targets, sizes from staged files, dropped operations with codes, medium and disk from WP-STU-4's plan); Dry run's "What lands where" tab with roots, registrations, totals and component toggles; links both ways with the Media disk map; `liminst preview --show tree`; MCP `get_install_tree`; D148.
- **Files owned:** `crates/li-studio/src/install_tree.rs` (new), `src/screens/dryrun/InstallTree*.tsx` (new), `PreviewScreen.tsx` (the tab strip only, after WP-STU-16 merges), `src/screens/media/` (the link out of the disk map only), `crates/li-cli/src/{cli.rs,preview.rs}`, additions to `studio.rs`, `mcp.rs`, `lib.rs`, `messages.ts`, SPEC §12 and §13.
- **Must not touch:** `li-media` (read its plan), `li-engine` (read the plan), `li-model` `Operation`.
- **Tests:** trees for lt-fizz on every target (golden text from the CLI), Quill's targets with stand-ins, a Startup shortcut on DOS shown dropped, `{windows}` files with `O` backups, a component toggle diff; the temporary root guard.
- **Evidence:** the tree for Quill on Windows 95 with sizes and the Program Manager group on Windows 3.1, and a disk map row linking to it.

### WP-STU-18 — Live view rails across screens

- **Branch:** `feat/studio-live-rails`, on WP-STU-14, WP-STU-16 and WP-STU-17.
- **Finish line:** the shared rail component (D150); Overview target cards (thumbnail, badge, size, fit pill, problems); Scripts' page-the-hook-serves view with `detect` fields and `on_commit` additions; Tauri's produced registrations and first page; components with sizes and roots on Overview.
- **Files owned:** `src/ui/LiveRail.tsx` (new), `ProjectScreen.tsx`, `ScriptScreen.tsx` (rail only), `TauriScreen.tsx` (rail only), `messages.ts`, `docs/studio.md`, D150.
- **Must not touch:** Flow, Layouts, Dry run, Media, Themes screens (they already have their views).
- **Tests:** UI tests per rail against the fake API; collapse state per screen.
- **Evidence:** each screen with its rail, in three locales.

## 14. Sonnet briefs

Paste one brief per builder. Each assumes the repository rules in `AGENTS.md` and `CLAUDE.md`, the PR house format (`## Summary` with bold lead-ins, `## Test plan` with a last "Not verified:" line), a label at open, and `Co-Authored-By` with the builder's own model.

### Brief: WP-STU-5 (in full)

> You are a Sonnet builder on Liminal Installer (`~/source/liminal-hq-labs/liminal-installer`). The main checkout belongs to the orchestrator: make a worktree at `~/source/worktrees/liminal-installer/templates-engine` on a new branch `feat/templates-engine` from `origin/main`, and work only there. Read `AGENTS.md`, `SPEC.md` §2 and §12, `crates/li-studio/src/scaffold.rs`, `crates/li-cli/src/{cli.rs,scaffold.rs}`, and `docs/plans/studio-editor.md` sections 3.1, 3.3 and 13 (WP-STU-5), which are your specification.
>
> **Goal.** A template engine that `liminst init`, the Studio's New project and later the MCP server share, with today's scaffold as the first template and no change to what `liminst init` writes by default.
>
> **Do this.**
>
> 1. Before changing anything, capture today's output: a test in `crates/li-studio` (or the new crate) that writes `scaffold::files` for a fixed `InitOptions` into a golden folder `crates/li-template/tests/golden/neutral/` (an `LI_UPDATE_GOLDEN=1` switch as `li-lpk` has). Commit nothing else yet; this golden is the finish line for step 4.
> 2. New crate `crates/li-template` (SPDX headers, workspace member, no UI dependency, `ts` feature like `li-model` for `TemplateInfo`, `TemplateParam`, `TemplateWrite`). Parse `template.toml` as in section 3.1: `[template]` `format` (refuse a value above 1 with a message), `kind` (`project`, `page`, `theme`), `id`, `version`, `name`, `description`, `renderers`; `[[param]]` `id`, `label`, `kind` (`text`, `id`, `choice` with `multi` and `choices`, `bool`, `path`), `default`. Embed the repository's `templates/` folder at build time; prefer `include_dir` if it is already in the lock file, otherwise a `build.rs` that writes a static table (no new heavy dependency).
> 3. `plan(template, params, dest) -> Result<Vec<TemplateWrite>, TemplateError>`: fill `{{name}}` in text files (`.toml`, `.json`, `.lua`, `.txt`, `.md`), copy others byte for byte, honour `# template: when <param> has "<value>"` (a whole file when on its first line; a TOML block when directly above it), add the derived values `product.slug` (the last part of the id) and `year`, and write `# Made from the Studio template <id>, version <n>.` as the first line of `installer.toml`, except for `neutral` with defaults, which must stay byte-identical (owner decision 3's default is the comment; keep `neutral`'s golden exact by giving its template a `record = false` key, documented). `apply` writes the plan and refuses an existing `installer/installer.toml` unless `force`.
> 4. `templates/project/neutral/`: move today's scaffold content out of `scaffold.rs` into files with `{{product.id}}`, `{{product.name}}`, `{{product.publisher}}` and `{{product.slug}}`. Make `li_studio::scaffold::{files, init}` call `li-template` (keep `validate`). The step 1 golden must pass unchanged.
> 5. CLI: `liminst init --template <id>` (default `neutral`), `--param key=value` (repeatable; `--id`, `--name`, `--publisher` stay as aliases for the three product parameters), `--dry-run` (print the paths and sizes, write nothing), `--list-templates`; `liminst template list [--kind k]` and `liminst template show <id>` (parameters and defaults).
> 6. Docs in the same change: `docs/templates.md` (the format, with the example from section 3.1), SPEC §2 (a `templates/` line is not part of a project; say where templates come from) and §12 (the flags), and D138 and D139 from section 10 of the plan in `docs/decisions.md` (the next free numbers if `main` has moved on).
>
> **Must not touch.** `apps/studio`, `li-model`, `li-engine`, other `li-studio` modules, `examples/`. If you need one, stop and report why.
>
> **Check before you commit.** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo nextest run -p li-template -p li-studio -p li-cli --locked`, `bash scripts/check-headers.sh`, markdownlint in Docker on the docs you changed, then `make validate`. Report the commands and results exactly.
>
> **Git.** Stage explicit paths, never `git add -A`. One commit, `feat(templates): a template engine and liminst init --template`, body in markdown with bold labels, hard-wrapped at about 72, written to a file and committed with `git commit -F`, ending with your model's `Co-Authored-By` trailer. Push the branch, open a PR labelled `enhancement` at open, in the house format. Do not merge.
>
> **Evidence.** `liminst template list`, `liminst init --dry-run` and `--template neutral --dry-run` output in `~/Documents/Liminal HQ/Liminal Installer/studio-editor/WP-STU-5/notes.md`.
>
> **Report.** The PR URL, the tests run, anything in the plan you changed and why, and any `OWNER DECISION: question | default taken | where to swap` lines.

### Brief: WP-STU-6

> Sonnet builder, Liminal Installer. Worktree `~/source/worktrees/liminal-installer/templates-starter`, branch `feat/templates-starter` from `origin/main` after WP-STU-5 merged. Specification: `docs/plans/studio-editor.md` sections 3.1, 3.2 and 13 (WP-STU-6), `docs/templates.md`. Write `templates/project/{windows-wizard,dos,game,tauri-app}` per Table 1 from the named examples (product names, ids and art become parameters or plain placeholders; no example's own art, music or text) and `templates/theme/{neutral,classic-wizard,win31,dos-blue,modern}`; give `classic-wizard` an 8-bit 164 by 328 placeholder `side.bmp` rendered by a script from an SVG master with a dark foot (house rule: art is an SVG master). Add `crates/li-examples-test/tests/templates.rs`: every project template with defaults and with each target choice, into a temporary folder; `check` has no errors; the preview runs for every target; every retro target compiles with `li-retro-build`. Add the list to `docs/templates.md` and D140. Do not touch `examples/`, `crates/li-template/src` or the Studio. Run `make validate`. Commit `feat(templates): the starter project and theme templates` via `git commit -F` with the house body and your model's trailer; PR labelled `enhancement`; do not merge. Evidence: `liminst preview --show screens` of each template's first page in `WP-STU-6/notes.md`. Report the PR URL and any `OWNER DECISION:` lines.

### Brief: WP-STU-7

> Sonnet builder, Liminal Installer. Worktree `.../templates-apply`, branch `feat/templates-apply` from `origin/main` after WP-STU-5 and WP-STU-2 merged. Specification: sections 3.1 to 3.3, 5.5, 9 and 13 (WP-STU-7). Make `history::Entry` hold one or more `(DocKey, before, after)` changes, undone and redone together, and make the history's limit count bytes as well as entries; add `DocKey::Theme(id)`. Add `li-studio/src/templates.rs` with `list_templates`, `plan_template`, `apply_template` (project, page: insert after a step and rewire `next`, rename clashing step and layout ids, pick the layout by theme family; theme) and `new_theme`, each one entry, with Tauri commands, MCP tools and generated bindings. Write `templates/page/*` (welcome, licence, folder, components, ready, copying, done, readme, sound card, update offer, confirm uninstall) from the examples' layouts, with `dos`, `classic` and `modern` versions where they differ. Paste SPEC §13 rows and D141. Do not touch screens or `li-template` internals. Run `cargo nextest run -p li-studio --locked`, bindings drift and `make validate`. Commit `feat(studio): apply page and theme templates as one undo`; PR; do not merge. Report as usual.

### Brief: WP-STU-8

> Sonnet builder, Studio UI. Worktree `.../studio-new-project-templates`, branch `feat/studio-new-project-templates` after WP-STU-6 and WP-STU-7 merged. Specification: section 3.3 and 13 (WP-STU-8). In `DialogPages.tsx`'s New project body add the gallery (cards with a live `PreviewTree` thumbnail of the template's `preview.json` step in its look, name, renderer badges, description; arrow keys move, Enter picks), the parameter form from `TemplateParam`, the "Files to be written" list from `planTemplate`, and create through `applyTemplate`; components in a new `src/templates/`; every string through `t()`. The browser demo answers from an embedded list. Do not touch screens, `packages/renderer` or `packages/chrome`. Run the UI checks (`format:check`, `typecheck`, `test:js`, `check:i18n`) under `ulimit -v` and `timeout`. Commit `feat(studio): pick a template in New project`; PR; do not merge. Evidence in three locales. Report as usual.

### Brief: WP-STU-9

> Sonnet builder, Studio. Worktree `.../studio-flow-editor`, branch `feat/studio-flow-editor` after WP-STU-7 merged. Specification: section 4 and 13 (WP-STU-9). Add the Steps list beside the graph (walk order; reorder by drag and Alt+Up and Alt+Down rewiring linear runs, refused across branches and with a message, per D142), "Add page" from page templates, the condition box (`check_condition` in `li-studio` parsing with the engine's `cond`, completion from targets, components, `list_binds` and `system`), per-step engine problems in the flow view (from `checks.rs`, with step ids), the filmstrip and the `flowView` setting in both `settings.ts` and `settings.rs`. Do not touch Layouts or `li-engine`. Run `cargo nextest run -p li-studio`, the UI checks and `make validate`. Commit `feat(studio): a steps list, live problems and conditions in the flow editor`; PR; do not merge. Report as usual.

### Brief: WP-STU-10

> Sonnet builder. Worktree `.../node-schema`, branch `feat/node-schema` after WP-STU-2 merged. Specification: sections 5.1 and 13 (WP-STU-10). Write `li-model/src/node_schema.rs` from SPEC §6 Tables 2 and 3 (kinds, properties with type, values, renderers, help; accepted children), export it with ts-rs, and add a test that every property named in SPEC's two tables is in the schema. Add the `unknown-property` warning. Split `LayoutsScreen.tsx` into `src/screens/layouts/{Tree,Inspector,PreviewPane}.tsx` with no behaviour change: the existing tests must pass without edits. Make `palette.ts` read accepted children from the schema. Commit as two commits (`feat(model): a node schema for layouts`, `refactor(studio): split the Layouts screen into tree, inspector and preview`); PR; do not merge. Report as usual.

### Brief: WP-STU-11

> Sonnet builder, Studio UI. Worktree `.../studio-inspector`, branch `feat/studio-inspector` after WP-STU-10 merged. Specification: section 5.4 and 13 (WP-STU-11). Rebuild `Inspector.tsx` from the node schema: grouped typed fields with help, WP-STU-2's bind picker as the `bind` field, art (assets and presets), colour (swatches, hex, contrast note, VGA snap on the DOS look), items table, condition box (from WP-STU-9), asset and file pickers, placeholder completion, per-renderer dots and Reset to base; commit on blur or Enter. Own only `Inspector.tsx`, `src/screens/layouts/pickers/` and property helpers in `layoutEdit.ts`. Commit `feat(studio): a typed inspector with pickers`; PR; do not merge. Evidence in three locales. Report as usual.

### Brief: WP-STU-12

> Sonnet builder, Studio UI and renderer. Worktree `.../studio-layout-dnd`, branch `feat/studio-layout-dnd` after WP-STU-11 and WP-STU-3 merged. Specification: sections 5.2, 5.3 and 13 (WP-STU-12). Add `packages/renderer/src/editLayer.tsx` (drop indicators, drag from the preview, `data-accepts` from the schema) used only in edit mode, with `PreviewTree.tsx` gaining hooks only; drag in `Tree.tsx`; the D144 keys and ARIA tree keys; the insert panel with search and live drawings; each gesture one `saveLayout` with a clear label; a test that `apps/runner` does not import the edit layer. Record a short webm of a drag and its undo. Commit `feat(studio): drag, keys and an insert palette in the layout editor`; PR; do not merge. Report as usual.

### Brief: WP-STU-13

> Sonnet builder, Studio. Worktree `.../studio-themes`, branch `feat/studio-themes` after WP-STU-7 and WP-STU-1 merged. Specification: section 6 and 13 (WP-STU-13). Add the Themes screen (`/themes`, `Ctrl+8`, one entry in `menuModel.ts`), `li-studio/src/theme_edit.rs` with `toml_edit` edits through `DocKey::Theme`, assets through `DocKey::Asset` with the 1 MiB rule, New theme from theme templates, and the side-image panel at true geometry with the foot, limits and live `bad-side-image` warnings; Tauri commands and MCP tools. Commit `feat(studio): a Themes screen with New theme and the side picture at size`; PR; do not merge. Report as usual.

### Brief: WP-STU-14

> Sonnet builder, Studio. Worktree `.../studio-flow-walk`, branch `feat/studio-flow-walk` after WP-STU-9 merged. Specification: section 8.2 and 13 (WP-STU-14). Extract the Dry run's walker from `engine.rs` into `walk.rs` (no copy), add `walk_flow(flow, scenario)` with `skipped_because` and `branch_taken`, the scenario panel, the path drawing, the filtered filmstrip and Compare targets; a test that the walk equals the Dry run for every example target. Commit `feat(studio): walk a flow through a scenario`; PR; do not merge. Report as usual.

### Brief: WP-STU-15

> Sonnet builder, Rust and scripts. Worktree `.../studio-compiled-look`, branch `feat/studio-compiled-look` from `origin/main`. Specification: section 7 and 13 (WP-STU-15). Read `win32/tools/wine-e2e.sh`, `retro/win16/tools/e2e-wine.sh`, `dos/tools/e2e.sh`, `crates/li-retro/src/{gui.rs,sim.rs}` and `crates/li-retro-build/tests/win32.rs`. Write `compile_page` (compile with `li-retro-build`, run on `HostPlatform` with `ScriptGui` to the step, return `CompiledPage` with differences from the layout tree) and test it against the Win32 and Win16 page goldens. Write `realrender.rs` and `scripts/realshot.sh` (Wine and Xvfb with `/SHOT` for Win32; Wine and an X capture for Windows 3.1; DOSBox and `DUMP.TXT` for DOS), a cancellable job with a cache under `~/.cache/liminal-installer/realshots/`; first find out whether `/PLAY` can stop at a page, and add `/STOPAT=<step>` to the Win32 runtime only if it cannot (never to Windows 3.1). Never kill a process by name; kill only your own PIDs. Record one manual run per runtime with timings in the PR. Commit `feat(studio): compiled content and real renders of a step`; PR; do not merge. Report as usual.

### Brief: WP-STU-16

> Sonnet builder, Studio UI. Worktree `.../studio-real-render-ui`, branch `feat/studio-real-render-ui` after WP-STU-15, WP-STU-10 and WP-STU-3 merged. Specification: section 7.3 and 13 (WP-STU-16). Add the fidelity words to WP-STU-3's badges, `CompiledPanel.tsx`, `RealRender.tsx` (button, progress, cancel, compare side by side or by toggle, Stale tag, the off-by-default auto switch) in `PreviewPane.tsx` and Dry run's stage area; fixture pictures for the browser demo. Commit `feat(studio): show the compiled look beside the live one`; PR; do not merge. Report as usual.

### Brief: WP-STU-17

> Sonnet builder, Studio and CLI. Worktree `.../studio-install-tree`, branch `feat/studio-install-tree` after WP-STU-15, WP-STU-16 and WP-STU-4 merged. Specification: section 8.3 and 13 (WP-STU-17). Write `install_tree.rs` per D148 (engine plan unresolved to placeholders for modern targets; the real `li-retro` install of the compiled project on `HostPlatform` in a fresh temporary folder for retro targets, with dropped operations and their check codes; sizes from staged files, else "not staged"; medium and disk from WP-STU-4's plan), `liminst preview --show tree`, MCP `get_install_tree`, the Dry run tab and the two-way link with the Media disk map. Commit `feat(studio): what lands where, with sizes and disks`; PR; do not merge. Report as usual.

### Brief: WP-STU-18

> Sonnet builder, Studio UI. Worktree `.../studio-live-rails`, branch `feat/studio-live-rails` after WP-STU-14, WP-STU-16 and WP-STU-17 merged. Specification: section 8.1 and 13 (WP-STU-18). Add `src/ui/LiveRail.tsx` and the rails on Overview (target cards), Scripts (the page the hook serves with `detect` fields and `on_commit` additions) and Tauri (produced registrations and first page). Commit `feat(studio): a live view on every screen`; PR; do not merge. Evidence in three locales. Report as usual.
