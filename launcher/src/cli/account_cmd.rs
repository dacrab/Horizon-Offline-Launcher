//! `account …`: names and UUIDs only; tokens are never printed.
use super::{json, AccountCmd};
use horizon_launcher::account::{self, Accounts};
use horizon_launcher::backend;
use horizon_launcher::i18n::tr;

pub(super) fn command(action: AccountCmd, as_json: bool) -> Result<(), String> {
    let accounts = Accounts::load();
    let find = |accounts: &Accounts, who: &str| {
        accounts
            .find(who)
            .cloned()
            .ok_or_else(|| format!("No signed-in account {who}. See `horizon-launcher account`."))
    };
    match action {
        AccountCmd::List => {
            let offline_selected = accounts.selected_offline().map(|a| a.name.clone());
            if as_json {
                json(serde_json::json!({
                    "accounts": accounts.accounts.iter().map(|a| serde_json::json!({
                        "name": a.name, "uuid": a.uuid,
                        "selected": accounts.selected.as_ref() == Some(&a.uuid)
                            && offline_selected.is_none(),
                        "authentication": account::session::status(account::store(), &a.uuid),
                    })).collect::<Vec<_>>(),
                    "offline_accounts": accounts.offline.iter().map(|a| serde_json::json!({
                        "name": a.name, "uuid": a.uuid(),
                        "selected": offline_selected.as_deref() == Some(&a.name),
                    })).collect::<Vec<_>>(),
                    "plays_as": accounts.player().map(|w| w.name().to_owned()),
                    "playing_offline": offline_selected.is_some(),
                    "sign_in_configured": account::client_id().is_some(),
                    "owner": accounts.has_owner(account::store()),
                }));
            } else if accounts.accounts.is_empty() && accounts.offline.is_empty() {
                println!(
                    "No Microsoft account signed in and no offline account. Sign in with one \
                     that owns Minecraft: Java Edition (horizon-launcher account sign-in), or \
                     add an offline name (horizon-launcher account add-offline NAME) to play \
                     single-player and on offline-mode servers."
                );
            } else {
                for a in &accounts.accounts {
                    let mark = if accounts.selected.as_ref() == Some(&a.uuid)
                        && offline_selected.is_none()
                    {
                        "*"
                    } else {
                        " "
                    };
                    let status = account::session::status(account::store(), &a.uuid);
                    // Why it couldn't be checked (a keyring that didn't answer, #12179).
                    let why = match status.state {
                        account::session::State::Retry => format!(": {}", status.message),
                        _ => String::new(),
                    };
                    println!("{mark} {}  {}  {}{why}", a.name, a.uuid, status.label());
                }
                for a in &accounts.offline {
                    let mark = if offline_selected.as_deref() == Some(&a.name) {
                        "*"
                    } else {
                        " "
                    };
                    println!("{mark} {}  {}  Offline account", a.name, a.uuid());
                }
                if !accounts.has_owner(account::store()) {
                    if offline_selected.is_some() {
                        println!(
                            "Offline accounts play single-player and on offline-mode servers. \
                             Online servers and downloading Minecraft need a Microsoft account \
                             that owns Minecraft: Java Edition: {}",
                            tr(backend::SIGN_IN_HINT)
                        );
                    } else {
                        println!(
                            "{} {}",
                            account::NoOwner::default(),
                            tr(backend::SIGN_IN_HINT)
                        );
                    }
                }
            }
        }
        AccountCmd::Refresh { who } => {
            if accounts.find(&who).is_none() {
                if let Some(a) = accounts.find_offline(&who) {
                    return Err(format!(
                        "{} is an offline account: there is no sign-in to refresh.",
                        a.name
                    ));
                }
            }
            let status = account::session::refresh(&who)?;
            if as_json {
                json(serde_json::to_value(&status).map_err(|e| e.to_string())?);
            } else if status.state != account::session::State::Ready {
                return Err(format!("{}: {}", status.label(), status.message));
            } else {
                println!("{}: {}", status.label(), status.message);
            }
        }
        AccountCmd::Session { who } => {
            if accounts.find(&who).is_none() {
                if let Some(a) = accounts.find_offline(&who) {
                    return Err(format!(
                        "{} is an offline account: the game plays with its name, so there is \
                         no session to renew.",
                        a.name
                    ));
                }
            }
            let dir = backend::game_home().join("sessions");
            match (account::session::renew_for_game(&dir, &who), as_json) {
                (Ok(file), true) => json(serde_json::json!({ "session_file": file })),
                (Ok(file), false) => println!("{}", file.display()),
                (Err(status), true) => json(serde_json::json!({ "authentication": status })),
                (Err(status), false) => return Err(status.message),
            }
        }
        AccountCmd::SignIn { target: Some(who) } => {
            let a = find(&accounts, &who)?;
            let sign_in = account::SignIn::start_for(a.clone());
            let mut shown = false;
            let signed_in = loop {
                match sign_in.state() {
                    account::SignInState::Code(code) if !shown => {
                        shown = true;
                        if as_json {
                            json(serde_json::json!({
                                "link": code.verification_uri,
                                "code": code.user_code,
                            }));
                        } else {
                            eprintln!(
                                "To sign {} in again, open {} in a browser and enter the code {}",
                                a.name, code.verification_uri, code.user_code
                            );
                        }
                    }
                    account::SignInState::Done(result) => break result?,
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            };
            if as_json {
                json(serde_json::json!({ "signed_in": signed_in.uuid }));
            } else {
                println!("Signed in as {} again.", signed_in.name);
            }
        }
        AccountCmd::SignIn { target: None } => {
            // Through `SignIn` like the targeted path: it reloads the accounts
            // under the account lock when the browser approves, so accounts
            // signed in/out or selected meanwhile (GUI, another CLI) survive.
            // Adding to the copy loaded at entry here would save it stale.
            let sign_in = account::SignIn::start();
            let mut shown = false;
            let signed_in = loop {
                match sign_in.state() {
                    account::SignInState::Code(code) if !shown => {
                        shown = true;
                        eprintln!(
                            "To sign in, open {} in a browser and enter the code {}",
                            code.verification_uri, code.user_code
                        );
                    }
                    account::SignInState::Done(result) => break result?,
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            };
            println!("Signed in as {}.", signed_in.name);
            if let Some(said) = account::no_keychain() {
                eprintln!("{said}");
            }
        }
        AccountCmd::SignOut { who } => match accounts.find(&who).cloned() {
            Some(a) => {
                let uuid = a.uuid.clone();
                Accounts::transact(account::store(), |acc| {
                    acc.remove_inner(account::store(), &uuid)
                })?;
                println!("Signed out {}.", a.name);
            }
            None => {
                let removed = std::cell::RefCell::new(None);
                Accounts::transact(account::store(), |acc| {
                    *removed.borrow_mut() = Some(acc.remove_offline(&who)?);
                    Ok(())
                })?;
                println!(
                    "Removed offline account {}.",
                    removed.into_inner().unwrap().name
                );
            }
        },
        AccountCmd::AddOffline { name } => {
            let added = std::cell::RefCell::new(None);
            Accounts::transact(account::store(), |acc| {
                *added.borrow_mut() = Some(acc.add_offline(&name)?);
                Ok(())
            })?;
            let a = added.into_inner().unwrap();
            if as_json {
                json(serde_json::json!({ "name": a.name, "uuid": a.uuid() }));
            } else {
                println!(
                    "Added offline account {} ({}). The game plays as it.",
                    a.name,
                    a.uuid()
                );
            }
        }
        AccountCmd::Remove { who } => {
            let removed = std::cell::RefCell::new(None);
            Accounts::transact(account::store(), |acc| {
                *removed.borrow_mut() = Some(acc.remove_offline(&who)?);
                Ok(())
            })?;
            println!(
                "Removed offline account {}.",
                removed.into_inner().unwrap().name
            );
        }
        AccountCmd::Select { who } => {
            let picked = std::cell::RefCell::new(None);
            Accounts::transact(account::store(), |acc| {
                *picked.borrow_mut() = Some(acc.select(&who)?);
                Ok(())
            })?;
            println!("The game plays as {}.", picked.into_inner().unwrap().name());
        }
    }
    Ok(())
}
