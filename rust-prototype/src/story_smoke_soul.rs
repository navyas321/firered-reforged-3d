//! The story smoke's fifth half (0.17.0, story stretch 5): from the POKe FLUTE and the two SNORLAX to KOGA's SOULBADGE, and then the
//! Safari Zone's story items. It starts from the state the fourth half leaves (`FR3D_STORY_FROM=<the state>` with `FR3D_STORY_AFTER=Route
//! 16's SNORLAX woken and beaten`), like every half, and plays as the others do: each beat is known from what the game shows (the map the
//! player stands on, the BAG, a person who is gone, a trainer beaten, a line the game said), never from a variable, and nothing is set or
//! placed by hand.
//!
//! The way is FireRed's first road to Fuchsia, the one the FLUTE opens on Route 12: south past the first SNORLAX, Routes 13 and 14 and
//! Route 15 (every trainer who sees the player is fought on the way), Fuchsia City, its Center, and KOGA's gym with its six trainers (the
//! maze of walls the player cannot see is the map's own). The Cycling Road (Routes 16 to 18) is the other road, and its rules are another
//! piece's. The Safari Zone's story items come after the SOULBADGE, so that the badge never waits for the Safari game: the GOLD TEETH in the
//! West area, the Secret House's HM03 (SURF) and the warden's HM04 (STRENGTH). The lead trains to the level of what it meets by the one rule of
//! G-2, and heals at a Center as a player does.
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy};

/// KOGA's highest Pokemon (43): the level the lead trains to before the gym (G-2).
const KOGA: &str = "TRAINER_LEADER_KOGA";

/// Every trainer of the map (and there is one at least) is beaten.
fn all_beaten(w: &Seen, map: &str) -> bool {
    let trainers = w.field.stands_on(map, &w.session.state);
    !trainers.is_empty() && trainers.iter().all(|t| w.session.state.events.flag_get(0x500 + t.trainer))
}

/// A beat that is a way into a map, walked after the lead is healed and trained: the Center, the grass, the leader or the way.
macro_rules! into {
    ($name:expr, $map:expr) => {
        Beat { name: $name, reached: |w| w.s.game.map == $map, acts: &[Act::Go($map, None)] }
    };
}

pub(super) const BEATS: &[Beat] = &[
    // ---- Routes 12 to 15 and Fuchsia City.
    Beat {
        name: "Route 13",
        reached: |w| w.s.game.map == "route13",
        acts: &[Act::Buy("lavender_mart"), Act::Heal("lavender_center"), Act::Train("route12", Goal::Way("route13"), "lavender_center"), Act::Heal("lavender_center"), Act::Go("route13", None)],
    },
    Beat {
        name: "Route 14",
        reached: |w| w.s.game.map == "route14",
        acts: &[Act::Train("route13", Goal::Way("route14"), "lavender_center"), Act::Heal("lavender_center"), Act::Go("route14", None)],
    },
    Beat {
        name: "Route 15",
        reached: |w| w.s.game.map == "route15",
        acts: &[Act::Train("route14", Goal::Way("route15"), "lavender_center"), Act::Heal("lavender_center"), Act::Go("route15", None)],
    },
    Beat {
        name: "Fuchsia City",
        reached: |w| w.s.game.map == "fuchsia",
        acts: &[Act::Train("route15", Goal::Way("fuchsia"), "lavender_center"), Act::Heal("lavender_center"), Act::Go("fuchsia", None)],
    },
    Beat { name: "Healed at Fuchsia's Center", reached: |w| w.s.game.map == "fuchsia_center" && healthy(w.session), acts: &[Act::Go("fuchsia_center", None), Act::Heal("fuchsia_center")] },
    // ---- KOGA: the gym's six trainers in a maze of walls that cannot be seen, the SOULBADGE and TM06.
    Beat {
        name: "Into Fuchsia's Gym",
        reached: |w| w.s.game.map == "fuchsia_gym",
        acts: &[Act::Go("fuchsia", None), Act::Heal("fuchsia_center"), Act::Train("route15", Goal::Leader(KOGA), "fuchsia_center"), Act::Heal("fuchsia_center"), Act::Go("fuchsia_gym", None)],
    },
    Beat { name: "The Fuchsia Gym's six trainers beaten", reached: |w| all_beaten(w, "fuchsia_gym"), acts: &[Act::Spar] },
    Beat {
        name: "KOGA's SOULBADGE and TM06",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 4) && has_item(w.session, "ITEM_TM06"),
        acts: &[Act::Talk("fuchsia_gym", "Koga")],
    },
    into!("Out of the gym into Fuchsia City", "fuchsia"),
    // ---- The Safari Zone's story items (the Safari game itself is another piece's): the entrance's counter asks 500 and gives the balls
    // and the steps (the smoke answers YES), the West area holds the GOLD TEETH on the ground and the door of the Secret House (HM03).
    // The warden, his teeth in the BAG, gives HM04 when the player walks out and speaks to him.
    Beat {
        name: "Into the Safari Zone",
        reached: |w| w.s.game.map == "safari_zone_center",
        acts: &[Act::Answer(true), Act::Go("safari_zone_entrance", None), Act::Go("safari_zone_center", None)],
    },
    Beat { name: "The Safari Zone's West area", reached: |w| w.s.game.map == "safari_zone_west", acts: &[Act::Go("safari_zone_west", None)] },
    Beat { name: "The GOLD TEETH on the ground", reached: |w| has_item(w.session, "ITEM_GOLD_TEETH"), acts: &[Act::Go("safari_zone_west", None), Act::Take("ItemGoldTeeth")] },
    Beat { name: "The Secret House's HM03 (SURF)", reached: |w| has_item(w.session, "ITEM_HM03"), acts: &[Act::Go("safari_secret_house", None), Act::Talk("safari_secret_house", "Attendant")] },
    Beat {
        name: "The warden's HM04 (STRENGTH) for the GOLD TEETH",
        reached: |w| has_item(w.session, "ITEM_HM04") && !has_item(w.session, "ITEM_GOLD_TEETH"),
        acts: &[Act::Go("fuchsia", None), Act::Go("safari_wardens_house", None), Act::Talk("safari_wardens_house", "Warden")],
    },
];
