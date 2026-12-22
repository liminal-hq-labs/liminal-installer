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

Exit codes: 0 success, 1 failure (changes rolled back), 2 bad arguments, 3 cancelled, 4 no window.

## The window

The theme's size plus the title bar, fixed, centred (Wayland places windows itself), with `setup.ico` as its icon. The title bar is Lintel's, in the Windows 11 style on Windows and GNOME's elsewhere, with Minimise and Close. Cancel, Escape and Close ask “Exit setup?” in a child window; on the finish page Close is Finish. A run with no flow, such as a repair, shows its progress and an end screen.

Browse opens the system's chooser: the common item dialog on Windows, the desktop's portal on Linux, else `zenity`. With neither, the window says so and the folder can be typed. The box takes the folder picked plus the product's folder name.

## Files beside the program

`setup.ico`, `theme-light.json`, `theme-dark.json` and `NOTICE.txt`, as the one-file setup packs them ([runtime-options.md](runtime-options.md#one-file-for-a-lintel-target)). They are read from beside the program, from a pack appended to it, or from the kept copy in `.liminal/runner/`, where an install puts them.

## Building

```sh
cd canvas
cargo build --release -p liminal-canvas            # this system
bash tools/size.sh                                  # the Windows program (cargo xwin), size and import gates
bash tools/check.sh runner                          # lints, tests and the gates
```

## Measured

| What | Value | Where |
|---|---|---|
| `liminal-canvas.exe` | 12.9 MB, 5.4 MB deflated | cross-build, fat LTO |
| Linux program | 13.9 MB | x86_64 release |
| Launch to first paint | 275 ms median of three; 763 ms the first launch after copying | Windows 11 VM, 1100 by 720 window at 175 percent |
| Working set | 53 MB (29 MB private) at 1100 by 720; 34 MB at 640 by 480 | the same |

## Not yet

- Narrator, an input method, Windows text scaling, high contrast, Windows 10 and ARM64 have not been run.
- Access keys, the default-button role, automation ids and heading levels wait on Lintel and accesskit ([the view's README](../canvas/view/README.md#what-waits-on-lintel-wp-rto-11b)).
- The system accent is left out wherever it reads below Lintel's contrast floor, which includes Windows' default blue on the light Windows 11 look.
- The runner's own words are English only.
- The window shows before its first frame is drawn.
