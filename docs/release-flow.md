# Release flow

This repository is the unofficial Horizon Offline Accounts fork. It does not publish upstream
game releases or signed launcher releases.

## Offline account releases

- `.github/workflows/offline-launcher-release.yml` (workflow name `offline-launcher-release`) runs
  automatically on pushes to `offline-accounts` that change the launcher, packaging or changelog.
  When `launcher/Cargo.toml` names a version with no `offline-v<version>` release yet, it builds
  the Linux AppImage and Windows setup exe on GitHub-hosted runners, writes an unsigned
  `SHA256SUMS`, and publishes the release with the matching `CHANGELOG.md` section and the title
  `Horizon Offline Accounts v<version>`. Release tags point at the built commit.
- To cut a release, bump `version` in `launcher/Cargo.toml` (and its `launcher/Cargo.lock` entry),
  move `CHANGELOG.md`'s `Unreleased` section under `## <version> — <date>`, and push to
  `offline-accounts`. Pushes with an already released version skip the build.
- Run it by hand for an unreleased version or a prerelease:
  `gh workflow run offline-launcher-release --ref offline-accounts` (add `-f prerelease=true` for a
  prerelease). Manual dispatch refuses an already published tag, and a tag that does not name the
  built version is refused.
- Both builds bake in `HORIZON_LAUNCHER_NO_SELF_UPDATE=1`, so fork builds never replace themselves
  with an upstream launcher.
- `.github/workflows/launcher.yml` is the upstream launcher workflow retained for build checks;
  this fork has no release signing keys configured for it.

## CI

- `.github/workflows/ci.yml` (`checks`) runs on GitHub-hosted runners for every branch push and
  pull request.
- Upstream's Nightly, game-build, hosted parity, translation and governance automation is removed.
  Local vanilla comparison tooling remains in `tools/` (see [parity-workflow.md](parity-workflow.md)).
