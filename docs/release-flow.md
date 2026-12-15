# Release flow

This repository is the unofficial offline-launcher fork of Horizon. It does not publish upstream
game releases or signed launcher releases.

## Offline launcher releases

- `.github/workflows/offline-launcher-release.yml` is the fork's release workflow. Run it by hand
  from `offline-accounts`: `gh workflow run offline-launcher-release --ref offline-accounts`.
- It builds the Linux AppImage and Windows setup exe on GitHub-hosted runners, writes an unsigned
  `SHA256SUMS`, and publishes an `offline-v<version>` GitHub release with the matching
  `CHANGELOG.md` section. A tag that does not name the built version is refused.
- Both builds bake in `HORIZON_LAUNCHER_NO_SELF_UPDATE=1`, so fork builds never replace themselves
  with an upstream launcher.
- `.github/workflows/launcher.yml` is the upstream launcher workflow retained for build checks;
  this fork has no release signing keys configured for it.

## CI

- `.github/workflows/ci.yml` (`checks`) runs on GitHub-hosted runners for every branch push and
  pull request.
- Upstream's Nightly, game-build, hosted parity, translation and governance automation is removed.
  Local vanilla comparison tooling remains in `tools/` (see [parity-workflow.md](parity-workflow.md)).
