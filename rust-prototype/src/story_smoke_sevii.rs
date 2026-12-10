//! The story smoke's ninth piece (0.18.0 play test, route legs S01 to S03 of design/PLAYTEST-0.18.0.md): the Sevii Islands' first visit, between
//! BLAINE's VOLCANOBADGE and GIOVANNI. It starts from the state the seventh half leaves (`FR3D_STORY_FROM=<the state>` with
//! `FR3D_STORY_AFTER=BILL's offer on Cinnabar Island: the ferry is not sailing yet`) and plays as every half does: keys only, each beat known from
//! what the game shows (the map the player stands on, the BAG, a trainer beaten, a line said), never from a variable and nothing set by hand. The
//! two witnesses that are a flag, as ARTICUNO's is, are named where they stand: MOLTRES's (a wild battle leaves nothing else to see).
//!
//! The way is FireRed's (pokefirered data/maps/OneIsland_*, TwoIsland_*, ThreeIsland_*, MtEmber_*, data/scripts/seagallop.inc): the ferry from Vermilion
//! City to One Island, CELIO and BILL in the Pokemon Center (the METEORITE and the TRI-PASS), the ferry to Two Island and the METEORITE to the
//! Joyful Game Corner's owner; the ferry to Three Island, the bikers and the Berry Forest's HYPNO, LOSTELLE brought home to Two Island (the MOON
//! STONE); then Kindle Road to Mt. Ember's MOLTRES, the Ember Spa's HM06, and BILL's way back to Cinnabar Island from One Island's Center.
//!
//! Beats named here are walked by the legs S01 (to the METEORITE on Two Island), S02 (to LOSTELLE at home) and S03 (back on Cinnabar Island). Not yet
//! played: this half is written from the scripts, as the Marsh, Volcano and League halves were, and the play test is what first walks it; a beat
//! that cannot be reached is a bug record, not a reason to change the beat.
use super::story_smoke::{Act, Beat, Seen, all_beaten_on, has_item};

/// A beat that is a way into a map, walked on foot.
macro_rules! into {
    ($name:expr, $map:expr) => {
        Beat { name: $name, reached: |w| w.s.game.map == $map, acts: &[Act::Go($map, None)] }
    };
}

/// FLAG_FOUGHT_MOLTRES (constants/flags.h): MOLTRES's battle leaves no trainer and no line; its own flag is the witness.
const FLAG_FOUGHT_MOLTRES: u16 = 0x2BD;
/// VAR_MAP_SCENE_CINNABAR_ISLAND (vars.h 165): 3 when BILL's scene in One Island's Center sails RED to Cinnabar, 4 once Cinnabar's return scene ran.
const VAR_MAP_SCENE_CINNABAR_ISLAND: u16 = 0x4071;
/// VAR_MAP_SCENE_THREE_ISLAND (vars.h 175): ThreeIsland scripts.inc 260 sets it to 4 once the bikers are beaten and gone.
const VAR_MAP_SCENE_THREE_ISLAND: u16 = 0x407B;
/// A line the game (or a battle) said, lower case, a line break a space.
fn said(w: &Seen, words: &str) -> bool {
    w.said.iter().any(|l| l.contains(words))
}

