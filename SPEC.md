# Liminal Installer specification

The file formats, operations and interfaces behind the [architecture](docs/architecture.md). Examples use the Lieutenant Fizz project. The CLI is called `liminst`. When this document and the code disagree, decide which is right and fix the other in the same change.

## Status

Everything in this specification is in progress. Nothing is released, and any part may change between commits.

- **Engine** (plan, stage, commit, record): in progress. Install, update, modify, repair, uninstall and launch work end to end on Linux through the runner (§14).
- **CLI** (`check`, `preview`, `build`, `keygen`, `feed`, `theme`, `studio`): in progress. `check`, `preview`, the Linux `build` (themed `.run` and `.lip`) and the DOS `build` (`SETUP.LPK`, `zip`, `floppy-1440`) the Win32 `build` (the same outputs for `windows-x86`) and the Windows 3.1 `build` (`SETUP.LPK`, and a `SETUP.EXE` when one is named) work, and feeds and themes are signed.
- **Renderers**: `tui` is in progress; `tui-retro` works for DOS (`SETUP.EXE` in Rust, see [docs/retro-dos.md](docs/retro-dos.md)); `web` works as a Tauri window, the web runner (see [docs/web-runner.md](docs/web-runner.md)); `win32-classic` works for Windows 95 and later on 32-bit x86 (`SETUP.EXE` in Rust with native controls, see [docs/retro-win32.md](docs/retro-win32.md); checked under Wine, the check on a Windows Me machine is pending); `win16` works for Windows 3.1 and 3.11 (`SETUP.EXE` in Rust in several 16-bit code segments, with native controls; see [docs/retro-win16.md](docs/retro-win16.md); checked under Wine and on Windows 3.11 in DOSBox-X, real hardware untested); `canvas` is in progress as a scaffold or design.
- **Studio** and its MCP server: in progress. GraphQL is deferred (D26). The Themes screen (§13, D145) edits a theme's `theme.toml`, assets and side picture through the backend, and the Components screen (§13, D178) edits components and stages their files.
- **Media** (`[[media]]`, the `li-media` crate, the Studio's Media screen): designed (§13, D83 to D85, D137). The screen, the `li-media` wire types, its planner and its edit of `installer.toml` exist: the desktop shell and the MCP server plan a medium from the project's real files and read and change its `[[media]]` entries, and the browser demo plans from sample sizes. Building a medium and `liminst media plan` are not built.
- **Tauri apps** (`[tauri]`, `liminst import tauri`, WebView2, the two Windows modes, per-product updates): in progress. Built and tested against the simulated machine; on Windows the engine's real machine writes the real registry, `.lnk` shortcuts with an AppUserModelID, and asks for elevation (§15).
- **Example installers** for Planboard, Lt. Fizz, Neutral and Plume Notes (a Tauri app): in progress.
- **Feeds, the web stub and the Hub**: in progress.
- **Delta updates, a theme gallery and macOS notarization in the CI step**: in progress as designs only.

## 1 · Conventions

- Hand-written files are TOML. Files the Studio writes (flows, layouts) are JSON, each with a `$schema` and a `version`.
- Paths in a project use `/` and are relative to `installer/`. Install-time paths use placeholders: `{install}`, `{user_data}`, `{system_data}`, `{start_menu}`, `{desktop}`, `{startup}`, `{temp}`, and on the Windows 3.x and Windows 95 targets `{windows}` and `{system}` (§4).
- Versions are semantic versions. A product's version comes from its build (for example `Cargo.toml` or a tag), not from the installer project.
- Targets are named `os-arch` plus a renderer, such as `dos-x86:tui-retro` or `linux-x86_64:canvas`. An `os-arch` may be declared once per renderer; declaring the same pair twice is an error.

## 2 · Project layout

```text
installer/
	installer.toml        product, publisher, targets, signing
	components.toml       what gets installed
	flows/
		install.flow.json   one flow per lifecycle
		update.flow.json
		modify.flow.json
		uninstall.flow.json
		launch.flow.json
	layouts/*.layout.json layouts shared by every theme
	scripts/*.lua         project hooks
	themes/<name>/        theme.toml, assets and the layouts only this theme has; or a reference to a published theme
	feed/channels.toml    where releases are announced
```

A new project starts from a **template**: a folder with a `template.toml` (kind `project`, `page` or `theme`, id, `format`, `version`, typed parameters) and the files it writes, with `{{param}}` filled in text files and `# template: when` blocks for choices. The bundled `neutral` project template is the scaffold above with one Linux target, the `neutral` theme and an install flow, and `liminst init` with no template writes it. Four more start a project in a look: `windows-wizard` (a Windows 95 wizard with a side picture; Windows 3.1 optional), `dos` (blue text mode; Windows 3.1 and Windows optional), `game` (a retro game box with a sound-card page and a launch flow; web optional) and `tauri-app` (a canvas installer for a Tauri app on Linux, macOS and Windows). The format is in [docs/templates.md](docs/templates.md) (D138, D139, D140). The Studio applies the other two kinds to the open project. A **page template** (`page/<id>/`: `step.json`, `layouts/<id>.layout.json` and, where the looks differ, `themes/<family>/<id>.layout.json` for the `dos`, `classic` and `modern` families) inserts one step after a chosen step of a flow, rewires `next`, renames an id the project already uses (`licence` becomes `licence-2`, and its layout follows), writes the shared layouts and a family's own version into each project theme of that family, and is refused when the flow cannot take the step (a second commit or finish step, a branch or an action, a built-in action that does not exist, a script hook the project lacks or that a DOS or Windows 3.1 target cannot run). A **theme template** (`theme/<id>/files/`) writes a new `themes/<id>/` folder and may make it the project's or one target's theme. Four theme templates are bundled, `neutral`, `classic-wizard`, `dos-blue` and `modern`, each the theme folder of a project template (generated by `scripts/sync-theme-templates.sh`, kept equal by a test) with `theme.id` and `theme.name` as its parameters (D168). Either is one entry in the undo history (D141).

## 3 · installer.toml

```toml
[product]
id        = "hq.liminal.lt-fizz"
name      = "Lieutenant Fizz — Episode One"
publisher = "Liminal HQ"
version   = { from = "git-tag" }
licence   = "LICENCE.TXT"

[defaults]
scope = "user"        # user | machine | ask
theme = "fizz-setup"

[[target]]
id       = "dos-x86"
renderer = "tui-retro"
theme    = "fizz-dos"
outputs  = ["floppy-1440", "zip"]

[[target]]
id       = "windows-x86_64"
renderer = "canvas"
outputs  = ["setup-exe", "msix"]

[signing]
feed_key = "keys/feed.pub"   # pinned into every build
```

```toml
[tauri]                    # optional: a Tauri 2 product (§15)
config   = "../src-tauri/tauri.conf.json"
windows  = "native"        # native | wrap

[updates]                  # optional: who updates the installed product (§15)
mode     = "both"          # none | liminal | tauri | both
feed     = "https://example.org/feed.json"
channel  = "stable"
check_interval_hours = 24
```

A `[[target]]` is one `os-arch` id drawn by one renderer; the same id may appear once per renderer, and `os-arch:renderer` names one of them. Its `renderer` is one of `tui-retro`, `tui`, `win16`, `win32-classic`, `canvas` and `web`; its `theme` (the project default when left out) must be a theme of the project; its `outputs` name only what a build of that renderer writes. `liminst check` and `build` read the ids, the renderers each suits and the outputs from one table in `li-build` (`target_catalogue`, `outputs_for`), which the Studio shows, so an editor never offers what a build refuses. A target does not list its components: a component lists its targets (§4). The first target is the one the dry run and the preview start with. The Studio edits targets as text (§13): adding, changing, moving, renaming and removing one is a format-keeping edit and one undo entry, and the components a target gets are written to the components' `targets` lists.

```toml
capabilities = ["run"]     # optional: what the project may do beyond copying and registering (before [product])

[[uninstall.pre]]          # optional: a program to run before files are removed or replaced (§8)
run            = "{install}/HOSTLINK.EXE"
args           = "/quit"
wait_ms        = 3000      # 0 starts it and goes on; the default
ignore_failure = true      # carry on when it fails or outlasts wait_ms; the default is to stop
```

`capabilities` lists what the project asks to be allowed. `run` is the only one: it lets `[[uninstall.pre]]` start a program of the product, and `liminst check` reports `run-undeclared` for an entry without it and `unknown-capability` for any other name. A theme cannot add an operation, and a script cannot add this one (a script's own capabilities are the `li.*` modules of §7).

### Product identity fields

`[product]` also carries optional fields for every place a product's identity shows. A missing field has a plain default and never a template leftover, and a project that sets none of them is written back with none.

| Field | Is | When missing |
|---|---|---|
| `icon` | An `.ico` beside `installer.toml`: the setup program's icon | The bundled Liminal installer icon |
| `uninstall_icon` | An `.ico`: the uninstaller's icon | The bundled Liminal uninstaller icon |
| `description` | One line saying what the product is | The name |
| `homepage` | An `http` or `https` address | No link: no `Homepage:` line, no `URLInfoAbout` |
| `support` | An `http` or `https` address for help | No `HelpLink` |
| `copyright` | The copyright line, such as `© 2026 Liminal HQ` | `© {publisher}`, with no year |
| `licence` | The licence file the licence page shows | No licence page (see below) |
| `licence_id` | An SPDX expression such as `Apache-2.0 OR MIT` | Package metadata says `Proprietary` or `custom` |
| `readme` | An installed path such as `{install}/README.TXT` | No Readme shortcut or value |

`licence` is the file a person reads and `licence_id` is what a package says: an RPM's `License:`, a PKGBUILD's `license=()`, a FreeBSD manifest's `licenses` (an expression with `OR` or `AND` becomes a list and a `licenselogic`) and the Debian `copyright` file. The licence file's name never reaches a package's licence field. `description` is a Debian `Description:` and an RPM `Summary:`, and `homepage` is the Debian `Homepage:`, RPM `URL:`, PKGBUILD `url=` and FreeBSD `www`. `copyright` is the macOS `NSHumanReadableCopyright` and the Debian `copyright` file's line.

`liminst check` reports these findings, each with the file and, for an icon, the target:

| Code | Severity | When |
|---|---|---|
| `bad-icon` | error | `icon` or `uninstall_icon` cannot be read, or its directory is not an icon's |
| `icon-no-classic` | error | A `win32-classic` target and the icon has no 32 by 32 image at 8 bits or fewer (Windows 95 cannot show a 32-bit image) |
| `icon-no-16-colour` | error | A `win16` target and the icon has no 32 by 32 image in 16 colours |
| `icon-too-large` | error | The icon file is over 256 KiB |
| `bad-url` | error | `homepage` or `support` is not an `http` or `https` address with a host |
| `readme-not-installed` | error | `readme` is not a file below `{install}`, or no component of a target installs it |
| `licence-missing` | error | The install flow has a licence page (a layout with a control bound to `licence.accepted`) and `licence` is unset or the file is gone |
| `licence-placeholder` | warning; error for `build` when the file is a bundled template's text | The licence file is a bundled template's text, compared after `{{product.name}}` is filled, or says "This file is a stand-in." |
| `stale-product-name` | warning | A layout's text names a bundled sample product, such as "Neutral Sample", and the product is not that one |
| `uninstall-finish-reuses-install` | warning | The uninstall flow's finish step uses the install flow's finish layout |

An icon is checked from its directory only; no image is decoded.

`feed_key` is the public half of a key made by `liminst keygen`. A relative path is looked up beside `installer.toml`, then in the project folder. `build` reads it and carries it in the `.lip` (§14), where the installed runner keeps it. A product with no `feed_key` cannot update from a feed unless the person names a key.

## 4 · Components

```toml
[[component]]
id       = "game"
name     = "Game program"
required = true
files    = [{ from = "dist/{target}/FIZZ.EXE", to = "{install}/" }]
shortcut = [{ name = "Lieutenant Fizz", target = "{install}/FIZZ.EXE", in = "start_menu" }]

[[component]]
id      = "sound"
name    = "Sound drivers"
targets = ["dos-x86", "win16-x86"]
files   = [{ from = "dist/sound/*.DRV", to = "{install}/SOUND/" }]
```

A shortcut's `in` names where it goes: `start_menu`, `desktop` or `startup`. `startup` is the person's Startup folder on Windows 95 and later (the shell's Startup folder, below `Programs\Startup` on the oldest shells) and `~/.config/autostart` on Linux, so a product can start a helper when the person logs in. A Linux shortcut in `startup` is a desktop entry, which the session reads as an autostart entry; a Windows one is a `.lnk` directly in the folder, not in the product's Start menu folder. `args` is the shortcut's command line after the target (`args = "/quit"` for a "Stop the helper" item): a Linux desktop entry gets it after the quoted program in `Exec=`, a Windows shortcut sets it as the link's arguments. `liminst check` reports `unknown-shortcut-place` for any other name; DOS and Windows 3.1 have no Startup place and no fixed command line, so it reports `startup-unsupported` and `shortcut-args-unsupported` as warnings for a component that applies to such a target, and the build leaves the shortcut out (`startup`) or makes the plain launcher (`args`). A Run key value is the other way to start a program at logon on Windows: `registry.set` writes any string value, so `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` with the program's path as the value is a `registry.set` in a script's `on_commit` plan; the Win32 retro runtime writes no registry value of its own for a product, and the Startup shortcut is its way.

A component starts ticked unless it says `default = false`, which makes it optional and unticked: the components page draws its box empty, the person ticks it to get it, and an install that names no components (`liminst install` with no `--component`, a silent install, the web runner's first page) leaves it out. It is also left out of the plan, so none of its files, shortcuts or registrations are made. A `required` component is always installed, so it cannot say `default = false`: `check` reports `required-default-off` and `build` refuses. A component that owns no files, only a `file_types` entry, is how a product offers to take over an extension as a choice: ticked, the file type is registered and the previous owner kept for the uninstall (§8); unticked, the extension is not touched.

A file may go to `{windows}/` or `{system}/` in place of `{install}/`: the machine's Windows folder or its system folder, as Windows reports them, which is where Display Properties finds a screen saver (`.SCR`). Only a file directly in one of those folders, and only on a `win16` or `win32-classic` target: `check` reports `system-folder-unsupported` for a component that applies to any other target (DOS has no Windows folder) and `system-folder-subfolder` for a path in a folder below one, and `build` refuses both. Shortcuts and file types still name a program under `{install}`. Choosing the saver in Display Properties is left to the person.

A component may also declare `file_types` (`extension`, `name`, `open_with`), `url_schemes` and `path` additions. Each turns into plan operations (§8). `services` (systemd user units, launchd agents, Windows services) and `registrations` (such as an agent plugin folder) are planned: the model has no such fields yet, so `components.toml` cannot carry them and the Studio does not edit them. `origin = "tauri"` marks a component that `liminst import tauri` generated between marker comments in `components.toml`; the next import replaces it (§15).

**Sources.** A rule's `from` is a path below `installer/` with `/` separators and `{target}` replaced by the target's id. Its last segment may hold `*` and `?`, and a trailing `/` names a whole folder tree. It has to name regular files below `installer/`: the payload walker skips symbolic links and anything outside the folder, and `..`, a drive letter or a leading `/` is refused by the Studio. One expansion, the engine's `expand_sources` over the files below `installer/`, decides what a rule matches for the plan, the pack, the build, `check` and the Studio (D163). A rule's `to` starts with one of `{install}`, `{windows}`, `{system}`, `{user_data}`, `{system_data}`, `{start_menu}`, `{desktop}`, `{startup}` or `{temp}` (§1); a `to` that ends in `/`, or a source with a pattern or a tree, puts each match in that folder under its own name, and an exact source with a `to` that names a file installs it under that name. A component's `targets`, when it names any, are ids the project declares; empty means every target. Editing components in the Studio keeps the file's comments and the way each array was written, refuses a component the Tauri import made (the next import replaces it), and a component that is `required` cannot start unticked (§13).

## 5 · Flows

A flow is a directed graph of steps. Every path must reach a `finish` step, and every flow has exactly one `commit` step; the CLI refuses a flow that breaks either rule.

| Type | What it does |
|---|---|
| `page` | Shows a layout and collects fields into the flow's state. |
| `action` | Runs a script or a built-in action without a page, such as launching the app. A built-in is written `"on_enter": "builtin:<name>"`; the names are `check-feed`, `launch-app`, `detect-sound` and `check-disk-space`, and `check` refuses any other. The lifecycle carries out the first two, so the flow runner does not run a script for them. The DOS runtime carries out the last two (`detect-sound` fills `sound.card`, `sound.port`, `sound.irq` and `sound.dma` from `BLASTER` or a port probe; `check-disk-space` on a page refuses Next when the install does not fit the drive); every other runner skips them. The DOS runtime has no scripts: a step on a `tui-retro` target may name only a built-in, `check` reports any script hook as `script-on-retro`, and `build` refuses it. |
| `branch` | Chooses the next step from a condition. |
| `commit` | Turns the plan into changes. Its page shows progress and any theme billboards. |
| `finish` | Ends the flow and writes the receipt. |

Table 1. Step types.

```json
{ "id": "sound-card", "type": "page", "layout": "sound-card",
	"when": "target.renderer in ['tui-retro', 'win16']",
	"on_enter": "scripts/sound-setup.lua#detect",
	"next": "ready" }
```

Conditions use a small expression language over `target`, `components`, `state` and `system` (OS version, free space, existing install). No function calls, so every renderer can evaluate them, the retro runtime included.

## 6 · Themes and layouts

```toml
[theme]
id        = "fizz-setup"
name      = "Fizz Setup"
renderers = ["win16", "win32-classic", "canvas", "web"]
fallback  = "plain"

[pages]                     # pages this theme adds to any flow
intro = { layout = "intro", before = "welcome", skippable = true }

[audio]
music = "assets/theme.mod"  # the engine always adds a mute control

[win32]                     # the win32-classic renderer's own touches
side_image = "side.bmp"     # a picture for the left of the wizard, below the theme's folder
```

`side_image` is an uncompressed, bottom-up Windows bitmap of 8 or 24 bits, at most 320 by 600 pixels and 256 KiB. `liminst build` for a `win32-classic` target checks it and carries it in `SETUP.LPK`; `check` reports `bad-side-image` for a missing or unusable file. The wizard is as tall as the picture (plus the button row) and as wide as the picture plus a 336-pixel page, so a 164 by 328 picture gives a 500 by 380 window, and the picture's own pixels are what the person sees (the product's name is part of the art; the step, `Step N of M`, is drawn over its foot in white, so the foot must stay dark). A page fuller than the window shortens its licence box, which scrolls, and is then laid out again with closer rows, before the window grows; it grows at most once and then keeps that size, and Back, Next and Cancel keep their own places on every page. A theme with no `[win32]` section keeps the teal banner, the 520-pixel window and the page area of 450 pixels (340 on a screen under 600 pixels high). Other renderers ignore the key.

A theme may also carry a **stage**, `themes/<name>/layouts/stage.layout.json`: the screen around every page, with a `slot` node where the page's own layout is drawn. The stage holds what every page of the theme shares (the `backdrop` and its wordmark, the status meters, the taskbar label) and a page's layout is only its `dialog` or `window`. A screen is composed when a step is shown: the stage of the target's theme (or of the nearest theme on its `fallback` chain) with the page in its slot, or appended to the stage's root when it has no slot. A page whose root is a `backdrop` draws itself and the stage does not apply to it, which is how one page gets its own copy of the stage. A stage node with `show_on` or `hide_on`, each a list of step ids or step types (`page`, `action`, `branch`, `commit`, `finish`), is drawn only on the steps it names, or on every step but those. Every renderer, `liminst preview` and the Studio see the composed screen.

A layout for a step is found in the target's theme (`themes/<name>/layouts/<id>.layout.json`), then in each theme on its `fallback` chain that the project has, then in the project's shared `layouts/`. `fallback = "plain"` names the built-in plain look every renderer has, so the project need not carry a theme of that name. A layout is a tree of nodes. Each node may carry `@renderer` overrides; a renderer uses its override where one exists and the base node otherwise.

| Node | Notes |
|---|---|
| `window`, `backdrop`, `dialog` | Containers. `backdrop` fills the screen, as in the classic setup look. |
| `stack`, `grid` | Layout in rows, columns or cells. |
| `text`, `image`, `billboard` | Content. Billboards rotate while files copy. |
| `meter` | A live gauge fed by the engine: `file` (the file being copied right now), `total` (progress across the whole package) or `free_space` (free space left on the target drive, with a “Low” warning when the install would leave it nearly full). Classic themes show all three together on the backdrop, as 90s setups did; each theme can switch them off. |
| `slot` | In a theme's stage only: where the page's layout goes. |
| `button`, `checklist`, `radio`, `field`, `path`, `progress` | Controls, bound to state with `bind`. |
| `custom` | `web` and `canvas` only: theme-drawn content such as a game. Other renderers skip it. |

Table 2. Layout nodes.

A node's `bind` names the state it reads and writes. The Studio suggests the valid names for a node's kind (`list_binds`, §13): a `meter` or `progress` binds `engine.meter.file`, `engine.meter.total` or `engine.meter.free_space`; a `checklist` binds `components.selected`, `components`, `finish.launch` or `uninstall.options`; a `path` binds `install.path`; a `radio` binds `install.scope` or `licence.accepted`; a `field` binds any state name the project chooses. The suggestions also include every bind the project's other layouts already use for that kind. A bind that is not suggested is still valid.

In the Studio's Layouts screen a theme's layouts are grouped under the theme and the project's shared layouts under their own heading, each in the order the open flow shows them from its start (layouts the flow does not show come last, marked), and the screen names the file of the open layout and the other groups that define the same id.

Nodes read these properties, all optional. A renderer ignores any it does not know. `li-model` holds both tables as data (`node_schema()`: each kind, the properties it reads with their types and help, and the children a container accepts), the Studio's inspector and palette read it from the backend (`get_node_schema`, §13), and `check` in the Studio warns `unknown-property` for a property a node's kind does not read, such as `lable` for `label`.

| Property | On | Meaning |
|---|---|---|
| `region` | any child of a `dialog`, `window` or `backdrop` | Where the node sits: `side` (art and step lists beside the content), `footer` (the button row, with a `note` text on `window` looks), `hints` (a key-hint bar of `text` nodes with a `key`), `status` (meters shown together on the backdrop). The `tui` renderer leaves out `side` and `hints`. |
| `title`, `subtitle`, `credit`, `taskbar`, `fill` | `backdrop` | The wordmark and its second line, the credit line, the taskbar label of a classic look and the DOS fill character. |
| `icon`, `caption` | `window` | A title-bar icon (an `art` value) and a line of text under the window. |
| `art`, `panel`, `ground` | `image` | Pixel or vector art drawn as inline SVG, and the colours of a side panel behind it. |
| `captions`, `slides` | `billboard` | `captions` are `{title, text, art}` slides shown in turn; `slides` names the theme assets. |
| `source`, `label`, `caption`, `low_below`, `warn_label`, `place` | `meter` | What it measures (`file`, `total` or `free_space`), its label and caption, the fraction of the drive under which free space is “Low” (default 0.05) and the word shown then (default “Low”), and where it is drawn: `backdrop` (the default for a meter in the stage or with `region = "status"`) or `dialog`, inline in the page. `tui` reads `meter` too. |
| `show_on`, `hide_on` | any node in a stage | Step ids or step types the node is drawn on, or left out of. |

| `role`, `value`, `max`, `text` | `progress` | `role = "steps"` draws “Step n of m” with a block bar. On the DOS artboard the side column draws the `text` and a block bar of `value` in `max`. |
| `art` (pixel form) | `image` | On the DOS artboard each `[x, y, w, h, "#rrggbb"]` rect becomes cells: the nearest of the 16 VGA colours, two pixel rows to a text row in half and full blocks. |
| `source`, `scroll`, `lines` | `text` | `source` names a project file shown as scrolling text (the DOS runtime reads it at build time; `lines`, default 8, is its height). |
| `enabled_when` | `button` | A condition (§5); the button is disabled until it holds. The DOS runtime honours it. |
| `key`, `text` | `text` in a `hints` region | One hint: `key` (shown in red on the DOS hint bar) and its `text`. |
| `role`, `state`, `key` | `text` | Roles are `heading`, `body`, `caption`, `error`, `document`, `summary`, `title`, `subtitle`, `note`, `step-item` and `task`; `state` is `done`, `current` or `todo`; `key` marks a hint-bar key. |
| `items` or `options`, `cards`, `sunken` | `checklist`, `radio` | A list of `{id, label, description, required, checked, badges}`, or the name of a list: `"components"` or a state field such as `"sound.cards"`. |
| `hotkey`, `browse` | `button`, `path` | The access key underlined (classic) or coloured (DOS), and the label of a Browse button. |
| `variant` | `button`, `image` | A `button` with `variant = "link"` draws as a hyperlink (an “Open README” line); an `image` with `variant = "hero"` draws as a wide banner card that fills the width of the content. Other renderers draw both as before. |
| `control` | `checklist` | `"toggle"` draws each item as a switch on a settings-style row, for optional components; the default is a checkbox. Looks without switches draw a checkbox. |

Table 3. Node properties.

The Studio's add-node palette offers every node kind, grouped (containers, content, controls, status meters, other) with a short description, and presets for the usual combinations: a footer button row, side art, a billboard, a checklist of the components, a radio group, a field, a path with Browse, step progress, key hints and the three status meters together. The meters are added to the theme's stage when the theme has one, so every page shows them; a stage node is shared by all pages of the theme and the Layouts screen says so. A meter's `bind` is `engine.meter.<source>`; the engine's progress events feed it, and the Dry-run preview animates the three (free space follows the chosen folder and components, and reads “Low” when the install would leave the drive nearly full).

The Studio's inspector draws one field per property of the node's kind from the schema, typed and grouped (content, layout, behaviour and per-renderer), with the property's help under it, and a value is saved when the field is left or Enter is pressed. The rules behind the fields come from the backend, not from the web view: `list_pickable_files` (the pictures or text files below `installer/` a `source` can name), `list_art_presets` (pixel art an `image` can start from), `list_swatches` (the 16 VGA colours for `tui-retro` and `tui`, a general set for the other looks), `list_placeholders` (the `{names}` a text may hold) and `check_prop` (whether one value suits its property: a number, a choice, a colour as `#rrggbb`, art, items, a condition that parses (the inspector's condition field uses `check_condition` and the flow editor's box instead), a file inside the project). `check_prop` refuses a value that cannot be saved (an error note), warns about one that can (`low-contrast` under 3:1 against the look's panel, `missing-file`, `unknown-placeholder`, `unknown-property`) and, for a colour on a DOS look, says which VGA colour the artboard draws instead (`vga-snap`). A colour edited as a `tui-retro` or `tui` override is saved as that VGA colour; elsewhere the note is shown and the value is kept as typed. A property that an override changes shows a dot, and "Reset to base" removes the override's value.

The Studio's Layouts screen moves nodes by hand through the same rules, which the backend holds: dragging a row of the tree or a node of the preview, or an item of the insert panel (a search box and the node kinds and presets, each drawn small in the current look), shows where it would land (before, after or inside) and why a drop is refused, and each drop is one undo entry. Every drag has a keyboard equivalent: Alt+Up and Alt+Down move among siblings, Alt+Right moves into the previous sibling, Alt+Left out to the parent, Ctrl+C, Ctrl+X, Ctrl+V and Ctrl+D copy, cut, paste and duplicate (nodes travel as JSON), Delete removes and Escape selects the parent. The tree is an ARIA tree with one row in the tab order, and Alt+click in the preview selects the parent of the node hit.

`art` is `{ width, height, scale, rects }` for pixel art, with each rect `[x, y, w, h, colour]`, or `{ viewBox, shapes }` for vector shapes (`rect`, `path`, `circle` with `fill`, `stroke`, `width`). Text properties may hold `{placeholders}` such as `{product.version}`, `{target.id}` and `{install.path}`; a screen fills them from the run's values, and a name with no value stays as written.

Studio and design looks. A target's renderer and theme pick how the Studio draws a layout: `tui-retro` and `tui` the DOS text look (VT323, a cyan title bar, a `░` backdrop, a double-line dialog with its title in the border and a key-hint bar), `win16` the Windows 3.1 look (800 by 600: a flat blue Setup backdrop with the product name, a white dialog in a grey sizing border and a thin black frame, a pale blue title bar with the system-menu box at the left and no close button or taskbar, rounded grey buttons with a heavier default, a black-filled gauge, the bold system font, the status meters as gauges inside the dialog, and no side column, as the Win16 runtime draws it), `win32-classic` the Windows 95 classic look (a blue gradient backdrop with an italic shadowed wordmark, a bevelled dialog with a navy title bar and a teal side panel, sunken lists and the status meters), and `canvas` and `web` the Afterglow look, the Neutral look for the `neutral` theme or a root with `style = "neutral"`, or the Windows 11 look for the `fizz-modern` theme or a root with `style = "win11"`; a `web` or `canvas` preview carries a small badge naming its renderer and draws a `custom` node as “Web content” or “Drawn by the theme on a canvas” (no other difference is drawn: there is no canvas renderer yet). The Windows 11 look is Fluent: an 8px Mica window over a soft wallpaper with a title bar and caption buttons, 4px controls, a rail of steps on the left, switches for optional components, slim progress bars with rounded ends, and the stage's status meters as a band above the footer (the free-space bar carries a “Low” badge). It is light or dark by the system's colour scheme, and the Studio's Colours switch (System, Light, Dark, shown for this look only) pins one. The Afterglow, Neutral and Windows 11 looks share one set of design tokens (shape, shadow and the names of the colours each fills in) and one window structure, so a page reads alike in all three. The example themes are `fizz-dos`, `fizz-win95` and `fizz-modern` (Lieutenant Fizz), `afterglow` (Planboard), `neutral` and `installshield-classic`, a product-agnostic InstallShield-style version of the classic look.

For `tui` and `tui-retro` targets the Studio can also show the real terminal output instead of its own drawing, labelled “Terminal (real)”. The `tui` renderer draws into a ratatui buffer, and `render_cells` returns that buffer cell for cell as a `CellGrid`: each cell has one grapheme (`ch`), a foreground and background colour (`default`, one of the sixteen named ANSI colours, `indexed:N` or `#rrggbb`) and the modifiers bold, dim, italic, underline and reversed. `CellGrid::to_ansi` writes the same grid as an ANSI string. The Studio runs a live session per open screen, in Rust, so the webview keeps no terminal state: opening one takes a target, an install-flow step (or a layout id) and the page state, and each key press returns the new frame, the updated state and what the key did (nothing, a changed value, a chosen button or Esc). In the Dry-run screen a chosen Next, Back or Cancel button moves through the flow. The full-screen preview window offers the same View switch for these targets and opens on the step, target and view that were showing; its terminal is an 80 by 25 cell screen drawn at the largest whole-number zoom that fits. Inside the terminal every key, Esc included, belongs to the installer (Esc cancels back to the first step); `F6` leaves the terminal, after which Esc leaves full screen and closes the window. A session resolves the page as a preview does, and fills `{placeholders}` from the preview's sample values.

Every control has an accessible name, and every renderer supports keyboard-only use. A theme can't turn either off.

## 7 · Scripts

Scripts are Lua 5.4 on modern targets. For DOS and Win16 the CLI compiles them for the retro runtime's Lua-compatible subset and refuses features it lacks. A script names the capabilities it needs; everything else is refused.

| Hook | When | May change |
|---|---|---|
| `detect(page)` | A page opens | Page fields |
| `validate(page)` | Before Next | Nothing; returns problems |
| `on_commit(plan)` | Plan is built | Adds plan operations |
| `on_uninstall(plan)` | Uninstall plan is built | Adds plan operations |

Table 3. Hooks.

Modules: `li.env` (`get`, `os`, `arch`), `li.fs` (read; writes only through the plan), `li.ui` (`note`, `dialog`), `li.plan` and `li.net` (needs `net`). A script names its capabilities in a header comment (`-- capabilities: env, ui`); there is no `require`, and the modules are globals. A page's fields are in `page.fields`. `li.retro.sound` and `li.retro.video` are designs only.

## 8 · Plan operations

A plan is an ordered list of operations. Each records enough to undo itself before it runs.

| Operation | Undo |
|---|---|
| `mkdir`, `copy`, `write_file` | Remove what was added; restore what was replaced from the journal |
| `write_ini`, `write_json` | Restore the earlier contents |
| `shortcut`, `file_type`, `url_scheme` | Remove the registration (a shortcut in `startup` is removed with the others, and recorded in the receipt like them) |
| `uninstall.pre` | None: it runs before the other operations are undone, and reverting it changes nothing |
| `registry.set` (Windows) | Restore or delete the value |
| `path.add`, `service.install` | Remove the entry; stop and remove the service |
| `os.register` | Remove the Add/Remove Programs entry or package database record |
| `prereq.webview2` (Windows) | None: WebView2 is shared by other apps and is never removed |
| `tauri.wrap` (Windows) | Run the product's own uninstaller silently and in place, then remove `uninstall.exe` and the publisher key it leaves |
| `receipt.write` | Always last; never undone, only replaced |

Table 4. Operations.

`uninstall.pre` is a program the installer runs before it removes or replaces a file: an uninstall runs it first, and an update, a modify or a repair runs it first when it is about to replace or remove a file (a repair with nothing to restore does not). A running helper holds its program open, and Windows refuses to delete a running program (error 5 or 32), so the product stops the helper here (`HOSTLINK.EXE /quit`). The program runs as `run args`, with `run` below `{install}` on the Windows 95 runtime and any path with a placeholder in the engine; it waits up to `wait_ms` milliseconds for it (0 starts it and does not wait). It fails when it cannot be started, exits with a code other than 0 or is still running when the wait ends, and a failure stops the work before anything is removed, unless the entry says `ignore_failure = true`. An install records it in the plan (the last operation before `receipt.write`, so an undo reaches it first) and in the receipt, which carries it to the later run; a first install runs nothing. Only the engine and the Windows 95 runtime perform it. The DOS and Windows 3.1 runtimes cannot start a program, so `liminst check` reports `uninstall-pre-unsupported` and the build leaves it out with a warning. A batch file works wherever `CreateProcess` accepts one (Windows NT and later); a program should be an `.EXE`.

**Delete at restart.** A file that is still in use when an uninstall removes it is not an error where the machine can say "later". The Win32 runtime tries for about four seconds (a program that has only just exited), then asks Windows to remove it the next time it starts: `MoveFileEx` with `MOVEFILE_DELAY_UNTIL_REBOOT` on Windows NT, 2000, XP and later and ReactOS, which adds it to `PendingFileRenameOperations`, and on Windows 95, 98 and Me, which have the function and not the flag, a `NUL=` line in the `[Rename]` section of `WININIT.INI` in the Windows folder, with the short form of the path. A folder that holds only such files is asked for too (Windows NT and later; Windows 95, 98 and Me leave the empty folder). The uninstall carries on, writes a log line for each (`removed at restart: path`) and tells the person once at the end: "1 file is still in use. Windows will remove it the next time it starts." The engine does the same for a machine that can schedule a removal (the simulated machine does; the real machine of the Linux engine says no, so a locked file there is the error it always was), keeps a file's folder for the restart when only such files are in it, and `uninstall` returns the paths in its report. The receipt is removed with the install, so what is waiting is recorded by the system's own list and in the uninstall's report, not in a receipt that no longer exists.

A `registry.set` value may be written `dword:xxxxxxxx` (a `REG_DWORD`, as in a `.reg` file), and a `{placeholder}` in a value is resolved when it is written; the receipt keeps the placeholder form. On Windows the value goes to the real registry (§15); a key is `HKLM\...` or `HKCU\...`, opened in the 64-bit view (so `HKLM\SOFTWARE\WOW6432Node\...` is the 32-bit view's data, as Microsoft documents the WebView2 key), and `HKLM32\...` or `HKCU32\...` opens the 32-bit view of the path after it. `prereq.webview2` and `tauri.wrap` are the Windows operations of a Tauri product (§15). Each records what it did in the receipt: the version the WebView2 step found and whether it ran an installer, and the uninstall entry the wrapped setup left.

The DOS runtime performs `mkdir`, `copy`, `write_ini` and `shortcut` (a launcher batch file), then writes the receipt. File types, URL schemes and `PATH` entries are skipped with a build warning. The Win32 runtime (`windows-x86` with `win32-classic`) performs `mkdir`, `copy`, `shortcut` (a `.lnk` in a Start menu folder named for the product) and `file_type` (the product's own association in `HKEY_CLASSES_ROOT`, with what it replaced kept in the receipt), adds the product to Add/Remove Programs and keeps an uninstaller in the install folder; it also makes a shortcut with a command line and one in the Startup folder (compiled format 6), runs `[[uninstall.pre]]` before an uninstall or an install over an earlier one removes or replaces a file, and leaves a file that is still in use for the next restart; it skips URL schemes and `PATH` entries with a build warning, and `detect-sound` (see [docs/retro-win32.md](docs/retro-win32.md)). The Windows 3.1 runtime (`win16-x86`) performs the same operations with Program Manager items for shortcuts and `file_type` as a line in the `[Extensions]` section of `WIN.INI` (`ext=PROGRAM ^.ext`, three-letter extensions only), announced with `WM_WININICHANGE` (see [docs/retro-win16.md](docs/retro-win16.md)). The Windows 3.1 and Win32 runtimes copy a `{windows}` or `{system}` file to the folder `GetWindowsDirectory` or `GetSystemDirectory` names (`C:\WINDOWS\SYSTEM` on Windows 3.x, 95, 98 and Me; `System32` on Windows NT and later, which a 32-bit program on 64-bit Windows reaches as `SysWOW64`). A file already there that no earlier install of this product put there is copied to `BACKUP\WIN\` or `BACKUP\SYS\` in the install folder before it is replaced, and is put back when the install is rolled back or removed.

**The uninstall's pages.** A retro uninstall runs the project's `uninstall` flow (or just does the work when it has none), and every page speaks of the product, never of a template: the bundled layouts use `{product.name}` binds, not a sample's name. The step caption of a native window (`Step N of M`) counts the pages of the running flow only, so the uninstall flow's `done` step is the last page of its own flow ("Step 2 of 2" for confirm, copy and finish) even though the install flow has a step of the same id. The bundled project templates end the uninstall flow on a `removed` layout ("{product.name} has been removed", no launch option), and each look (classic, DOS, modern) has its own; a project that reuses the install `done` layout there is where a finish page can offer to launch what was just removed. The templates' stand-in `LICENCE.TXT` keeps its marker line ("This file is a stand-in."), which is what the checks look for.

## 9 · Lifecycle and receipts

| Command | Starts from | Does |
|---|---|---|
| install | Nothing, or an older receipt | Runs the install flow |
| update | Receipt and feed | Downloads changed files, keeps choices |
| modify | Receipt | Adds or removes components |
| repair | Receipt | Checks hashes, restores what is missing or changed |
| uninstall | Receipt | Undoes the recorded operations in reverse |
| launch | Receipt | Starts the app, offering an update first if the feed has one |

Table 5. Lifecycle commands.

Example 1. A receipt, shortened.

```json
{ "version": 1, "product": "hq.liminal.lt-fizz", "installed": "1.0.0",
	"target": "windows-x86_64:canvas", "scope": "user",
	"feed": "https://example.org/feed.json", "channel": "stable",
	"components": ["game", "levels"],
	"operations": [ { "op": "copy", "to": "{install}/FIZZ.EXE", "sha256": "…" } ] }
```

A receipt also records `updates`, the product's `[updates]` section at install time (absent on older receipts, which the installer updates), and a wrapped install's `external` entry inside its `tauri.wrap` operation (§15).

Receipts are kept in `{install}/.liminal/receipt.json` and indexed per user and per machine, so the Hub can find every installed product. The retro runtime writes the same data as `INSTALL.LIR`: a text file of `LIR 1`, `product=`, `version=`, `target=`, `dir=`, `components=` lines and one `D` (directory made), `F name size crc` (file, with a CRC-32), `I` (INI) or `B` (launcher batch) record per line; the Win32 runtime adds `X` (a file of the uninstaller, below the install directory), `S` (a Start menu shortcut, by full path) and `R` (the Add/Remove Programs registry key), and writes `D` records of directories outside the install directory by full path, as the DOS runtime does for a parent it made. The Windows 3.1 runtime adds `X` records for its kept uninstaller (`UNINST.EXE` and `UNINST.DAT`), `G group|item` (a Program Manager item) and `P group` (the group was made by this install, so the uninstall deletes it; a group that was already there is left, with the items that are not ours). The Win32 runtime also writes `U run|args|wait_ms|ignore` (a program to run before the files go; the full path of the program, the command line, the wait in milliseconds and `1` to ignore a failure; escaped as the `A` record is), and a shortcut in the Startup folder is an `S` record like the others. A file type a retro install registers adds `A ext|prog_id|exe|previous` (the extension without its dot, the registered name, the full path of the program that opens it and what owned the extension before; the last field is left out when nothing did, and `%`, `|`, CR and LF are written `%25`, `%7C`, `%0D` and `%0A`). The uninstall puts `previous` back only while the extension still names this program, so a choice the person made since is left alone, and takes the type's own keys either way; a second install over the first keeps what the first one replaced. A file outside the install folder is an `F` record by full path, and a file it replaced is `O path|backup` (the full path, then the copy below the install directory, escaped as in `A`). The uninstall removes the `F` file, then copies the backup back, removes the copy and removes `BACKUP` when it is empty; a second install over the first keeps the first's `O` record and does not back up its own file. `components=` lists the components that were installed, required ones included, so an unticked optional component is absent from it and from the records; the uninstall follows the records and removes nothing that was not installed. A reader that does not know a letter ignores the line. It records CRC-32, not SHA-256; uninstall removes the files, then the directories it made when they are empty. See [docs/retro-dos.md](docs/retro-dos.md).

## 10 · Platform integration

| Platform | Apps list | Shortcuts and file types |
|---|---|---|
| Windows 95–11 | Uninstall registry key (`UninstallString`, kept `UNINST.EXE`) | Start Menu and Startup .lnk (`IShellLink`, with arguments), ProgIDs |
| Windows 3.1 | A kept `UNINST.EXE` and an "Uninstall" item in the group; `SETUP /U` from the media too | Program Manager group (DDE) |
| Linux, FreeBSD | Package database for native packages | XDG desktop entries (autostart entries for `startup`), shared MIME info, icon theme |
| macOS | `pkgutil` receipt for .pkg | /Applications, Launch Services |
| DOS | None | Optional batch launcher |

Table 6. Where each platform's registrations go.

## 11 · Feeds

```json
{ "version": 1, "publisher": "Liminal HQ",
	"products": [ {
		"id": "hq.liminal.planboard", "name": "Planboard",
		"channels": { "stable": "0.9.0" },
		"releases": [ { "version": "0.9.0", "artefacts": [
			{ "target": "linux-x86_64:canvas", "kind": "payload",
				"url": "https://example.org/planboard-0.9.0-linux.lip",
				"size": …, "sha256": "…" } ] } ],
		"themes": ["afterglow"] } ] }
```

A feed is published with a detached signature at `feed.json.sig`: the Ed25519 signature, as hex, over the exact bytes of `feed.json`. Clients check it against the pinned key before reading anything else, and refuse a feed whose version or timestamp goes backwards (the runner remembers the last feed it verified). An artefact's `url` may be an `http(s)` URL, an absolute path, or a path beside the feed. A feed may also carry a `themes` section that lists shareable themes (see D8 in [docs/decisions.md](docs/decisions.md)).

## 12 · CLI

| Command | Purpose |
|---|---|
| `init` | Create `installer/` in a product repository from a project template (`--template ID`, default `neutral`; `--param name=value`, repeatable; `--dry-run` lists the files and writes none; `--force` overwrites) |
| `template list`, `template show ID` | List the bundled templates (and those in `--templates-dir DIR`, a folder of `project/<id>/`, `page/<id>/` and `theme/<id>/`), or show one: its parameters, defaults and files |
| `check` | Validate the project for every target |
| `preview --target t` | Dry run; prints the plan the engine would build, and draws each step. `--show tree` prints the install tree instead (what lands where, with sizes, registrations and the disks it ships on; `--components a,b` ticks optional components; `--json` prints the Studio's own answer; D171) |
| `build --target t` | Write the themed and native outputs for a target; `--json` prints the build report |

`--target` takes the `os-arch` id, which finds the first target of that id, or the `os-arch:renderer` form to pick one of several targets that share an `os-arch`, such as `windows-x86_64:web`. A renderer the command cannot draw (`web`, `canvas`) is previewed as text with the `tui` renderer.
| `keygen` | Make an Ed25519 key pair: `<out>.key` (secret) and `<out>.pub` (public, as hex) |
| `feed add` | Add the built release to a feed; `--sign-key` signs it |
| `theme pack` | Package a theme for sharing; `--sign-key` signs it |
| `studio --mcp` | Serve the project to agents over MCP, with no window; `--port` picks the port |
| `lpk pack`, `list`, `unpack`, `verify` | Make, list, unpack and check a Liminal Pack (`.LPK`, [docs/lpk-format.md](docs/lpk-format.md)); `pack` takes `--volume-size` (a number, `k`, `m` or `floppy-1440`), `--first-volume-size`, `--chunk-log2`, `--target` and `--fixed-time`, and writes `NAME.LPK`, `NAME.L02` and so on when the pack spans volumes; `verify` exits 2 on the first damaged chunk, file or missing volume |
| `import tauri [PATH]` | Import a Tauri 2 `tauri.conf.json` into the project (§15); with no `PATH`, the one `[tauri] config` names; `--json` prints the report |

Table 7. `liminst` commands.

**Media commands (planned).** `build --media <id>` builds one `[[media]]` entry (a disk or disc that holds several targets) in place of `-t`, and `media plan <id> [--json] [--exclude c] [--include c]` prints the plan the Studio's Media screen draws: the volumes, every file's raw, packed and on-disk size, the per-component switch deltas and the warnings of §13. Both are written in `li-media`, not in `li-cli`, so the CLI, the Studio and the MCP tools run the same code (D83). Neither exists yet.

`check` loads the project with the engine and reports the CLI's checks (flows, themes, layouts, accessible names, components) with the engine's condition, component and hook checks. `preview` prints the engine's Plan phase against a simulated machine, so it shows the same operations, hashes and script hooks an install runs. Exit codes: 0 success, 1 the project has errors, 2 the command could not run.

`build` outputs, by name: for a `tui-retro` target, `zip` and `floppy-1440` (`SETUP.EXE`, `SETUP.LPK`, a Liminal Pack that holds the compiled project and the files, and `README.TXT`, also written loose under `dos/`; `--dos-runtime PATH` names a prebuilt `SETUP.EXE`, else one is found or built from `dos/`; a payload too big for a floppy is reported, and disks do not span yet); for the others, `lip` (the payload and bundled project, §14), `run` (with `--engine PATH`, a themed self-extracting installer that carries the runner and the `.lip`; without it, a `.run` that only extracts the files and a receipt), and the native formats `deb`, `rpm`, `arch`, `msi`, `msix` and `pkg`. A themed `run` also writes its `.lip`, which is what `feed add` publishes. `feed add --sign-key FILE` writes `<feed>.sig`; without a key it removes a signature that no longer matches. `theme pack --sign-key FILE` writes `<archive>.sig`, the hex signature over the archive. For a `web` target, `web` is built by default (and any other output the target lists): a `web/` folder with the runner, `payload.lip`, the project files and `manifest.json` (and, for a Windows target with a runner, `<slug>-<version>-setup.exe`, §14); `--web-runner PATH` names a built runner, `--build-web-runner` runs `bun run --cwd apps/runner tauri build --no-bundle` first, and without either the folder holds a placeholder (§14).

**One build library.** `liminst build`, the Studio and the MCP server all build through the `li-build` crate (D156), which holds the builder (`BuildRequest`, `Builder`, `NativeBuilder`, the DOS, Win32 and Windows 3.1 outputs, and the web bundle), the checks a build refuses on (`check`, `diag`) and the loaded `Project`; `li-cli` keeps the argument parsing and the printing and re-exports them. `li-build` has no UI dependency. `build --json` prints a `BuildReport` in place of the lines: the target (`os-arch:renderer`), the version, the output folder, the artefacts (`kind`, `path`, `bytes`, `sha256` for a file, `note`), the compiler's warnings, and the findings of the checks that ran first. A build writes into `<out>/.partial-<n>/` and moves the result into place only when it has finished, so a failed or cancelled build leaves the last good outputs as they were (D157). A caller may pass a `Progress` (the stage, the item, bytes done and the log) and a `Cancel` token, checked between stages and between files; a child tool (`build.sh`, `bun`) runs in its own process group and the group is ended on cancel. The runtime's `SETUP.EXE` is found in one place (`runtimes::find`: the named path, `LIMINST_<DOS|WIN32|WIN16>_RUNTIME`, then the checkout's `dos/dist`, `win32/dist` and `retro/win16/out`, found by walking up), and the same call serves the Studio's media planner and real render (D158). The CLI may run a checkout's `build.sh` for a runtime that is not built (`allow_runtime_build`); the Studio does not, and a missing runtime is an error that names the three ways to supply one. `target_catalogue()` lists the `os-arch` ids (their family, which renderers suit each, whether each is verified or a placeholder such as macOS) and `outputs_for(target)` lists the outputs of a target (the tools each needs and whether they are present, and whether the build writes the finished file or only what a vendor tool turns into one); `check` reads its renderers and `build` its output names from those tables (D159). A finding may carry an `at` that names the component, rule, target, flow, step, layout or output at fault. `JobTable` runs a job on a worker thread, with a state (`running`, `done`, `failed`, `cancelled`), progress, cancel, the last 200 log lines and a result kept until it has been read twice or the project closes.

Example 2. A CI job.

```yaml
- uses: liminal-hq/installer-action@v1
  with:
    targets: windows-x86_64,linux-x86_64,dos-x86
    sign-key: ${{ secrets.FEED_KEY }}
    feed: feed/stable.json
```

The **Liminal Pack** (`.LPK`) is the pack format the retro runtimes read, specified byte by byte in [docs/lpk-format.md](docs/lpk-format.md) (D47 to D50). A pack is one or more volumes. Each volume has a 48-byte header and a 32-byte footer with CRC-32s; volume 1 has the directory of files (8.3 and long names, size, DOS date and time, attributes, CRC-32, the flags `EXECUTABLE`, `REPLACE_IF_NEWER` and `SHARED`, and a target mask). File data is in chunks of at most 32 KiB, each stored or raw deflate, so a 16-bit unpacker needs one 32 KiB buffer. A set of disks is a set of volumes: a chunk is never split across two, a next-volume marker ends a volume in the middle of a file, and the reader asks its caller for each volume. The reader (`li-lpk`, `no_std`, no allocation) refuses any damage with a typed error and never hands on a chunk that failed its checksum. The format has a major and a minor version: a reader accepts every minor of its major and refuses must-understand flags it does not know.

## 13 · Studio API for agents

The Studio serves MCP on `127.0.0.1`, protected by a token, as the Planboard server does. There is no GraphQL API (D26). The Studio prints the address at start and never the token; Preferences shows it on request, copies it and replaces it, and a client holding the old one is refused from then on. The server runs only while `mcpEnabled` is on. Every change goes through the same undo history as a person's. When the server cannot start, such as when its port is taken, the Studio says why in the agent card and in Preferences under Agents.

**Undo history.** One list of entries for the person and for agents. An entry holds the changes to one or more documents (a flow, a layout, a script, the Tauri files, the media entries, a whole theme folder) and is undone and redone as one: undo restores the last change first, redo replays the first first, and a write that fails half way puts back what it had written and leaves the cursor where it was. The history keeps at most 200 entries and 64 MiB of documents (each entry counts its before and after), dropping the oldest; the newest entry is always kept so that it can be undone. A change event names every document it changed (`docs`).

`liminst studio --mcp` serves the project given by `-C` the same way with no window, until Ctrl+C. It listens on `127.0.0.1`, on `--port` or a free port. Its first two lines of standard output are `Studio MCP server: <url>` and `Token: <token>`; this is the one place a token is printed, it is new on every run, and it is never logged. The undo history lives in memory for the run, and every change is written to the project's files at once.

| Tool | Purpose |
|---|---|
| `get_project`, `list_targets` | Read the project and its variations |
| `get_flow`, `update_flow` | Read and patch a flow graph |
| `get_layout`, `update_layout` | Read and patch a layout, for one renderer or all |
| `list_layouts` | Every layout in the order a flow shows them (shared first, then each theme), with its file below `installer/`, its step position, whether it is a theme's stage, and the other layouts of the same name |
| `get_node_schema` | The layout node schema: every kind, the properties each reads and the children each container accepts; needs no open project |
| `list_binds` | The binds a node of one kind can take, each with a one-line description; the node's `bind` is free text, so any other value is also accepted |
| `list_pickable_files`, `list_art_presets`, `list_swatches`, `list_placeholders` | What the inspector's pickers offer: project pictures or text files below `installer/`, pixel art presets, a look's colours (the 16 VGA colours on a DOS look), and the `{placeholders}` a text may hold; the last three need no open project |
| `check_prop` | Whether one value suits a node property (type, choice, colour with its contrast and VGA snap, art, items, condition syntax, file path); returns `ok`, notes with codes and the normal form of the value |
| `move_node`, `insert_node` | Move a node of a layout to another place, or insert nodes, as one undo entry: `placement` is `inside` (last child), `before`, `after` or, for an insert, `auto` (inside the target when it takes them all, else just after it). Checked against the node schema: the root does not move, a node does not go into itself and a container takes only the kinds the schema lists; a refusal says why and changes nothing. Returns the layout and the node's new path |
| `read_script`, `write_script`, `test_script` | Work on scripts and run their tests, optionally against one target; a test's report carries, for each hook, its summary, its lines and the page `fields` it set (`detect`) |
| `get_script_step` | The first step whose `on_enter` names a script file (as `path` or `path#hook`), with its flow and hook, or null (D176) |
| `check_script_syntax` | Check Lua source without running it: syntax errors and warnings |
| `run_preview`, `get_preview` | Dry-run a target; get the plan, problems and a screenshot of each step. The target asked for is kept and rerun after each change (D166, below) |
| `tui_render`, `tui_key` | Open a live session on a `tui` target's page and press keys in it; get the real terminal screen as text and ANSI (and the cell grid on request) |
| `get_compiled_page` | What the real runtime of a retro target puts on a page, read from the real `li-retro` flow run on the host: title, "Step n of m", every widget (kind, text, values, check and radio states, enabled buttons), the DOS cells, the layout nodes the runtime does not draw and the compiler's warnings (D146) |
| `real_render_tools`, `real_render_key`, `real_render`, `real_render_status`, `real_render_cancel` | Run the real runtime headless to one page (Wine and Xvfb, DOSBox) as a cancellable job; the picture is cached by a key over the compiled pack, the runtime's bytes, the step and the page state, so a changed key means the held picture is stale (D147). Linux only |
| `get_build_plan`, `build_target`, `build_all`, `build_status`, `build_cancel`, `list_builds`, `get_build_runtimes`, `set_build_runtime` | Build from the Studio as `liminst build` does, on a cancellable job (D157, D158): what a build needs and whether it can start; build one target or all of them and poll its phases, bytes, log and per-target report (each output's path, size and SHA-256) or causes; stop it; and name the `SETUP.EXE` or runner a build carries |
| `get_tauri`, `import_tauri`, `update_tauri_settings` | Read the Tauri state (import, drift, product fields, WebView2, Windows mode, updates); import a `tauri.conf.json`; change `windows`, `overrides`, `webview2` and `updates`. Each change is one undoable entry (§15) |
| `list_templates`, `check_template`, `preview_template`, `plan_template`, `apply_template`, `new_theme` | List the templates of a kind with their parameters (project templates in the gallery's `order`); say which answers do not fit their parameters (`check_template`, no open project needed); draw a project template's first page for the target its `preview.json` names, with samples for answers not given yet (`preview_template`, writes nothing); say what one would write without writing it; apply a page template (after a step, with clashing ids renamed), a theme template or a project template; make a theme from a theme template. Applying a page or a theme is one undoable entry across every file it writes (§13 history below, D141) |
| `check_condition`, `move_step` | Check a condition with the engine's parser (the error and its span, components it names that the project lacks, and what could be typed next); move a step before or after another, rewiring `next` and refusing across a branch or the commit step |
| `walk_flow`, `compare_flow_targets` | The Flow screen's walk-through (D169). Walk a flow for a scenario (`target`, optional `components`, `state` and `system` values as text, JSON read as JSON) with the Dry run's own walker: each step reached with `taken`, its place on the path (`number`), the `when` that skipped it (`skipped_because`), for a branch the condition that held and where it went (`branch_taken`), and the layout it draws or `screen_missing`; nothing is saved. Compare walks a flow for every target with its default scenario and answers `shown`, `skipped` (with the `when`), `missing_layout` or `not_reached` for each step and target |
| `list_themes`, `get_theme`, `update_theme`, `import_asset`, `remove_asset` | The Themes screen's calls (D145). List the themes with the targets that use each; read one (its `theme.toml` as written with its comments, its pages, music, assets with what uses each, the Win32 side picture with the wizard's size and how light its foot is, and the findings `bad-side-image`, `light-foot`, `missing-music` and `missing-layout`); change it with a format-keeping edit (`name`, `renderers`, `fallback`, `pages`, `music`, `side_image`, or `toml` to replace the file); copy a file into its folder (a replacement of the side picture must pass the `bad-side-image` check) and remove one. A `theme.toml` change is one undoable entry; an asset up to 1 MiB is one undoable entry, and a larger one is written with no entry and the result says `undoable: false` |
| `get_install_tree` | What lands where for a target with `components` ticked: the roots by placeholder with a sample path, every folder and file with its size, component and disks, the registrations (shortcuts, Program Manager items, file types, registry values, programs to run before an uninstall, the receipt), the totals against the sample machine's free space and the notes. A modern target is the engine's plan; a retro target is the real `li-retro` install of the compiled project run on the host, with the operations the retro build drops struck through (`dropped`) and labelled with the check's code. A file that is not staged has no size and counts as unknown. `against` compares with another choice of components (D171) |
| `target_catalogue`, `outputs_for`, `list_dest_placeholders`, `list_shortcut_places` | The lists the editors offer, from the tables `check` and `build` read: the `os-arch` ids with their renderers and whether each is verified; the outputs of a target with the tools each needs and whether they are installed; the folders a destination may start with on a target and the places a shortcut may go, each with the `check` code and reason when a target refuses it |
| `get_components`, `add_component`, `update_component`, `move_component`, `rename_component`, `split_component_for_target`, `remove_component` | Read and edit `components.toml`. Each edit is a format-keeping change and one undo entry; a generated component (`origin = "tauri"`) is refused. A rename also rewrites a medium's `exclude`; a removal takes the name out of it. Flow conditions that name the id are listed in the answer and not rewritten, and a removal lists the staged files only that component used. `split_component_for_target` gives one target a copy (`<id>-<target>`, after the original) that applies to it alone, while the original keeps the other targets, as one undo entry (D188) |
| `get_targets`, `add_target`, `update_target`, `move_target`, `rename_target`, `remove_target`, `set_target_components` | Read and edit the `[[target]]` tables of `installer.toml`, each as one undo entry. A rename writes the new id into the components' `targets` lists and the media that name it; a removal takes the id out of them (a component that named only that target keeps naming it and the answer says so). `set_target_components` writes the components' lists: leaving a component out of a target names the other targets, naming every target gives it an empty list again, and a component that would apply to no target is refused. A target is named as `os-arch`, or `os-arch:renderer` where two targets share an id |
| `match_sources`, `expand_component`, `expand_target` | What a rule's `from` matches for a target with sizes; where each file of a component lands (source, whether it is staged, destination as the plan writes it and with the target's sample folders, size); the same for every file a target gets, with bytes per root and the media that carry the target |
| `list_unstaged`, `stage_files`, `stage_status`, `stage_cancel`, `list_staged`, `unstage_files`, `refresh_staged` | Get the product's files into `installer/dist/`. `list_unstaged` is one row per rule and target that `check_project` says matches nothing. `stage_files` copies picked files on a job (a folder for a tree), keeps the product's name for an exact source and points the rule, its shortcuts and its file types at it as one undo entry (`mode` `rule_name` keeps the rule's name instead), refuses to overwrite a different file without `replace`, warns when the rename of a shared rule reaches other targets (and `list_unstaged` rows name them in `shared_with`), and warns about a name that is not 8.3 on a DOS or Windows 3.x target; the copy goes to temporary names and is moved into place together, so a cancel leaves `dist/` as it was, and the copied bytes are not in the undo history. `list_staged` lists every file below `installer/dist/` with the rules that use it, where it came from on this machine and whether that changed, and says once when the folder is in a git checkout and not ignored; `unstage_files` and `refresh_staged` remove files and copy again from their origins |
| `get_history` | The undo history: each entry's label, source, every document it changed and whether it is applied |
| `check_project` | The same checks as `liminst check`, each finding with its `code` and, where it knows, the component, rule, target, step or layout at fault in `at` |

Table 8. MCP tools.

**Staged files raise a change event (D187).** A copy that ends, `unstage_files` and `refresh_staged` send a change event of kind `files` (no document, no preview rerun, `source` of the caller) once the files are in place, as an edit sends `edit`, so a window open on the project re-reads its checks, unstaged list, components and targets without being asked and without polling.

**The dry run follows edits (D166).** `run_preview` makes its target the one the Studio follows. After every change event except `open` (an edit, an undo or a redo, from a person or an agent) the Studio reruns that preview on a worker once the changes have been quiet for 300 ms, so a burst of edits makes one run. A newer change, or a `run_preview` asked for by hand, cancels a run still to come, and a run that ends after one is dropped. The change event carries `preview_rerun` (the target it will rerun), and the result is a `studio://preview` event: `outcome` `done` with the `preview`, or `failed` with `error` (`{ kind, message }`); `get_preview` holds the new preview once a rerun is done. A failure keeps the last good preview where it is shown. Opening a project forgets the target, so nothing reruns until a preview is asked for. The `previewAutoRun` setting (on by default) turns the rerun off. The Studio window runs the preview on the Dry run's first visit and has Run again beside the target.

**Builds.** `build_target` and `build_all` call `li_build::build_target`, the function `liminst build` calls, so the outputs and their bytes are the CLI's, written to `<root>/build/<target id>/` (no second implementation: the window is a view over these tools). Each runs as a job: it returns at once with a `job` id (or, with `wait`, when it ends), and `build_status` answers with `state` (`pending`, `running`, `done`, `failed`, `cancelled` or `refused`), `phase` (`check`, `compile`, `pack`, `runtime`, `write` or `package`), the bytes done and total of the current item, the last 200 log lines and one `results` entry per target. The shell also sends every change of a build as a `studio://job` event carrying the same status (a phase at once, bytes and log lines at most ten times a second). A build writes to `<out>/.partial-<n>/` and moves the result into place only when it succeeds, so `build_cancel`, a failure or a refusal leaves the last good outputs as they were. A build all builds one target at a time in the order `installer.toml` lists them, carries on after a failure, stops after the target it is on when cancelled, and ends with a `message` such as `Built 3 of 6 targets; failed: win16-x86:win16`. Two builds of one target do not run together.

The Studio window shows a build's result with one more command that has no MCP tool, because an agent cannot open a file manager and gets the paths from `build_status` instead: `reveal_build_output(path)` shows a file or folder in the file manager, and only a path inside the `out_dir` of a build of this session (without `..`) is shown (D173). The Build panel asks `get_build_plan` before it starts one, so the errors, the missing runtime and the version prompt come from the same answer an agent reads.

Before it starts, the checks `liminst build` refuses on run. With errors nothing starts: the status is `refused` and each result carries the errors as `causes` (`kind` `check_error`, the finding's `code`, and `at` naming the component and rule, target, step, layout or output at fault). A failed build's cause is mapped the same way: `missing_source` at the component and rule, `compile_error` at the flow and step where the compiler says so, `runtime_missing` and `runtime_unreadable`, `tool_missing`, `tool_failed` and `io`; a finished build lists an output it left out, such as a floppy image the files do not fit, as `output_not_built` at that output. `get_build_plan` gives the same errors as `blocking` before the button is pressed, with the version it would use, `needs_version` (a project that reads its version from a git tag and has none) and the status of each runtime the target carries. A build with `needs_version` is refused as invalid input unless `version` is given; `save_version` then writes it as the product's literal `version`, keeping the file's layout and comments, as one undo entry.

The Studio never builds a runtime (`allow_runtime_build` is off). A target's `SETUP.EXE` comes from the path named in Preferences (`set_build_runtime`), then the runtime's environment variable (`LIMINST_DOS_RUNTIME`, `LIMINST_WIN32_RUNTIME`, `LIMINST_WIN16_RUNTIME`), then this repository's own build found from the project, the working folder or the program. Real render and the media planner look the same way (D181). When none is found, the build fails with a `runtime_missing` cause whose message names the three ways to supply one; the person picks a file, which is kept in Preferences. The Windows 3.1 runtime stays optional, as in the CLI. `get_build_runtimes` lists each runtime (`dos`, `win32`, `win16`, `web-runner`, `engine`) with what Preferences names and where it was found.

The Studio runs the engine itself, not a stand-in. `check_project` is one set (D161): the checks `liminst check` and `build` run (`li-build`'s own and the engine's: condition syntax, components named in conditions, hooks and built-in actions), in the CLI's wording, plus the findings only the Studio makes: a rule that matches nothing as the engine's error (`missing-source`, worded "no file matches the pattern for target …" with `{target}` filled in), a script that does not define the hook a step names (`missing-hook`) and a flow error with its step. A finding carries its `code` and an `at` naming the component, rule (its `from`), shortcut, file type, target, flow, step, layout or output at fault, so an editor marks the row; findings with one code and one place are one finding, and the narrower place wins. The checks run over the files on disk, which every change writes through. `run_preview` takes a target as `os-arch:renderer` and returns the engine's Plan phase against a simulated machine, with the problems found and one screen per step. The flow is walked as that target would walk it: a step whose `when` is false is listed as skipped and has no screen, a `branch` takes the first branch whose condition holds (else `next`), and a page's `detect` hook runs first against sample state. Each step carries `layout_tree`, the layout as the target's renderer draws it (its `@renderer` overrides applied, list references such as `items = "components"` expanded, `LICENCE.TXT` read in) and the page `state`; the preview also carries the target's `renderer` and `theme`, the `product` and sample `vars` for `{placeholders}`. The Studio draws each step from these as the rich screen of the target's look. `tui` targets also carry the renderer's text dump as a SVG, shown as a collapsible text version, and that dump fills `{placeholders}` from the same values. A step with no layout for the target has none. A theme's own layouts, in `themes/<id>/layouts/`, are listed and edited as `theme/id`. `tui_render` takes a `tui` target, a `page` (an install-flow step or a layout id), optional `state`, `keys` to press first, a size (`cols` and `rows`, 80 by 24 by default) and `close`; it returns a `session` id, the screen as `text` and `ansi`, the `focus` (what the focused control is, as a screen reader would say it) and the page `state`. `tui_key` presses `key` or `keys` in that session and also returns the `outcome` of the last key (`none`, `changed`, `activate` with the button's action, or `cancel`); `close` frees the session, and the oldest of 32 open sessions is dropped when more are opened. Both accept `grid` to add the cell grid. Keys are single characters or names such as `Tab`, `BackTab`, `Enter`, `Escape`, `ArrowDown` and `Space`. `test_script` runs the source it is given, which may be unsaved, in the script sandbox against a sample page (`install.path`, `components`) and a sample plan, calling each hook the script defines. With a `target` (`os-arch:renderer`) the sample is that target's: `li.env.os()` and `li.env.arch()` answer with the target's own, `li.env.get` also knows `target`, `install` and `version`, and `components` is what the target gets. Without one, a fixed sample is used. The report lists the target, the hooks present, the modules the script's capabilities open, any capability denial or script error as a problem, a line for each hook's result, each field `detect` set, each problem `validate` returned and each operation a hook added, and one entry per hook that ran (`tests`: the hook, whether it passed, a one-line summary and what it listed).

`check_script_syntax` compiles the source in an empty Lua state without running it, so no hook is called and nothing in the script executes. A syntax error comes alone, with its line and the column of the token Lua stopped near. Otherwise it returns warnings, each with a line, column, span and code: `undeclared-capability` (a `li.*` module used without the capability that opens it, reported at its first use), `unknown-capability` (an error, in the header), `unknown-module`, `unavailable-module` (`li.retro.*`, designs only), `sandbox-global` (`require`, `pcall`, `io`, `os` and the other globals the sandbox removes), `hook-parameter` (`on_commit` and `on_uninstall` take `plan`; `detect` and `validate` take `page`) and `retro-subset`. The retro Lua subset lacks `li.net`, `utf8`, `string.pack`, `string.unpack`, `string.packsize`, `goto` and `<close>` variables.

**Errors.** A failed Studio call, whether a Tauri command or an MCP tool, carries `{ "kind": …, "message": … }`. `message` is for a person; `kind` is for code and is one of `not_found` (a document, target, tool or file does not exist), `invalid_input` (an argument or document is not acceptable), `io` (a file could not be read or written), `project` (no project is open, or there is nothing to undo), `script` (a script could not be tested), `backend` (the engine failed), `agent` (the agent server could not do it) and `internal` (the shell failed). A Tauri command rejects with that object. A JSON-RPC error carries it in `error.data`, so an unknown method is `not_found` and a missing `name` is `invalid_input`. A tool that fails returns a result with `isError: true`, the message as text and the same object in `structuredContent`. The Rust types that cross these boundaries are exported to TypeScript with ts-rs into `packages/protocol` (`@liminal-hq/installer-protocol`), which the Studio UI imports.

### The Themes screen

The Themes screen is the eighth screen (View > Themes, `Ctrl+8`, the `/themes` route; D145). Every rule on it comes from the backend: the screen draws what `get_theme` answers and holds no copy of a limit or a check. A browser demo stands in with generated data.

- **The list** shows each theme's name, id, renderers, how many targets use it, whether it is the project's default, whether it has a stage and how many findings it has. The default theme is picked first.
- **Settings** is a form over `theme.toml`: the name, the renderers as switches (one stays on), `fallback`, the music (a sound among the assets), the side picture (a `.bmp` among the assets), and the `[pages]` table as rows of `layout`, `before`, `after` and `skippable` with Add page and Remove. The theme's layouts are links into the Layouts screen, and the targets that use it are listed. Each edit is made in the file with `toml_edit`, so comments, order and spacing stay as written, and is one undoable entry.
- **Assets** lists every file of the theme's folder but `theme.toml` and the layouts: a thumbnail for pictures, the name, kind, size (and pixels for a bitmap or PNG) and what uses it (`win32.side_image`, `audio.music`, or the layouts that name it). Import copies a file in (as `assets/<name>`), Replace copies over one, Remove asks in a confirmation window; Use as side picture and Use as music set the key. A file up to 1 MiB is kept in the undo history, so Undo takes an import or a removal back; a larger file is written without an entry and the screen says so.
- **Side picture** draws the Win32 wizard at its true size (§6): the picture at its own pixels, the 336-pixel page beside it, the 52-pixel button row, and `Step N of M` in white over the picture's foot, with the facts (pixels, bits, bytes, the window's size) and the findings. `bad-side-image` is the check `liminst check` runs, the same code; `light-foot` is a warning when the mean luma of the bottom 24 rows is above 50% (an estimate), because the white caption would be hard to read. Pictures and other files the screen only displays load through Tauri's asset protocol: the shell lets each file of the picked theme in when it is read, and nothing else. Replacing a picture goes through `import_asset`, which refuses a side picture that fails the check and leaves the old file.
- **theme.toml** is the file as written, in a text editor, saved as one change that is checked first (it must parse, and its id must be its folder's).
- **New theme** makes a theme from a theme template with an id, a name (the template's own `theme.id` and `theme.name` parameters, each drawn once; the card's built-in fields appear only for a template that lists none), the template's other parameters and a choice of what uses it (nothing yet, the whole project, or one target): one undoable entry across the theme's folder and `installer.toml` (D141).

### The Dry run's install tree

Dry run has two tabs: **Steps and plan** (the Dry run as before) and **What lands where** (D171). The second draws `get_install_tree` for the target picked in the toolbar; every rule comes from the backend and the screen holds none. A browser demo stands in with generated data.

- **Components.** The target's components with a switch each (a required one cannot be turned off), the files each brings and their size, and a colour that the rows share. Turning one on or off reads the tree again compared with the target's default choice: rows that came carry a green edge and the word "Added" for a screen reader, and rows that went stay in the list struck through as "No longer installed" and are left out of the totals.
- **Roots.** One section for each placeholder the install writes to: `{install}`, `{start_menu}`, `{desktop}`, `{startup}`, `{windows}`, `{system}`, `{user_data}`, `{system_data}`, each with a sample (`C:\LTFIZZ`, `~/.local/share/lt-fizz`) and the bytes below it. A row is a folder or a file with its size, its component, a note when a script's `on_commit` added it, and a note when the install replaces a file that was already there (`O` in the receipt; the old one is kept below the install folder). A file whose source is not in `dist` says "Not staged" and is counted as unknown, never estimated.
- **Registrations.** Shortcuts (with their place: the Start menu, the Startup folder, a Program Manager group or a launcher batch file), file types and URL schemes, registry values, `path.add`, services, INI and JSON writes, programs to run before an uninstall, and the receipt the uninstall reads. On a retro target an operation the compiled project lacks is struck through with the check's code: `startup-unsupported` (a Startup shortcut on DOS or Windows 3.1), `shortcut-args-unsupported` (a shortcut's arguments on those runtimes, which keep the shortcut and drop the arguments) and `uninstall-pre-unsupported`; `not-compiled` is this view's own label where no check names the reason.
- **Totals.** Files, folders, bytes of the staged files, files not staged, the registrations, how many the retro build leaves out, and whether the bytes fit in the sample machine's free space (12.4 GB, the Dry run's own sample).
- **Disks.** On a retro target in a project with media, a file names the disk and pack it ships on (`Disk 1 · SETUP.LPK`), from the media plan (`li-media`; there is no second planner). The link opens the Media screen's disk map with that row open and picked; the details pane of a pack file has "Show where it lands", which opens this tab with the file marked.

The tree is read from the project's files, so it never changes them and adds no undo entry. A retro install runs on the host in a new temporary folder (`~/.cache/liminal-installer/install-tree/`, removed when the call ends), and `HostPlatform::host` keeps every path below that folder, `..` included. `liminst preview --show tree` prints the same tree as text and `--json` as the Studio's own JSON; the text is the golden format of the tests.

### The Components screen

The Components screen is the ninth screen (View > Components, `Ctrl+9`, the `/components` route; D178). Every list, rule and check on it comes from the authoring commands of §4 and this section (`get_components`, `update_component`, `list_dest_placeholders`, `match_sources`, `expand_component`, `stage_files`, `list_staged` and the rest); the screen draws what they answer and holds no copy of a rule. A browser demo stands in with generated data.

- **The list** shows each component in file order with its name, id, Required or Optional (and Starts unticked), the targets it applies to as chips (or All targets), the total size of its files on the chosen target and a red dot when a check points at it. Add component, Remove, Move up and Move down sit above it, and Alt+Up and Alt+Down move the one picked. It is a `listbox` with arrow keys, Home, End and type-ahead.
- **The editor** has sections. Identity: the id (changing it is `rename_component`), the name, Required, Starts ticked (on and disabled for a required component, with the reason) and Applies to, a checkbox for each target with All targets as the empty list. Files: one row for each rule with its source and its Install to (the backend's placeholders for the chosen target as a select with a sub-folder after it; a folder the target cannot take is listed, disabled, with the reason and the code `check` uses), the files the source matches for the target chosen at the top with their sizes or Nothing matches in red, a table of matches per target for a rule with `{target}`, Choose file, Choose files or Choose folder (by what the source is) and a drop zone. Shortcuts, File types, URL schemes and `PATH` are small tables. A shortcut's place and arguments follow the target's own support (`startup-unsupported`, `shortcut-args-unsupported`), and its target and a file type's open-with field suggest the component's own install paths. What lands where lists every file the component installs on the chosen target with its place on the sample machine and its size, Not staged in red for a missing one, with totals.
- **Edits.** A text field writes when it is left or Enter is pressed. Each write is one `update_component` and one undo entry named for the component; the backend's refusal is shown and the typed text stays.
- **Rename and remove.** Renaming lists what was rewritten (a medium's `exclude`) and the flow conditions that still name the component, each a link to the Flow screen, and leaves the conditions as written (owner question 11). Remove asks in a confirmation window that names the staged files only that component used; they stay in the project, marked Unused. Undo brings the component back.
- **Generated components.** A component with `origin = "tauri"` is read-only, with a link to the Tauri screen (owner question 12).
- **Staged files** at the foot lists everything under `installer/dist/` with its size, the rules that use it, where it came from on this computer, Unused for a file no rule uses, Remove and Refresh from origin; a picture shows a thumbnail through the asset protocol, one file at a time (`grant_staged_asset`), and the git note is said once. The files a picker or a drop gives are copied by `stage_files`, which points the rule at them; the copy shows its progress.

### The Media screen

A **medium** is one disk or disc that holds several targets, declared as a `[[media]]` entry in `installer.toml` with `kind` (`floppy-1440` or `cdrom`), `label`, `serial`, `common`, `exclude`, `overflow`, `reserve`, `readme`, `extra` and `autorun`, and one `[[media.target]]` (`target`, `dir`) per target. The Media screen is the seventh screen (View > Media, `Ctrl+7`, the `/media` route). It lists the project's media, and for the one picked shows how full it is, what is on it and what can change. It does not build anything (D85).

- **List.** One row per medium: its kind, id, label, a pill (fits, a warning, or does not fit), the free bytes and "N disks" when the medium spans. Add floppy and Add CD make an entry with every retro target (DOS at the root, Windows 3.x in `WIN31`, Windows 95 in `WIN95`; the label is the product's name in upper case, letters and digits only, cut to 11 characters (16 on a CD); `exclude` is empty; `common = "auto"`, `overflow = "error"`, `reserve` 16 KiB; `autorun` is the Windows 95 target on a CD). Remove asks in a confirmation window. Every add, edit and removal is one undoable history entry, and Undo and Redo reach it from the Edit menu.
- **Capacity.** A meter (`role="meter"`) of used, common-pack and free bytes and the reserve, drawn in VT323 block cells (one cell per 16 KiB on a floppy) and spoken as text, and under it a second bar, "Without sharing", for what the same medium would need if `COMMON.LPK` did not store shared files once.
- **Tabs.** Disk map (an ARIA tree of the image with a details pane), Sizes (a table per component and one per file, with the "On this medium" switches, the reserve and the overflow choice), Targets (folder and runtime of each target), Label and README, and Autorun (CD only).
- **Warnings.** Each is `{ code, severity, subject, message }` and links to the tab that fixes it:

| Code | Meaning | Tab |
|---|---|---|
| `does_not_fit` | The payload is larger than the disk; the largest files are named | Sizes |
| `below_reserve` | Less than `reserve` bytes would be free | Sizes |
| `default_on_later_disk` | A component ticked by default lands on a later disk | Sizes |
| `win16_window` | `COMMON.LPK` uses 4 KiB chunks because Windows 3.x reads it, at a stated cost against 32 KiB | none |
| `label` | The label breaks the label rule below | Label and README |
| `dir_not_8_3` | A target's folder is not a valid 8.3 name, or two targets use one folder | Targets |
| `autorun_target` | `autorun` names a target that is not on the medium | Autorun |
| `runtime_estimated` | No `SETUP.EXE` was found for a target, so its budgeted size is used (a warning); or the target cannot be compiled because its files are not staged, so its files are not counted (an error) | Targets |
| `runtime_lacks` | A runtime is older than a feature the medium needs (spanning, the redirect page) | Targets |
| `name_83` | A destination path does not suit DOS or Windows 3.x | Disk map |
| `file_missing` | The file `readme` or `extra` names is not there, so it is not counted | Label and README |

Table 9. Media warnings.

**Fit.** The plan carries its own `fit`: `cannot_plan` when a target's programs or files are missing (a `runtime_estimated` or `runtime_lacks` error, or `file_missing`), so the sizes leave something out and say nothing about the disk; otherwise `does_not_fit` for a payload over the disk, `tight` for one under its reserve, and `fits`. `fit_because` lists the codes behind it. The Studio draws the pill from `fit` alone, so a medium with free space showing and a program not built reads "Cannot plan: programs not built", with the free space labelled as without the missing programs, and never "Does not fit" (D164).

The rules `validate` checks, in `li-media` and the UI alike, are those of the floppy writer: a label is at most 11 characters from the capital letters, the digits, the space and ``_ - ! # $ % & ' ( ) @ ^ { } ~``; a serial is `auto` or eight hexadecimal digits, shown as `XXXX-XXXX`; a folder is empty (the root) or one 8.3 name (a stem of 1 to 8 and an extension of 0 to 3 of the same characters without the space), used once in the medium. A CD's ISO volume id is the label in d-characters (at most 32) and its Joliet label at most 16 characters.

**The plan.** `li_media::plan` turns what a medium holds into the `MediaPlan` the screen draws, and does no input or output: the Studio's `media` module (`li-studio`) gathers the input from the project, so the screen, the MCP tools and, later, `liminst` plan from the same files (D137). It works as follows.

- **Real files.** Each retro target (`tui-retro`, `win16`, `win32-classic`) is compiled with `li-retro-build`, so `SETUP.PRJ` is the compiled project and each file is the staged file a build would pack. Each distinct file is measured with `li-lpk`'s packer at the window of the targets that read it (4 KiB for Windows 3.x, 32 KiB for the rest), chunk by chunk, headers included. Nothing is built or written, and the same bytes are measured once.
- **Layout.** A target has its own folder (`dir`, empty for the root) holding `SETUP.EXE` and `SETUP.LPK`. With `common = "auto"`, a file that two or more targets of the medium install with the same bytes is stored once in `COMMON.LPK` at the root under a name such as `C0000001`, at the smallest window of the targets that read it, with the components that start unticked last. A pack's size is exact: the 48-byte header, one directory entry per file, every chunk and the 32-byte footer, the number the packer writes. A file takes whole clusters (512 bytes on a floppy, 2048 on a CD, 1,457,664 bytes of data and 650 MiB), and each folder takes one. With `overflow = "span"` and a `COMMON.LPK` too big for disk 1, it continues in `COMMON.L02` and on, split as the packer splits it, whole chunks with a next-volume marker; a medium that continues has a `runtime_lacks` warning until a `SETUP.EXE` asks for the next disk.
- **What is an estimate.** A `SETUP.EXE` is read from the path named in Preferences, else from `LIMINST_DOS_RUNTIME`, `LIMINST_WIN16_RUNTIME` or `LIMINST_WIN32_RUNTIME`, else from `dos/dist`, `win32/dist` or `retro/win16/out` of a checkout found by walking up from the project (never built); when none is found it is counted at a budget (165,000 bytes for DOS, 206,179 for Windows 3.x, 140,000 for Windows 95 and later, the sizes the release plan measured) and the target's `estimated` is true, with a `runtime_estimated` warning. A target whose files are not staged adds nothing and has a `runtime_estimated` error that names the missing file. `SETUP.PRJ` is as compiled today, without the fields that name a shared pack. The ISO 9660 structures of a CD (system area, descriptors, path tables) are not counted. A required component stays on whatever `exclude` says.
- **Switches.** Each component's `delta_if_toggled` and `fits_if_toggled` come from planning the medium again with that component flipped, so they are exact to the cluster, and `without_sharing` from planning it again with `common = "none"`.
- **`serial = "auto"`.** `4C49` then the major version as one hexadecimal digit, the minor as two and the patch as one (0.1.0 is `4C49-0010`); a suffix such as `-rc.2` is ignored. A version that is not known, or does not fit (a major or patch over 15, a minor over 255), gives `4C49-5253`, the serial the floppy writer has always written, and a `label` warning says so. The version is the literal one, else the latest git tag.
- **README.** The text of `readme`, else a generated one naming the product, the version and how to start each target, with `README.TXT` on the first disk; `extra` files are counted at their sizes; `AUTORUN.INF` is `open=` and `icon=` the autorun target's `SETUP.EXE`.

**Reading and changing media.** `li_media::read_media`, `add_media`, `set_media` and `remove_media` take the text of `installer.toml` and return the new text, leaving comments and every other section as they were; an edit that changes the targets rewrites that entry's `[[media.target]]` tables. A field an entry leaves out has its default (`serial = "auto"`, `common = "auto"`, `overflow = "error"`, `reserve` 16 KiB). The Studio writes the result as one undoable change (`DocKey::Media`, whose document is `installer.toml`), refuses an edit that adds a label, serial or folder error, and keeps a `readme` or `extra` path inside the project relative to it.

**Media tools.** `list_media`, `get_media_layout` (the plan), `estimate_media` (the plan with unsaved `overrides`; nothing is written), `set_media` (an `edit`, undoable), `add_media` (a `kind`, with every retro target) and `remove_media` are registered; `build_media` (returns a job) and `get_media_build` (the job's log tail and artefacts) are planned. The server answers each request once, so a client reads build progress by asking again (D85).

**Compiled content and real render.** Two tiers beyond the live look, for the retro targets (`tui-retro`, `win16`, `win32-classic`). `get_compiled_page` (the Tauri command `get_compiled_page`) compiles the project as `liminst build` does and runs the real flow on `HostPlatform` with `ScriptGui` to the step, returning a `CompiledPage`: the page as the runtime lists it, the layout nodes it leaves out (`image`, `custom`, the `side`, `hints` and off-page `status` regions on a native window) and text it does not carry. A `state` is text values for the page's own controls, applied by going back and forward again; the first page takes none. DOS also gets its 80 by 25 cells, equal to the goldens. `real_render` runs `scripts/realshot.sh`: the real `SETUP.EXE` under Wine and Xvfb (Windows 95 and later with `/PLAY` and `/SHOT`; Windows 3.1 with `/PAUSE` and an X capture) or DOSBox (typed keys and a capture), to one page, and saves a PNG under `~/.cache/liminal-installer/realshots/<key>.png` (`LI_REALSHOT_CACHE` moves it). The job is queued, one at a time, and cancelled by ending its own process group. The tools it needs are named when missing (`real_render_tools`), and the runtime's `SETUP.EXE` is found by `li-build`'s `runtimes::find`, as `liminst build` finds it: from `LIMINST_<DOS|WIN16|WIN32>_RUNTIME` or the checkout's `dos/dist`, `retro/win16/out` and `win32/dist` (D158). Failures are `{ kind, message }` like every Studio call (D146, D147).

**Fidelity badges and the real render view.** Every Studio preview carries a fidelity badge: `Real` for the `tui` renderer's own terminal, `Same renderer as the installer` for `web` and `canvas`, and `Approximate — the Windows 95, Windows 3.1 or DOS setup program lays this out itself` for `win32-classic`, `win16` and `tui-retro` (and for the `tui` look drawn as HTML), which opens the compiled content. For a retro target, the Layouts preview and the Dry-run stage show the compiled content (the widgets, the layout nodes the runtime leaves out, the compiler's notes) and a Real render: a button that starts the backend job, shows its progress, can cancel it and shows the picture beside the live look (side by side, or the live look or the picture alone, chosen with Left and Right). A picture whose key is not the key the page has now is shown with "Stale — render again" and never as current; "Render again after edits" is off at first; a picture already cached is shown at once; a missing tool is named with what to install. A picture is a file shown through Tauri's asset protocol, which the shell allows one cached file at a time, and is never sent as base64 through a command (D148). The Layouts preview draws the layout the target would draw (`get_layout_choice`: the target's theme's own layout, then its `fallback` chain, then the shared one, with the stage of the first theme on the chain that has one), "Preview as" offers the renderers the project's targets use and starts as the first target's, and the preview says the project's own `{product.name}` and `{product.publisher}` (D146, D149).

### The Studio window

The Studio draws the shared Liminal HQ window chrome in its desktop window: a 40px title bar with the gradient wordmark, an app menu, window buttons and an optional menu bar. The app menu is one flat list of groups (New project…, Open project…, Open recent, Reload; Save; Undo, Redo; the eight screens and Show menu bar; Run check, Run dry-run preview; Preferences…, Keyboard shortcuts, Connect an agent…, About, Quit) opened from the wordmark, `F10` or a lone `Alt`. A strip of quick actions (Undo, Redo, Save, Open project) follows the wordmark, with the menu bar on or off: each button is the menu command of the same name, enabled when it is, showing its shortcut in its tooltip and running as the menu item does. The menu bar (File, Edit, View, Project, Help) holds the same commands and takes `F10`, `Alt` and `Alt` plus a letter while it shows. Preferences, Keyboard shortcuts, Connect an agent, New project, About and confirmations are child windows of the main window. New project (`Ctrl+N`) asks for a name, id, publisher and a folder, writes the same files as `liminst init` into a folder named after the project, and opens it; it refuses an id that is not reverse-DNS and a folder that already holds a project. Keyboard shortcuts lists the table every shortcut is matched against. Connect an agent shows the endpoint, copies the URL, the token or a sample `mcpServers` client configuration, and says why the server is off when it failed to start. Opening another project drops the previous project's selections and loaded documents. Reload (`F5`) reads the open project from disk again and keeps the screen, the selections and the agent endpoint; the desktop window never takes a web view page reload (`F5`, `Ctrl+R`, `Ctrl+Shift+R` run Reload or nothing), so the project stays open. The status bar counts errors and warnings (a click opens the Overview's checks), and its History count leaves out undone entries. A browser tab, used for development only, draws a plain header instead. Preferences, opened with `Ctrl+,`, the app menu or File, is a child window with a side nav that becomes a select when narrow. **New project** (`Ctrl+N`) is a window of its own with a gallery of the bundled project templates, in the order each template's `order` sets (`neutral`, `windows-wizard`, `dos`, `game`, `tauri-app`). Each card carries a thumbnail of the template's first page, drawn by the shared renderer from the backend's `preview_template` (the step and target in the template's `preview.json`, in that target's look), its name, renderers, default targets and description. Arrow keys move between cards and Enter picks one. The picked template's parameters become a typed form: text and id fields, a choice as a list, a multiple choice as checkboxes, a bool as a checkbox and a path with Browse. The backend's `check_template` says what is wrong with each answer as it is typed, `preview_template` redraws the first page with the answers (missing ones stand in as samples), and `plan_template` lists the files to be written once the answers fit and a folder is chosen. Create runs `apply_template` and opens the project on the Overview, whichever screen was showing. Before a folder is chosen the form says the files go in its `installer` folder, the same for every template, and the file count comes from `plan_template`. The first-page preview and each thumbnail scale the look's whole stage into their box, centred and uncropped. A backend message with backticks is drawn with each backtick span as code, in the Overview's checks, the media warnings and the toasts; the text itself is unchanged (D165). A project template whose `tauri.config` parameter names an existing `tauri.conf.json` has it imported once the project is open (`then_import` in the plan); otherwise the import stays pending on the Tauri screen. The browser demo draws the same gallery from the template folders read at build time and cannot create a project. See "Studio preferences" below for the settings.

**Studio preferences.** Every change applies at once and is written to `settings.json` in the app's config directory (`app_config_dir()`: `$XDG_CONFIG_HOME/ca.liminalhq.installerstudio` on Linux, `~/Library/Application Support/ca.liminalhq.installerstudio` on macOS, `%APPDATA%\ca.liminalhq.installerstudio` on Windows) as a merge. A write that is refused leaves the value as it was and the row says why. Every open window follows a change at once, the theme included. The file has a `version` (1); a file written before it, with only `menuBar` and `theme`, is read as version 1, a field that is missing or invalid takes its default, and keys the Studio does not know are kept. The size of the main and Preferences windows is kept in `.window-state.json` beside it. A settings file left in the config directory of the earlier identifier (`hq.liminal.installer-studio`) is copied across once, when the new directory has none.

**The window and its text.** The Studio's page is React 19. Every string a person sees comes from a message catalogue (`en-CA`, with the accented `en-XA` and the right-to-left `ar-XB` pseudo-locales in a development build, chosen with `?locale=` in the address), so the layout can be checked against longer and mirrored text. The eight screens (Overview, Flow, Layouts, Scripts, Dry run, Tauri, Media, Themes) are routes in the main window, and every other window (Preferences, About, Keyboard shortcuts, Connect an agent, New project, confirmations) is the same page with a `?window=` label. The Scripts screen keeps the draft when another screen is shown, and its undo history starts afresh when the screen is shown again.

**The Flow screen.** It shows one flow at a time (a tab per flow) as the step graph or as the Steps list, switched by the View buttons and remembered in `flowView`. The Steps list names the steps in the order a person walks them from `start`, a branch step's steps nested one level below it with the branch's condition as a chip, and steps no path reaches last, marked "Not reached"; each row has the step's type, id, layout and `when`, and the problems on it. Dragging a row onto another, or Alt+Up and Alt+Down, asks the backend to move the step (`move_step`): it rewires the `next` links of the run the step leaves and the run it joins as one undoable change, and it is refused with a message across a branch, across the commit step, for a branch, commit or finish step, and for a step that more than one step leads to. Every problem on the screen comes from the backend: `get_flow` returns the flow's rules (`Flow::validate`) and the engine's checks of its conditions, the components they name, hooks, built-in actions and `script-on-retro`, each with the step it concerns; a step with an error has a red edge in the graph and a red mark in the list, and a problem selects its step. The `when` of a step and of each branch is a condition box that asks the backend (`check_condition`) as the person types: it underlines the part of the text the engine's parser cannot read, says that a component named in the condition is not in `components.toml`, and offers `target.*` fields, `'id' in components` for each component, the `state.*` names the flow's layouts bind (`list_binds`) and `system.*` (Ctrl+Space shows them all, Up and Down choose, Tab or Enter accepts). Add page opens a panel listing the page templates, with the step to go after (by default before the commit step) and the files the choice would write (`plan_template`); a page the flow cannot take shows the backend's reason and cannot be added, and Add page applies it (`apply_template`) as one undo entry. Under the flow, a strip of small drawings shows each page the install flow shows on the chosen target, skipped pages faded; choosing one opens its layout in Layouts.

**The walk-through.** Under the flow, a panel follows a flow for a scenario: the target (the same one the pages strip draws), the components ticked (the target's own choice until one is changed), answers for `state.*` (a name such as `update.available` and a value; `true`, `3` or a list is read as JSON, anything else is text, and a dotted name is a path through nested objects as `state.update.available` reads it) and the machine's `system.*` facts (`os`, `arch`, `free_space`, `installed`). The engine does the walking (`walk_flow`, the Dry run's walker with `cond::eval_bool`, so the two cannot disagree): the panel lists the path with each taken step numbered, each skipped step faded with the `when` that skipped it, each branch with the condition that decided it or "no condition held", and a step whose layout the target has no page for marked. The graph draws the same path bold with numbered badges and faded skipped steps, the Steps list numbers its rows, and the pages strip shows only the pages the walk takes. "Compare targets" (`compare_flow_targets`) lines the flow's steps up against every target with its default scenario. A scenario lasts for the session: it is not saved in the project, and opening another project clears it (D169).

**The script editor.** The Scripts screen is a CodeMirror 6 editor with Lua 5.4 colouring that follows the theme, line numbers, active-line highlight, bracket matching and closing, folding by block, undo and redo, and find and replace. Completion and hover text come from the `li-script` API: the modules `li.env`, `li.fs`, `li.ui`, `li.plan` and `li.net` (each member shows the capability it needs), the hooks `detect(page)`, `validate(page)`, `on_commit(plan)` and `on_uninstall(plan)`, `page.fields`, `plan:add`, and the capability names in a `-- capabilities:` header. Findings from `check_script_syntax` are drawn as squiggles and gutter markers after a pause in typing. The editor's text is a draft held in the app: it survives redraws and other screens, File > Save saves it from any screen, "Discard changes" in the unsaved-changes confirmation clears it, and choosing another script with unsaved edits asks first. Keys: Tab indents (Esc then Tab moves focus out), Ctrl+S saves, Ctrl+Enter runs the test, Shift+Alt+F formats. Format re-indents by block and bracket depth with tabs, trims trailing space, uses line feeds and ends the file with one newline, and never touches the inside of a long string or comment. Test run shows "Running…", then "Tested at HH:MM:SS · n ms" with "(unsaved text)" or "(saved file)", toasts pass or fail, marks the report out of date when the draft or the target changes, and prints a console with a line for each hook, its errors and a summary. The target picker chooses whose sample the test uses. The footer shows "Ln n, Col n" and "Lua 5.4 · retro subset checked".

**The live view rail.** The Overview, Scripts and Tauri screens have a right-hand column, the live view rail, that draws what the person is making for the screen's selection (D150). The Overview's rail has a card per target (its first page in its look with the fidelity badge, its install size, its media fit pill and its problem count) and, for the target picked, its components with their sizes and its roots. The Scripts rail shows the page of the step `get_script_step` names for the open script, drawn with the fields the last `detect` run set (D177), the lines the last test run printed for `detect` and `on_commit` (marked out of date when the editor has moved on), and the install-tree rows that scripts add. The Tauri rail shows the install tree's registrations (shortcuts, file types, URL schemes, the WebView2 step and the rest) and the first page. Every picture and number is the backend's answer to `get_layout_choice`, `get_layout`, `get_install_tree` and the media plans. A rail folds to a strip, and each screen keeps its own fold until the window closes. The `liveRail` setting shows or hides the rails on every screen. The Flow, Layouts, Dry run, Media and Themes screens have their own views and no rail.

Table 7a. Settings and defaults.

| Section | Setting | Default | Effect |
|---|---|---|---|
| General | `menuBar` | off | The menu bar under the title bar |
| General | `reopenLastProject` | off | Opens `lastProject` on start when none is given on the command line |
| General | `confirmDiscard` | on | Asks before Reload, Open project or closing throws away unsaved script edits; off discards them without asking |
| General | `recentLimit`, `recentProjects` | 10 (5 to 20), empty | File > Open recent, newest first, with Clear recent projects |
| Appearance | `theme` | `afterglow` | `afterglow` (dark), `afterglow-light`, `afterglow-dark` (neutral dark) or `system`, which follows the desktop between `afterglow` and `afterglow-light` |
| Appearance | `density` | `comfortable` | `compact` tightens lists, tables and toolbars |
| Appearance | `reduceMotion` | `system` | `system`, `on` or `off` |
| Appearance | `textSize` | 100 (90 to 130) | Scales the text of the app and the settings pane |
| Editor | `editorFontSize`, `tabWidth`, `wrapLines`, `lineNumbers`, `formatOnSave` | 13 (10 to 24), 4 (1 to 8), on, on, off | The Scripts screen, live; format on save runs the Lua formatter (see "The script editor") |
| Preview | `previewTarget`, `previewAutoRun`, `showSkippedSteps` | first target, on, on | The target a dry run starts on; the Studio running the dry run again after a change (D166); listing steps skipped for the target |
| Live view | `liveRail` | on | Shows the live view rail beside the Overview, Scripts and Tauri screens |
| Flow | `flowView` | `graph` | `graph` or `steps`: whether the Flow screen shows the step graph or the Steps list |
| Agents | `mcpEnabled`, `mcpPort` | on in a debug build and off in a release build, 0 | Whether the MCP server runs and where; 0 picks a free port and a port in use refuses the change |
| Projects | `projectsFolder` | none | Where Open project… starts |
| Projects | `runnerPath`, `dockerPath` | none | The `liminal-engine` runner and Docker; each must answer `--version` before it is saved |
| Builds | `dosRuntimePath`, `win32RuntimePath`, `win16RuntimePath`, `webRunnerPath` | none | The `SETUP.EXE` a DOS, Win32 or Windows 3.1 build carries and the web runner a `web` bundle carries, each a file that exists; with none named a build looks for this repository's own. The runner (`runnerPath`) is the `liminal-engine` a themed `.run` carries. Naming one through `set_build_runtime` saves it here |

Advanced reveals the settings file and the log folder, shows the version and resets every setting to its default after a confirmation (recent projects included; keys the Studio does not know stay).

## 14 · The runner

`liminal-engine` is the small program a themed installer hands over to. It reads a `.lip`, loads the project bundled in it, and runs the real flows with the `tui` renderer.

A `.lip` is the container of `li-pack`: the files the target's components name, at their project-relative paths, plus a bundle under `_project/`:

| Entry | Holds |
|---|---|
| `_project/installer/…` | `installer.toml`, `components.toml`, `flows/`, `themes/` and `scripts/` |
| `_project/target` | The target id the payload was packed for, such as `linux-x86_64` |
| `_project/version` | The product version of the build |
| `_project/feed.pub` | The pinned feed key, as hex, when `signing.feed_key` is set |

Table 9. A bundled `.lip`.

The themed `.run` is the shell stub of `li-package` followed by a gzip tar of `engine/liminal-engine` and `payload.lip`. The stub verifies the checksum, extracts to the prefix (`--prefix`, else `/opt/<slug>` as root, else `$XDG_DATA_HOME/<slug>`) and runs `engine/liminal-engine install --from <prefix>`, passing on everything after `--`.

| Command | Does |
|---|---|
| `install [--from DIR] [--lip FILE] [--component ID]… [--feed F] [--channel C]` | Runs the install flow. The install directory is the flow's `install_dir` answer, else `--install-dir`, else `--from`. `--feed` is kept in the receipt for later updates |
| `update [--feed URL\|PATH] [--feed-key FILE]` | Verifies the feed, downloads the release's `.lip`, checks its size and SHA-256 against the feed, and updates with the new `.lip`'s project, keeping the installed components |
| `modify [--component ID]…` | Installs exactly these components (the default is those installed now) |
| `repair` | Redoes every recorded operation whose file is missing or changed |
| `uninstall` | Undoes the receipt in reverse, then removes the runner's own files |
| `launch [--feed F]` | Starts the first shortcut's target; if the feed has a newer release it says so first, then starts the product |

Table 10. Runner commands.

- **Flows.** `install` needs an install flow. `update`, `modify` and `uninstall` run the project's flow of that name when it has one, with the work at its `commit` step, and otherwise just do the work. `repair` and `launch` have no flow.
- **Interactive and headless.** With a terminal each page is drawn with the `tui` renderer (`--look retro|plain`, else `retro` for `tui-retro` targets); the commit page redraws as `Progress` events arrive, and Esc on it cancels and rolls back. With `--headless`, or with no terminal, every page is answered from `--answer key=value` (a value is JSON when it parses, else text; `components=a,b` selects components) and Next is pressed.
- **Where it lives.** After an install the runner copies itself, the `.lip` and the pinned key to `{install}/.liminal/runner/`, and removes what the stub extracted. Later commands find the install from their own location, or from `--install-dir`. `uninstall` removes that folder, then `.liminal` and the install directory if they are empty. On Windows a running program cannot be deleted, so an `uninstall` started from the stash runs from a copy in the temporary folder (`liminal-uninstall-*`) and a hidden helper removes the stash once both processes have exited (D152).
- **Feeds.** A feed is a `feed.json` path, the folder that holds it, or a URL (fetched with `curl`). The detached `feed.json.sig` must verify against the key pinned at install (or `--feed-key`) before anything is read; a feed older than the last one verified is refused.
- **Scope.** A user scope installs for the person running it, with the user-scope directories of `li-engine`'s `RealMachine`. A machine scope on Windows needs an elevated process: when the runner is not elevated it starts itself again with the `runas` verb (the elevation prompt), waits, and exits with the elevated run's exit code; a prompt the person declines is an error. It then uses the shared Start menu, desktop and Startup folders and `HKLM`. The same holds for `update`, `modify`, `repair` and `uninstall` of a machine-scope receipt. Linux and macOS never ask: a machine scope there is the person's own `sudo`.
- **Exit codes.** 0 success, 1 failure (the engine rolled every change back), 2 bad arguments, 3 the person cancelled.
- **Updates.** `update` does nothing but say so for a product whose receipt says the app updates itself (`updates` mode `tauri`), and `launch` offers no update for it. `launch` checks the feed only when the receipt's `check_interval_hours` has passed since `{install}/.liminal/last-update-check` (always, with none), and first catches the receipt up when the app updated itself (§15).

### The web runner

`liminal-runner` (`apps/runner`) is the `web` renderer's runner: the same commands, options, exit codes and files as `liminal-engine`, but each page is drawn in a Tauri window by the shared React renderer (`packages/renderer`) instead of in a terminal. With no command it runs `install`, finding `payload.lip` beside itself, or inside itself when it is a one-file setup (below). See [docs/web-runner.md](docs/web-runner.md).

**One-file setup.** `liminst build` for a Windows `web` target that has a runner also writes `<slug>-<version>-setup.exe` (D151): the runner, then a stored `.LPK` of `payload.lip` and `manifest.json`, then a 24-byte trailer (`LISETUP1`, the pack's offset and length). Run with no `--from` or `--lip`, the runner finds the trailer, unpacks the pack from its own file into a temporary `liminal-setup-*` folder, installs from there and removes the folder when it ends. With no `--install-dir` it installs to `%LOCALAPPDATA%\Programs\<name>` (user scope) or `%ProgramFiles%\<name>` (machine scope). The runner it keeps in the install has no pack.

- **Pages.** Each page of the real flow is sent to the window as the layout tree for the target (overrides applied, the theme's stage composed, lists expanded), the page's values under their bound keys (`install.path` is the flow's `install_dir`, `components.selected` its `components`), the `{placeholder}` values and the nodes a button's `enabled_when` switches off. A condition reads the page's values as `state.<key>`, a dotted key being nested (`state.licence.accepted`).
- **Commit.** The commit page does not wait; progress readings move its meters. Cancelling stops the commit at its next operation and the engine rolls back (exit code 3).
- **Headless.** `--headless` opens no window and answers each page from `--answer`, as `liminal-engine` does, but presses Next only when the page has it switched on; `--events FILE` records the events as JSON lines. `liminal-runner-headless` is the same flow without Tauri.
- **Targets.** A `.lip` built for a target that shares its `os-arch` with another names it as `os-arch:renderer`; the runner then keeps only that target of the bundled project, so the right theme runs and the receipt records `os-arch:renderer`.
- **Bundle.** `liminst build` for a `web` target writes `web/` with the runner, `payload.lip`, `project/installer/…` and `manifest.json`.
- **Window.** The window opens at the look's size (Afterglow and Neutral 1024 by 720, Windows 11 1100 by 720); Enter, Ctrl+Enter, Esc and Alt+Left press the default, Cancel and Back buttons; every control has an accessible name and a live region announces pages and progress.

## 15 · Tauri apps

Design and reasons: [docs/tauri-apps.md](docs/tauri-apps.md); Windows facts: [docs/tauri-windows-spike.md](docs/tauri-windows-spike.md); decisions D52 to D55.

**Import.** `[tauri] config` names a Tauri 2 `tauri.conf.json` relative to `installer/`; `tauri.windows.conf.json`, `tauri.macos.conf.json` and `tauri.linux.conf.json` beside it are read too (the Windows one is merged over the base with RFC 7396 for the Windows settings). `liminst import tauri` writes `installer/tauri.json`, a snapshot with `product_name`, `identifier`, `app_version`, `main_binary_name`, `publisher`, `homepage`, `description`, `targets`, `windows` (`webview2`, `install_mode`, `allow_downgrades`, `start_menu_folder`, `has_installer_hooks`, `has_custom_template`), `resources` (`from`, `to`), `external_bin`, `file_associations`, `deep_link_schemes` and `updater` (`endpoints`, `pubkey`, `windows_install_mode`, `create_artifacts`), and `sources`, the SHA-256 of each file it read. It fills `[product]` `id`, `name`, `publisher` and a literal `version` (not a field named in `[tauri] override`, and not a version written as `{ from = … }`), adds `[updates] mode = "tauri"` when the app has an updater and the project has no `[updates]`, and replaces the generated block of `components.toml` (components with `origin = "tauri"`). The Studio does the same through `import_tauri` as one undoable change.

**Drift.** `check` reports `tauri-drift` (error) for each source file whose hash differs from the snapshot, that is new, or that is gone; `tauri-not-imported` and `tauri-config-missing` (errors) when `tauri.json` or the config is not there. It also reports `tauri-webview2-skip`, `tauri-webview2-path`, `tauri-webview2-installer`, `tauri-native-hooks`, `tauri-wrap-installer`, `tauri-wrap-unsupported` and `tauri-bad-override`, and for updates `updates-needs-tauri` (error), `updates-no-updater`, `updates-no-feed`, `updates-conflict` and `updates-native-updater` (warnings).

**WebView2.** `prereq.webview2` has `mode` (`downloadBootstrapper`, `embedBootstrapper`, `offlineInstaller`, `fixedRuntime`, `skip`, with Tauri's names), `silent`, `path` (`fixedRuntime`) and `min_version`; an operation exists for every mode but `skip`. The runtime is present when `pv` under `{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` in `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients`, else in `HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients`, is a version other than empty or `0.0.0.0` and at least `min_version`. When it is not, the engine runs the bootstrapper (`downloadBootstrapper` fetches `https://go.microsoft.com/fwlink/p/?LinkId=2124703` with `curl`; `embedBootstrapper` carries `dist/webview2/MicrosoftEdgeWebview2Setup.exe`) or the offline installer (`dist/webview2/MicrosoftEdgeWebView2RuntimeInstallerX64.exe`, from `https://go.microsoft.com/fwlink/?linkid=2124701`) as `<exe> /silent /install` (`/install` when `silent` is false), and fails the install, rolling it back, on any exit code but 0 or when the runtime is still missing. `fixedRuntime` copies the runtime folder with the app and checks it is there. The Dry-run's plan records what a machine with the runtime shows (`found`).

**Windows modes.** `[tauri] windows` is `native` (the default) or `wrap`, per product; macOS and Linux are always native. `native` plans, after WebView2 and the components, the `registry.set` operations Tauri's installer writes (the Add or Remove Programs key with the engine's own `UninstallString`, the publisher and product key, the file-type and URL-scheme classes), in `HKCU` for a user scope and `HKLM` for a machine scope. `wrap` plans WebView2, a copy of `dist/{target}/<productName>-setup.exe` (or `[tauri.wrap] installer`) to `{temp}` and `tauri.wrap`, and leaves out the generated components' files, shortcuts and registrations. `tauri.wrap` runs `setup.exe /S [/UPDATE] [/currentuser|/allusers] /D=<dir>` (`/UPDATE` when the product's key exists; the scope switch for `nsis.installMode: both`; `/D=` last), reads exit 0 as success, 2 as stopped and 740 as needs elevation, then records `external` (`kind`, `hive`, `uninstall_key`, `uninstaller`, `install_location`, `version`, `main_binary`, `publisher_key`) from the setup's Uninstall key. Its undo runs `uninstaller /S _?=<dir>` and removes `uninstall.exe` and the publisher key.

**Updates.** `[updates] mode` is `none`, `liminal` (the default), `tauri` or `both`; `feed`, `channel` and `check_interval_hours` are optional. The installer applies feed updates for `liminal` and `both` only. The version on the machine wins: a feed release applies only when it is newer than what is installed, and when the app updated itself the engine moves the receipt to the installed version before `launch`, `update` and `repair` (a wrapped install's `external` is read again; a native install's copies lose their hash so a repair never restores old content). The receipt records `updates`.

**The real machine on Windows.** `RealMachine::from_environment` on Windows uses the person's known folders for the placeholders (`{user_data}` is `%LOCALAPPDATA%`, `{system_data}` is `%ProgramData%`, and a machine scope switches `{start_menu}`, `{desktop}` and `{startup}` to the shared folders) and the `windows` crate for everything the Linux machine fakes. `registry.set` values are read and written in `HKCU` and `HKLM` (a `REG_SZ`, or a `REG_DWORD` for `dword:xxxxxxxx`; the previous value is read back in the same form, so an undo restores it); a delete removes the value and then each empty parent key below `Software` (never `Software` or `Software\Classes`). File types, URL schemes, `PATH` entries and the other stand-in records stay in the JSON stand-in file. A shortcut is a `.lnk` named as the Start menu shows it (`Plume Notes.lnk`, the way Tauri's own installer names it, not the lowercase slug of a desktop entry), written through `IShellLink`; on a Windows Tauri target it carries the product's bundle identifier as its AppUserModelID (`shortcut` has an optional `app_id`), so the taskbar, the Start menu and notifications treat it as the running app. `is_elevated` reads the process token, and `relaunch_elevated` starts the runner again with `ShellExecuteEx` and `runas`. A machine from `RealMachine::new` or `sandboxed` never touches the system's registry or shell, so the same tests pass on every platform. Verified on Windows 11 (`docs/tauri-windows-spike.md#the-engines-real-machine`).

**The simulated machine.** `SimMachine` answers for WebView2 (`with_webview2`, `offline`, `elevated`, `with_os`), for `curl` and the WebView2 installers, and, through `SimNsis`, for the Tauri setup and its uninstaller as the spike observed them. `Machine` gained `run`, `registry_value` and `download`, then `shortcut_extension` and `write_shortcut` (both defaulted, so the simulated machine still writes desktop entries).

**Studio.** `get_tauri` returns a `TauriView`: `configured`, `config`, `config_found`, `imported`, `stale`, `drift`, `pending` (the values a re-import would change), `snapshot`, `windows`, `needs_wrap`, `identity` (imported against project value, `overridden`, `differs`), `webview2` (imported, override, effective, each mode's size and network need, and what the step does with and without the runtime), `updates` and `problems`. `import_tauri` and `update_tauri_settings` change `installer.toml`, `components.toml` and `tauri.json` as one history entry (`DocKey` `tauri`). The same state is on the Tauri screen.
