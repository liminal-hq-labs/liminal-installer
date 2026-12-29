# The WinUI 3 shell

The `winui3` runtime option draws an installer's pages with WinUI 3, Windows' own toolkit, so the setup program looks like a Microsoft app. It is **experimental**. This page is about the two pieces, `li_setup.dll` and the shell, and how a build packs them into the one-file setup program (WP-RTO-9). The spike behind them is S3 (D235, D236).

## Parts

| Part | Is |
|---|---|
| `crates/li-setup-ffi` | `li_setup.dll`: a C ABI over `li_render_web::Session`, so `li_runner::execute` and `li-engine` run the real flows, receipts and rollback. About 4.6 MB. It also builds as an ordinary library, so its tests run on Linux with fake callbacks |
| `winui/` | The shell: a C# Native AOT program (`LiminalSetup.exe`) with no installer logic. It draws the layout tree, collects answers and hands them back |
| `winui/tools/publish.ps1` | Publishes the shell, adds `li_setup.dll`, prunes, and fails past the size budgets |
| `winui/tools/smoke.ps1` | Starts the shell on a staged bundle, finds the heading through UI Automation, cancels and expects exit code 3 |
| `.github/workflows/winui.yml` | The `li-setup-ffi` job (Linux) and the `WinUI shell` job (`windows-2022`); `release.yml` calls it and attaches `liminal-winui-shell-win-x64.zip` to a tag's release |

## The C ABI

One run per process. Every string is UTF-8, NUL-terminated JSON of the web runner's wire types (`packages/protocol`: `RunInfo`, `PageView`, `ProgressView`, `PageAnswer`, `PageUpdate`).

```text
li_run(args_json, callbacks) -> exit code      blocks; call it from a worker thread
  callbacks.info(user, RunInfo)                the first event
  callbacks.page(user, PageView) -> PageAnswer a page that waits: the callback blocks until the person answers;
                                               a commit page returns null at once; null for a waiting page is a Cancel
  callbacks.progress(user, ProgressView) -> 0 | 1   0 cancels
  callbacks.message(user, kind, text)          "done", "cancelled" or "failed" (with the text)
  callbacks.release(user, text)                frees what `page` returned
li_update(state_json) -> PageUpdate            from the UI thread: the nodes switched off now and the new {placeholder} values
li_browsed(folder) -> folder                   the install folder a picked folder stands for (plain text): the pick plus the product's folder
li_cancel()                                    from any thread
li_free(text)                                  frees what li_update and li_browsed returned
li_abi_version() -> 2
```

`args_json` is a JSON array of the runner's arguments without the program name (`["install", "--install-dir", "C:\\Quill"]`; none means `install`). `--headless` runs with no callbacks, answering from `--answer`, and `--events FILE` records the events as the web runner does. Exit codes: 0 done, 1 failed (rolled back), 2 bad arguments, 3 cancelled, and 4 from the shell when it cannot start its window (so a first stage can fall back to the classic setup program).

After a successful install, windowed or `--headless`, the library copies the shell's folder (when it holds `li_setup.dll`) into `{install}/.liminal/runner/`, because the runner's own copy of one program cannot start a WinUI shell: without `Microsoft.WindowsAppRuntime.dll` beside it the shell fails at start with `0xC0000409`. The install's Installed apps entry runs that kept shell (D280).

## Started with a package identity

Settings' Installed apps list does not start an entry's `UninstallString` itself: `sihost.exe` starts it, with Settings' package identity (`windows.immersivecontrolpanel_…_cw5n1h2txyewy`) and Settings' folder as the working folder, but with no application id. Programs and Features, `cmd` and Explorer start it with none. The Windows App SDK cannot load into that process. `Microsoft.WindowsAppRuntime.dll` has a static `NotificationTelemetryHelper` (`dev/PushNotifications/externs.h`) whose constructor sees a package, calls `GetCurrentApplicationUserModelId`, gets `APPMODEL_ERROR_NO_APPLICATION` (`0x80073D57`) and throws inside the DLL's start-up, and the loader's fail-fast ends the process with `0xC0000409`. The shell's code never runs, because the runtime's own auto-initializer loads the DLL as a module initializer, before `Main`.

Only the process `sihost.exe` starts carries the identity: a plain child of it has none. So the shell switches the auto-initializer off (`WindowsAppSdkUndockedRegFreeWinRTInitialize` in the project) and starts in `Startup.cs`: when `GetCurrentPackageFullName` finds a package, it runs the same arguments in a copy of itself with `LIMINAL_SETUP_RELAUNCHED=1` in the copy's environment (a copy never starts another), waits, and exits with the copy's code. Otherwise it does what the auto-initializer did (the base folder variables, then `WindowsAppRuntime_EnsureIsLoaded`) and carries on. The kept-copy uninstall then runs as it does from Programs and Features: the copy reruns from `%TEMP%`, and the removal helper's pause outlasts both kept processes. `LIMINAL_SETUP_ASSUME_PACKAGED=1` makes the shell act as if it had an identity; the smoke test uses it to check the second start and the exit code (D281).

## What the shell draws

The shell draws any theme, whether or not it lists `winui3` (D252). The page's layout tree arrives composed with the theme's stage. The shell takes the frame (`window` or `dialog`), and sorts its children by `region` as the renderer's frames do: `side` becomes the rail, `footer` the button bar (text there is the note), a `meter` in `status` a strip above the footer, the rest the body. Node kinds: `stack`, `grid` (as a stack), `text` (every role the renderer knows), `image` (`rects` and `shapes` art, a `panel` colour), `billboard` (rotating captions), `meter` and `progress`, `button` (and its link variant), `checklist` (check boxes, or toggle switches for `control = "toggle"`), `radio` (`RadioButtons`), `field` and `path` (a text box, a combo box for `options`, a Browse folder picker). `custom` draws a line saying it is not drawn. A change calls `li_update`, and the answer switches nodes off and refreshes `{placeholder}` text, so Next is a real disabled button until the licence is accepted.

