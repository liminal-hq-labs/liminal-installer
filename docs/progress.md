# Progress

What is done and what is next, newest first. Decisions are in [decisions.md](decisions.md); behaviour is in `SPEC.md`.

## 2026-12-22: Lintel on Windows 11 (WP-RTO-11h)

**Done.** The one-file Lintel `setup.exe` ran on Windows 11 for Lt. Fizz (with a classic fallback) and the neutral example: every page at 100, 175 and 200 percent in light and dark, install, uninstall from the kept runner, `/CLASSIC`, `/MODERN`, exit code 4, high contrast running the classic setup, Browse adding the product folder in the Lintel, web and WinUI 3 windows, and the system accent in its readable shade. The matrix's Windows 11 row for `canvas` is verified; the option stays Experimental (D278). The Studio's Windows card measures the real program (12.9 MB).

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-11/h/` (README, contact sheets, UIA trees, log and scripts).

**Next.** Narrator (needs an audio path or another way to capture what it says), the 1.1 s start against 600 ms, an Installed apps entry for engine installs on Windows, and the Lintel asks (access keys, automation ids, heading levels, high contrast).

## 2026-12-22: Browse adds the product folder in the web runner and WinUI 3

**Done.** A folder picked with Browse gets the product's folder name in the web runner (Linux included) and the WinUI 3 shell, as in the classic Win32 and canvas windows (D274). The rule is `li_runner::browse`; `li_setup.dll` is ABI 2.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-11/browse-folder/` (README).

**Next.** A Windows 11 check of the WinUI 3 shell's picker.

## 2026-12-22: Chosen install folder and canvas accent

**Done.** The web runner and the WinUI 3 shell install to the folder picked or typed (D272), and `canvas` draws the system accent in a shade that reads rather than dropping it (D273).

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-11/fix-folder-accent/` (README; accent frames before and after).

**Next.** Browse in the web runner and the WinUI 3 shell takes the picked folder as it is, where the classic Win32 and canvas windows add the product folder (D255, D268).

## 2026-12-22: The canvas runner (WP-RTO-11d)

**Done.** `liminal-canvas` (`canvas/runner`) is the canvas renderer's window on Linux (X11 and Wayland) and Windows: the web runner's flows and exit codes, a folder chooser, an exit confirmation, `--shot`, and a size-gated cross-build in the `Canvas runner` job (D267 to D269, [canvas.md](canvas.md)). The page captures no longer depend on how fast the machine is.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-11/d/` (README; Xvfb, nested Weston and Windows 11 shots).

**Next.** Narrator, high contrast, the licence notice (11g), the Studio card (11f) and the Windows 11 pass through a real `setup.exe` (11h).

## 2026-12-22: Canvas in the one-file setup (WP-RTO-11e)

**Done.** A `windows-x86_64:canvas` target's `setup-exe` is the Win32 first stage, the classic fallback, and a deflated pack of the canvas runner and what it reads; `setup-exe-raw` is the runner with the same files appended (D266). The first stage knows runtime code 3 and runs the classic setup when Windows' high contrast is on. The runner is found by `--canvas-runner`, `LIMINST_CANVAS_RUNNER` or a checkout's build; with none, builds are what they were. `SETUP.EXE` gains 88 bytes of code and no bytes on disk (166,400).

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-11/e/` (README; a real Lintel window from the S4 spike, carried in the composite and drawn under Wine).

**Next.** The canvas runner (WP-RTO-11d), its licence notice (11g), the Studio card and its Preferences entry (11f), and the Windows 11 pass (11h). High contrast and the unpack time have not been run on Windows.

## 2026-12-22: A silent uninstall stays silent (WP-W95-2)

**Done.** `UNINST.EXE /U /S` now passes `/S` (and `/COMPONENTS=`) to its temporary copy, so the copy shows no confirm page and the first program returns the real exit code (0 on success) instead of blocking until someone clicks Remove (D256). The arguments are built by `li_retro::app::temp_copy_args` (host-tested). `wine-e2e.sh`'s `uninstall-wait` silent run now scripts a Cancel click on the confirm page: a copy that showed the page would end with 3; it ends with 0 and everything removed. `SETUP.EXE` is 166,400 bytes (was 165,888), same 114 imports.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/windows-95/fixes/WP-W95-2/` (Windows 95 OSR2.5 and Windows Me runs, README).

