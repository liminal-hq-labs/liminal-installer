# Provenance

The canvas workspace builds on [Lintel](https://github.com/liminal-hq-labs/lintel), the Liminal HQ Labs UI toolkit. Lintel is not copied in: Cargo fetches it as a git dependency pinned by full commit SHA, so there is one source of truth for which Lintel a build uses.

- **Source:** `liminal-hq-labs/lintel`, commit `24c5c8bcaf9a22835b1990be4049cbba2a40804c` (Lintel's `main` when the workspace was created).
- **Licence:** Apache-2.0 OR MIT, the same as this repository.
- **Crates used:** `lintel-core`, `lintel-i18n`, `lintel-render` (default features off: the CPU backend), `lintel-scene`, `lintel-shell`, `lintel-text`, `lintel-tokens` and `lintel-widgets`.
- **Patch:** `[patch.crates-io] winit` points at the same repository and commit. Lintel keeps a patched winit in `third_party/winit` (outside its workspace, `package = "winit"`), and Cargo finds it by package name inside the git checkout.

## How the patch was proved

A scratch crate depending on `lintel-shell` from the pinned commit, with the patch above, locked `winit 0.30.13` with the source `git+https://github.com/liminal-hq-labs/lintel?rev=24c5c8bc…`, and `cargo check` built it. `lintel-shell` calls `Window::set_shadow_margin`, which only the patched winit has, so a build that used crates.io's winit would fail. The same patch built the probe window that ran on Linux (X11) and on Windows 11.

The runner (`canvas/runner`) is the member that takes `lintel-shell`, so it is built with the patched winit. It names winit too, at the same version and features.

## Waiting on Lintel

Another package (WP-RTO-11b) adds what the window needs to Lintel on branches. Until those merge into Lintel's `main` and the pin moves, the tests that need them are marked `#[ignore = "waits on Lintel: WP-RTO-11b item N …"]`, and `view/README.md` lists them.

## Worked around in the runner

- **Wayland clipboard.** `lintel-shell` drops its clipboard after the event loop has closed the display, and smithay-clipboard's worker thread then segfaults as it releases its keyboard. The runner wraps the clipboard so it is never dropped.
- **No Maximise on a fixed-size window.** The runner turns the maximise button off with winit and gives Lintel's Windows caption a layout whose maximise area is off the window, so Minimise is not taken for it.

Both go when Lintel does them itself.

## Bumping

1. Pick the Lintel commit (a merged `main`, never a branch tip) and put its full 40-character SHA in every `rev` in `Cargo.toml`, including the winit patch. All of them must match.
2. Run `cargo update -p lintel-core -p winit` (or `cargo update --workspace`) and check that `Cargo.lock` names the new SHA for every Lintel crate and for winit.
3. Run `canvas/tools/check.sh`. If Lintel's look changed, review the frames the failed goldens drew (in `LI_GOLDEN_FAILURES`, else `li-canvas-view-golden-failures` in the temporary folder), then regenerate with `LI_UPDATE_GOLDEN=1` and commit them with the bump.
4. Lift the `#[ignore]` from every test whose Lintel item the new commit brings, and update `view/README.md`.
5. If Lintel's colour roles or themes changed, the drift test fails: update `li_build::canvas_theme` (`CANVAS_ROLES`, `CANVAS_BASES`) in the same change.
6. Run `canvas/tools/notice.sh` and commit `NOTICE.txt`: it names the Lintel crates, their fonts and whatever their dependencies became.
7. Update the commit above and record the bump in `docs/decisions.md` if it changes behaviour.
