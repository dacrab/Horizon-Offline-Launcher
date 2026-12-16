# Horizon — Offline Accounts

An **unofficial, personal fork** of [Horizon](https://github.com/horizon-rust/horizon), a
Minecraft: Java Edition 26.3 client and server written in Rust.

This fork exists for one purpose: offline accounts in Horizon and its launcher. It is not
affiliated with, endorsed by, or supported by the Horizon Team or playhorizon.dev.
Do not report problems with this fork upstream, and do not download builds from this
repository expecting official Horizon support.

## What is different here

- Offline accounts and automatically published offline-account Horizon builds (`offline-v*`
  releases).
- CI runs on GitHub-hosted runners instead of the upstream Blacksmith and self-hosted pool.
- Upstream's Nightly/game release, hosted parity, translation and governance automation is removed;
  fork builds are released unsigned through `offline-launcher-release.yml`.

Everything else is the upstream project. The code is unchanged except for the
fork-specific commits on `offline-accounts`.

## Offline accounts

A launcher account can be a name only: no sign-in, no token. It plays single-player and
offline-mode servers as `OfflinePlayer:<name>` (vanilla's offline UUID). Add one in
Settings → Account, or with `horizon-launcher account add-offline "Player One"`.

Offline accounts use the default skin unless you drop `offline-skin.png` (64×64 or 64×32) and
`offline-skin.txt` (`classic` or `slim`) in the launcher's data folder
(`~/.local/share/horizon-launcher` on Linux); `offline-cape.png` in the same folder adds a cape.

A launcher built from this fork has **no Microsoft sign-in** unless you register your own
`HORIZON_MSA_CLIENT_ID` (see [docs/microsoft-account.md](docs/microsoft-account.md)). Download
and prepare the game with an install you already own, or with `horizon-prepare`, before playing
offline.

## What you need

- Your own copy of **Minecraft: Java Edition 26.3**. This project ships no Minecraft
  files; it builds them from the copy you own.
- Windows, macOS or Linux. Windows on x64 or ARM64, macOS 12 or later, Linux on x86-64.

## Build and run

The full instructions are in [docs/native-client.md](docs/native-client.md#run-from-a-checkout).

```sh
cargo build --profile fast -p horizon-game
```

Run the game with a scratch home so saves and options stay out of the checkout:

```sh
scratch=$(mktemp -d)
HORIZON_HOME="$scratch" XDG_DATA_HOME="$scratch/data" XDG_CONFIG_HOME="$scratch/config" \
  HORIZON_NO_AUDIO=1 target/fast/horizon-game --game-dir "$scratch"
```

Checks before a commit:

```sh
python3 tools/pr_ready.py
```

## Releases

Only releases published on this repository's
[Releases](https://github.com/dacrab/Horizon-Offline-Launcher/releases) page are from
this fork. The `offline-v*` tags belong to the offline-account builds.

Pushing a version bump to `launcher/Cargo.toml` and its `CHANGELOG.md` section on `offline-accounts`
builds the Linux AppImage and Windows setup and publishes the release automatically as
**Horizon Offline Accounts v<version>**; pushes with an already released version skip the build.
To run the workflow by hand:

```sh
gh workflow run offline-launcher-release --ref offline-accounts
```

## Licence and attribution

Horizon is released under the [GNU LGPL, version 3 or later](LICENSE) for the project's
original work. Code merged before the move from MIT stays available under the
[MIT licence](LICENSES/MIT.txt). Dependencies keep their own licences; see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

This fork keeps the same licence. Changes made here are released under the same terms.
The upstream project was founded by Ludovic Marie and built by the Horizon Team and its
contributors.

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR
MICROSOFT. Minecraft is a trademark of Mojang Synergies AB; its code and assets belong
to Mojang and Microsoft under the [Minecraft EULA](https://www.minecraft.net/en-us/eula).
