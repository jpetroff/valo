# Releasing and publishing valo

How a valo release is built and published, the checklist for the next one, and the decisions behind it. Users read about downloads in `README.md` ("Download") and `docs/lang/03-running-and-tooling.md` §3.1; this file is the *how* and the *why*.

## What a release is
- A git tag `v<version>` on `main` + a GitHub release of the same name with prebuilt `valo` archives.
- Built and published only by `.github/workflows/release.yml`; nothing is uploaded by hand.
- Published today: the `valo` CLI only. Not published: `valo-lsp`, `valo-dap`, `valo-vm`, the VS Code extension, crates.io packages, the browser build.

| asset | target | built on | runs on |
|---|---|---|---|
| `valo-linux-x64.tar.gz` | `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | Linux x86-64, glibc ≥ 2.35 |
| `valo-macos-aarch64.tar.gz` | `aarch64-apple-darwin` | `macos-latest` | macOS on Apple silicon (unsigned) |
| `<asset>.sha256` | – | – | `sha256sum -c` / `shasum -a 256 -c` |

- Archive contents, flat: `valo`, `LICENSE`, `README.md`.
- Asset names carry no version: `https://github.com/jpetroff/valo/releases/latest/download/<asset>` always points at the newest release (used in the README and §3.1 of the language docs).

## Checklist for the next release
1. Pick the version (semver; pre-1.0: minor = breaking, patch = fixes). Set `version` in the root `Cargo.toml` `[workspace.package]` **and** the `valo-vm` / `valo-compiler` versions under `[workspace.dependencies]`; `cargo build` to refresh `Cargo.lock`.
2. If the CLI changed for users (flags, commands, exit codes): update `docs/lang/03-running-and-tooling.md`, `docs/impl/09-driver-and-cli.md`, `README.md`.
3. `make ci` (or `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`) on the branch; open a PR; merge with a merge commit after CI is green.
4. Tag the merge commit on `main` and push the tag:
   ```bash
   git switch main && git pull --ff-only
   git tag -a v0.2.0 -m "valo 0.2.0"
   git push origin v0.2.0
   ```
5. Wait for the `release` run (`gh run list --workflow release.yml`; ~2.5 min, macOS arm64 runners may queue). It fails early if the tag ≠ `v` + Cargo version.
6. Verify: `gh release view v0.2.0`; download the Linux archive from `releases/latest/download/`, `sha256sum -c`, run `./valo -v` (branch must say `main`, commit = the tagged commit) and a one-line script.
7. Add a row to the release log below.

## The workflow (`.github/workflows/release.yml`)
Triggers: push of a `v*` tag; or by hand (Actions → release → Run workflow, input `tag`) to rebuild an **existing** tag.

| job | steps |
|---|---|
| `build` (matrix: `linux-x64`, `macos-aarch64`) | checkout the tag with full history → stable Rust + target → tag = `v` + version of `valo-compiler`? → set `VALO_BUILD_BRANCH` → `cargo build --release --locked -p valo-compiler --bin valo --target …` → smoke test (`--version`, run a `print`) → tar.gz + sha256 → upload artifact |
| `release` | download both artifacts → if the release exists: `gh release upload --clobber` (replace assets); else `gh release create --verify-tag --generate-notes` with install notes prepended, title `valo <version>` |

- Permissions: `contents: read` everywhere, `contents: write` only for `release`; uses the run's `GITHUB_TOKEN`, no secrets.
- Release notes = an install section (platform table, `curl … | tar xz`, macOS quarantine note) + GitHub's generated list of merged PRs since the previous tag. Edit on GitHub afterwards for highlights or breaking changes.
- Release profile (root `Cargo.toml`): `lto = "thin"`, `codegen-units = 1`, `strip = true` → ~5 MB binary, ~2 MB archive.

## Build information (`valo -v` / `--version`)
`compiler/build.rs` sets compile-time variables read by `VERSION` in `compiler/src/main.rs`:

