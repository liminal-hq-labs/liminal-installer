# CLAUDE.md

A summary of [AGENTS.md](AGENTS.md), which is canonical. Keep the two in sync.

## What this is

Liminal Installer is a Liminal HQ Labs experiment: Themeable installers, updaters and launchers for every platform, from one project. Experimental, so anything may change. Behaviour lives in `SPEC.md`, decisions in `docs/decisions.md`.

## Rules to remember

- **Canadian English.** Real em dashes. Sentence case. No hard-wrapped markdown prose. Ship the result, not the journey: no "this PR" or reviewer names in code or docs.
- **Conventional Commits.** Body in markdown with bold labels and no headings, hard-wrapped, written to a file and committed with `git commit -F`. End with a `Co-Authored-By` trailer.
- **Git.** Topic branches, merge commits only, branches deleted on merge. Never push, tag, publish or dispatch workflows unless asked. Never `git add -A` or `git commit -a`. `PLAN.md` stays out of git.
- **Formatting.** Tabs everywhere except YAML. Rust uses rustfmt with hard tabs (`rustfmt.toml`); the Studio UI's TypeScript, CSS and JSON use Prettier (`.prettierrc`), never the vendored chrome or generated bindings.
- **Headers.** SPDX header on every source, script, YAML, TOML and SVG file: summary line, blank, "(c) Copyright 2026 Liminal HQ, Scott Morris", `SPDX-License-Identifier: Apache-2.0 OR MIT`.
- **Studio UI.** React 19, zustand, TanStack Router and CSS Modules in `apps/studio`. Every visible string comes from `src/i18n/messages.ts` through `t()`; `bun run check:i18n` fails on a literal in JSX. Tokens are `--lis-*` in the generated `src/theme/tokens.css`. The rich preview renderer is `packages/renderer`, shared with the web runner (`apps/runner`, `docs/web-runner.md`); the runner's own strings are in its `src/i18n/messages.ts`.
- **Architecture.** Core first: `li-model` and `li-engine` have no UI dependency. Plan before commit, and every operation records its undo. Themes cannot add operations. Scripts hold only the capabilities they declare. `SPEC.md` first. Vendored chrome in `packages/chrome` is refreshed only by its `PROVENANCE.md`.
- **Packs.** `.LPK` is specified in `docs/lpk-format.md` first. `li-lpk`'s reader is `no_std`, allocates nothing and never panics on bad input; a format change follows its compatibility rule and updates the golden files (`LI_UPDATE_GOLDEN=1`).
- **Toolchain.** Rust 1.98.0 (`rust-toolchain.toml`), `cargo nextest`. `make validate` is the single local gate. Markdown, shell and workflow checks run in Docker.
- **DOS.** The `tui-retro` runtime is Rust: `dos/` (Desk's foundation, copied with `dos/PROVENANCE.md`, its own workspace) over `crates/li-retro` (`no_std`, host-tested). No Lua on DOS: steps name `builtin:` actions. Windows 3.1 stays C in `retro/`. `make dos` runs the DOS checks.
- **Win16.** `retro/win16` is the same core for Windows 3.1, built for 16-bit code segments by the vendored rust-win16 packer (its own workspace; each segment has a budget in `res/lisetup.segments.json`). `make win16` runs the checks.
- **Win32.** `win32/` builds `SETUP.EXE` for Windows 95 and later: Rust `no_std`, no C runtime, `core` built from source for a Pentium, ANSI imports on `win32/tools/imports.allow`, subsystem 4.0, over `li-retro`'s flow VM and `Gui` trait. What only Windows 95 and later does (a Startup shortcut, shortcut arguments, `[[uninstall.pre]]`, delete at restart) is behind `li-retro`'s `shell-extras` feature, which DOS and Win16 leave off so they do not change. `make win32` runs the checks and the Wine install.
- **Canvas.** `canvas/` is its own workspace over Lintel pinned in `canvas/PROVENANCE.md`: `canvas/view` (pages as Lintel elements, goldens) and `canvas/runner` (`liminal-canvas`, `docs/canvas.md`). `make canvas` runs its checks. Cross-build the Windows program on the host (`canvas/tools/size.sh`) or take the CI artefact; never build Rust in the VM.
- **Windows real machine.** `li-engine/src/real_windows.rs` (the `windows` crate, `cfg(windows)`): registry in both views, `runas` relaunch for a machine scope, `.lnk` with AppUserModelID. `new` and `sandboxed` machines never touch the system. Format and lint it with `rustfmt --edition 2024` and `cargo xwin clippy ... --target x86_64-pc-windows-msvc`; CI has a `Windows real machine` job. Never build Rust in the VM.
- **Runtime options.** A target's renderer plus `[target.win32]`, `[target.window]` and `fallback` choose how its setup is built and looks (`docs/runtime-options.md`). Types in `li-model/src/runtime.rs`; the one table of facts, the per-Windows matrix and the checks in `li-build` (`runtime.rs`, `check/runtime.rs`). Sizes carry a kind (measured, estimate, unknown); a screen words codes and holds no rule. A project with none of the new keys builds as before.
- **Templates.** `crates/li-template` (no UI dependency) reads template folders (`template.toml`, `{{param}}` in text files, `# template: when` blocks) and plans then applies them; `templates/` is bundled into it. `liminst init` with no template is `templates/project/neutral`, byte for byte (`docs/templates.md`).
- **Stamping.** `crates/li-stamp` (host only, no UI dependency, specified in `docs/stamp.md`) writes a setup program's icons, Version tab and manifest into a PE, and icon images into an NE in place. `li-build`'s `identity::for_target` derives every value for a target, and `build` and `liminst identity` both read it; the Studio will too. The bundled default icons are `assets/icons/dist`, compiled in with `include_bytes!`.
- **WinUI 3.** `winui/` is the `winui3` shell: C# Native AOT, unpackaged and self-contained, pinned and size-gated (`winui/tools/publish.ps1`, `winui.yml`), with no installer logic. It runs the flows through `li_setup.dll` (`crates/li-setup-ffi`, a C ABI over the web runner's session and JSON; `docs/winui.md`). C# builds only on Windows CI or in the VM's build snapshot; the DLL is cross-built with `cargo xwin` and `-C target-feature=+crt-static`. Every `.cs` and `.csproj` carries the SPDX header and `dotnet format whitespace` is its format check.
- **Wire types.** Rust types the UI or MCP clients receive derive `ts_rs::TS`; their TypeScript is generated into `packages/protocol` and committed, never hand-edited. Failures are `{ kind, message }` (`StudioError`).
- **CI.** One job per check. Test results reach the PR through the pr-results publisher (`publish-test-results.yml`, pinned by SHA) from the `*-test-results` and `event-file` artefacts. Shared images come from `liminal-hq/.github`. Dependabot is off unless the project opts in.
- **Icons.** Every icon is an SVG master in `assets/icons` (a hand-placed `-small.svg` for 16 px); `scripts/render-icons.sh` writes the PNGs and `.ico` files in `assets/icons/dist`, which are never edited by hand (`docs/icons.md`).
- **Docs.** Update `SPEC.md` and `docs/decisions.md` in the same change as the behaviour.

## Commands

```sh
bash scripts/check-headers.sh
make validate                    # fmt, clippy, nextest, headers, UI checks incl. i18n (needs bun), bindings drift
cargo nextest run --workspace --locked --profile ci   # as CI runs it
bash scripts/check-banner.sh     # add --shots /tmp/shots for review frames
bash scripts/render-icons.sh --check   # icons in assets/icons/dist match the SVG masters; drop --check to regenerate
python3 -I -m unittest discover -s scripts/icons -p 'test_*.py'   # .ico entries, decoding and size budgets
bash scripts/e2e-linux.sh        # install, update, repair, uninstall in Debian (docker)
make dos                         # DOS runtime: fetch tools, fmt, clippy, build, DOSBox install and uninstall
make win16                       # Windows 3.1 runtime: host tests, packer tests, build, NE check, sizes, Wine install and uninstall
make canvas                      # canvas view over Lintel: fmt, clippy, goldens, keyboard scripts, CANVAS_ROLES drift, deny, capture drift
make win32                       # Win32 runtime: fmt, clippy, build, Pentium and import scans, host tests, Wine install and uninstall
bun run format:check             # Prettier; `bun run format` fixes
bun run typecheck && bun run test:js && bun run check:i18n
bash scripts/check-bindings-drift.sh   # ts-rs bindings in packages/protocol; regenerate with scripts/generate-protocol-bindings.sh
(cd apps/studio/src-tauri && cargo check && cargo clippy -- -D warnings)
(cd apps/runner/src-tauri && cargo check && cargo clippy -- -D warnings)
docker run --rm -v "$PWD:/workdir" davidanson/markdownlint-cli2:v0.17.2 "**/*.md"
```
