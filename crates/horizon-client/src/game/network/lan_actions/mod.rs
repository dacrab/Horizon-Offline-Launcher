//! What guests do in a hosted world. The host's gameplay code is written for
//! the one local player, so a guest's action runs through it with the guest's
//! state swapped in for the duration of the call (position, inventory, game
//! mode, experience, mining and item use): digging, placing, using items and
//! blocks, attacking and the commands all behave exactly as they do for the
//! host, and every world change they cause reaches all players through the
//! block log, the level events and the entity tracker.
use super::{
    Dim, Game, GuestUse, Hit, InteractTarget, Mining, Screen,
    building_players::{BuildingPlayer, BuildingPlayers, HubBodies, shared},
    lan::LanHost,
    lan_crafting::MenuRemoval,
    level_sounds::LevelSound,
    respawn_anchor::RespawnConfig,
};
use horizon_client::{
    containers::BlockEntity,
    entities::Experience,
    first_person::{Hand, SwingAnimation},
    items::ItemStack,
    lan::{
        guest::SPECTATOR,
        hub::TickCtx,
        menu::{Rules, Slots},
    },
    motion::{MotionEvent, MotionWorld, PlayerMotion},
    pose::Dimensions,
};
use horizon_core::{
    geometry::{Aabb, Vec3},
    random::RandomSource,
};
use horizon_protocol::{
    packets::play::{self, Clientbound as C, Serverbound as S},
    text::literal,
};
use horizon_world::entity_move::EntityMoveWorld;
use mod_api::{ActionRefused, GameMode, SoundSource};
use winit::keyboard::KeyCode;

include!(concat!(env!("OUT_DIR"), "/lan_action_modules.rs"));
include!("shared.rs");
pub(in crate::game) use pickups::ArrowColumns;

#[cfg(test)]
thread_local! {
    /// The guest turns this thread entered (`enter_guest_at`), for a test that counts a loop's swaps.
    pub(in crate::game) static LOCAL_SWAPS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
pub(super) use interaction::Gone;

/// Vanilla's `ExtraCodecs.intRange(1, 99)`: the count `ItemStack.CODEC` carries, so the bound the
/// packet's codec enforces.
const CREATIVE_COUNT_LIMIT: u32 = 99;

/// The count that codec accepts: vanilla's `1..=99`, raised by a stack size a native mod put above
/// 99.
fn creative_stack_limit(stack_max: u32) -> u32 {
    stack_max.max(CREATIVE_COUNT_LIMIT)
}

/// What a dead player's packet gets from `lan_guest_packet`, per handler in
/// `ServerGamePacketListenerImpl` (26.3): `hasClientLoaded` is false while
/// `waitingForRespawn`, so the handlers behind it drop the packet; every other
/// handler runs as for a living player; a container click is answered with
/// the menu sent again and no click made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeadGuestPacket {
    /// The packet's handler runs as for a living player.
    Run,
    /// The handler is behind `hasClientLoaded`: the packet is dropped.
    Drop,
    /// `handleContainerClick`'s dead branch: resend the menu, make no click.
    ResendMenu,
}

fn dead_guest_packet(packet: &S) -> DeadGuestPacket {
    match packet {
        S::ContainerClick(_) => DeadGuestPacket::ResendMenu,
        // Behind hasClientLoaded: handleMovePlayer (the hub moves players
        // itself and never queues these), handlePlayerAction, handleUseItemOn,
        // handleUseItem, handleAttack, handleInteract, handlePlayerCommand,
        // handleMoveVehicle and handleSpectatorAction. CustomPayload's passage
        // channel is answered before this table; Horizon's own channels have
        // no vanilla handler and keep the old gate.
        S::MovePlayerPos(_)
        | S::MovePlayerPosRot(_)
        | S::MovePlayerRot(_)
        | S::MovePlayerStatus(_)
        | S::PlayerInput(_)
        | S::PlayerAction(_)
        | S::UseItemOn(_)
        | S::UseItem(_)
        | S::Attack(_)
        | S::Interact(_)
        | S::PlayerCommand(_)
        | S::MoveVehicle(_)
        | S::SpectatorAction(_)
        | S::CustomPayload(_) => DeadGuestPacket::Drop,
        _ => DeadGuestPacket::Run,
    }
}

