# Agent notes — offline launcher fork

This is a personal fork of Horizon. Keep changes here; never open pull requests or
issues against `horizon-rust/horizon`.

## Rules

- **Licence:** keep [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
  State fork changes in the commit message. Never commit Mojang files, game jars,
  assets, decompiled sources or `.local/`.
- **Isolate game runs:** put scratch dirs in `HORIZON_HOME`, `XDG_DATA_HOME`,
  `XDG_CONFIG_HOME`, and set `HORIZON_NO_AUDIO=1`; pass `--game-dir <scratch>`.
  Never write to `~/.local/share/{applications,horizon,horizon-launcher}`.
- **CI:** the workflows run on GitHub-hosted runners. Upstream's Blacksmith and
  self-hosted pools, parity harnesses and release signing are gone; do not add them
  back. `checks` runs on every branch push.
- **Everything players run is Rust.** Python and Java stay in `tools/` for development.

## Build and test

```sh
cargo check -p <crate>
python3 tools/pr_ready.py
python3 tools/ci/check_repository_hygiene.py
cargo build --profile fast -p horizon-game
```

Run one focused test while editing, the full set before a push:

```sh
cargo test -p horizon-client-lib --lib
cargo test -p horizon-client-lib --lib mod_content::tests:: -- --ignored
```

## Where things are

- [docs/architecture.md](docs/architecture.md): crates, `Game` layout, server thread.
- [docs/native-client.md](docs/native-client.md): build, resources, packaging, `horizon-ctl`.
- [docs/layers.md](docs/layers.md): engine / platform / Horizon dependency boundary.
- [docs/parity-workflow.md](docs/parity-workflow.md): vanilla comparison tooling that is
  still useful locally even though the hosted harnesses are removed.
