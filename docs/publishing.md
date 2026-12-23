# Publish from a GitHub Release

[The release workflow](../.github/workflows/release.yml) starts on [release.published](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#release). Saving a draft, pushing a tag or merging a PR does not upload packages. Publishing the GitHub Release makes its page public immediately. Registry uploads happen separately after checks and approval.

## Trusted publishing preflight

For the existing eight crates and npm runtime, verify both trusted publishing variables are enabled in the GitHub environment. Check each crate individually, including `flat-rpc-client`, and the npm runtime against the [publisher settings](#switch-to-trusted-publishing). A successful GitHub login alone does not establish access to every crate.

## Before the first release

1. Finish the [distribution review](distribution.md), verify account control and check the package names again. Confirm the [release criteria](specs/07-quality.md#release-train) for the intended version. The current manifest version is a development target.
2. Open the repository's [Environments settings](https://github.com/GenrikhFetischev/flat-rpc/settings/environments) and select `registry-release`. Check the required reviewer is GenrikhFetischev and only tags matching `v*` are allowed. The designated maintainer can approve their own release. Restrict permission to create release tags to trusted maintainers.
3. For new package names, provision short-lived **environment secrets** directly in GitHub. Do not send tokens through chat, commit them or put them in environment variables marked as public configuration.
   - `CARGO_REGISTRY_TOKEN` holds a [crates.io token](https://crates.io/settings/tokens) permitted to publish new crates. Limit it to the eight names in the [distribution review](distribution.md) where supported.
   - `NPM_TOKEN` holds an [npm granular token](https://docs.npmjs.com/creating-and-viewing-access-tokens/) authorized to create the unscoped package `flat-rpc` with [CI publishing permission](https://docs.npmjs.com/requiring-2fa-for-package-publishing-and-settings-modification/). If the registry requires broad access to create a new name, use a dedicated publisher account and the shortest expiry available.
4. Leave `CRATES_TRUSTED` and `NPM_TRUSTED` unset for this first upload. The workflow checks both registries have configuration before any upload. Presence checks cannot verify permissions.

## Release procedure

1. Update all eight Cargo versions, exact internal requirements, the npm runtime version, lockfiles and playground generation manifest together. Keep the wire version independent. Run the rehearsal below and merge the reviewed change to main.
2. In [GitHub Releases](https://github.com/GenrikhFetischev/flat-rpc/releases/new), select that main commit and create the matching tag, for example `v0.1.0`. For a version such as `0.1.0-beta.1`, use `v0.1.0-beta.1` and tick the prerelease box. Publish only when ready.
3. The workflow verifies ancestry, version and prerelease status, then runs the full CI suite including dry runs. Review the exact commit, workflow and package contents before approving the publish job in [Actions](https://github.com/GenrikhFetischev/flat-rpc/actions/workflows/release.yml). Cargo publishes the workspace in dependency order. npm publishes the tarball with provenance under `next` for prereleases and `latest` for stable releases.
4. Verify registry versions and installed clients. The publish job checks both registries before uploading, selects missing crates in one Cargo invocation and checks the full set again after npm. Each existing version must match the packed archive (Cargo sparse index SHA-256 or npm SHA-512 integrity). A yanked crate or digest conflict stops publication. Investigate the tag, toolchain and package contents before preparing a new coordinated version. Never overwrite a released version.

## Recover a partial release

Rerun the failed job for the same approved commit. Keep the packaging toolchain unchanged to reproduce the archives. The workflow retries rate-limited reads up to three times, honoring Retry-After up to two minutes and stopping for longer waits. It polls for visibility after successful uploads. The final npm check allows about 15 minutes of polling delays while npm processes the package. It retries reads only. If an upload command fails, check the registry response and wait out any indicated cooldown before rerunning. The next run checks both registries again, including uploads that succeeded before a timeout.

Run `node --test scripts/publish.test.mjs` to rehearse recovery offline. The tests simulate registry responses and capture publication commands without credentials or uploads.

## Switch to trusted publishing

After the first upload, revoke and remove the bootstrap tokens. Configure [crates.io trusted publishing](https://crates.io/docs/trusted-publishing) for each crate and [npm trusted publishing](https://docs.npmjs.com/trusted-publishers/) for the runtime. Use GitHub Actions, repository `GenrikhFetischev/flat-rpc`, workflow filename `release.yml`, environment `registry-release`. Enable npm publishing. Set the corresponding GitHub environment **variables** `CRATES_TRUSTED=true` and `NPM_TRUSTED=true` only after configuring trust. Subsequent runs use short-lived OIDC credentials.

## Rehearse without uploading

Use the repository's Node version, npm, stable Cargo with workspace publishing support, and a compatible flatc or curl. From a clean checkout run

```sh
npm ci --ignore-scripts
cargo build --locked -p flat-rpc-cli
target/debug/flat-rpc flatc
sh scripts/rehearse.sh
cargo publish --workspace --locked --dry-run
npm publish --workspace flat-rpc --access public --dry-run --tag "$(node scripts/release.mjs --package-channel)"
```

The [rehearsal](../scripts/rehearse.sh) extracts the Cargo archives outside the repository. Temporary patches point to those extracted crates because first-party dependencies may be unpublished. It installs the CLI, runs the build helper and installs the npm tarball. Third-party dependencies still come from registries or local caches.

| Consumer | Evidence |
| --- | --- |
| Rust | Compile Notes with the runtime alone and with the websocket feature. Alias the dependency as `flat-rpc-server` for generated paths. |
| Node | Import the runtime and WebSocket subpath without a browser global. Run the installed npm shim with the installed Cargo CLI. |
| TypeScript | Compile strict NodeNext bindings and call both Notes methods against the installed Rust consumer. |
| Schema upgrade | Check compatibility with flatc and rerun the original client against an additive server change. |
| Chromium | Separate CI integration against workspace sources covers the browser transport. |

This rehearsal covers the current package set. Independent upgrades between published versions require a prior release.

## Rehearse coordinated native delivery

The required `delivery` check assembles the five [native packages](native-cli.md) from the current workflow run, the combined launcher, the JavaScript runtime and the eight Rust crates. It has read-only repository access and no registry credentials. This rehearsal does not change the live release workflow, which currently publishes only the Rust workspace and npm runtime. The first public upload of each native package and enabling trusted publishers remain separate release-owner tasks.

Open the Check run in GitHub Actions and download `delivery-rehearsal` within seven days. Extract it into an empty directory. From that directory verify the archives on Linux with

```sh
(cd delivery && sha256sum --check SHA256SUMS)
```

On macOS use `shasum -a 256 -c SHA256SUMS` inside `delivery`. Review the following files before approving a release.

- `delivery/plan.json` identifies the commit, version, npm channel and package order. Cargo dependencies precede dependents. The five platform archives precede the launcher. Each npm upload is rehearsed offline with scripts disabled. The plan records the provenance flag for live CI. No signed attestation is issued during a dry run.
- Each target JSON file records the source commit, runner target, workflow run, toolchain versions, FlatBuffers source and executable hashes. Check the commit against the intended release and review the upstream compiler revision. Checksums alone cannot authenticate an untrusted workflow.
- `evidence/sbom.cdx.json` lists external Cargo and npm dependencies of the root workspace, including development and target-specific packages, plus flatc. `evidence/osv.json` records the OSV scan. Incomplete scans fail the check. Review reported vulnerabilities and any `REVIEW REQUIRED` entries in `rust-notices.txt` before distribution. The inventory includes dependencies outside the shipped binaries. Each native package also carries the compiler notice and license.
- Rehearsal simulates interruption after each package, skips matching digests and rejects conflicts. It does not consult the live registries for publication state. Keep the approved archives for retries because rebuilding native tools may change their bytes.

Run the ordering, restart and scan tests locally with `node --test scripts/delivery.test.mjs scripts/evidence.test.mjs`. For the complete rehearsal use the five native CI runners. A single-platform fixture cannot stand in for the combined launcher.
