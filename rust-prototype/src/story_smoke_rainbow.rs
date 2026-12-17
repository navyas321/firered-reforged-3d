//! The story smoke's islands-after-the-League half (0.18.0 playtest piece 7, legs P01 to P08 of design/PLAYTEST-0.18.0.md): from the Hall of
//! Fame and the walk home to Pallet Town (K20), OAK's National POKeDEX, then the Sevii Islands' second visit in FireRed's order: the RAINBOW
//! PASS (the Rockets on Mt. Ember, the Ruby Path's RUBY, CELIO), LORELEI and the Rockets in the Icefall Cave (HM07), the SAPPHIRE found in the
//! Dotted Hole, recovered in the Rocket Warehouse, the EGG of the Water Labyrinth, the Tanoby Ruins woken, and the SAPPHIRE handed to CELIO.
//! It starts from the state the League half leaves, or from P01's seed (60 kinds owned, made by the state-maker), with `FR3D_STORY_FROM` and
//! `FR3D_STORY_AFTER=<a beat name>`, and plays as every half does: each beat is known from what the game shows (the map the player stands on,
//! the BAG, a trainer beaten, a line the game said), never from a variable, and nothing is set or placed by hand.
//!
//! Written and never played: the playtest is its proof. The names are all of this file's own (a test reads that they are unique); the first
//! visit's beats (S01 to S03) are `story_smoke_sevii.rs`'s, which this half follows.
use super::story_smoke::{Act, Beat, Seen, has_item, won};

/// A line the game (or a battle) said, lower case, a line break a space.
fn said(w: &Seen, words: &str) -> bool {
    w.said.iter().any(|l| l.contains(words))
}

/// The player stands on the island or its harbour (the Seagallop lands at the harbour, seagallop.rs arrival_script).
fn landed(w: &Seen, island: &str) -> bool {
    w.s.game.map == island || w.s.game.map.strip_suffix("_harbor") == Some(island)
}

