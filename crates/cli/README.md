# Crucible CLI

`crucible` is the command line for Crucible games. `npx crucible docs cli` lists every command. This file covers building and testing the CLI. The guides cover using it: `docs/cli.md` for the commands and `docs/oc.md` for Open Cloud keys, operations, flows, and exit codes.

## Docs topics

Each file in `docs` is one topic, named by its file stem. `crucible-docs` in `crates/docs` embeds the topics and searches them. Its `TOPICS` list names every `docs/*.md` file, and its tests fail when the list and the folder differ. When stdin or stdout is not a terminal, or with `--plain`, `crucible docs` lists the topics and `crucible docs <topic>` prints one as the file's exact bytes. When both are a terminal, they open the reader in `src/docs`, which renders the Markdown with `pulldown-cmark`, highlights code with `syntect` and `two-face`, and runs on `ratatui`. `build.rs` draws each `mermaid` fence with `mermaid-text` at a few widths, so the binary carries no Mermaid renderer. A fence that does not render becomes a build warning and is drawn as its source, and the `crucible-docs` tests fail on it. It also bundles only the `two-face` syntaxes that the docs' fence languages need, with the syntaxes they include, so a new fence language needs no list edit. `src/docs/languages.rs` maps fence aliases such as `luau` and `console` to syntaxes, and `cargo test` checks that every fence parses as it would with the full set.

A topic starts with a `# Title` line, a blank line, and a one-line summary that ends with a period. `crucible docs` prints that summary, and `cargo test` fails for a topic without one. Use plain Markdown, because a website will render the same files. Document only what the code exports today. Keep the `## crucible <command>` sections in `docs/cli.md` in alphabetical order.

## Build the CLI

Run this from the repository root with the toolchain pinned in the repository's `rust-toolchain.toml`. The binary is `target/release/crucible`.

```console
cargo build --release --locked --package crucible
```

## npm packages

The CLI ships on npm the way oxlint does. The `@trioforge/crucible-cli` package holds a Node shim and the `crucible` bin. npm reserves the unscoped `crucible` name, so the CLI ships in the `@trioforge` scope. Each supported platform has its own package with the binary: `@trioforge/crucible-cli-darwin-arm64`, `@trioforge/crucible-cli-win32-x64`, and `@trioforge/crucible-cli-linux-x64`. The shim lists them as optional dependencies, so npm and pnpm install only the one that matches the machine's `os` and `cpu`. The shim runs that binary with the same arguments and exits with its code. If the platform package is missing, the shim exits 1 and names the package. On Windows it runs `upgrade` from a copy of the binary in the temporary folder, because the upgrade's install replaces the platform package and Windows cannot delete a running binary. It also deletes the old binaries that npm and pnpm moved aside beside the platform package when an older shim ran the upgrade in place.

`crates/cli/npm/stage.mjs` writes the packages from built binaries. Every package takes its version from `[workspace.package]` in `Cargo.toml`. The runtime, CLI, and npm packages use the root MIT license. The Cargo crates remain unpublished on crates.io.

```console
node crates/cli/npm/stage.mjs build/npm win32-x64=target/release/crucible.exe
```

`crates/cli/npm/package.test.mjs` stages the debug binary from `cargo test`, packs the packages with `npm pack`, installs them into a temporary project, and runs `npx crucible`. Set `CRUCIBLE_BINARY` to test another binary.

## Release packages

`.github/workflows/release.yml` runs on `v*` tag pushes and on a manual run from the Actions tab. It builds MSVC Windows x64, static musl Linux x64, and Apple Silicon macOS arm64 binaries on GitHub-hosted runners. Windows checks the static CRT. Linux checks `file` and `ldd`. macOS checks the arm64 executable and system library links. All three execute the binary.

The packaging job builds the runtime, generates `THIRD_PARTY_NOTICES` with cargo-about from the locked dependency graph, and stages all packages at the version in `Cargo.toml`. The platform packages include the notices and MIT license. Notices include dependency license texts, the Rojo source location for its MPL-2.0 license when Rojo is bundled, tsrs's NOTICE, and roblox-ts's MIT license for the runtime library the binary embeds. New dependency licenses outside `crates/cli/about.toml` fail the job for review.

