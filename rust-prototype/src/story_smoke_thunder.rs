//! The story smoke's third half (0.13.0 T-1): from MISTY's CASCADEBADGE in Cerulean City to LT. SURGE's THUNDERBADGE with TM34. It
//! starts from the state the second half leaves (story-state-04.json beside the second half's result, the CASCADEBADGE beat's number
//! in that run: `FR3D_STORY_FROM=<that file>` with `FR3D_STORY_AFTER=MISTY's CASCADEBADGE`), or from a state made by the same rule;
//! with neither, the whole story is played (story_smoke.rs). `FR3D_STORY_HALF=second` ends a run at the CASCADEBADGE.
//!
//! Each beat is known from what the game shows: the map the player stands on, the BAG, the team's moves, a person who is gone, a
//! trainer beaten, a line the game said. Never from a variable, and nothing is set or placed by hand. The acts are the first half's
//! (walk, talk, spar, heal, train by the one rule of G-2) and four of this stretch's own: `Meet` (a person who has walked to
//! where they stand now), `Read` (a machine or sign, from the side FireRed has it read from), `Cans` (the Gym's switches, read
//! can by can from what the lines say) and `Teach` (CUT from the HM, by START, BAG and the TM CASE).
//!
//! A stop is a finding, with its cause: story_smoke.rs's stop line names the beat, the map and cell, the act in hand, what the field
//! waits for, the script that is running (its label), the trainers on the map and how many are beaten, and the last line said.
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, knows_move};

/// LT. SURGE's highest Pokémon (RAICHU, 24): the level the lead trains to before the gym (G-2).
const SURGE: &str = "TRAINER_LEADER_LT_SURGE";
/// The rival's team on the S.S. ANNE (his starter is the one the player's is strong against; all three teams end at 20).
const RIVAL: &str = "TRAINER_RIVAL_SS_ANNE_CHARMANDER";

/// The rival who waits north of Cerulean City before the Nugget Bridge (a script trigger, not a trainer who sees the player, so the
/// way's trainers do not show him: the first run of this half lost to him again and again). The lead trains to his team's top.
const CERULEAN_RIVAL: &str = "TRAINER_RIVAL_CERULEAN_CHARMANDER";

/// Every trainer of the map (there are `n` of them) is beaten.
fn all_beaten(w: &Seen, map: &str, n: usize) -> bool {
    let trainers = w.field.stands_on(map, &w.session.state);
    trainers.len() == n && trainers.iter().all(|t| w.session.state.events.flag_get(0x500 + t.trainer))
}

/// A line the game said has these words in it (lower case).
fn said(w: &Seen, words: &str) -> bool {
    w.said.iter().any(|l| l.contains(words))
}

/// Vermilion's Cut tree is not there (the player cut it; FireRed puts it back when the map is entered again).
fn tree_gone(w: &Seen) -> bool {
    w.s.game.map == "vermilion" && w.field.actors.map == "vermilion" && w.field.actors.actors.iter().any(|a| a.object.script.ends_with("CutTree") && !a.present)
}

