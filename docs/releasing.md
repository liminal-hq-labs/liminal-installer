# Releasing

How Liminal Installer is built and published, what needs secrets, and what has only been checked in CI. Decision D10 in [decisions.md](decisions.md) records why.

## Table of contents

- [Workflows](#workflows)
- [The reusable action](#the-reusable-action)
- [Secrets](#secrets)
- [Cutting a release](#cutting-a-release)
- [What is verified where](#what-is-verified-where)

## Workflows

| File | Runs on | What it does |
|---|---|---|
| `.github/workflows/ci.yml` | Pull requests and `main` | Lint, headers, banner, format, clippy and tests. One job per check |
| `.github/workflows/release.yml` | Tags `v*` and manual dispatch | Builds, packages and publishes. Never runs on pull requests |
| `.github/workflows/studio.yml` | Pull requests and `main` that touch `apps/studio`, tags and dispatch | Typecheck, Vitest, `cargo check` and clippy for the Tauri Studio, then `tauri build` on tags and dispatch |

Table 1. Workflows.

`release.yml` has four stages:

- **Build:** `scripts/ci-stage.sh` builds `li-cli` and, when the workspace has it, `li-runner`, then archives the binaries as `liminal-installer-<platform>.tar.gz`. The platforms are `linux-x86_64` (`ubuntu-24.04`), `linux-aarch64` (`ubuntu-24.04-arm`), `windows-x86_64`, `macos-aarch64` (`macos-latest`) and `macos-x86_64` (`macos-15-intel`, the successor to the retired `macos-13`). A FreeBSD job runs in a virtual machine through `cross-platform-actions/action` and is allowed to fail.
- **Package:** `scripts/ci-package.sh` runs `liminst check` and `liminst build` for every `examples/*/installer` project that declares the platform's target, then finishes the native packages. It does nothing while `examples/` is empty.
  - Linux: `.run`, `.deb`, `.rpm` and Arch sources come straight from `liminst build`.
  - Windows: WiX 5 is installed as a dotnet tool and builds an `.msi` from the generated `.wxs`, with `SourceDir` set to the project's `installer/` folder. `makeappx` packs an unsigned `.msix` when the Windows SDK has it.
  - macOS: `pkgbuild` and `productbuild` make the `.pkg` from the generated distribution XML, and `hdiutil` wraps the installer `.app` in a `.dmg`.
- **Sign:** optional steps sign with `signtool`, `productsign` and `notarytool` when their secrets are set.
- **Publish:** only on a tag. Collects every artefact, writes `SHA256SUMS` with `sha256sum`, and runs `gh release create --generate-notes`. The notes are grouped by pull request label through `.github/release.yml`. A tag with a hyphen, such as `v0.2.0-rc.1`, is marked as a pre-release. Only this job has `contents: write`.

## The reusable action

`.github/actions/installer-action` is the composite action behind SPEC Example 2. Use it from another repository as `liminal-hq-labs/liminal-installer/.github/actions/installer-action@<tag>`, or locally with `from-source: true`.

| Input | Meaning |
|---|---|
| `targets` | Comma-separated target ids to build |
| `project-dir` | The folder that holds `installer/` (default `.`) |
| `feed`, `feed-url` | The feed file to update and the URL prefix where built files will be hosted |
| `sign-key` | The feed signing key, passed as a secret. Written to a private temporary file and removed afterwards |
| `version`, `from-source`, `output-dir` | Which `liminst` to use and where outputs go |

Table 2. Action inputs.

It installs `liminst` (from a release, or with `cargo install` when `from-source` is set), runs `liminst check`, runs `liminst build` for each target, and, when `feed` is set, builds each target's `.lip` payload (the file an update applies) and adds it with `liminst feed add`. A target with no payload, such as a DOS floppy, is left out of the feed with a notice.

### Signing the feed

`sign-key` is the secret half of a key pair from `liminst keygen --out keys/feed`: the hex in the `.key` file, stored as a secret (`FEED_KEY` below). The public half, `keys/feed.pub`, is committed and named by `[signing] feed_key` in `installer.toml`, so every build pins it and the runner refuses a feed that was not signed by the matching key.

```yaml
- uses: liminal-hq-labs/liminal-installer/.github/actions/installer-action@v0.1.0
  with:
    targets: windows-x86_64,linux-x86_64
    feed: site/feed.json
    feed-url: https://example.org/plume/
    sign-key: ${{ secrets.FEED_KEY }}
```

With the key, `feed add` signs the exact bytes it writes and puts `feed.json.sig` beside the feed; publish both. Without it the feed is written unsigned and any older signature is removed, because it would no longer match; the runner refuses an unsigned feed. The key is written to a file only the runner's user can read, passed with `--sign-key`, and removed when the step ends; it is never printed.

The runner checks, in order: the signature against the pinned key, that the feed is no older than the last one it saw (a rollback is refused), and the size and SHA-256 of the artefact before anything is installed. `crates/li-runner/tests/signed_feed.rs` runs all of it on Linux: an update from 1.0.0 to 1.0.1 from a folder and from an `http` URL, and a refusal, with its message, for a feed signed with another key, a rolled-back feed and a changed artefact. The `tauri-notes` example carries a test key pair for this in `installer/feed/` (`test-only-feed.key` and `.pub`); it is public and signs nothing real.

`bash .github/actions/installer-action/test-sign-key.sh` runs the action's own build and feed steps (read from `action.yml`) on that example with `sign-key` set, then updates a 0.4.1 install from the feed it wrote; `bash .github/actions/installer-action/test-sign-key.sh unsigned` leaves the key out and shows the runner refusing the feed.

## Secrets

Every secret is optional. A missing secret skips its step, and the workflow never prints a secret value.

| Secret | Used for |
|---|---|
| `WINDOWS_CERT_PFX`, `WINDOWS_CERT_PASSWORD` | Base64 PFX and its password, for signing `.msi` and `.msix` |
| `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD` | Base64 Developer ID certificate and its password, imported into a temporary keychain |
| `APPLE_INSTALLER_IDENTITY` | The "Developer ID Installer" identity that `productsign` uses |
| `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | Notarisation with `notarytool`, and stapling |
| `FEED_KEY` | Passed by a consumer to the action's `sign-key` |

Table 3. Secrets.

## Cutting a release

1. Merge to `main` with the checks green.
2. Tag the commit: `git tag v0.1.0 && git push origin v0.1.0`.
3. Watch the `Release` run. A failed FreeBSD job does not block publishing; a failed build job does.

To rehearse without publishing, dispatch `Release` by hand. It builds and packages but skips the publish job, because that job requires a tag.

## What is verified where

Checked locally: `actionlint` on every workflow and the action, `shellcheck` on `scripts/ci-stage.sh` and `scripts/ci-package.sh`, header and markdown checks, and the DOS spike in `retro/`.

Only CI can check:

- The Windows, macOS, `ubuntu-24.04-arm` and FreeBSD builds.
- WiX, `makeappx`, `productbuild`, `hdiutil`, signing and notarisation.
- The `gh release create` step and the grouped notes.
- The Studio workflow, until `apps/studio` lands.
- The packaging scripts against real examples, because `examples/` does not exist yet. The macOS `.pkg` and Windows `.msi` are built from an empty payload root and the project's `installer/` folder respectively, so adjust the scripts once examples define their staged files.
