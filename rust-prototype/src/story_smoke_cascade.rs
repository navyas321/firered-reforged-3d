//! The story smoke's second half (0.12.0 G-1): from Cerulean City to MISTY's CASCADEBADGE. It starts from the state the
//! first half leaves when it reaches Cerulean City (story-state-NN.json beside its result, NN the beat's number: the Cerulean City one), so the two halves run
//! apart: `FR3D_STORY_FROM=<that file>` plays only these beats, `FR3D_STORY_HALF=first` plays only the first half, and
//! with neither the whole story is played (story_smoke.rs). The beats are known from what the game shows (the BAG, the
//! flags, the map and the team), never from a flag the smoke writes; the acts are the first half's, each general.
use super::story_smoke::{Act, Beat, Goal, has_item, healthy, lead_level, leader_level};

/// Misty's highest Pokémon, from the game's own trainer data: the level the lead trains to before the gym (G-2).
const MISTY: &str = "TRAINER_LEADER_MISTY";

pub(super) const BEATS: &[Beat] = &[
    // A player heals, and trains in Route 4's grass east of Mt. Moon (Route 5 lies behind a Cut tree, and no trainer that the lead cannot beat sees it there), until the lead is as strong as the
    // leader's best Pokémon, then heals again.
    Beat {
        name: "Trained and healed, ready for Misty",
        reached: |w| leader_level(w.session, MISTY).is_some_and(|l| lead_level(w.session) >= l) && healthy(w.session),
        acts: &[Act::Buy("cerulean_mart"), Act::Heal("cerulean_center"), Act::Train("route4", Goal::Leader(MISTY), "cerulean_center"), Act::Heal("cerulean_center")],
    },
    Beat { name: "Into Cerulean's Gym", reached: |w| w.s.game.map == "cerulean_gym", acts: &[Act::Go("cerulean_gym", None)] },
    // The gym's two trainers see the player on the way up; any not yet fought are walked up to.
    Beat {
        name: "The Gym's two trainers beaten",
        reached: |w| {
            let trainers = w.field.stands_on("cerulean_gym", &w.session.state);
            trainers.len() == 2 && trainers.iter().all(|t| w.session.state.events.flag_get(0x500 + t.trainer))
        },
        acts: &[Act::Spar],
    },
    Beat {
        name: "MISTY's CASCADEBADGE",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 1) && (has_item(w.session, "ITEM_TM03") || has_item(w.session, "ITEM_TM03_WATER_PULSE")),
        acts: &[Act::Talk("cerulean_gym", "Misty")],
    },
];