**Next.** Windows 98 and the retail Windows 95 floor are still unchecked.

## 2026-12-22: Browse adds the product folder; the uninstaller waits for its copy (WP-W95-1)

**Done.** Browse on the Win32 folder page puts the folder picked plus the product's folder name in the box, as the default is derived, and does not add it twice. `UNINST.EXE /U` waits for its temporary copy and exits with the copy's code (0, or 3 for a cancel), so Add/Remove Programs is current at once; a second instance of the copy (`/CLEAN`) removes the first `UNINST.EXE` and the folder after it ends (D255). `SETUP.EXE` is 163,328 bytes (was 160,768), same 114 imports.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/windows-95/fixes/WP-W95-1/` (Windows 95 and Windows Me shots, guest listings and exit codes, README).

**Next.** (Done in WP-W95-2.) Windows 98 and the retail Windows 95 floor are still unchecked.

## 2026-12-22: A second install from a CD no longer fails with Windows error 5 (WP-ROS-1)

**Done.** The ReactOS finding G4 ("cannot copy the uninstaller to <folder> (Windows error 5)" on an install over an earlier one) was the uninstaller copy keeping the read-only attribute of a setup run from a CD or ISO: `CopyFile` carries attributes, so the first install left a read-only `UNINST.EXE` and the next `CopyFile` over it was refused. Windows does the same; the Windows 11 and Me runs had started the setup from a writable folder. The Win32 runtime now clears the read-only attribute before and after its copies, and `li-runner` does the same for its stash, its temporary uninstaller and the WinUI shell folder (D254). Reproduced and fixed on ReactOS from a read-only ISO and under Wine; `wine-e2e.sh` gained a `read-only` reinstall run, and `li-runner` a host test.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-ROS-1/` (README, ReactOS screenshots of main failing and the fix passing, the Wine repro script).

**Next.** None from this package.

## 2026-12-22: One answer on which themes a renderer supports (WP-RTO-13)

**Done.** The Runtime screen refused the WinUI 3 card for Lt. Fizz's `fizz-modern` while `check` only warned and `build` went on. Both now ask `theme_supports_renderer` in `li-build`: a theme supports a renderer it lists, and the WinUI 3 shell draws any theme (D252, owner decision: the docs were silent, default taken, one constant to swap). A test makes the Studio and `check` agree for every theme of every example against every option's renderer. The browser demo's copy of the rule follows.

**Next.** None from this package.

## 2026-12-22: the first stage honours `webview2` (WP-RTO-12, part 1)

**Done.** The one-file setup's first stage now acts on `[target.window] webview2` (D253). The build writes it into byte 41 of the `LISETUP2` trailer (the size stays 48); `li_retro::chooser` decides (`Webview2`, `Choice::Bootstrap`, `after_bootstrap`, host-tested for every row) and `win32/setup/src/chooser.rs` carries it out. `fallback` is the old behaviour, `require` names WebView2 in a message and exits 1 even with a classic pack, and `bootstrap` downloads Microsoft's Evergreen bootstrapper with `curl.exe`, runs it silently behind a small waiting window and looks again, falling back or saying so if WebView2 is still missing. Only Windows 10 1809 and later, 64-bit, are asked. The bootstrapper is downloaded, not embedded. The first stage grew by 3 KiB.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-12/`.

**Part 2.** Profiled the one-file web setup's start-up on Windows 11: about 1.0 s to the window (1.8 s on the first run after a boot), of which the stage's own unpacking is about 0.25 s and a fresh 14 MB executable costs another 0.35 s or so in Windows; the earlier 4.3 s did not reproduce. No safe win in the first stage, so no code changed; the findings and the one owner decision (cache the runner between runs?) are in the evidence folder.

**Next.** Windows 10 and a slow disk for the start-up figures; owner's call on caching the unpacked runner.

## 2026-12-21: Win32 keyboard use and small page fixes (WP-WME-2)

**Done.** Six findings from the Windows Me pass. The licence page's radio buttons can be reached and chosen from the keyboard (Tab lands on the group, the arrow keys move and tick), the page's Tab order is the page's controls then Back, Next and Cancel, and Enter presses Next, Install or Finish after a click on a box or a radio button (D250). "Step n of m" counts only the pages the person sees (6 on Windows for Lt. Fizz, no jump from 4 to 6). The uninstall's finish page says "Uninstall Complete". `/DUMP`'s `look:` line reports the parts used, with their names, and what was asked. An upgrade starts with the components the last install recorded (D251; owner decision 13, default: remember). The win32 `SETUP.EXE` grew from 157,696 to 160,768 bytes. Checked on Windows Me and Windows 11 with the keyboard, and under Wine.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/windows-me/fixes/WP-WME-2/` (README, screenshots, keystroke logs, `/DUMP` files).

