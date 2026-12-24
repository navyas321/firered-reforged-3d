//! The story smoke's ninth piece (0.18.0 play test, route legs S01 to S03 of design/PLAYTEST-0.18.0.md): the Sevii Islands' first visit, between
//! BLAINE's VOLCANOBADGE and GIOVANNI. It starts from the state the seventh half leaves (`FR3D_STORY_FROM=<the state>` with
//! `FR3D_STORY_AFTER=BILL's offer on Cinnabar Island: the ferry is not sailing yet`) and plays as every half does: keys only, each beat known from
//! what the game shows (the map the player stands on, the BAG, a trainer beaten) or, where the game shows nothing, a flag or scene variable of the decomp's own script, and nothing set by hand. The
//! witnesses that are a flag or a scene variable, as ARTICUNO's is, are named where they stand and cite the decomp's script: the METEORITE handed over, the bikers gone,
//! LOSTELLE rescued, MOLTRES fought (a wild battle leaves nothing else to see); no beat is known from the words of a line, which any other line could repeat.
//!
//! The way is FireRed's (pokefirered data/maps/OneIsland_*, TwoIsland_*, ThreeIsland_*, MtEmber_*, data/scripts/seagallop.inc): the ferry from Vermilion
//! City to One Island, CELIO and BILL in the Pokemon Center (the METEORITE and the TRI-PASS), the ferry to Two Island and the METEORITE to the
//! Joyful Game Corner's owner; the ferry to Three Island, the bikers and the Berry Forest's HYPNO, LOSTELLE brought home to Two Island (the MOON
//! STONE); then Kindle Road to Mt. Ember's MOLTRES, the Ember Spa's HM06, and BILL's way back to Cinnabar Island from One Island's Center.
//!
//! Beats named here are walked by the legs S01 (to the METEORITE on Two Island), S02 (to LOSTELLE at home) and S03 (back on Cinnabar Island). Not yet
//! played: this half is written from the scripts, as the Marsh, Volcano and League halves were, and the play test is what first walks it; a beat
//! that cannot be reached is a bug record, not a reason to change the beat.
use super::story_smoke::{Act, Beat, has_item};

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
/// A cell of Three Island's row of bikers' battle triggers (map.json coord_events: (7..11, 26) at scene 3).
const BIKERS_ROW: (i32, i32) = (9, 26);
/// VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F (vars.h 170): TwoIsland_JoyfulGameCorner scripts.inc 152 sets it to 2 when LOSTELLE's daddy takes the METEORITE.
const VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F: u16 = 0x4076;
/// FLAG_RESCUED_LOSTELLE (flags.h 700): ThreeIsland_BerryForest scripts.inc 35 sets it once LOSTELLE's HYPNO is fought and the berry is given to the player.
const FLAG_RESCUED_LOSTELLE: u16 = 0x2A3;