| line | variable | source (first that exists) |
|---|---|---|
| `valo 0.1.0` | `CARGO_PKG_VERSION` | `Cargo.toml` |
| `built:  2026-12-10 16:32 UTC` | `VALO_BUILD_DATE` | `SOURCE_DATE_EPOCH`, else the clock when build.rs ran |
| `branch: main` | `VALO_BUILD_BRANCH` | env `VALO_BUILD_BRANCH` → `git symbolic-ref` → `GITHUB_HEAD_REF` → `GITHUB_REF_NAME` → `unknown` |
| `commit: 6e2d5c5e48` | `VALO_BUILD_COMMIT` | env `VALO_BUILD_COMMIT` → `git rev-parse --short=10 HEAD` → `unknown` |

- A tag checkout is a detached HEAD, so the workflow computes the branch: the remote branch containing the commit, preferring the default branch; the tag name if none.
- build.rs reruns only when `HEAD`, the current branch ref or `packed-refs` changes. Local `cargo build` after edits keeps the old date: fine locally, always fresh in CI. It watches only files that exist (a missing file would rerun it, and rebuild the crate, on every build).
- No date library: days → civil date by Hinnant's algorithm in build.rs.

## Decisions
| # | decision | mark | rejected alternatives (reason) |
|---|---|---|---|
| R1 | Platforms: linux-x64 and macos-aarch64 only | U | Windows, macOS x86-64, Linux arm64: not asked for yet; one matrix row each to add |
| R2 | Linux build = glibc on the oldest Ubuntu runner (22.04) | D | static musl: runs everywhere but ~60% slower (153 ms vs 243 ms on an allocation + recursion benchmark, 2026-12-10, commit ca1719f) because of musl's allocator; musl + mimalloc: adds a C dependency; `ubuntu-latest`: needs newer glibc |
| R3 | Asset names without version | D | `valo-0.1.0-linux-x64.tar.gz`: breaks the stable `latest/download` link |
| R4 | Tag must equal `v` + Cargo version; build fails otherwise | D | derive the version from the tag: two sources of truth |
| R5 | Release only from a tagged commit on `main`, merged with a merge commit | D | tag a PR branch: unreviewed code; squash merges: the PR commit would not be on `main` |
| R6 | Publish `valo` only | D | add `valo-lsp`/`valo-dap` to the archives: possible later, editors install them with `make install` today |
| R7 | macOS binary unsigned, not notarized | D | signing needs an Apple Developer account and secrets |
| R8 | CLI: `valo FILE [ARGS]…` (no `run`), `-v`/`--version` with build info; shipped in v0.1.0 | U | keep `valo run`: user asked to drop it; `valo run …` now exits 64 with a hint |

## Fixing a bad release
- Wrong binaries, same code: fix the workflow on `main`, then run it by hand with the tag → assets are replaced (`--clobber`).
- Wrong code: release a new patch version. Deleting a published tag breaks downloads and checksums people have; only do it right after publishing:
  ```bash
  gh release delete v0.2.0 --cleanup-tag --yes
  git tag -d v0.2.0
  ```

## Open items
- More platforms (R1); signing/notarization (R7); `valo-lsp`/`valo-dap` archives (R6).
- crates.io (`cargo install valo-compiler`): needs package metadata (`repository`, `readme`, `keywords`) and publish order `valo-vm` → `valo-compiler`; build info there falls back to `unknown`.
- Install script or Homebrew tap.
- A `CHANGELOG.md` if generated PR lists stop being enough.
- No `ci.yml` runs native tests on PRs (only `wasm.yml`); the release workflow is the only native build on GitHub. Running `cargo test --workspace` in CI before tagging would catch more.

## Release log
| version | date | commit | run | notes |
|---|---|---|---|---|
| v0.1.0 | 2026-12-10 | `6e2d5c5` (merge of PR #29) | `48593916070`, ~2.5 min | first release; `valo FILE` replaces `valo run`, `-v`/`--version`; Linux archive verified by download + checksum + run |
