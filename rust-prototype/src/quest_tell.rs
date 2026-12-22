//! The game's side of telling the quest log an event (slice 6c, part 2): the gates the story puts on an event (`quest_log_events::is_told`) and the hook that records it
//! where the player stands. The places that tell: a shop's door (`shop_closed`); the battle's end and an item's use follow the same `tell`.
use super::persistence::Session;
use firered_native_prototype::quest_log_events::{is_told, Progress};
use firered_native_prototype::quest_log_mapsec;
use firered_native_prototype::shops::Shop;
use fr3d_app_base::Simulation;

/// FLAG_SYS_GAME_CLEAR and FLAG_SYS_CAN_LINK_WITH_RS (SYS_FLAGS 0x800 + 0x2C and + 0x44).
const FLAG_GAME_CLEAR: u16 = 0x82C;
const FLAG_CAN_LINK_WITH_RS: u16 = 0x844;

/// How far the story has gone, as the gates read it.
pub(super) fn progress(session: &Session) -> Progress {
    Progress { game_clear: session.state.events.flag_get(FLAG_GAME_CLEAR), can_link_with_rs: session.state.events.flag_get(FLAG_CAN_LINK_WITH_RS) }
}

/// The byte of the map section the player stands in (the table's own; 0xFF when the map has none).
pub(super) fn map_sec(s: &Simulation) -> u8 {
    quest_log_mapsec::id_of(&s.world.map(&s.game.map).region_section).unwrap_or(0xFF)
}

/// SetQuestLogEvent: the event is told if the story's gates let it through, and recorded in the scene it begins or joins. Returns whether it was recorded.
pub(super) fn tell(session: &mut Session, s: &Simulation, id: u16, payload: &[u16], story_trainer: bool, wild_species: Option<u16>) -> bool {
    if session.recap.active() || !is_told(id, progress(session), story_trainer, wild_species) {
        return false;
    }
    let observed = super::quest_observed(s);
    let Session { quest, state, .. } = session;
    quest.tell(&mut state.quest_log, id, payload, &observed)
}

/// A mart's door closes: what the visit bought and sold is told, in that order.
pub(super) fn shop_closed(session: &mut Session, s: &Simulation, shop: &Shop) {
    for (id, payload) in shop.quest_events(map_sec(s)) {
        tell(session, s, id, &payload, false, None);
    }
}