pub(super) const BEATS: &[Beat] = &[
    // ---- S01: the ferry from Vermilion City, One Island's Pokemon Center (BILL's METEORITE and CELIO's TRI-PASS), the METEORITE to Two Island.
    Beat {
        name: "The ferry from Vermilion City to One Island",
        reached: |w| w.s.game.map == "one_island_harbor" || w.s.game.map == "one_island",
        acts: &[Act::Go("vermilion", None), Act::Ferry("vermilion", "FerrySailor", "One Island")],
    },
    Beat {
        name: "One Island's Pokemon Center: the METEORITE and the TRI-PASS",
        reached: |w| has_item(w.session, "ITEM_METEORITE") && has_item(w.session, "ITEM_TRI_PASS"),
        acts: &[Act::Go("one_island_center", None), Act::Talk("one_island_center", "Celio")],
    },
    Beat { name: "Healed at One Island's Center", reached: |w| super::story_smoke::healthy(w.session) && w.s.game.map == "one_island_center", acts: &[Act::Heal("one_island_center")] },
    Beat {
        name: "The ferry from One Island to Two Island",
        reached: |w| w.s.game.map == "two_island_harbor" || w.s.game.map == "two_island",
        acts: &[Act::Go("one_island_harbor", None), Act::Ferry("one_island_harbor", "Sailor", "Two Island")],
    },
    Beat {
        name: "The METEORITE handed to the Joyful Game Corner's owner",
        reached: |w| !has_item(w.session, "ITEM_METEORITE") && said(w, "from bill"),
        acts: &[Act::Go("two_island_game_corner", None), Act::Talk("two_island_game_corner", "LostellesDaddy")],
    },
    // ---- S02: LOSTELLE, lost in the Berry Forest on Three Island (the bikers on the way, the HYPNO in the forest), brought home.
    Beat {
        name: "The ferry from Two Island to Three Island",
        reached: |w| w.s.game.map == "three_island_harbor" || w.s.game.map == "three_island",
        acts: &[Act::Go("two_island_harbor", None), Act::Ferry("two_island_harbor", "Sailor", "Three Island")],
    },
    Beat { name: "Three Island's bikers fought", // ThreeIsland scripts.inc 260: VAR_MAP_SCENE_THREE_ISLAND (0x407B) is set to 4 once the bikers are beaten and gone.
    reached: |w| w.session.state.events.var_get(VAR_MAP_SCENE_THREE_ISLAND) == Ok(4), acts: &[Act::Go("three_island", None), Act::Spar] },
    into!("Into the Berry Forest", "berry_forest"),
    Beat { name: "LOSTELLE met in the Berry Forest, her HYPNO fought", reached: |w| said(w, "hypno"), acts: &[Act::Talk("berry_forest", "Lostelle")] },
    Beat {
        name: "The MOON STONE from the Joyful Game Corner's owner",
        reached: |w| has_item(w.session, "ITEM_MOON_STONE"),
        acts: &[Act::Go("two_island_game_corner", None), Act::Talk("two_island_game_corner", "LostellesDaddy")],
    },
    // ---- S03: Kindle Road and Mt. Ember (MOLTRES), the Ember Spa's HM06, BILL's way back to Cinnabar Island.
    Beat {
        name: "The ferry from Two Island to One Island again",
        reached: |w| w.s.game.map == "one_island_harbor" || w.s.game.map == "one_island",
        acts: &[Act::Go("two_island_harbor", None), Act::Ferry("two_island_harbor", "Sailor", "One Island")],
    },
    Beat { name: "Kindle Road walked and its trainers fought", reached: |w| all_beaten_on(w, "kindle_road"), acts: &[Act::Go("kindle_road", None), Act::Spar] },
    into!("Into Mt. Ember's exterior", "mt_ember_exterior"),
    Beat {
        name: "MOLTRES fought on Mt. Ember's summit",
        reached: |w| w.session.state.events.flag_get(FLAG_FOUGHT_MOLTRES),
        acts: &[Act::Go("mt_ember_summit", None), Act::Talk("mt_ember_summit", "Moltres")],
    },
    Beat {
        name: "The Ember Spa's HM06",
        reached: |w| has_item(w.session, "ITEM_HM06"),
        acts: &[Act::Go("kindle_road_ember_spa", None), Act::Talk("kindle_road_ember_spa", "RockSmashMan")],
    },
    // BILL's scene in One Island's Center (OneIsland_PokemonCenter_1F/scripts.inc 413-489): with the Center's scene at 2 (set when the
    // METEORITE is handed over, TwoIsland_JoyfulGameCorner/scripts.inc 152) each trigger at x 12, y 6 to 9 starts it. It sets the Center's
    // scene to 3 and Cinnabar's to 3 and sails RED with BILL to Cinnabar Island, whose return scene (CinnabarIsland/scripts.inc 65-77) sets
    // 4. The ferry offers Vermilion only from 4 on (seagallop.inc 4), so the leg ends on Cinnabar, as FireRed's story does.
    Beat {
        name: "Back on Cinnabar Island with BILL",
        reached: |w| w.s.game.map == "cinnabar_island" && w.session.state.events.var_get(VAR_MAP_SCENE_CINNABAR_ISLAND) == Ok(4),
        acts: &[Act::Go("one_island_center", Some((12, 8)))],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every beat of this half has its own name (the runner finds a beat by it), and so does the chain it joins.
    #[test]
    fn the_sevii_beats_are_named_once_and_do_not_repeat_another_half() {
        let mut names: Vec<&str> = BEATS.iter().map(|b| b.name).collect();
        let own = names.len();
        names.extend(super::super::story_smoke_volcano::BEATS.iter().map(|b| b.name));
        names.extend(super::super::story_smoke_league::BEATS.iter().map(|b| b.name));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), own + super::super::story_smoke_volcano::BEATS.len() + super::super::story_smoke_league::BEATS.len());
        assert!(BEATS.len() >= 15);
    }
}
