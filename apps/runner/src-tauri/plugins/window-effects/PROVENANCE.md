# Provenance

`tauri-plugin-window-effects` (Rust) and `@liminal-hq/plugin-window-effects` (its guest-side TypeScript) are a copy of Waypoint's plugin that reports which window effects work on this system (Mica, Acrylic, blur, transparency) and applies one to a window by its label. The web runner uses it for its backdrop. The Rust crate is a path dependency of `apps/runner/src-tauri`, and the TypeScript is a Bun workspace member the runner imports.

- **Source:** `liminal-hq/waypoint`, `plugins/window-effects`
- **Commit:** `a3c9894728da69a9b44e66310e66cde64c10ea60` (the plugin's own last change is `d7f9e5bdc9585326dd5357f3d044bb1ec085e199`)
- **Licence:** `Apache-2.0 OR MIT`, as upstream. Both licence files are copied from the repository's root.

## Changes

Only what a copy outside Waypoint's workspace needs:

- `Cargo.toml` writes out every value it took from the Waypoint workspace (`edition`, `authors`, `license`, `rust-version`, `repository` and each `workspace = true` dependency, at the versions that workspace pins).
- `package.json` is a private workspace package whose entry point is the TypeScript source (`guest-js/index.ts`), so there is no `dist-js` build; its Rollup scripts and dev dependencies are gone.
- Left out: `rollup.config.js` and `tsconfig.json` (both extend Waypoint's shared files) and the `dist-js` build output.

The Rust and TypeScript sources, the generated bindings in `guest-js/bindings`, `api-iife.js`, `permissions/default.toml` and the tests are upstream's, with upstream's four-space indentation. Neither `cargo fmt`'s hard tabs nor Prettier is run over them (`apps/runner/src-tauri/` is in `.prettierignore`), and `scripts/check-headers.sh` skips this folder, because the generated bindings and the permission set carry no header upstream.

## Refresh

1. Check out the commit to take in the Waypoint repository.
2. Replace this folder's files with `git archive <commit> plugins/window-effects`, then copy `LICENSE-APACHE` and `LICENSE-MIT` from Waypoint's root.
3. Delete `rollup.config.js` and `tsconfig.json`, write out the workspace values in `Cargo.toml` again, and restore this folder's `package.json`.
4. Update the commit above.
5. In `apps/runner/src-tauri` run `cargo check --locked` and `cargo clippy -- -D warnings`, and from the repository root `bun run typecheck && bun run test:js`.

Do not edit the files in place. A fix belongs upstream and comes back through a refresh.
