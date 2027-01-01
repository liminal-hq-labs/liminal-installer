# Runtime options

A project chooses, per Windows target, how its setup program is built, what it carries and how it looks on new and old Windows. The choice is a **runtime option**: a renderer plus that renderer's look settings (D226). This page is the reference for the model and the rules; `SPEC.md` §3 is the summary and `docs/decisions.md` has the reasons.

## Contents

- [The options](#the-options)
- [In installer.toml](#in-installertoml)
- [What an option asks of a machine](#what-an-option-asks-of-a-machine)
- [What runs where](#what-runs-where)
- [The .run for a Lintel target](#the-run-for-a-lintel-target)
- [What has been run](#what-has-been-run)
- [Checks](#checks)
- [The title bar](#the-title-bar)
- [Known gaps](#known-gaps)
- [Where the rules live](#where-the-rules-live)

## The options

| Option id | Plain name | Renderer | Target ids | Status |
|---|---|---|---|---|
| `dos-text` | DOS text mode | `tui-retro` | `dos-x86` | Ready |
| `win16` | Windows 3.1 | `win16` | `win16-x86` | Ready |
| `win32-classic` | Classic Windows | `win32-classic`, `look = "classic"` | `windows-x86`, `windows-x86_64` | Ready |
| `win32-modern` | Windows, modern look | `win32-classic`, `look = "auto"` or `"modern"` | `windows-x86`, `windows-x86_64` | Ready |
| `web-native` | Web window, native fit | `web` | `windows-x86_64` | Ready |
| `winui3` | WinUI 3 | `winui3` | `windows-x86_64` | Experimental |
| `lintel` | Lintel canvas | `canvas` | `windows-x86_64`, `linux-x86_64` | Experimental |

`win32-classic` keeps its renderer id although it can now look modern: renaming it would break projects, receipts and goldens (D227). A target with the `tui` renderer, or on a system no option lists, has no option.

The `lintel` option's window is `liminal-canvas` ([canvas.md](canvas.md)). A `windows-x86_64` target's `setup-exe` carries it when a build of it is given or found, and is skipped with a note otherwise. A `linux-x86_64` target's `.run` carries the Linux build of it beside the terminal engine ([The `.run` for a Lintel target](#the-run-for-a-lintel-target)).

## In installer.toml

```toml
[[target]]
id       = "windows-x86_64"
renderer = "web"
theme    = "quill-modern"
outputs  = ["setup-exe"]
fallback = "windows-x86:win32-classic"

[target.win32]             # win32-classic only
look   = "auto"            # auto | classic | modern
accent = "system"          # system | theme

[target.window]            # web and winui3; canvas reads accent only
titlebar             = "native"    # native | custom
backdrop             = "mica"      # mica | acrylic | none
solid_when_unfocused = true
accent               = "system"    # system | theme
webview2             = "fallback"  # web only: fallback | bootstrap | require
```

Every key is optional, and a table that is missing stays missing when the file is written, so a project that has none of them builds exactly as it did before. The defaults are the ones shown first or written here: `look = "classic"` (a target with no `[target.win32]` is classic), `accent = "system"`, `titlebar = "native"`, `backdrop = "mica"`, `solid_when_unfocused = true`. `webview2` is `fallback` when the target names a `fallback` and `bootstrap` when it does not. An unknown key or word is a parse error.

- **`look`.** `classic` is the Windows 95 look on every Windows. `modern` turns on themed controls, the system font, per-monitor DPI and the title bar and corner settings wherever the running Windows has them. `auto` is `modern` from Windows 10 and `classic` below it, decided at run time.
- **`accent`.** For `win32-classic`, the banner colour when the theme has no side picture. For `web`, the window's accent. The WinUI 3 shell does not read it yet and always uses the system accent. For `canvas`, the accent of buttons, ticks and meters, darkened or lightened where the system's colour would not read (D273).
- **`solid_when_unfocused`.** The web runner reads it. The WinUI 3 shell does not yet.
- **`backdrop`.** Mica falls back to none where Windows has no effect to give; Acrylic maps to Windows' desktop acrylic on `winui3`.
- **`webview2`.** What the one-file setup's first stage does when Microsoft Edge WebView2 is missing, which is not the product's `prereq.webview2`: `fallback` runs the `fallback` target, `bootstrap` fetches and runs Microsoft's Evergreen bootstrapper (it is downloaded, not carried: about 1.7 MB per file for something most machines never need) and then runs the window, falling back or showing a message if that fails, `require` shows a message that names WebView2 and exits with an error, even when a fallback is there. The build writes the choice into the file's trailer (D253; [web-runner.md](web-runner.md#one-file-for-windows)). It applies only to Windows 10 1809 and later, 64-bit; older Windows runs the fallback as before. A `winui3` target does not need WebView2 and ignores it.
- **`fallback`.** Another target of the same project and operating system family, as `os-arch:renderer`, whose reach goes lower. It is the cross-runtime version of `look = "auto"`.
- **Which themes a renderer draws.** A theme lists the renderers it was written for (`renderers`). A renderer can draw a theme that lists it, and the WinUI 3 shell can draw any theme: it composes the page tree and takes its colours from the theme's stage, so it needs no listing (D253). `theme_supports_renderer` in `li-build` is the one rule. `liminst check` warns `renderer-not-supported` (when the theme has no `fallback`) and the Runtime screen refuses a card with `theme-cannot-draw` through it, so they cannot disagree.
- The theme owns what pages look like and the web window's size. The target owns what ships and how the window behaves.

## What an option asks of a machine

`runtime_options()` in `li-build` returns, for each option, its size, what it needs, the Windows it reaches and what happens below that. A size is `measured` when a build found the runtime file, `estimate` when it is a spike's number, and `unknown` when nobody has measured it. The Studio and the build swap an estimate for a measured size when they find the runtime file (D239, D241): the Classic Windows runtime, the WinUI 3 shell's folder and the Lintel runner have been measured that way (the Windows program for a Windows target, the runner built for this machine for a Linux one; D275).

| Option | Setup size (estimate) | Needs | Reaches | Below its reach |
|---|---|---|---|---|
| Classic Windows | 218 KB stamped, 82 KB deflated, plus `SETUP.LPK` | Nothing | Windows 95 and later | Not applicable |
| Windows, modern look | 221 KB stamped | Nothing | Windows 95 and later | Windows 95 to 2000 keep the classic look |
| Web window, native fit | 14.1 MB runner | Microsoft Edge WebView2 | Windows 10 1809 and later, 64-bit | The fallback target, or a message |
| WinUI 3 | 68 MB in 240 files, 26 MB zipped | Nothing; it carries its own runtime | Windows 10 1809 and later, 64-bit | The fallback target, or a message |
| Lintel canvas, Windows | 12.5 MB in one file | Nothing | Windows 10 1809 and later, 64-bit | The fallback target, or a message |
| Lintel canvas, Linux | Unknown | X11 or Wayland libraries for the window; see below | 64-bit Linux | The terminal setup |

The Lintel estimate is the Lintel spike's CPU build (7.8 MB) plus the engine as `li_setup.dll` measures it (4.6 MB). The runner itself, cross-built with the static C runtime, measures 12,884,992 bytes, 5,386,952 deflated, and imports only system DLLs; `canvas/tools/size.sh` holds it to 13.2 MB and 6 MB (D289).

DOS and Windows 3.1 have no estimate: the runtime file the build finds is measured at build time.

## What runs where

`runtime_matrix(project, target)` gives one row for each kind of Windows: Windows 95 to Me, NT 4 and 2000, XP, Vista to 8.1, Windows 10 before 1809, Windows 10 1809 and later, Windows 11, 32-bit Windows 10 and 11, and ARM64 Windows 11. A row says what the person sees (`classic-look`, `themed-controls-classic-layout`, `modern-look`, `web-window`, `winui-window`, `canvas-window`, `runs-fallback`, `message` or `not-built`), which target runs it, and how sure that is: `verified` (run on that Windows), `by-reading` (worked out from the code and documentation) or `not-verified`. Rows nobody has run are shown, not hidden. A DOS, Windows 3.1 or non-Windows target has no rows.

With `look = "auto"`, Windows 95 to 2000 keep the classic look, XP to 8.1 get themed controls with the classic layout and font, and Windows 10 and later get the modern look. With `modern`, everything from XP up is modern and Windows 95 to 2000, which have no themes, stay classic. A `web`, `winui3` or `canvas` target runs its `fallback` on every Windows below its reach, or shows a message when it has none. A `canvas` target's Windows 11 row is `verified` (D278); its other rows are `not-verified`.

## A Lintel target

A `canvas` target on `windows-x86_64` or `linux-x86_64` is the `lintel` option (D257). Its window draws its own title bar and reads one `[target.window]` key, `accent` (D258).

A theme may carry `canvas/light.json` and `canvas/dark.json`, which change colour roles for the Lintel window and nothing else (D259):

```json
{ "name": "Mine", "base": "afterglow-light", "roles": { "surface.app": "#f3f3f3" } }
```

`roles` is required, `name` and `base` are optional, and no other key is read. A role is `group.field` from `CANVAS_ROLES`, a base is one of `CANVAS_BASES` (both in `li-build`'s `canvas_theme.rs`) and a colour is `#rrggbb`. `liminst check` reads the files of the theme each `canvas` target draws with and reports `canvas-theme-invalid`.

## One file for a web target

A Windows `web` target's `setup-exe` is the Win32 first stage with the classic fallback and the runner inside (D231, D232): the first stage runs the runner where the machine can and the classic setup where it cannot, so one file reaches Windows 95 and later. `setup-exe-raw` is the runner on its own (D151). The layout, the trailer and the switches (`/CLASSIC`, `/MODERN`) are in [web-runner.md](web-runner.md#one-file-for-windows); the facts it adds to the matrix:

- With a `fallback`, the rows below the web option's reach run that target; the first stage makes the choice at run time, so the rows are `by-reading` until a Windows 95, 98 or Me machine runs it.
- The file is about the stub (150 KB), the classic pack, the modern pack and the runner: the project's files are carried twice (D240).
- The first stage asks for administrator rights only when the modern target installs for the machine, and asks again for the classic path when it needs them (D233).

## One file for a WinUI 3 target

A `winui3` target's `setup-exe` is built the same way, with the WinUI 3 shell's folder where the runner would be (D245). The first stage needs no WebView2 for it, only Windows 10 1809 and 64-bit. The build needs the folder: `--winui-shell DIR`, `LIMINST_WINUI_SHELL`, Preferences > Runtimes or a checkout's `winui/out/shell`; with none it skips `setup-exe` and says so. The pack holds the folder with its subfolders, deflated (68 MB becomes about 26 MB), `payload.lip`, `NOTICE.txt` and the product's icon; the licence page carries Microsoft's clause (D237). See [winui.md](winui.md#in-a-build).

## One file for a Lintel target

A `windows-x86_64:canvas` target's `setup-exe` is the same composite, with the canvas runner as the modern program:

```text
SETUP.EXE (stamped stub) | SETUP.LPK (the fallback's, when one is named) | deflated .LPK (RUN.EXE, payload.lip, manifest.json, …) | LISETUP2 trailer (runtime 3)
```

| In the modern pack | Is |
|---|---|
| `liminal-canvas.exe` (`RUN.EXE`) | the runner |
| `payload.lip` | the payload with the project bundled in it |
| `manifest.json` | product, target, look, window size, sizes and SHA-256 hashes |
| `setup.ico` | the product's `icon`, when it names one |
| `NOTICE.txt` | the licences of what the runner is built from |
| `theme-light.json`, `theme-dark.json` | the theme's `canvas/light.json` and `canvas/dark.json`, when it has them |

`setup-exe-raw` is the runner with the same files appended under the `LISETUP1` trailer (D151), with no first stage.

**One 64-bit file.** `setup-exe-x64` in place of `setup-exe` leaves the first stage out: the runner is stamped as PE32+ with the product's icons, Version details and manifest (`asInvoker` for a user-scope install, per-monitor DPI aware), then the pack is appended (D293). The file is named as `setup-exe`'s is, so a target names one of the two, and it takes no `fallback`. What it gives up is the first stage's own words: 32-bit Windows and Windows before 10 1607 refuse the file themselves, and from 1607 to 1803 the runner says what it needs and exits 1. Neither has been tried on such a Windows.

**Finding the runner.** `--canvas-runner PATH`, then `LIMINST_CANVAS_RUNNER`, then a checkout's `canvas/target/x86_64-pc-windows-msvc/release/liminal-canvas.exe`; an empty `LIMINST_CANVAS_RUNNER` means there is none. A named file that cannot be read fails the build. With no runner, `setup-exe` and `setup-exe-raw` are skipped with the "not available yet" note, as before. `NOTICE.txt` is read from beside the runner, else from `canvas/NOTICE.txt` of the checkout the runner is in; with neither, the build warns (`canvas-notice-missing`) and carries none. A Linux `canvas` target has its own path, [below](#the-run-for-a-lintel-target), and any other `canvas` target builds as before.

**What the first stage does.** The runner needs Windows 10 1809 and 64-bit and nothing else. With Windows' high contrast on and a `fallback` named, the classic setup runs instead, since the runner does not draw high contrast; `/MODERN` overrides that, and `/CLASSIC` and exit code 4 work as for the web runner.

## The .run for a Lintel target

A `linux-x86_64:canvas` target's `.run`, built with `--engine`, carries the window and the terminal engine (D276):

| In `engine/` | Is |
|---|---|
| `liminal-setup` | the script the `.run` starts: the window when one can open, else the terminal engine |
| `liminal-canvas` | the canvas runner for Linux |
| `liminal-engine` | the terminal engine |
| `NOTICE.txt` | the licences of what the runner is built from |
| `theme-light.json`, `theme-dark.json` | the theme's `canvas/light.json` and `canvas/dark.json`, when it has them |
| `setup.ico` | the product's `icon`, when it names one |

The `.run` unpacks them to a temporary folder and starts the script there; the install folder is untouched until the install begins, and the temporary one goes when the setup ends (D290). The install keeps all of them in `.liminal/runner/`, so `.liminal/runner/liminal-setup repair` and `uninstall` choose the same way.

**The terminal engine runs** when neither `DISPLAY`, `WAYLAND_DISPLAY` nor `WAYLAND_SOCKET` is set, when the window program cannot load or reach the display (`liminal-canvas --probe`, asked before any work), when the window cannot be shown (exit 4), or with `--text`, `--headless` or `--look`: `sh product.run -- --text`. A run that fails or is cancelled in the window is not run again. The terminal fills the same placeholders and takes the same ticks and folder as the window (D292); a page can leave a picture out of it with an override for `tui`.

**Finding the runner.** `--canvas-host-runner PATH`, then `LIMINST_CANVAS_HOST_RUNNER`, then a checkout's `canvas/target/release/liminal-canvas`; an empty variable means there is none. It must be an x86-64 Linux program. With none, or without `--engine`, the `.run` is the one a canvas target had before, byte for byte, and the build says why it has no window. Other output formats (`deb`, `rpm`, `arch`) carry no window.

**What the machine needs.** The terminal engine and the window are dynamically linked, so each needs a glibc at least as new as the one it was built against; the build's note on the `.run` names the window's. Build both on the oldest distribution the product supports. The window also loads, as it starts, the X11 libraries (`libX11`, `libXcursor`, `libXi`, `libxkbcommon-x11`) or the Wayland ones (`libwayland-client`, `libxkbcommon`), which desktops have and servers and containers often do not; the Browse button needs a desktop portal or `zenity`. A machine without them gets the terminal setup.

## What has been run

One pass per option, with Lieutenant Fizz installed through a real `liminst build` output, same seven pages and the same file names for each (WP-RTO-10; the pictures and the matrix are in `~/Documents/Liminal HQ/Liminal Installer/runtime-options/`, `matrix.md` and `WP-RTO-10/`):

| Option | Windows 11 | ReactOS | Windows Me | Windows 95 |
|---|---|---|---|---|
| Classic Windows | all pages, light | all pages | the fallback below ran its code | all pages, plain and IE4 shells |
| Windows, modern look | all pages, light and dark (dark changes the title bar only) | all pages; `auto` shows the classic look below Windows 10, as specified | not run; `auto` and `modern` draw classic | `auto` and `modern` draw classic |
| Web window, native fit | all pages, light and dark; about 4.3 s from start to window for a 3-file product by 0.5 s polling; WP-RTO-12 measured about 1.0 s with 30 ms polling | not run (no WebView2) | the first stage chose the classic setup; all seven pages ran | the same |
| WinUI 3 | all pages, light and dark; about 3.7 s to window; Microsoft's clause on the licence page | not run | not run | not run |
| Lintel canvas | all pages at 100, 175 and 200 percent, light and dark, and the neutral example; about 1.1 s from launch to the first painted page; install, uninstall from the kept runner, `/CLASSIC`, `/MODERN`, exit code 4 and high contrast choosing the classic setup (WP-RTO-11h) | not run | not run | not run |

On ReactOS a second install from the same read-only CD now works: the "Windows error 5" there was the uninstaller copy keeping the CD's read-only attribute, which Windows does too, and is fixed (D254, WP-ROS-1). A Windows 11 run proves the Windows 11 row of `runtime_matrix()`; the Windows Me run is the first real run of a web target's fallback chain on a Windows 95 family system, and the Windows 95 to Me row of `runtime_matrix()` is `verified` for what the Windows Me and Windows 95 runs proved: the classic setup (install, launch, upgrade, reinstall, uninstall, keyboard use), the one-file web `setup.exe` choosing classic, `/CLASSIC`, `/MODERN` failing cleanly (exit 4), and `look = "auto"`, `"modern"` and accent settings drawing classic. Windows 95 is OSR2.5 in the DOSBox-X test bed ([win95-testbed.md](win95-testbed.md)), run twice, on its own shell with `COMCTL32` 4.70 and with the Internet Explorer 4 shell (4.72); it also ran the Browse picker, a machine-scope install and the `WININIT.INI` removal of the uninstaller's copy after a restart. Retail Windows 95 and Windows 98 have not run (no image). A WinUI 3 target's row on 95 and Me stays not verified. The Lintel pass ran with the network cable off; its folder chooser, and the web and WinUI 3 windows' choosers, add the product folder to a pick, and Windows' default accent is drawn in the shade D273 gives. Not run anywhere: Windows 10, 32-bit Windows, ARM64, Windows 98 (no image exists), high contrast in a web or WinUI 3 window, Narrator, right to left, signed files, and a Windows without WebView2.

## Checks

| Code | Severity | Meaning |
|---|---|---|
| `fallback-missing` | Error | `fallback` names a target the project does not declare |
| `fallback-cycle` | Error | Following `fallback` leads back to the target |
| `fallback-family` | Error | The fallback is another operating system family |
| `fallback-not-lower` | Error | The fallback does not reach any lower than the target |
| `fallback-placeholder` | Error | The fallback is a `canvas` target outside Windows, which has no window yet |
| `window-field-unused` | Warning | A `[target.win32]` or `[target.window]` table, or a `winui3` or `canvas` key, that the renderer does not read. For `canvas`: `webview2`, `solid_when_unfocused`, `titlebar = "native"` and any `backdrop` but `none` |
| `webview2-no-fallback` | Warning | `webview2 = "fallback"` with no `fallback` named |
| `canvas-theme-invalid` | Error | A `canvas/light.json` or `canvas/dark.json` of a theme a `canvas` target draws with is not JSON of that shape, or names a colour, role or base that is not one |
| `runtime-outweighs-product` | Warning | A `winui3` target whose files total under 50 MB |

## The title bar

On Windows the title bar belongs to the operating system, so the looks that keep it behave as Windows does:

- **Modern Win32 look.** The setup asks Windows to darken the title bar in dark mode, which only Windows 11 honours (D228). On Windows 10 and earlier it stays light.
- **Classic look.** The title bar follows the system colours.
- **Web window with `titlebar = "native"`.** The same: the system's title bar follows the system colours.
- **Matching a dark theme.** Set `titlebar = "custom"`. The window then drops the system frame and the page draws its own bar in the theme's colours.

## Known gaps

These are recorded, not hidden. The decisions that raised them are D229 to D246; the owner decisions are in the plan's section 6 and the evidence folder's `owner-decisions-and-gaps.md`.

- **WinUI 3, window settings.** `solid_when_unfocused` and `accent = "theme"` are saved and shown by the Runtime screen but the shell does not read them yet. The web runner reads both.
- **The `webview2` setting.** The first stage reads it and acts (D253), checked on Windows 11 with the WebView2 key hidden and in Wine. The bootstrapper is downloaded with `curl.exe`, not carried, and its signature is not checked; a machine with no network runs the fallback or shows a message.
- **Sizes over budget.** The first stage is about 11.5 KiB over its 8 KiB budget (3 KiB of it the `webview2` setting, D253); the WinUI shell's working set at its welcome page is 132 MB against 130 MB. Both were accepted when they were found.
- **Size shown against size shipped.** The Classic Windows card reads the unstamped runtime (136 KB); the file a person gets is stamped (195 KB). The modern look's 221 KB is a spike's estimate; the real file is 196 KB stamped.
- **The licence clause.** Microsoft's distributable-code wording (`winui::LICENCE_CLAUSE`) is the build's own plain summary and needs a read before a release (D237).
- **Matrix rows.** Windows 11 and the Windows 95 to Me row are verified, the latter by runs on Windows Me and Windows 95 OSR2.5; nothing has run on Windows 98. The other rows are by reading or not verified.
- **Payload twice.** The composite carries the product's files twice (D240). The first stage unpacks the runtime before the window; WP-RTO-12 measured the web file at about 1.0 s from launch to window on Windows 11 (the earlier 4.3 s did not reproduce), a quarter of a second of it the stage's own unpacking and most of the rest Windows scanning the freshly written runner and the runner's own start. Nothing in the stage is worth changing (`WP-RTO-12/findings-startup.md`).
- **Classic look and an em dash.** The stock font has no em dash on Windows 11, Me and 95 (on Me and 95 it is the system's own font, which draws the same bar in the Start menu, not ours), so a product name such as "Lieutenant Fizz — Episode One" draws a bar in the banner; ReactOS and the modern look draw it.
- **Lintel.** A build finds a canvas runner and does not build one. The table's size is an estimate until a runner is found (the Studio then shows 12.9 MB, measured). Only the Windows 11 row is verified, and the option stays Experimental: Narrator has not been run, the one-file setup takes about 1.1 s to its first page against a 600 ms budget (0.8 s of it before the runner starts: the first stage inflating it and Windows scanning the new file), the working set at 175 percent is 59 MB against 45 MB, the window does not draw high contrast (with no classic fallback it runs in its own colours), access keys, automation ids and heading levels wait on Lintel, and a component switch reaches UI Automation as a button. A Lintel install, like a web or WinUI 3 one, is listed in Installed apps, and its Uninstall and quiet uninstall run the kept runner in `.liminal\runner\` (D280). The Studio's card is the runner's own frame when a runner built for this machine is found, else an approximate look badged as one; the frame is drawn on Linux, so a Windows target's picture has the title bar the runner draws there, not Windows' (D275). On Linux only the `.run` carries the runner. A `titlebar` or `backdrop` left at its default is told apart from a written one only by reading `installer.toml`.

## Where the rules live

- `crates/li-model/src/runtime.rs`: the types and their defaults.
- `crates/li-build/src/runtime.rs`: `runtime_options()`, `runtime_matrix()`, `option_id_for()` and `options_for_target_id()`.
- `crates/li-build/src/canvas_theme.rs`: the Lintel colour files, their roles, bases and check.
- `crates/li-build/src/check/runtime.rs`: the checks.
- `packages/protocol`: the generated TypeScript of the wire types, never edited by hand.
