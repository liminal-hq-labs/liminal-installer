# Templates

A template is a folder that makes something new: a project, a page or a theme. `li-template` reads it, checks the answers and turns it into files; `liminst init --template`, the Studio and the MCP tools all call it. Decisions D138 and D139.

## Folder

```text
templates/
	project/<id>/
		template.toml
		preview.json            optional: which flow, step and target a gallery thumbnail draws
		files/                  copied below installer/
	page/<id>/                  applied by the Studio to an open project
	theme/<id>/
		template.toml
		files/                  copied to themes/<theme id>/
```

The bundled set is `templates/` at the repository root, embedded in the binary by `crates/li-template/build.rs`. A person's own folder has the same layout and is read with `liminst --templates-dir DIR`; it is listed after the bundled templates, and an id that is already taken is skipped. A template that cannot be read is left out and reported, so one bad folder does not hide the rest. A symbolic link anywhere in a template folder is refused.

## template.toml

```toml
[template]
format      = 1                 # the file format; a newer one is refused
kind        = "project"         # project | page | theme
id          = "neutral"         # lowercase letters, digits, `.`, `-`, `_`
version     = 1                 # the template's own revision
name        = "Neutral"
description = "One line for a list"
renderers   = ["tui"]           # what it is made for
stamp       = true              # record the template in installer.toml (default true)
order       = 1                 # where a gallery lists it: lower first, then the rest by id

[[param]]
id      = "targets"
label   = "Targets"
kind    = "choice"              # text | id | choice | bool | path
multi   = true                  # a choice may take several values
choices = ["windows-x86", "dos-x86"]
default = ["windows-x86"]
```

A project template always has three more parameters, with no default: `product.id` (an `id`), `product.name` and `product.publisher` (`text`). `product.slug` (the last part of the id) and `year` are derived. A parameter with no `default` must be given.

- `text` can sit inside a TOML or JSON string: not empty, no control characters, quotes or backslashes.
- `id` is reverse-DNS, such as `hq.liminal.planboard`.
- `choice` is one of `choices`, or a list of them with `multi`. On the command line, give a list with commas or repeat `--param`.
- `bool` is `true` or `false`.
- `path` is a file path with no quotes or line breaks.

## Filling

Only `.toml`, `.json`, `.lua`, `.txt` and `.md` files are filled; every other file is copied byte for byte. File names are never filled.

- `{{name}}` is replaced by the parameter's value (a list is joined with commas). Text that only looks like a placeholder, such as `{{1, 2}}` in Lua, is left alone; a well-formed name that no parameter has is an error.
- A file whose first line is `# template: when CONDITION` is written only when the condition holds, and the line is removed.
- A `# template: when CONDITION` line above a block keeps or drops the block. A block that starts with a table header (`[[target]]`) runs to the next header or marker; any other block runs to the next blank line, header or marker. `# template: end` closes a block early. A dropped block takes the blank lines after it.
- A condition is `name` (a bool), `not name`, `name is "value"` or `name has "value"` (a multiple choice contains it).

That is all the logic. A project made from a template starts with `# Made from the Studio template ID, version N.` in `installer.toml`, unless the template sets `stamp = false`. Nothing reads that line.

## Applying

`li_template::plan(template, params, dest, options)` lists every file and its bytes without writing. `apply` writes them, after the whole plan succeeds. A project template writes into the project's `installer/` folder, and refuses one that already holds `installer.toml` unless `force`. A path that leaves the folder, and a symbolic link in the way, are refused with `path_escape`. Every failure is a `{ kind, message }` error: `invalid_template`, `newer_format`, `unknown_template`, `invalid_param`, `unknown_param`, `missing_param`, `path_escape`, `exists`, `unsupported` or `io`.

The `neutral` template is the scaffold `liminst init` has always written; `crates/li-template/tests/neutral.rs` keeps it equal, byte for byte, to the old generator.

## The starter set

Decision D140. Each project template is a copy of an example's files with the product as parameters; none carries an example's story text, pictures or music.

| Template | Targets (default first) | Themes | Flows | Notes |
|---|---|---|---|---|
| `neutral` | `linux-x86_64` (`tui`) | `neutral` | install | What `liminst init` writes with no template |
| `windows-wizard` | `windows-x86` (`win32-classic`); `win16-x86` | `classic-wizard` | install, modify, uninstall | A 164 by 328 side picture, `side.bmp`, drawn from `side.svg` by `scripts/render-template-art.sh` |
| `dos` | `dos-x86` (`tui-retro`); `win16-x86`, `windows-x86` | `dos-blue` | install, uninstall | Built-ins only (`check-disk-space`), no scripts |
| `game` | `dos-x86`, `win16-x86`, `windows-x86`; `web` | `dos-blue`, `classic-wizard`, `modern` | install, launch, uninstall | A sound-card page on DOS and Windows 3.1 (`detect-sound`); a music slot left empty in `classic-wizard/theme.toml`; `web` is `windows-x86_64` with the `web` renderer |
| `tauri-app` | `linux-x86_64`, `macos-aarch64`, `windows-x86_64` (all `canvas`) | `neutral` | install, update, launch, uninstall | A `tauri.config` path parameter for the Studio's import; no `[tauri]` table until the import adds it |

All five take `targets` as a multiple choice. Every theme is written whatever the targets, so a person can add a target later. A template ships no payload: the components name files in `dist/`, which `check` reports as `missing-source` warnings until the product's files are there, and the retro targets use 8.3 names (`APP.EXE`, `GAME.EXE`) so the same project can add a DOS or Windows 3.1 target.

### preview.json

```json
{ "flow": "install", "step": "welcome", "target": "windows-x86" }
```

