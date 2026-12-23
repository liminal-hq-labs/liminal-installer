# The canvas runner

`liminal-canvas` installs, updates, modifies, repairs and uninstalls a product in a window drawn by [Lintel](https://github.com/liminal-hq-labs/lintel). It is the `canvas` renderer's counterpart of the web runner: the same engine, flows, layouts, scripts, receipts and rollback, in one program with no libraries to carry.

## Parts

| Part | Is |
|---|---|
| `li_render_web::Session` | Runs the flow on its own thread; pages out, answers in. The same as the web runner and the WinUI 3 shell |
| [`canvas/view`](../canvas/view/README.md) | A page as Lintel elements: the looks, the keys, the accessibility tree and headless frames |
| `canvas/runner` | The window, the dialogs, the folder chooser and the command line |

`canvas/` is its own Cargo workspace over Lintel pinned by commit ([PROVENANCE.md](../canvas/PROVENANCE.md)).

## The command line

The commands and options of `liminal-runner`, with `install` when none is given, and:

| Switch | Does |
|---|---|
| `--headless` | No window; every page is answered from `--answer` |
| `--events FILE` | Writes every event of the run, one JSON object per line |
| `--theme light` or `dark` | Forces the scheme; otherwise the window follows the system, live |
| `--shot STEP --out FILE.png` | Draws the page of that step with no window. A step after the commit installs first |
| `--scale N` | The scale of a `--shot` picture |
| `--probe` | Exits 0 if the desktop can be reached, else 4; nothing runs |

Exit codes: 0 success, 1 failure (changes rolled back), 2 bad arguments, 3 cancelled, 4 no window.

The Studio's Lintel card is a `--shot` of the target's first page by the runner built for the Studio's machine, in a scratch home, with the theme's colour files beside a copy of the program ([studio.md](studio.md#compiled-content-and-real-render), D275).

## The window

The theme's size plus the title bar, fixed, centred (Wayland places windows itself), with `setup.ico` as its icon. The title bar is Lintel's, in the Windows 11 style on Windows and GNOME's elsewhere, with Minimise and Close. Cancel, Escape and Close ask “Exit setup?” in a child window; on the finish page Close is Finish. A run with no flow, such as a repair, shows its progress and an end screen.

Browse opens the system's chooser: the common item dialog on Windows, the desktop's portal on Linux, else `zenity`. With neither, the window says so and the folder can be typed. The box takes the folder picked plus the product's folder name.

## In a Linux .run

A `linux-x86_64:canvas` target's `.run` carries this program as its window, beside the terminal engine and a script that picks one ([runtime-options.md](runtime-options.md#the-run-for-a-lintel-target), D276). `--probe` is what the script asks first: it makes winit's event loop and exits 0, or 4 with the reason, and starts no run. A run with no flow, such as a repair, begins its work before there is a window, so asking by opening one would be too late.

Build it on the oldest distribution the product supports: it needs a glibc at least as new as the one it was built against.

## Files beside the program

`setup.ico`, `theme-light.json`, `theme-dark.json` and `NOTICE.txt`, as the one-file setup packs them ([runtime-options.md](runtime-options.md#one-file-for-a-lintel-target)). They are read from beside the program, from a pack appended to it, or from the kept copy in `.liminal/runner/`, where an install puts them.

## Building

```sh
cd canvas
cargo build --release -p liminal-canvas            # this system
bash tools/size.sh                                  # the Windows program (cargo xwin), size and import gates
bash tools/check.sh runner                          # lints, tests and the gates
bash tools/check.sh licences                        # cargo-deny and the NOTICE.txt drift check
```

## Licences and NOTICE

`canvas/deny.toml` holds the allowed licences (Apache-2.0, MIT, BSD-3-Clause, OFL-1.1, Unicode-3.0 and Zlib, with ISC for `libloading` and BSL-1.0 for `clipboard-win` and `error-code`) and where crates may come from: crates.io and Lintel, at a pinned revision.

`canvas/NOTICE.txt` is written by `tools/notice.sh` and committed: what `cargo tree` links into the program on Linux and on Windows, the Lua that `mlua` compiles in, the Rust standard library and the four fonts, each with its licence texts. A crate published without a copy of its licence gets the standard text of the licence it names, and AccessKit's crates get Chromium's, whose code they derive from. Run the script again after any change to `Cargo.lock`.

## CI and releases

| Job in `canvas.yml` | Does |
|---|---|
| Canvas view, Canvas runner | the checks above; the runner job also uploads the Windows program and Lt. Fizz's `payload.lip` |
| Canvas licences | `check.sh licences` |
| Canvas smoke | on `windows-2022`, `tools/smoke.ps1`: install, repair and uninstall with no window, then through UI Automation the welcome heading, Next disabled until the licence is accepted, and Esc to exit code 3. The tree is uploaded as `canvas-uia-dump` (`tools/uia.ps1`) |

The heading is found by its localized control type, since it has no `HeadingLevel` (D262). A session that cannot show a window runs the headless half only and says so in a warning.

A tagged release attaches `liminal-canvas-windows-x86_64.exe` (the size-gated cross-build), `liminal-canvas-linux-x86_64` and `NOTICE.txt`.

## Measured

| What | Value | Where |
|---|---|---|
| `liminal-canvas.exe` | 12.9 MB, 5.4 MB deflated | cross-build, fat LTO |
| Linux program | 13.9 MB | x86_64 release |
| Launch to first paint | 275 ms median of three; 763 ms the first launch after copying | Windows 11 VM, 1100 by 720 window at 175 percent |
| Working set | 53 MB (29 MB private) at 1100 by 720; 34 MB at 640 by 480 | the same |
| One-file `setup.exe` to first paint | 1.11 s median of four at 100 and 200 percent, 1.43 s at 175 percent on a fresh boot; the runner starts about 0.83 s after launch | Windows 11 VM, Lt. Fizz's composite (6.0 MB), 1100 by 760 |
| Working set through `setup.exe` | 39 MB at 100 percent, 59 MB at 175, 68 MB at 200 (14, 28 and 34 MB private) | the same |

The runner's own start is the 275 ms above; the rest is the first stage inflating 5.4 MB to the program in `%TEMP%` and Windows scanning the file it has just written. The pass, its pictures and what it does not cover are in `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-11/h/`.

## Run on Windows 11

Through a real `liminst build` composite, with the network cable off: every page of Lt. Fizz and the neutral example at 100, 175 and 200 percent in light and dark; install, the kept runner in `.liminal\runner\`, uninstall from it with and without its window, and nothing left in `%TEMP%`; `/CLASSIC`, `/MODERN`, a runner exit code 4 running the classic setup (and returning 4 with `/MODERN`); high contrast running the classic setup when the file has one; Browse with the system chooser adding the product folder; Windows' default accent drawn in its readable shade (D273). The UI Automation tree matches the view's accessibility goldens node for node, except that the heading has no `HeadingLevel`, automation ids and access keys are empty, and a component switch is a button.

## Not yet

- Narrator, an input method, Windows text scaling, a live scale change, Windows 10 and ARM64 have not been run.
- The window draws its own colours under high contrast; the first stage runs the classic setup instead when the file has one.
- No Installed apps entry is written; the product is removed through the kept runner.
- Alt+Left does not go back while the focus is in a text box.
- Access keys, the default-button role, automation ids and heading levels wait on Lintel and accesskit ([the view's README](../canvas/view/README.md#what-waits-on-lintel-wp-rto-11b)).
- The runner's own words are English only.
- The window shows before its first frame is drawn.
