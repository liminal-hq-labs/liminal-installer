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

`crates/li-examples-test/tests/templates.rs` makes every project template with its defaults, with each value of a multiple choice alone and with all of them; runs `check` (no errors); previews every flow on every target; and compiles every `tui-retro`, `win16` and `win32-classic` target with `li-retro-build`. Other tests check that no template carries an example's own words, that each `preview.json` names a real step, that `windows-wizard` carries a valid side picture and that `dos` uses only built-ins.
