# Changelog

Player-facing changes to this offline launcher fork. Each release's GitHub body is the section
for its version below; the `offline-launcher-release` workflow takes it from here.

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