Keys: Enter presses the default button unless a button, link or list has focus; Esc and the Cancel button ask "Exit Setup?" with No as the default; Alt+Left is Back; each button's `hotkey` is its access key. The headings carry UI Automation `HeadingLevel1`. A radio group is left unselected until the engine has a value for it, and focus skips it, because WinUI selects a radio when it takes focus.

The window reads `[target.window]` as `titlebar` (`native`, the default, or `custom`) and `backdrop` (`mica`, the default, `acrylic` or `none`). They arrive in `RunInfo.window`; `--titlebar` and `--backdrop` override them and `--theme light|dark` forces the colour scheme, for pictures. The window size is the theme's (`RunInfo.window`), kept inside 94 percent of the work area. The product's `.ico`, if one sits beside the shell, is the window icon.

## Building

```sh
# li_setup.dll, from Linux or Windows; the static C runtime keeps VCRUNTIME140.dll off the list of what a clean machine needs
RUSTFLAGS="-C target-feature=+crt-static" cargo xwin build -p li-setup-ffi --release --target x86_64-pc-windows-msvc
# the shell, on Windows only (.NET 8 SDK)
winui/tools/publish.ps1 -Dll path\to\li_setup.dll -Out winui\out\shell -Zip winui\out\liminal-winui-shell-win-x64.zip
```

The NuGet restore is locked (`winui/packages.lock.json`; regenerate it with `dotnet restore -r win-x64 -p:PublishAot=true --force-evaluate`, which adds the AOT compiler packages the publish needs). Never build Rust in a Windows VM; C# builds only on a Windows runner or in a VM with the .NET 8 SDK. `dotnet format whitespace winui/LiminalSetup.csproj --verify-no-changes` is the format check, and `scripts/check-headers.sh` covers `.cs`, `.csproj` and `.ps1`.

## In a build

`liminst build -t windows-x86_64:winui3 --winui-shell DIR` writes `<slug>-<version>-setup.exe`: the Win32 first stage, the classic fallback if the target names one, and a deflated pack of the shell's folder (`LISETUP2` trailer, runtime code 2; D232, D245). `DIR` is `winui/out/shell` from `publish.ps1` or the `WinUI shell` job's zip, unzipped; it must hold `LiminalSetup.exe` and `li_setup.dll`. The same folder is found from `LIMINST_WINUI_SHELL`, from Preferences > Runtimes (`winuiRuntimePath`), or from a checkout's `winui/out/shell`, in that order of the path named, the environment, the checkout. Without one the build skips `setup-exe` with a note. A file `payload.lip`, `manifest.json` or an `.ico` at the top of that folder is left out (a smoke test leaves them), and the product's own icon goes in as `setup.ico`, which the shell shows in its title bar.

At run time the first stage unpacks the pack to a `liminal-setup-*` folder in the temporary directory, starts `LiminalSetup.exe` with the same arguments, waits, and removes the folder. Exit code 4 (no window) runs the classic setup if there is one. The install keeps a copy of the shell in `.liminal/runner/` (`NOTICE.txt` and the icon with it).

**Licence.** Choosing `winui3` adds Microsoft's distributable-code clause to the licence page's text and puts the same notice in `NOTICE.txt` (D237). The clause is in `crates/li-build/src/winui.rs`; the wording wants a read by the owner or a lawyer before a release.

**Size.** The pack costs the folder's deflated size, the payload and a directory entry per file (about 100 bytes each), nothing else; a test holds a stand-in folder to that. The Runtime screen's WinUI 3 card shows the folder's size and file count as measured once it is found.

## Measured

On the Windows 11 VM (22621, 4 CPUs, VirtualBox graphics), unpackaged and self-contained, clean of any Windows App Runtime:

| What | Result | Budget |
|---|---|---|
| Shell folder, unpruned | 70.1 MiB in 238 files | 70 MiB, 240 files |
| After dropping unused `.mui` folders | 66.8 MiB in 67 files (saves 3.3 MiB) | |
| Zip | 25.3 MiB | 27 MiB |
| `li_setup.dll` | 4.6 MB | 6 MB |
| Window shown (four runs) | 360, 211, 176, 180 ms; median 195 ms | 300 ms |
| Working set at the welcome page | 132 MB (private 89 MB) | 130 MB |

The working set is 2 MB over its budget (the hero picture and the Rust library add to S3's 119 MB). The evidence pictures are in `~/Documents/Liminal HQ/Liminal Installer/runtime-options/WP-RTO-8/`.

## Not done

- **Uninstall from the kept copy.** `li_run` calls `li_runner::rerun_uninstall_status` (D246), so a shell uninstalling from `.liminal/runner` runs again from a copy of its whole folder and removes the kept shell. Checked on Windows 11 with the real shell: started directly, from the entry's `QuietUninstallString`, and from Control Panel's Programs and Features, it reruns from `%TEMP%`, removes everything and leaves no copy. Settings' Installed apps list starts it the same way since the shell leaves a lent package identity (below). `keep_shell` skips the install folder, so an install inside the shell's folder no longer recurses.
- **`solid_when_unfocused`, `accent = "theme"`**, the product icon in the title bar when no `.ico` is staged, right-to-left, and the shell's own strings in other languages (they are English constants in `Strings.cs`).
- **The maximise button** is dimmed, not hidden: `IsMaximizable = false` is all WinUI offers short of dropping the minimise button too.
- Windows 10 1809 to 22H2, 125 and 150 percent and other scales, high contrast, Narrator, a real GPU.
