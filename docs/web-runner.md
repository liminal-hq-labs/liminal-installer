# The web runner

The `web` renderer is a Tauri window that runs an installer project. It is the GUI counterpart of `liminal-engine`: the same engine, flows, layouts, scripts, receipts and rollback, with each page drawn by the React renderer the Studio uses for its previews. [SPEC.md §14](../SPEC.md#14--the-runner) has the commands; this page explains how the pieces fit.

## Parts

| Part | Is |
|---|---|
| `packages/renderer` (`@liminal-hq/installer-renderer`) | The React renderer: the Afterglow, Fizz classic, InstallShield-style, Neutral and Windows 11 looks, the node renderers, the theme stage composition and the status meters. Source only; the Studio and the runner both import it. It has no Studio state, and its few messages are `rendererMessages`, spread into each host's catalogue |
| `crates/li-render-web` | The engine side. `WebUi` is a `li_engine::Ui` that sends each page as an event and waits for the answer; `Session` runs one lifecycle command on its own thread; `run_headless` and `liminal-runner-headless` play the person with no window. It has no Tauri dependency, so its tests run in the ordinary workspace |
| `crates/li-runner` | The lifecycle commands. `execute` takes a `UiProvider`, so the terminal and the window drive the same code |
| `apps/runner` | The Tauri 2 shell and its page. The shell holds no installer logic: it forwards events, answers, cancels and changes |
| `packages/protocol` | The generated types of the events (`RunEvent`, `PageView`, `ProgressView`, `RunInfo`, `PageAnswer`, `PageUpdate`, `ShellError`) |

## The flow

1. The shell reads the command line. `--headless` never opens a window. Otherwise it opens a hidden window, and the page registers its listener and calls `runner_start`.
2. `Session::spawn` runs the command (`li_runner::execute`) on its own thread. The first thing the flow's UI sends is `info`: the product, mode, target, look, window size, the install directory, the components and the theme's stage. The shell sizes the window to the look, centres it and shows it.
3. Each page of the real flow is a `page` event: the layout tree with the theme's stage composed around it, overrides applied and `items = "components"` expanded; the page's values under the keys its controls bind (`install.path`, `components.selected`); the `{placeholder}` values; what validation rejected; and the paths of the nodes `enabled_when` switches off. The flow waits for `runner_answer`.
4. A change on the page calls `runner_update` with the page's values and gets back the new switched-off nodes and values (`install.size`, free space), so Next is a real disabled button until the licence is accepted. Browse sends the folder picked to `runner_browsed`, which answers with that folder plus the product's folder name (the last part of the default install folder), not added twice (D274); a folder typed by hand is used as typed.
5. The commit step sends a page that does not wait, then `progress` events (throttled to one every 30 ms) that move the meters. `runner_cancel` sets a flag; the next progress call returns false and the engine rolls back.
6. The run ends with `done`, `cancelled` or `failed`. The shell exits with 0, 3 or 1. Closing the window mid-run cancels it and waits for the rollback before exiting.

The engine's `install_dir` and `components` are the page's `install.path` and `components.selected`; `WebUi` maps them both ways.

## Modes

The runner takes the commands of `liminal-engine`:

| Command | Flow | Notes |
|---|---|---|
| `install` | the install flow | Default when no command is given. Finds `payload.lip` beside the runner (a staged bundle) or one folder up (the `.run`'s `engine/`) |
| `update` | the update flow | Verifies the signed feed, as the terminal runner does |
| `modify` | the modify flow, if any | Else only the work runs |
| `repair` | none | The renderer draws its own progress and end screens |
| `uninstall` | the uninstall flow | |

A project with no flow for a mode gets the renderer's own screens, drawn inside the theme's stage. After an install the runner keeps itself, the `.lip` and the pinned key in `{install}/.liminal/runner/`, under its own file name, so later modes need nothing that was not installed. On Windows the install's Installed apps entry names that copy: `UninstallString` is `"<copy>" uninstall` and `QuietUninstallString` is `"<copy>" --headless uninstall` (SPEC §8, D280); the WinUI 3 shell and the canvas runner keep theirs the same way.

## Window and look

A target whose renderer is `web` has a look picked by its theme and its stage's `style`: `fizz-modern` or `style = "win11"` is Windows 11, the `neutral` theme is Neutral, anything else is Afterglow. Afterglow and Neutral open at 1024 by 720 and scale their stage to the window as it is resized (the table is in `li_render_web::look` and the renderer's `STAGE`, kept the same).

**Windows 11 is the host's own window.** The runner never draws window chrome inside its real window: no drawn title bar or caption buttons, no border or shadow, no wallpaper. The renderer is asked for `fit: 'native'`, which draws only the client area: Fluent tokens with `light-dark()`, the system's accent through the CSS `AccentColor` keyword, and no wall, title or credit line. The window itself is Windows': created transparent, not resizable and not maximisable, centred, and sized to the area the page fills.

`RunInfo.window` (`RunWindow`) carries everything the shell and the page need. `titlebar`, `backdrop`, `solid_when_unfocused` and `accent` come from the target's `[target.window]` (`docs/runtime-options.md`), the size from the theme or the look, and every field has a default:

| Field | Values | Default | Does |
|---|---|---|---|
| `width`, `height` | CSS pixels | 680 by 480 for Windows 11 | The area the page fills. A theme sets both with `width` and `height` on its stage's root, within 480 by 320 and 1600 by 1200 |
| `titlebar` | `native`, `custom` | `native` | `native` is the system's title bar. `custom` removes the frame and the page draws the shared window chrome (`@liminal-hq/studio-chrome`, minimise and close only, double-click off, drag by the bar) in its Windows 11 style, 32 px taller |
| `backdrop` | `mica`, `acrylic`, `none` | `mica` | The material behind the transparent page, asked of the vendored window-effects plugin. Where the plugin reports the system cannot draw it, the page is solid (`#f3f3f3` or `#202020`) |
| `solid_when_unfocused` | boolean | `true` | The page turns solid while the window is not the active one. Windows flattens Mica and Acrylic then anyway, so `false` has little visible effect there |
| `accent` | `system`, `theme` | `system` | `theme` keeps the look's own brand colour |

The page marks the document `data-backdrop="mica"` (or `acrylic`) once the material is applied, and its surfaces become transparent only then. It asks again when the system's light or dark setting changes. No DWM caption colours are set: an explicit caption colour replaces the Mica under the bar.

**Previews may draw a frame; the runner never does.** The Studio's preview of a `fit: 'native'` page can draw a marked frame around it to show what Windows will draw; the runner passes no frame, and a test holds it to that.

**The window cannot start.** The shell exits with code 4 when it cannot make or show its window (a system with no WebView2 shows the system's own message first). A first-stage program that started the runner reads 4 as "run the classic setup instead".

The plugin behind the backdrop is Waypoint's `window-effects`, vendored in `apps/runner/src-tauri/plugins/window-effects` (`PROVENANCE.md` there says how it is refreshed). It is not edited here.

## Keyboard and accessibility

- Enter presses the page's default button, unless a control has focus; Ctrl+Enter presses it from anywhere, a choice included. Esc presses Cancel on a page (not during the commit, where only the Cancel button cancels). Alt+Left presses Back. A button that is switched off is a disabled `<button>`, so none of these press it.
- A new page puts focus on its first input or choice, else its default button.
- Choices are `role=radio` and `role=checkbox` with `aria-checked`; meters are `role=meter` with values; windows and dialogs carry their label. The main region is named for the product, and a polite live region says each page's title, what validation rejected, and the commit's progress by tenths.
- Every string the runner makes itself is in `apps/runner/src/i18n/messages.ts` and read with `t()`; the project's own pages are its own text.

## Headless and tests

`liminal-runner --headless` and the smaller `liminal-runner-headless` binary (in `li-render-web`, no Tauri) answer every page from `--answer key=value`, as `liminal-engine --headless` does, with one difference: they press Next only if the page allows it. A page whose Next is switched off (a licence not accepted) fails the run with a message naming the answer it needs. `--events FILE` writes every event the window would have got, one JSON object per line.

- `crates/li-render-web/tests/examples.rs` installs the Lt. Fizz (Windows 11) and Planboard (Afterglow) web targets into a scratch `HOME`, checks the look, window, pages, commit page, progress and the licence text, then uninstalls; it also repairs, modifies and updates through a signed feed.
- `apps/runner` tests drive the page with `createTestApi`, a scripted stand-in for the shell: pages, answers, the double press, cancel, the end and the failure, and the keys.

## Building a bundle

```sh
liminst build -t windows-x86_64:web --web-runner path/to/liminal-runner -o build/fizz
```

stages `build/fizz/web/`: the runner (`liminal-runner.exe` for a Windows target), `payload.lip`, `project/installer/…` and `manifest.json` (product, target, look, window, sizes and SHA-256 hashes). A `web` target builds this output by default, and any other output it lists as well; `--output` with names that omit `web` skips it. Without `--web-runner` the folder holds `liminal-runner.placeholder`, which says how to get a runner.

Building the runner is slow and needs the Tauri system libraries (WebKitGTK on Linux), so it is not part of `make validate`:

```sh
bun run runner:build                  # tauri build --no-bundle; writes liminal-runner under the target directory
liminst build -t windows-x86_64:web --build-web-runner   # runs that first, then stages the bundle
bun run runner:dev                    # the shell against the Vite dev server on port 1421
```

`bun run --cwd apps/runner tauri build` makes the platform installers of the runner itself. The runner builds for the platform it runs on; a Windows bundle needs a Windows build of the runner.

## One file for Windows

A `windows-x86_64:canvas` target builds the same file with the canvas runner as the modern program (see [runtime-options.md](runtime-options.md#one-file-for-a-lintel-target)); what differs is the modern pack and runtime code 3.

A Windows `web` target built with a runner writes `<slug>-<version>-setup.exe` beside `web/` when its outputs name `setup-exe`. It is not the runner: it is the Win32 `SETUP.EXE`, which starts on Windows 95 and later and chooses (D231, D232):

```text
SETUP.EXE (stamped stub) | SETUP.LPK (the fallback's, when one is named) | stored .LPK (RUN.EXE, PAYLOAD.LIP, MANIFEST.JSO) | LISETUP2 trailer
```

| Trailer bytes | Is |
|---|---|
| 8 | the magic `LISETUP2` |
| 8 + 8 | the classic pack's offset (from the start of the file) and length, little-endian; zeros with no fallback |
| 8 + 8 | the modern pack's offset and length |
| 1 | what the modern program needs: 1 the web runner (WebView2), 2 the WinUI 3 shell (nothing; it carries its own runtime), 3 the canvas runner (nothing; high contrast prefers the classic setup) |
| 1 | what to do when WebView2 is missing, the target's `[target.window] webview2` (D253): 0 `fallback`, 1 `bootstrap`, 2 `require` |
| 2 | zero (a trailer with anything here is not read) |
| 4 | the lowest Windows build the modern program runs on (17763, Windows 10 1809) |

The trailer counts only when the packs follow each other and the last ends where the trailer begins. The stub is everything before the first pack, and it is what the installed `UNINST.EXE` is. Both packs are ordinary `.LPK` files; the modern one has every chunk stored, and its `RUN.EXE` entry's long name is the runner's real file name. The code is `li_retro::chooser` (the trailer and `decide`, host-tested), `win32/setup/src/chooser.rs` (the machine) and `crates/li-build/src/composite.rs` (the writer).

**What the stub does.** `decide` takes the machine and the switches and returns one answer:

| Machine | Answer |
|---|---|
| Windows 10 1809 or later, 64-bit (x64 or ARM64), WebView2 installed | the runner |
| Windows 10 1809 or later, 64-bit, no WebView2 | what `webview2` says (below) |
| Anything lower (Windows 95 to 8.1, Windows 10 before 1809, 32-bit Windows 10 or 11) with a fallback | the classic setup inside the file |
| The same with no fallback | a message box that names the first missing thing (Windows, 64-bit) |
| A canvas runner (code 3) where it can run, with Windows high contrast on and a fallback | the classic setup inside the file, which draws in the system colours; with no fallback the canvas runner runs |
| `/CLASSIC` | the classic setup, whatever the machine; a message when the file has none |
| `/MODERN` | the runner, whatever the machine says |

The runner is unpacked into a `liminal-setup-*` folder in the temporary directory, started with the arguments the stub did not take (`/CLASSIC`, `/MODERN` and `/ELEVATED` are the stub's), waited for, and its exit code is the setup's; the folder goes when it ends. A runner that exits with 4 (its window could not start) is followed by the classic setup, unless `/MODERN` was given. The classic setup gets the same arguments, so runner-only arguments such as `--headless` need `/MODERN`.

**When WebView2 is missing (D253).** Only a machine that reaches the runner in every other way (Windows 10 1809 or later, 64-bit) is asked; older Windows never look for WebView2. The target's `[target.window] webview2` is the trailer's byte, so it works with no classic pack:

| `webview2` | The first stage |
|---|---|
| `fallback` (the default for a target with a `fallback`) | runs the classic setup; with none, the message that names WebView2 and gives Microsoft's link |
| `bootstrap` (the default for a target with none) | fetches Microsoft's Evergreen bootstrapper, runs it with `/silent /install`, looks for WebView2 again and runs the runner if it is there; if not, the classic setup, or with none the message "Setup could not install Microsoft Edge WebView2" |
| `require` | a message that names WebView2 and gives the link, and exit code 1, even when the file carries a classic setup |

The bootstrapper is not carried in the file: it is Microsoft's, about 1.7 MB, and carrying it would add that to every setup that never needs it. The first stage fetches `https://go.microsoft.com/fwlink/p/?LinkId=2124703` over HTTPS with the system's `curl.exe` (in Windows 10 1803 and later, so on every machine that gets this far; the same address and tool as `prereq.webview2 downloadBootstrapper`) into the temporary folder, and a small window with one line says that Setup is getting WebView2 while it waits. The file is deleted afterwards. The fetched file's signature is not checked here. `/CLASSIC` and `/MODERN` go first, as before. For tests, `LISETUP_WEBVIEW2_URL` replaces the address (any URL `curl` reads, such as `file:///`), and a `/DUMP` file receives each first-stage message as `message: text` instead of a message box.

**Elevation (D233).** The stub's manifest asks for administrator rights only for a `machine` scope; otherwise the runner relaunches itself with `runas` when it needs to. The classic setup and the `UNINST.EXE` it leaves write to Program Files, so on Windows Vista and later, when the process is not elevated, they start themselves again with `runas` (`/ELEVATED` marks the second run) and return its exit code; declining the prompt gives 1223. Windows 95 to XP need nothing.

**The x64 runner is not stamped (D234).** Only the stub carries the product's icons, Version tab and manifest. The runner sets its icon at run time.

**`setup-exe-raw`** writes `<slug>-<version>-setup-raw.exe`, the runner followed by one stored pack and a 24-byte `LISETUP1` trailer (D151), for a person who asks for a file with no first stage:

```text
liminal-runner.exe | stored .LPK (PAYLOAD.LIP, MANIFEST.JSO) | LISETUP1 | offset u64 | length u64
```

The runner opens its own file (`std::env::current_exe`), reads the last 24 bytes and, when the magic is there and the offset and length add up to the file's size, reads the pack through a ranged `li-lpk` source into a `liminal-setup-*` folder in the temporary directory. The install runs from that folder, which goes when the run ends (also before an elevated relaunch, which unpacks again for itself). The runner it keeps in `{install}\.liminal\runner` stops at the pack, so later commands carry no payload twice. With no `--install-dir` it installs to `%LOCALAPPDATA%\Programs\<name>` (user scope) or `%ProgramFiles%\<name>` (machine scope). The code is `li_runner::appended`; `liminst build` writes it in `crates/li-build/src/web.rs`.

The files are unsigned. Adding an Authenticode signature would have to cover the appended packs, so it is a step for a release, not for this format.

The file carries the payload twice, once in the classic setup and once beside the runner (D240); one shared payload is later work.

**Uninstall.** Windows will not delete a running program, so `uninstall` from `.liminal\runner` first copies the runner to a `liminal-uninstall-*` folder in the temporary directory and runs there (`li_runner::rerun_uninstall_from_temp`, called before a window opens). The copy undoes the receipt, then starts a hidden `cmd` that waits about four seconds and removes the stash, `.liminal`, the install folder if empty and its own folder, once both programs have exited.

**The runner in CI.** `runner.yml` builds the runner for `windows-x86_64` on a Windows runner (`bun run runner:build`) and uploads `liminal-runner-windows-x86_64.exe`; `release.yml` builds it the same way for a tag and the release carries it. On Linux, `cargo xwin build --release --target x86_64-pc-windows-msvc --features tauri/custom-protocol` in `apps/runner/src-tauri` makes the same file after `bun run --cwd apps/runner build`.

## Not done

- The finish page's "launch" choice is drawn and kept in the answers, but the runner does not start the product from it yet.
- A dark or light colour scheme switch is the system's; the runner has no setting for it.
- Free space for a folder the person types is measured when the page is answered, not as each key lands.
