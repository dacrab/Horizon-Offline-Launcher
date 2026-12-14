//! Offline accounts: a player name only, no sign-in and no token. The game derives the
//! offline UUID from the name itself, so an offline account plays single-player and on
//! offline-mode servers with no network and no keychain; downloading the game from Mojang
//! and playing a Java Edition instance still need an owning Microsoft account.
use super::{Account, Accounts};

/// An offline account: a player name only. No sign-in, no token, nothing in the keychain; the
/// game derives its UUID from the name (`OfflinePlayer:<name>`, as vanilla does for offline
/// play), so the same name is the same player in every world and on every offline-mode server.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OfflineAccount {
    pub name: String,
}

impl OfflineAccount {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
        }
    }

    /// The offline UUID (no dashes): vanilla's `UUID.nameUUIDFromBytes("OfflinePlayer:" + name)`.
    pub fn uuid(&self) -> String {
        offline_uuid_hex(&self.name)
    }

    /// The same UUID in the canonical dashed form, for display and heads.
    pub fn uuid_dashed(&self) -> String {
        let h = self.uuid();
        format!(
            "{}-{}-{}-{}-{}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    }
}

/// The offline UUID of `name` without dashes.
pub fn offline_uuid_hex(name: &str) -> String {
    format!("{:032x}", horizon_platform::protocol::offline_uuid(name))
}

/// Whether `name` can be an offline account's name: vanilla's `StringUtil.isValidPlayerName`
/// (1 to 16 printable ASCII characters, spaces included), without the surrounding whitespace
/// that a text field would otherwise keep.
pub fn valid_offline_name(name: &str) -> bool {
    (1..=16).contains(&name.chars().count())
        && name.chars().all(|c| (' '..='~').contains(&c))
        && name.trim() == name
}

/// Who plays: a signed-in Microsoft account, or an offline account.
#[derive(Clone, Debug, PartialEq)]
pub enum Who {
    Microsoft(Account),
    Offline(OfflineAccount),
}

impl Who {
    pub fn name(&self) -> &str {
        match self {
            Who::Microsoft(a) => &a.name,
            Who::Offline(a) => &a.name,
        }
    }

    pub fn uuid(&self) -> String {
        match self {
            Who::Microsoft(a) => a.uuid.clone(),
            Who::Offline(a) => a.uuid(),
        }
    }
}

/// The `offline` list as older launchers wrote it (plain names) and as this one writes it
/// (`{"name": …}` objects).
pub(crate) fn offline_accounts<'de, D>(deserializer: D) -> Result<Vec<OfflineAccount>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(values
        .into_iter()
        .filter_map(|v| match v {
            serde_json::Value::String(name) => Some(OfflineAccount::new(&name)),
            v => serde_json::from_value(v).ok(),
        })
        .collect())
}

impl Accounts {
    /// The offline account that plays, while one is selected.
    pub fn selected_offline(&self) -> Option<&OfflineAccount> {
        let name = self.offline_selected.as_deref()?;
        self.offline
            .iter()
            .find(|a| a.name == name)
            .or_else(|| self.find_offline(name))
    }

    /// Find an offline account by name (any case) or its offline UUID (with or without dashes).
    pub fn find_offline(&self, who: &str) -> Option<&OfflineAccount> {
        let undashed = who.replace('-', "").to_lowercase();
        self.offline
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(who) || a.uuid() == undashed)
    }

    /// Who plays now: the selected offline account while one is selected, else the selected
    /// Microsoft account (else the first one).
    pub fn player(&self) -> Option<Who> {
        if let Some(a) = self.selected_offline() {
            return Some(Who::Offline(a.clone()));
        }
        self.selected()
            .or_else(|| self.accounts.first())
            .cloned()
            .map(Who::Microsoft)
    }

    /// Add an offline account named `name` and play as it. The name is kept as given (its case
    /// is part of its offline UUID), and may not shadow a signed-in Microsoft account's name.
    pub fn add_offline(&mut self, name: &str) -> Result<OfflineAccount, String> {
        if !valid_offline_name(name) {
            return Err(
                "An offline name is 1 to 16 characters with no leading or trailing spaces: \
                 letters, digits and symbols are fine."
                    .into(),
            );
        }
        if self.find_offline(name).is_some() {
            return Err(format!("There's already an offline account named {name}."));
        }
        if self
            .accounts
            .iter()
            .any(|a| a.name.eq_ignore_ascii_case(name))
        {
            return Err(format!(
                "{name} is a signed-in Microsoft account. Play as it, or pick another offline \
                 name."
            ));
        }
        let account = OfflineAccount::new(name);
        self.offline.push(account.clone());
        self.offline_selected = Some(account.name.clone());
        Ok(account)
    }

    /// Remove the offline account `who` (its name or offline UUID).
    pub fn remove_offline(&mut self, who: &str) -> Result<OfflineAccount, String> {
        let account = self
            .find_offline(who)
            .cloned()
            .ok_or_else(|| format!("No offline account {who}."))?;
        self.offline.retain(|a| a.name != account.name);
        if self
            .offline_selected
            .as_deref()
            .is_some_and(|n| n.eq_ignore_ascii_case(&account.name))
        {
            self.offline_selected = None;
        }
        Ok(account)
    }

    /// Play as the offline account `who` (its name or offline UUID), remembering the Microsoft
    /// account that played before.
    pub fn play_offline(&mut self, who: &str) -> Result<(), String> {
        let account = self
            .find_offline(who)
            .cloned()
            .ok_or_else(|| format!("No offline account {who}."))?;
        self.offline_selected = Some(account.name);
        Ok(())
    }

    /// Play as `who`, Microsoft or offline (a name in any case, or a UUID): the one selection
    /// every surface (the account rows, `account select`, `play --account`) shares.
    pub fn select(&mut self, who: &str) -> Result<Who, String> {
        if let Some(a) = self.find(who).cloned() {
            self.selected = Some(a.uuid.clone());
            self.offline_selected = None;
            return Ok(Who::Microsoft(a));
        }
        let account = self
            .find_offline(who)
            .cloned()
            .ok_or_else(|| format!("No account {who}."))?;
        self.offline_selected = Some(account.name.clone());
        Ok(Who::Offline(account))
    }
}
