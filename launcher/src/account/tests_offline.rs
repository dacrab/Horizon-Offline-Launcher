//! Offline accounts: validation, selection, and playing with no network and no owner.
use super::tests::{notch, offline, secrets, signed_in, UUID};
use super::*;

#[test]
fn offline_accounts_validate_select_and_remove() {
    // Vanilla's vectors (horizon-protocol crypto): MD5("OfflinePlayer:" + name), version 3.
    assert_eq!(
        offline_uuid_hex("Notch"),
        "b50ad385829d3141a2167e7d7539ba7f"
    );
    assert_eq!(
        OfflineAccount::new("Notch").uuid(),
        "b50ad385829d3141a2167e7d7539ba7f"
    );
    for name in ["", " padded", "padded ", "ThisNameIsTooLong17", "été"] {
        assert!(!valid_offline_name(name), "{name:?}");
    }
    for name in ["A", "Builder_1", "xX-._xX", "Player One"] {
        assert!(valid_offline_name(name), "{name:?}");
    }

    let store = MemoryStore::default();
    let mut accounts = signed_in(&store, &secrets("mc-token", true));
    // A signed-in account's name is not an offline name, and a name is kept once.
    assert!(accounts
        .add_offline("notch")
        .unwrap_err()
        .contains("Microsoft"));
    let added = accounts.add_offline("Builder_1").unwrap();
    assert_eq!(added.uuid(), offline_uuid_hex("Builder_1"));
    // The new offline account plays; the Microsoft selection is remembered.
    assert_eq!(accounts.player(), Some(Who::Offline(added.clone())));
    assert_eq!(accounts.selected.as_deref(), Some(UUID));
    assert!(accounts
        .add_offline("builder_1")
        .unwrap_err()
        .contains("already"));
    assert!(accounts
        .add_offline("ThisNameIsTooLong17")
        .unwrap_err()
        .contains("16 characters"));

    // Selecting the Microsoft account by name plays as it again; the offline selection goes.
    assert_eq!(accounts.select("NOTCH"), Ok(Who::Microsoft(notch())));
    assert!(accounts.offline_selected.is_none());
    // Selecting by offline UUID (dashed or not) plays offline.
    let dashed = "b50ad385-829d-3141-a216-7e7d7539ba7f";
    let _ = accounts.add_offline("Notch2");
    assert_eq!(
        accounts.select(&offline_uuid_hex("Notch2")),
        Ok(Who::Offline(OfflineAccount::new("Notch2")))
    );
    assert_eq!(accounts.find_offline(dashed).map(|a| a.name.as_str()), None);
    assert!(accounts.select("Nobody").is_err());

    // Removing the account that plays leaves the Microsoft one playing; an owning account is
    // still an owner, an offline account alone never is.
    accounts.remove_offline("notch2").unwrap();
    assert_eq!(accounts.player(), Some(Who::Microsoft(notch())));
    assert!(accounts.has_owner(&store));
    assert!(accounts.remove_offline("Notch2").is_err());
    // An offline account alone owns nothing: only a prepared game, played with its name.
    let mut alone = Accounts::default();
    alone.add_offline("Solo").unwrap();
    assert!(!alone.has_owner(&store));
    assert!(alone.selected_offline().is_some());
}

#[test]
fn offline_skin_and_cape_come_from_the_data_folder() {
    let dir = std::env::temp_dir().join(format!("horizon-offline-assets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(offline_assets_env(&dir).is_empty());
    std::fs::write(dir.join("offline-skin.png"), b"png").unwrap();
    std::fs::write(dir.join("offline-skin.txt"), "slim\n").unwrap();
    assert_eq!(
        offline_assets_env(&dir),
        [
            (
                "HORIZON_OFFLINE_SKIN",
                dir.join("offline-skin.png").to_string_lossy().into_owned()
            ),
            ("HORIZON_OFFLINE_SKIN_MODEL", "slim".to_owned()),
        ]
    );
    std::fs::write(dir.join("offline-cape.png"), b"png").unwrap();
    assert_eq!(
        offline_assets_env(&dir).last(),
        Some(&(
            "HORIZON_OFFLINE_CAPE",
            dir.join("offline-cape.png").to_string_lossy().into_owned()
        ))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_offline_selection_plays_with_no_network_and_no_owner() {
    let store = MemoryStore::default();
    let mut accounts = Accounts::default();
    accounts.add_offline("Builder_1").unwrap();
    // Nothing listens: the Microsoft chain would fail, the offline pass never asks.
    let pass = launch_for_game(&offline(), None, &store, &mut accounts).unwrap();
    assert!(pass.session.is_none() && pass.owner.is_none());
    assert_eq!(pass.offline_player.as_deref(), Some("Builder_1"));
    assert!(pass.offline.as_deref().unwrap().contains("offline account"));
    // One launch as the offline account, while another account is selected to play.
    let mut other = signed_in(&store, &secrets("mc-token", true));
    other.add_offline("Builder_1").unwrap();
    other.select(UUID).unwrap();
    other.offline_selected = None;
    let pass = launch_as(&offline(), None, &store, &mut other, "Builder_1").unwrap();
    assert_eq!(pass.offline_player.as_deref(), Some("Builder_1"));
    // The saved selection did not move.
    assert!(other.offline_selected.is_none());
    assert_eq!(other.selected.as_deref(), Some(UUID));
    // An unknown name is still refused, as a Microsoft name that doesn't own is.
    assert!(launch_as(&offline(), None, &store, &mut other, "Nobody").is_err());
}