`node crates/cli/npm/release.mjs <binaries> <out> <notices>` expects directories named `linux-x64`, `win32-x64`, and `darwin-arm64`. It checks `npm pack --dry-run` for runtime output, side entries, and the compiler types, then packs the tarballs. CI runs `npm publish --dry-run` on each tarball without credentials. A manual run packs `<version>-dispatch.<run id>`, because npm refuses a dry run of a published version, and never publishes. Tags must match `v` plus the Cargo version.

The publish job runs on GitHub-hosted `ubuntu-latest`. npm provenance rejects self-hosted runners. The publish job holds no npm token. It authenticates through [trusted publishing](https://docs.npmjs.com/trusted-publishers/) (OIDC) from the `npm-release` GitHub Environment and publishes each package with provenance. Only a `v*` tag can deploy to that environment, and the `Release tags require CI` ruleset refuses a tag whose commit has not passed `check` and the three `cli` jobs. To make each release also wait for one approval in GitHub, add a required reviewer to the `npm-release` environment.

### Prepare the first release

Trusted publishing needs packages that already exist, so the operator publishes the first version by hand:

1. Make the source repository public. [npm provenance](https://docs.npmjs.com/generating-provenance-statements/) requires public source and a supported hosted runner.
2. Create the `npm-release` GitHub Environment and limit its deployment tags to `v*`. It holds no secrets.
3. Download the `npm-release` artifact from a green Release run on the commit to publish. As a member of the `@trioforge` npm organization, run `npm publish <tarball> --access public` for the platform packages, then `@trioforge/crucible` and `@trioforge/compiler-types`, then `@trioforge/crucible-cli`. The first version has no provenance.
4. For each of the package names, run `npm trust github <name> --file release.yml --repo Trio-Forge-Studio/crucible --env npm-release --allow-publish --yes` with npm 11.15.0 or newer. npm keeps one trust configuration per package, so to change an existing one, find its ID with `npm trust list <name>` and remove it with `npm trust revoke --id <id> <name>` first. The first command asks for 2FA, and npm offers to skip 2FA for the next 5 minutes, which covers the other names.

### Add a package

Trusted publishing only publishes versions of packages that already exist. Before the first tag that includes a new package, such as a new platform or `@trioforge/compiler-types`, an `@trioforge` organization member publishes a placeholder by hand. Download the `npm-release` artifact from a green pull request Release run and run `npm publish <tarball> --access public --tag next` for the new package's tarball. Its version is `<version>-pr.<run id>`, and npm publishes a prerelease only under a non-`latest` tag. Then run the `npm trust github <name> ...` command from step 4 above for the new package name.

### Cut a release

1. Bump `[workspace.package].version` in `Cargo.toml` and `version` in `packages/crucible/package.json` and `packages/compiler-types/package.json` together. Run Cargo to refresh `Cargo.lock` and retain it. Generated npm packages inherit the Cargo version.
2. Choose a version never used by any of the packages. The registry preflight checks both `versions` and `time` keys before publishing. Unpublishing does not make a version reusable.
3. Run the repository checks and review the package dry runs in CI. Commit and land the version change before tagging.
4. Create and push the exact version tag, replacing `X.Y.Z` below.

```console
git tag vX.Y.Z && git push origin refs/tags/vX.Y.Z
```

The tag must match the Cargo version. The workflow publishes the platform packages, `@trioforge/crucible`, and `@trioforge/compiler-types` before `@trioforge/crucible-cli`, because the shim's optional dependencies and the template's pins must resolve when it goes live. It stops at the first package npm refuses, so the shim never goes live without them. Prerelease versions require `npm publish --tag next` or another non-`latest` dist-tag. This workflow selects `next` for versions containing a hyphen and `latest` for stable versions.

### Recover and verify

npm cannot publish packages atomically. After a partial publication, rerun **failed jobs only** in the same Actions run. The successful packaging job's unused-version preflight and tarballs stay intact. The publish job reads each tarball's name and version, skips tarballs already published with matching registry integrity, and publishes the rest, the shim last. A full workflow rerun repeats preflight and rejects a partly published version. If tarballs differ or the artifacts have expired, release a fresh shared version. Never delete and recreate a tag or try to reuse an unpublished version.

After release, run `npm view <name>@X.Y.Z version dist.integrity dist.attestations` for all package names. Check the provenance badge and linked source on each npm package page. On Windows x64, Linux x64, and macOS arm64, run `npx @trioforge/crucible-cli@X.Y.Z --version` and confirm the shared version and embedded Rojo version.

## Create a game


`npx @trioforge/crucible-cli create my-game [path]` writes the embedded game template and installs dependencies. `--no-install` skips install. See `docs/cli.md` for arguments and exit codes.

In the generated game, run `npx crucible build`, then open `build/start.rbxl` in Studio.

`crates/cli/template` holds the real template files. `src/create.rs` embeds an explicit file table. Tokens use `__NAME__`, `__VERSION__`, and uppercase dependency names with punctuation replaced by underscores. Versions come from the Cargo package and repository manifests. A Rust test checks that the runtime, the compiler types, and the CLI share one version. Generated template files use MIT-0 and include their own `LICENSE`, independent of the MIT-licensed CLI.

Run `pnpm build` from the repository root first. The npm package test packs the built runtime and the compiler types, creates a project through the packed CLI, replaces its dependency pins with local test tarballs, installs it, and runs its full `check` script. Shipped templates contain no tarball paths.

## Upgrade a game

`npx crucible upgrade [version]` moves a game's `@trioforge/crucible-cli` and `@trioforge/crucible` to one version, reinstalls, and refreshes the template files the game has not edited. See `docs/cli.md` for the rules and exit codes.

`npx crucible upgrade` runs the game's installed, older binary. It resolves the version, bumps `package.json`, and installs. Then it hands off to the newly installed binary, which compares the old template with its own, writes the files, and prints the report. The reconcile rules live in the newer binary, so a fix to them reaches games still on an older version. The install step stays in the old binary, so a fix to how a released version installs reaches only later upgrades.

The npm package test stages the current binary at the CLI version and again at the next patch version, serves both from a local registry in a worker thread (`npm/test-registry.mjs`, which passes other packages through to npmjs), creates a game at the first version, upgrades it, and runs its `check`. The next version reuses the binary, so its shim reports the next version and rewrites the old snapshot it receives to stand in for a changed template and docs. The test also drives a failed install and its retry, and a pnpm game with the hoisted layout under `CI=true`. It checks that each upgrade leaves no old binary beside the platform package.

## Upgrade hand-off contract

Every released binary keeps this contract with every other, because an old binary hands off to whatever version a game installs, newer or older. `src/upgrade.rs` implements it.

1. The old binary runs `node <bin> --version` in the game's root, where `<bin>` is the `crucible` bin of the installed `@trioforge/crucible-cli` package. The first line of stdout must start with `crucible <semver>`, followed by a space or the end of the line. That output is frozen. The old binary stops if the version is not the target.
2. The old binary runs `node <bin> __upgrade-apply <old version> <old crucible spec> <old runtime spec>` in the game's root. `<old version>` is the `@trioforge/crucible-cli` package version installed before the upgrade. The two specs are the `crucible` and `@trioforge/crucible` strings from `package.json` before the bump.
3. Stdin is one JSON snapshot of the old binary's template, then EOF.

   ```json
   {"format":1,"version":"0.1.0","owned":[{"path":"AGENTS.md","section":"## Crucible","content":"<whole rendered file>"}],"docs":{"cli":"<sha256>"}}
   ```

   `owned` lists every file the old binary's template owns. `content` is the whole rendered file, and `section` is the heading of the part it owns, or `null` for the whole file. The reading binary cuts sections with its own rules. `docs` maps each topic name to the lowercase hex SHA-256 of the topic's Markdown bytes, exactly as `crucible docs <topic> --plain` prints them.
4. The new binary inherits the old binary's stdout and stderr. It prints the report on stdout and diagnostics on stderr. Exit 0 means the report is complete, and any other exit means the refresh did not finish. With no exit within 120 seconds, the old binary kills the process tree. On any failure the old binary exits 1 and says the template was not refreshed.
5. The new binary treats the old template as unknown, which lists differing files and writes none, when the snapshot's format is higher than its own, when the snapshot's `version` differs from `<old version>` and the two old specs are not both ranges it can evaluate that include the snapshot's `version`, or when either old spec is a range it can evaluate that excludes the snapshot's `version`.

Skew rules for the snapshot:

- A binary decodes every snapshot format up to its own. Each format has its own structs and its own decode arm, so an old format never goes through a newer struct.
- A binary refuses a format higher than its own and treats the old template as unknown. It lists the differences and writes nothing.
- Raise `FORMAT` for any change to the snapshot's fields or their meaning. Add the new structs and decode arm, and keep every older arm.

## Update the spec

The checked-in source is `crates/oc-registry/spec/openapi.json` from `Roblox/creator-docs` commit `46be165f526ec23305394ac0c56a95edd2d7f7d9`. `crates/oc-registry/spec/overlay.toml` contains guarded corrections and the two added operations. Every command reads the generated `crates/oc-registry/spec/registry.json`. The binary embeds that registry and loads no spec at runtime.

```console
cargo xtask spec update
cargo xtask spec check
```

`spec update` fetches the latest commit that changed Roblox's OpenAPI file, downloads that revision, rebuilds the registry, and prints JSON lists of added, removed, and changed operations. Review both spec files in git. An overlay expectation mismatch fails the build and requires a review of the upstream change.

After an overlay edit, run `cargo xtask spec build`. Keep the previous registry when updating so surviving operations retain their names. The weekly workflow updates, builds, and tests on Ubuntu and Windows with read-only repository permissions and no persisted checkout credentials. A separate write job creates the update PR from the verified files, with the operation diff and both verification results in its body. The commits API uses `GITHUB_TOKEN` when present. Bot PRs made with that token do not trigger CI, so the workflow's own verification job is the check. It opens the PR even if the updated-spec tests fail, then marks the workflow as failed. Overlay build failures stop the update before a PR.

## Verify changes

Run these from the repository root.

Publish tests use local HTTP servers and never upload to Roblox. Recovery tests replay the emitted `next` argument array through a process spawn API and check place ids and credentials, including a key read from `.env`. `next` is a JSON array of strings beginning with `"crucible"`. Run it through `npx` as argv without shell parsing or joining its elements. Recovery preserves an explicit `--verbose` flag and selects each remaining place with `--place=<name>`, including names that start with `-`.

```console
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask spec check
node --test crates/cli/npm/package.test.mjs
```

The behavior tests drive the real binary against local HTTP servers. `CRUCIBLE_OC_ORIGIN` overrides Roblox origins for these tests and always prints a warning. In that mode, the download client also permits HTTP loopback URLs. It still sends no key to a download URL. API requests never follow redirects.

The live suite is ignored by default. Set `ROBLOX_ASSETS_API_KEY` and run its read-only tests explicitly.

```console
cargo test --test live read_only_ -- --ignored
```

`CRUCIBLE_OC_LIVE_ASSET_ID` and `CRUCIBLE_OC_LIVE_PLACE_ID` override the read fixtures. The upload test additionally needs `ROBLOX_GROUP_ID` and the user's approval before setting `CRUCIBLE_OC_ALLOW_LIVE_UPLOAD=1` and running `cargo test --test live -- --ignored`. That test creates one 1x1 PNG decal and archives it. It records the operation in `build/live-upload-receipt.json`, resolves pending work during cleanup, archives any known created asset after an assertion failure, and verifies the archive. Unknown outcomes or failed cleanup require a manual Creations check or archival of the reported asset ID.