pub(super) const BEATS: &[Beat] = &[
    // ---- P01: OAK's lab, the scene of the National POKeDEX (a player with 60 kinds owned).
    Beat { name: "OAK's lab after the credits: the POKeDEX upgraded", reached: |w| said(w, "was upgraded"), acts: &[Act::Go("lab", None), Act::Talk("lab", "ProfOak")] },
    // ---- P02: the RAINBOW PASS: Mt. Ember's two Rockets, the Ruby Path to its end, the RUBY to CELIO on One Island.
    Beat {
        name: "The ferry from Vermilion City to One Island after the League",
        reached: |w| landed(w, "one_island"),
        acts: &[Act::Go("vermilion", None), Act::Ferry("vermilion", "FerrySailor", "One Island")],
    },
    // OneIsland_PokemonCenter_1F scripts.inc 337-352: with the National POKeDEX, CELIO asks for the gemstone and sets
    // VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F to 4, which Mt. Ember's Rockets and the Ruby Path wait for (MtEmber_Exterior 17-27).
    Beat {
        name: "CELIO asks for the gemstone",
        reached: |w| said(w, "needs a special gemstone"),
        acts: &[Act::Go("one_island_center", None), Act::Talk("one_island_center", "Celio")],
    },
    Beat { name: "Mt. Ember's Rockets beaten", // MtEmber_Exterior scripts.inc 42 and 78: the two Rockets are trainerbattle_no_intro TRAINER_TEAM_ROCKET_GRUNT_43 and _44.
    reached: |w| won(w.session, "TRAINER_TEAM_ROCKET_GRUNT_43") && won(w.session, "TRAINER_TEAM_ROCKET_GRUNT_44"), acts: &[Act::Sail("mt_ember_exterior", None), Act::Talk("mt_ember_exterior", "Grunt1"), Act::Talk("mt_ember_exterior", "Grunt2")] },
    // The two Rockets are `trainerbattle_no_intro` people (MtEmber_Exterior scripts.inc 28-80), not trainers that see him: Spar lists only the latter and walked to JOCELYN, behind
    // the boulders, for the whole leg (P02.3 and P02.4, BUG-a5646a91); they are talked to, as a player does, once CELIO's scene (var 4) has made them fight.
    // MtEmber_RubyPath_B3F's boulders at (10, 4) and (15, 13) shut the one way from the stairs from B2F (1, 4) to the ladder down to B4F at (5, 19)
    // (data check of 12-16: a flood fill of the room with its boulders as walls reaches 18 cells and no way to B4F; a search over the boulders finds
    // the way in 53 steps). A walk with `Go` stands there; `Clear` pushes them aside, to the cell above the ladder (5, 18, not the warp: `clear` never steps onto one).
    Beat { name: "The Ruby Path's RUBY", reached: |w| has_item(w.session, "ITEM_RUBY"), acts: &[Act::Clear("mt_ember_ruby_path_b3f", (5, 18)), Act::Go("mt_ember_ruby_path_b5f", None), Act::Take("Ruby")] },
    Beat { name: "The RAINBOW PASS from CELIO", reached: |w| has_item(w.session, "ITEM_RAINBOW_PASS"), acts: &[Act::Sail("one_island_center", None), Act::Talk("one_island_center", "Celio")] },
    // ---- P03: Four Island's Icefall Cave: the Rockets of its back room beaten, LORELEI's HM07.
    Beat {
        name: "The ferry from One Island to Four Island",
        reached: |w| landed(w, "four_island"),
        acts: &[Act::Go("one_island_harbor", None), Act::Ferry("one_island_harbor", "Sailor", "Four Island")],
    },
    Beat { name: "The Icefall Cave's back room, its Rockets beaten", // FourIsland_IcefallCave_Back scripts.inc 48: the Rockets fight from the scene, trainerbattle_no_intro TRAINER_TEAM_ROCKET_GRUNT_45 (the scene then sets
    // VAR_MAP_SCENE_ICEFALL_CAVE_BACK to 1, line 86): the win flag is the beat. The cave is joined to the town by water, so the way in sails
    // (route.rs, the_icefall_cave_and_four_island_s_harbor_are_joined_by_water_and_not_on_foot).
    reached: |w| won(w.session, "TRAINER_TEAM_ROCKET_GRUNT_45"), acts: &[Act::Sail("icefall_cave_back", None), Act::Spar] },
    Beat { name: "LORELEI's HM07 (WATERFALL)", reached: |w| has_item(w.session, "ITEM_HM07"), acts: &[Act::Talk("icefall_cave_back", "Lorelei")] },
    // ---- P04: Six Island: Ruin Valley's braille opened with CUT, the Dotted Hole's ladders to the Sapphire Room, the SAPPHIRE found and snatched.
    // From the Icefall Cave's back room (P03's end) the way out to the harbor is over water, as the way in was: on foot P04 found none and
    // stood in the back room (0.20.2, BUG-fabf2efb).
    Beat {
        name: "The ferry from Four Island to Six Island",
        reached: |w| landed(w, "six_island"),
        acts: &[Act::Sail("four_island_harbor", None), Act::Ferry("four_island_harbor", "Sailor", "Six Island")],
    },
    Beat { name: "The Dotted Hole's Sapphire Room (the SAPPHIRE snatched)", reached: |w| said(w, "i knew that there was a sapphire"), acts: &[Act::Go("ruin_valley", None), Act::CutDoor("ruin_valley", (24, 25)), Act::Go("dotted_hole_sapphire_room", None), Act::Take("Sapphire")] },
    // ---- P05: Five Island: the Rocket Warehouse (its door opened with the password), its Rockets beaten, the SAPPHIRE taken back.
    Beat {
        name: "The ferry from Six Island to Five Island",
        reached: |w| landed(w, "five_island"),
        acts: &[Act::Go("six_island_harbor", None), Act::Ferry("six_island_harbor", "Sailor", "Five Island")],
    },
    // FiveIsland_Meadow scripts.inc 9-27: the warehouse's door (the sign at (12, 21), map.json bg_events) opens when read with
    // FLAG_LEARNED_YES_NAH_CHANSEY set (P04's makes), and only then is its warp a way in (setmetatile ..._RocketWarehouseDoor_Unlocked). On
    // 98d44e0538 P05.2 found no way into it, cut a tree that shut nothing and stood (BUG-4ad0d9d7).
    Beat {
        name: "The Rocket Warehouse of Five Island",
        reached: |w| w.s.game.map == "rocket_warehouse",
        acts: &[Act::Go("five_isle_meadow", None), Act::Talk("five_isle_meadow", "Rocket1"), Act::Read("five_isle_meadow", "WarehouseDoor"), Act::Go("rocket_warehouse", None)],
    },
    Beat { name: "The Warehouse's Rockets beaten and the SAPPHIRE recovered", reached: |w| has_item(w.session, "ITEM_SAPPHIRE"), acts: &[Act::Spar, Act::Talk("rocket_warehouse", "Gideon")] },
    // ---- P06: the Water Labyrinth's man gives the EGG. The labyrinth is a sea route, so the way to the man sails (on foot P06 found no way from
    // the Rocket Warehouse on 0.20.2, BUG-f0f40519; route.rs, the_water_labyrinth_s_man_is_reached_by_water_and_left_by_water).
    Beat { name: "The Water Labyrinth's EGG", reached: |w| said(w, "received an egg"), acts: &[Act::Sail("water_labyrinth", Some("EggGentleman")), Act::Talk("water_labyrinth", "EggGentleman")] },
    // ---- P07: Seven Island: Sevault Canyon, the Tanoby Key's boulders on their switches, the Tanoby Ruins.
    Beat {
        name: "The ferry from Five Island to Seven Island",
        reached: |w| landed(w, "seven_island"),
        acts: &[Act::Sail("five_island_harbor", None), Act::Ferry("five_island_harbor", "Sailor", "Seven Island")],
    },
    Beat { name: "The Tanoby Key's boulders on their switches", reached: |w| w.s.game.map == "tanoby_key", acts: &[Act::Go("sevault_canyon", None), Act::Go("tanoby_key", None), Act::Push("tanoby_key")] },
    Beat { name: "The Tanoby Ruins", reached: |w| w.s.game.map == "tanoby_ruins", acts: &[Act::Go("tanoby_ruins", None)] },
    // ---- P08: the SAPPHIRE handed to CELIO on One Island: the link with RUBY and SAPPHIRE, and the guard of Cerulean Cave gone.
    Beat {
        name: "The ferry from Seven Island to One Island",
        reached: |w| landed(w, "one_island"),
        acts: &[Act::Sail("seven_island_harbor", None), Act::Ferry("seven_island_harbor", "Sailor", "One Island")],
    },
    Beat { name: "The SAPPHIRE handed to CELIO", reached: |w| said(w, "handed the sapphire"), acts: &[Act::Go("one_island_center", None), Act::Talk("one_island_center", "Celio")] },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A beat's name is its key (`FR3D_STORY_AFTER`): none repeats within this half, and none is empty.
    #[test]
    fn the_beat_names_are_unique() {
        let mut names: Vec<&str> = BEATS.iter().map(|b| b.name).collect();
        assert!(!BEATS.is_empty() && names.iter().all(|n| !n.is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), BEATS.len());
    }

    /// P02.3 and P02.4 (BUG-a5646a91): Mt. Ember's two Rockets are talked to (they are no trainer a Spar lists), each by its own script, and both
    /// are on the map.
    #[test]
    fn mt_ember_s_rockets_are_talked_to_not_sparred_with() {
        let beat = BEATS.iter().find(|b| b.name == "Mt. Ember's Rockets beaten").expect("the beat");
        assert!(!beat.acts.iter().any(|a| matches!(a, Act::Spar)));
        for who in ["Grunt1", "Grunt2"] {
            assert!(beat.acts.iter().any(|a| matches!(a, Act::Talk("mt_ember_exterior", w) if *w == who)), "{who} is talked to");
        }
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for who in ["Grunt1", "Grunt2"] {
            assert!(world.map("mt_ember_exterior").npcs.iter().any(|n| n.script.ends_with(who)), "{who} stands on the map");
        }
    }

    /// P05 reads the Rocket Warehouse's door before it goes in: the door is a sign of the meadow (FiveIsland_Meadow map.json bg_events, the
    /// world's own) and the way in is shut until it is read (BUG-4ad0d9d7).
    #[test]
    fn the_warehouse_door_is_read_before_the_warehouse_is_gone_into() {
        let beat = BEATS.iter().find(|b| b.name == "The Rocket Warehouse of Five Island").expect("the P05 beat");
        let at = |want: &dyn Fn(&Act) -> bool| beat.acts.iter().position(want);
        let read = at(&|a| matches!(a, Act::Read("five_isle_meadow", "WarehouseDoor"))).expect("the door is read");
        let go = at(&|a| matches!(a, Act::Go("rocket_warehouse", None))).expect("the warehouse is gone into");
        assert!(read < go);
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let door = world.map("five_isle_meadow").signs.iter().find(|g| g.script.ends_with("WarehouseDoor")).expect("the door's sign");
        assert_eq!(door.at, firered_native_prototype::Cell(12, 21));
    }

    /// P04 opens the Dotted Hole's door with CUT from the party card before it goes down (no walker act used CUT there: a tree was all `way_opener`
    /// knew, and the door has none): the act stands where the game's own rule cuts the door (CutMoveRuinValleyCheck: (24, 25) facing north), and
    /// comes after the walk to the valley and before the walk to the Sapphire Room.
    #[test]
    fn the_dotted_hole_s_door_is_cut_open_before_the_sapphire_room_is_gone_to() {
        use firered_native_prototype::{Cell, NORTH, core::{Data, State}, field_move as fm};
        let beat = BEATS.iter().find(|b| b.name == "The Dotted Hole's Sapphire Room (the SAPPHIRE snatched)").expect("the P04 beat");
        let at = |want: &dyn Fn(&Act) -> bool| beat.acts.iter().position(want);
        let valley = at(&|a| matches!(a, Act::Go("ruin_valley", None))).expect("the valley is gone to");
        let cut = at(&|a| matches!(a, Act::CutDoor("ruin_valley", _))).expect("the door is cut open");
        let room = at(&|a| matches!(a, Act::Go("dotted_hole_sapphire_room", None))).expect("the Sapphire Room is gone to");
        assert!(valley < cut && cut < room);
        let Some(Act::CutDoor(_, (x, y))) = beat.acts.get(cut) else { unreachable!() };
        let state = State::new(&Data::source(), 1, 2);
        assert!(fm::cuts_the_dotted_hole_door(&state, "SixIsland_RuinValley", Cell(*x, *y), NORTH), "the act stands where CUT opens the door");
    }
}