The flow, the step and the target (one of the template's default targets) a gallery thumbnail draws, in the target's look. A test checks that all three exist in a project made with the defaults.

### Tests

`crates/li-examples-test/tests/templates.rs` makes every project template with its defaults, with each value of a multiple choice alone and with all of them; runs `check` (no errors); previews every flow on every target; and compiles every `tui-retro`, `win16` and `win32-classic` target with `li-retro-build`. Other tests check that no template carries an example's own words, that each `preview.json` names a real step, that `windows-wizard` carries a valid side picture and writes `look = "auto"` for its Windows target and that `dos` uses only built-ins.

## Page templates

A page template is applied by the Studio to the flow of an open project, as one undoable change (D141).

```text
page/<id>/
	template.toml
	step.json                       the step to insert, with ids as the template names them
	layouts/<id>.layout.json        every layout the step needs; the step's `layout` must be one
	themes/<family>/<id>.layout.json  optional: a theme family's own version of a layout (dos, classic, modern)
```

The step goes after `at` (default: the step before the flow's commit step) in the flow `flow` (default `install`), takes over `at`'s `next`, and `at` now points at it. A step id or layout id the project already uses is renamed with `-2`, `-3` and so on, and the step's `layout` follows. The shared layouts go to `layouts/`; for each project theme whose renderers have a family (`tui-retro` is `dos`; `win16` and `win32-classic` are `classic`; `web` and `canvas` are `modern`), the family's version is written to `themes/<theme>/layouts/`. A family version needs a shared layout to fall back on. Page templates may use `{{product.id}}`, `{{product.name}}`, `{{product.publisher}}` and `{{product.slug}}` from the open project, and their own `[[param]]`s; the layouts use the engine's single-brace binds (`{product.name}`), which need no filling.

The Studio refuses a page and writes nothing when the flow cannot take its step: a commit step in a flow that has one, a finish step in a flow that has one, a branch or an action, a `builtin:` action that does not exist, a script hook the project does not have or one that a DOS or Windows 3.1 target could not run, a layout the template does not carry, or an `at` that is a finish step or a branch. After insertion the flow must show no validation error it did not show before.

The bundled pages are `welcome`, `licence`, `folder`, `components`, `ready`, `copying` (a commit step), `removing` (the commit step of an uninstall flow: "Removing {product.name}", no list of steps), `done` (a finish step), `removed` (the finish step of an uninstall flow: "{product.name} has been removed", no launch option), `readme`, `sound-card` (for `tui-retro` and `win16`, with `builtin:detect-sound`), `update-offer` and `confirm-uninstall`. They come from the examples' layouts with the product's own words and art taken out.

## Theme templates

```text
theme/<id>/
	template.toml
	files/                          copied to themes/<theme id>/; must hold theme.toml
```

### The bundled themes

Decision D168. Four, each the theme folder of a project template made generic. The project templates stay the place a look is edited; `scripts/sync-theme-templates.sh` writes `templates/theme/<id>/files/` from them (`--check` only compares), and `theme_templates_match_their_project_templates` in `crates/li-examples-test/tests/templates.rs` fails when a theme template and its project template disagree. `li-template` cannot share a folder between two templates (a symbolic link is refused), so one is generated from the other.

| Theme template | Made from | Renderers | Notes |
|---|---|---|---|
| `neutral` | `neutral` | `tui`, `tui-retro`, `canvas`, `web` | Four layouts; the product's name is a `{product.name}` bind |
| `classic-wizard` | `windows-wizard` | `win16`, `win32-classic` | Eight layouts and the 164 by 328 `side.bmp` drawn from `side.svg` by `scripts/render-template-art.sh` (which runs the sync) |
| `dos-blue` | `dos` | `tui-retro` | Nine layouts, on a blue backdrop |
| `modern` | `game` | `web`, `canvas` | Nine layouts; the game's sound-card page and three phrases about "the game" are left out |

In each, `theme.toml` reads `id = "{{theme.id}}"` and `name = "{{theme.name}}"`, and `{{product.name}}` in a layout is `{product.name}`, because a theme template knows no product. A theme template has no `preview.json`: only a project template has a first page to draw. No project template carries a Windows 3.1 theme of its own, so there is no `win31` theme template; `classic-wizard` serves `win16`. The Studio's test `every_bundled_theme_template_makes_a_theme_a_neutral_project_checks_and_previews` makes a project from `neutral`, adds a target for each look, applies the theme with `new_theme` and checks that `check` shows no new error and that the target's first page is drawn from the new theme.

A theme template always has two more parameters, with no default: `theme.id` (the folder and the theme's id, one safe name that the project does not have) and `theme.name`. `files/theme.toml` normally reads `id = "{{theme.id}}"`. The Studio writes the folder as one document, and with `use_for` sets the project's default theme (`project`) or one target's (`os-arch:renderer`) in `installer.toml`, keeping the rest of the file as it is.

## Studio calls

`list_templates(kind?)` (project templates in the gallery's `order`), `check_template(request)` (every answer that does not fit its parameter, with no open project), `preview_template(request)` (a project template's first page, from its `preview.json`, with samples for answers not given), `plan_template(request)` (what would be written, without writing), `apply_template(request)` and `new_theme(template, id, name?, params, use_for?)`, as Tauri commands and MCP tools; `get_history` reads the undo entries. `request` is `{ kind, id, params, at?, flow?, dest?, use_for? }`. A project template takes `dest`, the folder the project goes in, and writes no history entry. A project template's plan carries `then_import` when its `tauri.config` parameter names a file that exists; the Studio imports it after opening the project. A folder of a person's own templates is read after the bundled ones (`Studio::set_templates_dir`).