**Next.** Windows 95 and 98 keyboard checks; the Browse folder picker and the installing page from the Me pass's list of what was not verified.

## 2026-12-21: Win32 uninstall leftovers and the finish page's launch (WP-WME-1)

**Done.** Three bugs from the Windows Me pass. An install over an earlier install of the same product now carries the earlier receipt's records into its own (D247), so the uninstall after an upgrade that drops an optional component, or after a second run of the same version, removes every file, folder, Start menu folder and file type; folders go deepest first. The shared code means DOS and Windows 3.1 merge too (a Windows 3.1 reinstall keeps the group the first install made). The finish page's "Launch <product>" item starts the main program in the Win32 runtime (D248). The uninstaller's temporary copy is removed at the next restart on Windows 95, 98 and Me as well, through `WININIT.INI` (D249). `wine-e2e.sh` gained an upgrade, a reinstall and a launch run; `exit-code-exe.py` can create a marker file.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/windows-me/fixes/WP-WME-1/` (README, the Wine run's receipts and log).

**Next.** The keyboard and focus findings and the step counter from the same pass (a separate package).

## 2026-12-21: docs sweep after the runtime options

**Done.** Checked the docs against `main` after #128 to #138: the WinUI 3 uninstall is no longer listed as open, the `webview2` setting and the WinUI 3 window settings are said to be not yet read, `runtime-options.md` gained a note on who owns the title bar on Windows, the decision range reads D226 to D246, and `studio.md` no longer says the Components screen and target editor are missing. The Studio manual's screens, shortcuts and Coming badges were brought up to date.

## 2026-12-20: runtime options, evidence and the manual (WP-RTO-10)

**Done.** One pass per runtime option on a real `liminst build` output (Lieutenant Fizz): Classic Windows and Windows with the modern look on Windows 11 and ReactOS, the web window and WinUI 3 on Windows 11 in light and dark, and the web file's classic fallback on Windows Me. The Studio's Runtime screen was driven against the real backend (Tauri bridge) for the first time. [runtime-options.md](runtime-options.md) gained "What has been run" and "Known gaps". The Studio manual has a Runtime options chapter.

**Evidence.** `~/Documents/Liminal HQ/Liminal Installer/runtime-options/`: `matrix.md` (what ran where and what was found), `owner-decisions-and-gaps.md`, and `WP-RTO-10/` (73 pictures named `<option>-<machine>-<scheme>-<page>`, six contact sheets, the Studio's screens, the scripts and a README saying what each group does and does not show). The manual is `~/Documents/Liminal HQ/Liminal Installer/manual/`.

**Not verified.** Windows 10, 32-bit Windows, ARM64, Windows 95 and 98 (no 98 image), a Windows without WebView2, scales other than the VM's, high contrast, Narrator, right to left, signed files, uninstall and cancel in this pass.

**Next.**

- WinUI 3: read `solid_when_unfocused` and `accent = "theme"` (the uninstall from the kept copy is fixed, D246, #137; checked on the host, not yet with the real shell on Windows 11).
- The first stage: act on the `webview2` setting, or drop `bootstrap` and `require` from the Studio.
- Move the Windows Me row of `runtime_matrix()` to verified for a web target's fallback; decide whether `liminst check` should refuse a theme that does not list the renderer.
- Read the Microsoft licence clause before a release.
- Lintel (WP-RTO-11) once S4 reports.

## 2026-12-20: runtime options, packages 1 to 9

The model and rules (WP-RTO-1, #128), the native-fit web runner (WP-RTO-3, #129), the WinUI 3 shell and bridge (WP-RTO-8, #130), the modern Win32 look (WP-RTO-2, #131), the Studio backend (WP-RTO-5, #132), preview looks and frames (WP-RTO-4, #133), the Runtime screen (WP-RTO-6, #134), the first stage and one `setup.exe` (WP-RTO-7, #135) and WinUI 3 in builds (WP-RTO-9, #136), with D226 to D245. Per-package evidence is in `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-<n>/`.
