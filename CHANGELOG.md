# Changelog

Player-facing changes to Horizon Offline Accounts, an offline-account fork of Horizon. Each
release's GitHub body is the section for its version below; the `offline-launcher-release` workflow
takes it from here.

## 0.2.6 — 2026-12-17

Synchronizes the fork with upstream Horizon and brings the launcher fixes from that merge.

### Upstream sync

- Rebased on upstream `main`, bringing the latest engine, rendering, gameplay, mod API and
  launcher improvements while keeping offline accounts, Quiet Glass and the fork release flow.
- Updated the fork's tests, translations and tooling to match the new upstream checks.

### Launcher

- Added upstream's version and Minecraft-version pickers, official SMP launch pill, and
  crash recovery flow that can prepare resources and reshuffle the crash screen.
- Added `--timings` and `--verbose` diagnostics for native builds and a scrubbed local launcher
  log.
- Updated the English source catalog and Chinese translations for the merged launcher strings.
- Restored the tolerant settings parser, instance overflow protection and launcher test fixes.

## 0.2.5 — 2026-12-16

A quiet pass over the launcher's look and motion: the sunset scene and frosted plates stay, the
chrome stops shouting and interactions answer at once.

### Launcher

- Glow, gradients, the hover sheen, card lift and springy slides are gone; primary controls use
  one flat accent, selected pages a stable underline, and cards a hairline hover.
- Hover, switches, pills, menus, page switches and the sidebar rail switch at once instead of
  re-rendering the whole launcher for each animation frame; the looping progress shuttle is gone.
- Shadows are quieter, radii are tighter (8 px controls, 16 px panels, 20 px dialogs), and the
  old glow/gradients/sheen toggles and first-run "Fewer effects" step are removed.
- The sunset scene drives its pointer easing and ambient motion on one frame timer, so mouse
  events no longer draw duplicate frames; inactive backgrounds receive no pointer updates.

### Releases

- Pushing a new launcher version to `offline-accounts` now builds and publishes the Linux AppImage
  and Windows setup automatically as **Horizon Offline Accounts v<version>**; pushes with an
  already released version skip the build.
- Manual releases work with `gh workflow run offline-launcher-release`, default to a stable
  release, and tag the commit they were built from.

## 0.2.4 — 2026-12-16

An audit of the launcher's own code found several ways a bad file, a hostile download or a
stalled player could cost data. None of it changes gameplay.

### Data safety

- A `settings.json` or `accounts.json` that cannot be read or parsed is now kept beside the
  launcher as `settings.json.corrupt` / `accounts.json.corrupt` instead of being replaced by
  defaults on the next save. Before, one stray comma reset the proxy, game folder, language and
  every offline account.
- `accounts.json` is flushed to disk before it replaces the old file, so a power cut cannot leave
  an empty list that then reads as "no accounts".
- A Forge or NeoForge installer's processor outputs must stay inside the game folder. Before, a
  hostile or intercepted installer could name any file, and a checksum mismatch deleted it.
- A failed Realms world download now removes the half-written world instead of leaving it in the
  world list while the next attempt becomes `Realm-2`.
- Offline-account edits from two launcher processes (the window and `horizon-launcher account`)
  no longer overwrite each other on Linux.
- Signing in with a Microsoft name that is already an offline account is refused, so Play cannot
  quietly start as the wrong player.

### Launcher

- A corrupt `instances.json` no longer stops the launcher from opening: an impossible
  `last_played` is skipped instead of panicking at startup.
- The "use a free port" fix no longer overflows on port 65535.
- The Console tab keeps its filtered lines and copied text between redraws instead of
  lowercasing every line each frame.
- Only the newest 4 096 UI frame times are kept, not every frame of the session.
- Offline accounts no longer appear twice under Settings → Account, the account menu ticks the
  playing offline account, and the add form uses the launcher's glass styling.

### Worlds and servers

- Offline names with a space now join LAN worlds hosted by Horizon and splitscreen, not just
  singleplayer. A vanilla-hosted world still rejects them, as vanilla always has.
- Stalled players share one outbound memory budget, so a few clients that stop reading can no
  longer grow the server's queues until it is killed.