pub(super) const BEATS: &[Beat] = &[
    // Trained on Route 4: the rival stands on the way to Route 24. North over Cerulean's bridge (the rival waits at its foot, the Nugget Bridge's trainers and the Rocket on it), to Route 25.
    // 0.18.2: the rival has a beat of his own, known from FireRed's own variable (CeruleanCity/scripts.inc 56: VAR_MAP_SCENE_CERULEAN_CITY_RIVAL is 1 once
    // he is fought and gone), not from the bridge: the lead trains to his team's top, then the walk north to Route 24 meets him at the bridge's foot.
    Beat {
        name: "The rival at the Nugget Bridge's end",
        reached: |w| w.session.state.events.var_get(0x4052) == Ok(1),
        acts: &[Act::Buy("cerulean_mart"), Act::Heal("cerulean_center"), Act::Train("route4", Goal::Leader(CERULEAN_RIVAL), "cerulean_center"), Act::Heal("cerulean_center"), Act::Go("route24", None)],
    },
    Beat { name: "North over the bridge to Route 25", reached: |w| w.s.game.map == "route25", acts: &[Act::Go("route25", None)] },
    Beat { name: "BILL's sea cottage", reached: |w| w.s.game.map == "route25_sea_cottage", acts: &[Act::Go("route25_sea_cottage", None)] },
    // BILL the Pokémon asks for help (YES) and walks into the machine.
    Beat {
        name: "BILL asks for help and steps into the machine",
        reached: |w| said(w, "help me out"),
        acts: &[Act::Meet("route25_sea_cottage", "Bill")],
    },
    // The player reads BILL's computer, from the side FireRed has it read from: the cell separator runs and BILL steps out as himself.
    Beat {
        name: "The cell separator runs",
        reached: |w| said(w, "cell separator"),
        acts: &[Act::Read("route25_sea_cottage", "Computer")],
    },
    Beat {
        name: "BILL's S.S. TICKET",
        reached: |w| has_item(w.session, "ITEM_SS_TICKET"),
        acts: &[Act::Meet("route25_sea_cottage", "Bill")],
    },
    // 0.16.0 (LEFT-OUT row 56): BILL gives the LINKING CORD the next time he is talked to (the ticket first, the cord on the second word).
    Beat { name: "BILL's LINKING CORD", reached: |w| has_item(w.session, "ITEM_LINKING_CORD"), acts: &[Act::Meet("route25_sea_cottage", "Bill")] },
    // Back through Cerulean: the way south is through the robbed house's wall, and the Rocket stands behind it.
    Beat {
        name: "The Rocket behind the robbed house and TM28",
        reached: |w| has_item(w.session, "ITEM_TM28"),
        acts: &[Act::Talk("cerulean", "Grunt")],
    },
    Beat { name: "Route 5", reached: |w| w.s.game.map == "route5", acts: &[Act::Buy("cerulean_mart"), Act::Heal("cerulean_center"), Act::Go("route5", None)] },
    Beat { name: "Down the Underground Path", reached: |w| w.s.game.map == "underground_path_tunnel", acts: &[Act::Go("underground_path_tunnel", None)] },
    // The way to Vermilion City is read from here, which also makes Vermilion's Center the one a weak lead goes to.
    Beat {
        name: "Out of the Underground Path onto Route 6",
        reached: |w| w.s.game.map == "route6",
        acts: &[Act::Train("route6", Goal::Way("vermilion"), "vermilion_center"), Act::Go("route6", None)],
    },
    Beat { name: "Route 6's six trainers", reached: |w| w.s.game.map == "route6" && all_beaten(w, "route6", 6), acts: &[Act::Spar] },
    Beat { name: "Vermilion City", reached: |w| w.s.game.map == "vermilion", acts: &[Act::Go("vermilion", None)] },
    // The sailor at the pier asks for the ticket (the trigger is on the way to the ship) and the ticket is shown.
    Beat {
        name: "The ticket checked at the pier",
        reached: |w| said(w, "flashed the s.s. ticket"),
        acts: &[Act::Buy("vermilion_mart"), Act::Heal("vermilion_center"), Act::Train("route6", Goal::Leader(RIVAL), "vermilion_center"), Act::Heal("vermilion_center"), Act::Go("ssanne_exterior", None)],
    },
    // The ship's trainers that see the player are fought on the way; the rival waits in the corridor before the captain's door.
    Beat {
        name: "The ship's trainers and the rival",
        reached: |w| super::story_smoke::won(w.session, "TRAINER_RIVAL_SS_ANNE_CHARMANDER"),
        acts: &[Act::Go("ssanne_captains_office", None)],
    },
    Beat {
        name: "The captain's HM01",
        reached: |w| has_item(w.session, "ITEM_HM01"),
        acts: &[Act::Go("ssanne_captains_office", None), Act::Talk("ssanne_captains_office", "Captain")],
    },
    // Out of the ship the ship leaves; an old man in the city says it has.
    Beat {
        name: "The ship has left",
        reached: |w| said(w, "anne has departed"),
        acts: &[Act::Go("vermilion", None), Act::Talk("vermilion", "OldMan1")],
    },
    Beat { name: "CUT taught", reached: |w| knows_move(w.session, "MOVE_CUT"), acts: &[Act::Teach] },
    Beat { name: "The Cut tree cut", reached: tree_gone, acts: &[Act::Talk("vermilion", "CutTree")] },
    Beat {
        name: "Into Vermilion's Gym",
        reached: |w| w.s.game.map == "vermilion_gym",
        acts: &[Act::Buy("vermilion_mart"), Act::Heal("vermilion_center"), Act::Train("route6", Goal::Leader(SURGE), "vermilion_center"), Act::Heal("vermilion_center"), Act::Go("vermilion_gym", None)],
    },
    // The two switches under the trash cans, found as a player finds them (the lines the cans say), the beams gone.
    Beat { name: "The Gym's two switches found", reached: |w| said(w, "second electric lock opened"), acts: &[Act::Cans] },
    Beat { name: "The Gym's three trainers beaten", reached: |w| all_beaten(w, "vermilion_gym", 3), acts: &[Act::Spar] },
    Beat {
        name: "LT. SURGE's THUNDERBADGE and TM34",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 2) && has_item(w.session, "ITEM_TM34"),
        acts: &[Act::Talk("vermilion_gym", "LtSurge")],
    },
];

#[cfg(test)]
mod tests {
    use super::super::{persistence, story_smoke_cascade};
    use super::*;
    use crate::story_smoke::leader_level;

    /// The levels this half trains to come from the game's own trainer data (FireRed's trainer_parties.h: LT. SURGE's RAICHU is 24, the
    /// rival's starter on the ship 20), and the second half ends on the beat this one starts after, with the state number the proof's
    /// script reads (the fourth beat of the second half's own run).
    #[test]
    fn the_third_half_starts_where_the_second_ends_and_trains_by_the_game_s_own_data() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pewter");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        assert_eq!(leader_level(&session, SURGE), Some(24));
        assert_eq!(leader_level(&session, RIVAL), Some(20));
        assert!(leader_level(&session, CERULEAN_RIVAL).is_some_and(|l| l >= 18));
        let second = story_smoke_cascade::BEATS;
        assert_eq!(second.last().map(|b| b.name), Some("MISTY's CASCADEBADGE"));
        assert_eq!(second.len(), 4, "the proof reads story-state-04.json");
        let mut names: Vec<&str> = BEATS.iter().map(|b| b.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), BEATS.len(), "a beat's name is the key FR3D_STORY_AFTER finds it by");
    }
}