pub(super) const BEATS: &[Beat] = &[
    // ---- S01: with BILL from Cinnabar Island, One Island's Pokemon Center (BILL's METEORITE and CELIO's TRI-PASS), the METEORITE to Two Island.
    // S01 starts where K17 ends: BILL's offer declined, he waits in Cinnabar's Center. Vermilion's sailor has no SEAGALLOP before One
    // Island's Center has been seen (VermilionCity scripts.inc 52-74), and Cinnabar is no walk from Vermilion (S01.1, round 65, stood at
    // Cinnabar's gym with "no way to vermilion"). BILL asked again sails (CinnabarIsland_PokemonCenter_1F scripts.inc 29-50: YES sets
    // VAR_MAP_SCENE_CINNABAR_ISLAND_2 to 1 and warps out, where Cinnabar's frame script boards the SEAGALLOP to One Island). BILL's
    // scenes walk on to One Island's Center without a stop (S01.2, round 66, stood there with the METEORITE and the TRI-PASS): any One
    // Island map is the beat.
    Beat {
        name: "With BILL from Cinnabar Island to One Island",
        reached: |w| w.s.game.map.starts_with("one_island"),
        acts: &[Act::Answer(true), Act::Talk("cinnabar_center", "Bill")],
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
    // ---- S02: LOSTELLE, lost in the Berry Forest on Three Island (the bikers on the way, the HYPNO in the forest), brought home.
    // JoyfulGameCorner scripts.inc 90 (HelpFindLostelleScene, on first entering the Game Corner) sets VAR_MAP_SCENE_THREE_ISLAND to 2, which the bikers' scene needs.
    into!("Into Two Island's Joyful Game Corner: the owner asks after LOSTELLE", "two_island_game_corner"),
    Beat {
        name: "The ferry from Two Island to Three Island",
        reached: |w| w.s.game.map == "three_island_harbor" || w.s.game.map == "three_island",
        acts: &[Act::Go("two_island_harbor", None), Act::Ferry("two_island_harbor", "Sailor", "Three Island")],
    },
    // ThreeIsland scripts.inc 260: VAR_MAP_SCENE_THREE_ISLAND (0x407B) is set to 4 once the bikers are beaten and gone. The bikers
    // are not sparred: two rows of coord triggers start them (S02.1 stood on the island, BUG-737c1749). Row 27 at scene 2 is PAXTON's
    // talk (it sets 3), row 26 at scene 3 the fights; the walk north to BIKERS_ROW crosses both.
    Beat { name: "Three Island's bikers fought",
    reached: |w| w.session.state.events.var_get(VAR_MAP_SCENE_THREE_ISLAND) == Ok(4), acts: &[Act::Go("three_island", Some(BIKERS_ROW))] },
    into!("Into the Berry Forest", "berry_forest"),
    Beat { name: "LOSTELLE met in the Berry Forest, her HYPNO fought", reached: |w| w.session.state.events.flag_get(FLAG_RESCUED_LOSTELLE), acts: &[Act::Talk("berry_forest", "Lostelle")] },
    // Berry Forest is on Three Island: the Game Corner is on Two Island, a ferry away (the static leg check, S02: no walk from the forest to it).
    Beat {
        name: "The ferry from Three Island back to Two Island",
        reached: |w| w.s.game.map == "two_island_harbor" || w.s.game.map == "two_island",
        acts: &[Act::Go("three_island_harbor", None), Act::Ferry("three_island_harbor", "Sailor", "Two Island")],
    },
    Beat {
        name: "The METEORITE handed to the Joyful Game Corner's owner",
        reached: |w| !has_item(w.session, "ITEM_METEORITE") && matches!(w.session.state.events.var_get(VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F), Ok(v) if v >= 2),
        acts: &[Act::Go("two_island_game_corner", None), Act::Talk("two_island_game_corner", "LostellesDaddy")],
    },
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
    // Kindle Road is crossed by sea (OneIsland_KindleRoad's layout: from One Island's edge at x 0 to 2, y 130 to 133, the sea to the beach at
    // y 116 to 121, land to y 52 and the sea again to y 19; Mt. Ember's door is at (11, 6) and the Ember Spa's at (15, 58)). Its trainers
    // are not the leg's (playtest-route.json S03 proofs: MOLTRES, HM06, BILL's scenes); those whose sight the way crosses fight as it goes
    // (S03.1 on 2ce805f, BUG-09b5c65e: sparring every one, the walk stood at the islet SWIMMER Abigail (17, 132) stands on, no way on foot).
    // Healed at One Island's Center first, as a player does before the road and the mountain: S03.2 met MOLTRES after seven battles with
    // MEWTWO's CONFUSION spent.
    Beat {
        name: "Into Mt. Ember's exterior",
        reached: |w| w.s.game.map == "mt_ember_exterior",
        acts: &[Act::Heal("one_island_center"), Act::Sail("mt_ember_exterior", None)],
    },
    // MtEmber_Exterior's boulders at (22, 45) and (17, 46) stand between the way in from Kindle Road and the summit path's door (14, 24);
    // MtEmber_Summit's four at (8, 10), (8, 11), (9, 12) and (10, 12) between its door and MOLTRES (9, 6). STRENGTH pushes them aside.
    Beat {
        name: "MOLTRES fought on Mt. Ember's summit",
        reached: |w| w.session.state.events.flag_get(FLAG_FOUGHT_MOLTRES),
        acts: &[Act::Clear("mt_ember_exterior", (14, 25)), Act::Go("mt_ember_summit", None), Act::Clear("mt_ember_summit", (9, 7)), Act::Talk("mt_ember_summit", "Moltres")],
    },
    Beat {
        name: "The Ember Spa's HM06",
        reached: |w| has_item(w.session, "ITEM_HM06"),
        acts: &[Act::Sail("kindle_road_ember_spa", None), Act::Talk("kindle_road_ember_spa", "RockSmashMan")],
    },
    // BILL's scene in One Island's Center (OneIsland_PokemonCenter_1F/scripts.inc 413-489): with the Center's scene at 2 (set when the
    // METEORITE is handed over, TwoIsland_JoyfulGameCorner/scripts.inc 152) each trigger at x 12, y 6 to 9 starts it. It sets the Center's
    // scene to 3 and Cinnabar's to 3 and sails RED with BILL to Cinnabar Island, whose return scene (CinnabarIsland/scripts.inc 65-77) sets
    // 4. The ferry offers Vermilion only from 4 on (seagallop.inc 4), so the leg ends on Cinnabar, as FireRed's story does. A beat is
    // seen only on a free frame, and the scenes run on from BILL's to Cinnabar's with none: the beat is 3 or the 4 that follows it (S03.3
    // on 551e570 stood on Cinnabar at (21, 7) with the scene at 4, MOLTRES, HM06 and BILL's flags all set, waiting for the 3).
    Beat {
        name: "BILL's scene in One Island's Center",
        reached: |w| matches!(w.session.state.events.var_get(VAR_MAP_SCENE_CINNABAR_ISLAND), Ok(v) if v >= 3),
        acts: &[Act::Sail("one_island", None), Act::Go("one_island_center", Some((12, 8)))],
    },
    // The scene sails RED to Cinnabar Island and Cinnabar's return scene runs: a script carries the player, no act is needed (the leg ends there).
    Beat {
        name: "Back on Cinnabar Island with BILL",
        reached: |w| w.s.game.map == "cinnabar_island" && w.session.state.events.var_get(VAR_MAP_SCENE_CINNABAR_ISLAND) == Ok(4),
        acts: &[],
    },
];