- A client flooding unknown packets can no longer delay another player's input until they are
  kicked for timing out.
- A server started offline with operators logs one warning that names are not authenticated and
  anyone can take an operator's name.

### Releases

- The Windows setup no longer offers to replace itself with the upstream launcher, which would
  remove offline accounts. Both builds bake the no-self-update flag in, not just the AppImage.
- A release tag that does not name the built version now fails before anything is published.
- The AppImage is built on Ubuntu 22.04 again, so its glibc floor matches what the packaging
  script promises (Debian 12, Ubuntu 22.04 and newer).
- The 10-minute multi-platform launcher cron and the unused game-build, perf-wasm and
  pull-request bot workflows are gone from this fork.

## 0.2.3 — 2026-12-15

Launcher fixes backported from upstream `main` since the fork point. The full 436-commit drift is
mostly game work, which stays upstream; this is the part that reaches the launcher.

### Accounts

- Signed-out Microsoft accounts are flagged "Sign in again" in the account chip menu.
- The Microsoft account's "Play offline" button is gone: it cleared the selection, so Play then
  ran online as the first account. Offline accounts are the launcher's offline path.
- The account menu refreshes its profile list when the window regains focus.

### Reliability

- A failed install publication restores the version that was installed before it.
- Mod manifest, mod list and install journals are synced before a rename, so a crash cannot leave
  half-written state.
- Native builds stop waiting on cache cleanup at exit, keep reading stderr past non-UTF-8 bytes,
  and fall back to the unmodded base when no native mods remain enabled.
- A dangling symlink no longer counts as a free world or backup name.
- macOS installs use atomic renames and undo a failed `claim_move`.

### Servers and instances

- A new server's panel port no longer lands on its game port.
- Installer Javas are found newest-name-first.
- Instance groups sort case-insensitively and merge their headings.
- Hidden server flags written as floats are honoured; port-less bracketed IPv6 addresses lose
  their brackets.

### Settings and home

- `set_setting` trims values once, and `env_line` writes values `parse_env` reads back unchanged.
- The startup preview and telemetry block runs once instead of twice.
- A crash opens the Console/Log tab and confirms Copy inline.
- Copied crash reports are scrubbed of server addresses.
- Linux resize grips stay pinned, with a grip on the top edge too.
- Profile heads honour their retry window even without a fallback face.

### Security

- The proxy refuses oversized replayed client data and invalid plugin channel names.

## 0.2.2 — 2026-12-14

Offline accounts are now first-class in the launcher.

### Offline accounts

- Settings → Account lists your offline accounts with **Play as** and **Remove**, plus the add
  form, even when no Microsoft account is signed in. Before, that page only offered sign-in.
- Offline names follow vanilla: 1 to 16 printable ASCII characters, spaces allowed inside the
  name, no leading or trailing spaces.
- An offline name can have a skin, its model and a cape. Put `offline-skin.png` (64×64 or
  64×32) and `offline-skin.txt` (`classic` or `slim`) in the launcher's data folder, and
  `offline-cape.png` for a cape. On Linux that folder is `~/.local/share/horizon-launcher`.
- Choosing an offline account no longer shows a red "Playing offline" notice as if something
  went wrong. That warning is still there for a Microsoft account whose session could not be
  renewed.
- Offline UUIDs show dashed, like profile UUIDs, wherever the launcher shows them.

### Launcher

- The AppImage no longer replaces itself with an upstream build, which would silently drop
  offline accounts. Update by installing the next release from this fork.
- The sunset scene redraws at 15 fps instead of 32. That is about a third less idle CPU
  (8.5% to 5.5% of one core in the launcher's own benchmark) with the same frame times and the
  same drifting clouds, stars and fireflies.
- Home: the live "playing now" counts are quieter than your own play time, and the invite-code
  field no longer reads as disabled over the scene.

### Notes

- This build has no Microsoft sign-in unless a client ID is registered. Offline play works on a
  game you already prepared; a fresh install cannot download Minecraft by itself.
- Launcher offline accounts cannot be splitscreen guests: splitscreen has its own local offline
  profiles, and only Microsoft accounts come from the launcher.
- The release is unsigned, so `SHA256SUMS` is a plain checksum list, not a signature.
