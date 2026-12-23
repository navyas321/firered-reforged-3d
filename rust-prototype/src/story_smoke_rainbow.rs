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

/// FLAG_SYS_UNLOCKED_TANOBY_RUINS (flags.h): the Tanoby Key's six switches pressed (P07's proof).
const FLAG_SYS_UNLOCKED_TANOBY_RUINS: u16 = 0x849;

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
    Beat { name: "The Ruby Path's RUBY", reached: |w| has_item(w.session, "ITEM_RUBY"), acts: &[Act::Clear("mt_ember_ruby_path_b2f", (13, 8)), Act::Clear("mt_ember_ruby_path_b3f", (5, 18)), Act::Go("mt_ember_ruby_path_b5f", None), Act::Take("Ruby")] },
    Beat { name: "The RAINBOW PASS from CELIO", reached: |w| has_item(w.session, "ITEM_RAINBOW_PASS"), acts: &[Act::Go("mt_ember_ruby_path_b3f", None), Act::Clear("mt_ember_ruby_path_b3f", (2, 4)), Act::Go("mt_ember_ruby_path_b2f", None), Act::Clear("mt_ember_ruby_path_b2f", (2, 7)), Act::Go("mt_ember_ruby_path_b1f", None), Act::Sail("one_island_center", None), Act::Talk("one_island_center", "Celio")] },
    // ---- P03: Four Island's Icefall Cave: the Rockets of its back room beaten, LORELEI's HM07.
    Beat {
        name: "The ferry from One Island to Four Island",
        reached: |w| landed(w, "four_island"),
        acts: &[Act::Go("one_island_harbor", None), Act::Ferry("one_island_harbor", "Sailor", "Four Island")],
    },
    // ROCK SMASH at a rock of the town (FourIsland map.json: the one at (5, 11)): HM06 and the MARSHBADGE are held since S03 and K15; no earlier beat used the move in the field.
    Beat { name: "Four Island's breakable rock smashed", reached: |w| said(w, "used rock smash"), acts: &[Act::Smash("four_island", (5, 11))] },
    // The Icefall Cave: FireRed's HM07 is an item ball on the cave's 1F (FourIsland_IcefallCave_1F, (12, 16)), reached through thin ice that drops the player to the B1F
    // and the B1F's sliding ice; the 1F's parts are joined by the thin ice and the ladders: `Act::ThinIce` at (8, 3) (stepped twice: cracks, then breaks) drops him to the B1F's upper part, `Go` walks to its ladder (12, 3) up to 1F's east pocket, `ThinIce` at (16, 9) drops him to B1F (16, 9), the one landing whose slide (route.rs `spin`) reaches the ladder (15, 16), and `Go` takes the slide and the ladder; `Take` the ball. The back room is above the entrance's waterfall: its door is the ladder at the
    // pond's west end (9, 7), joined to the 1F's pocket (2, 8) that holds the back room's door (3, 6). So the order is: HM07 (over the ice), WATERFALL up the fall, then by sea to the back
    // (BUG-e63c5df0: the sailing walk went north through the fall without the move and the current pushed it back south, 60000 frames).
    Beat { name: "The Icefall Cave's HM07 taken over the ice, its waterfall climbed to the pond", reached: |w| said(w, "used waterfall"), acts: &[Act::Sail("icefall_cave_1f", None), Act::ThinIce("icefall_cave_1f", (8, 3), "icefall_cave_b1f"), Act::Go("icefall_cave_1f", None), Act::ThinIce("icefall_cave_1f", (16, 9), "icefall_cave_b1f"), Act::Go("icefall_cave_1f", Some((15, 16))), Act::Take("ItemHM07"), Act::Waterfall("icefall_cave_entrance")] },
    Beat { name: "The Icefall Cave's back room, its Rockets beaten", // FourIsland_IcefallCave_Back scripts.inc 48: the Rockets fight from the scene, trainerbattle_no_intro TRAINER_TEAM_ROCKET_GRUNT_45 (the scene then sets
    // VAR_MAP_SCENE_ICEFALL_CAVE_BACK to 1, line 86): the win flag is the beat. From the pond the way goes by the ladder and the 1F on foot (Sail walks too). The Rockets are no sight trainers and stand hidden until the scene: its triggers are the cells (11..13, 18) (coord events, VAR_MAP_SCENE_ICEFALL_CAVE_BACK 0), so the beat walks up the room to (12, 17), where the scene fights them (BUG-fabf2efb, round 98: Spar found nobody and the run stood at the door).
    reached: |w| won(w.session, "TRAINER_TEAM_ROCKET_GRUNT_45"), acts: &[Act::Sail("icefall_cave_back", None), Act::Go("icefall_cave_back", Some((12, 17)))] },
    Beat { name: "LORELEI's HM07 (WATERFALL)", reached: |w| w.session.state.events.var_get(0x4080) == Ok(1), acts: &[Act::Talk("icefall_cave_back", "Lorelei")] },
    // ---- P04: Six Island: Ruin Valley's braille opened with CUT, the Dotted Hole's ladders to the Sapphire Room, the SAPPHIRE found and snatched.
    // From the Icefall Cave's back room (P03's end) the way out to the harbor is over water, as the way in was: on foot P04 found none and
    // stood in the back room (0.20.2, BUG-fabf2efb).
    // The waterfall of the Icefall Cave's entrance was climbed in P03 (the way to the back room is over it); from the back room the way out to the harbor is by sea down the fall.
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
    // P06's proof holds the Lost Cave's scene (VAR_MAP_SCENE_FIVE_ISLAND_LOST_CAVE_ROOM10 = 1, the leg's title: "the Lost Cave's girl and Resort Gorgeous before it"): Selphy stands in
    // room 10 (FiveIsland_LostCave_Room10 scripts.inc: its on-frame scene fights her and sets the var, then warps the player to Resort Gorgeous (39, 10)). The rooms are joined by warps
    // (room 1 (8,5) -> 2 -> 3 -> 4 -> 5 -> 6 -> 7 -> 8 -> 9 -> 10), the walk finds the chain; the way there is by sea (Resort Gorgeous is on the labyrinth's far shore). BUG-9e66aa8f: the beat was missing and P06 ended with the var at 0.
    Beat { name: "The Lost Cave's Selphy found", reached: |w| w.session.state.events.var_get(0x4083) == Ok(1), acts: &[Act::Sail("lost_cave_room10", None)] },
    Beat { name: "The Water Labyrinth's EGG", reached: |w| said(w, "received an egg"), acts: &[Act::Sail("water_labyrinth", Some("EggGentleman")), Act::Talk("water_labyrinth", "EggGentleman")] },
    // ---- P07: Seven Island: Sevault Canyon, the Tanoby Key's boulders on their switches, the Tanoby Ruins.
    Beat {
        name: "The ferry from Five Island to Seven Island",
        reached: |w| landed(w, "seven_island"),
        acts: &[Act::Sail("five_island_harbor", None), Act::Ferry("five_island_harbor", "Sailor", "Seven Island")],
    },
    // The witness is the puzzle's own flag, not the map: the beat's walk (Go) reaches the map at once and a map witness passes the beat before the Push ever runs, so P07's proof
    // (FLAG_SYS_UNLOCKED_TANOBY_RUINS, set by SevenIsland_SevaultCanyon_TanobyKey EventScript_PuzzleSolved) was never made.
    Beat { name: "The Tanoby Key's boulders on their switches", reached: |w| w.session.state.events.flag_get(FLAG_SYS_UNLOCKED_TANOBY_RUINS), acts: &[Act::Go("sevault_canyon", None), Act::Go("tanoby_key", None), Act::Push("tanoby_key")] },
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

    /// P02.3 and P02.4 (BUG-a5646a91): Mt. Ember's two Rockets are talked to (they are no trainer a Spar lists), each by its own script, and each by its own script.
    #[test]
    fn mt_ember_s_rockets_are_talked_to_not_sparred_with() {
        let beat = BEATS.iter().find(|b| b.name == "Mt. Ember's Rockets beaten").expect("the beat");
        assert!(!beat.acts.iter().any(|a| matches!(a, Act::Spar)));
        for who in ["Grunt1", "Grunt2"] {
            assert!(beat.acts.iter().any(|a| matches!(a, Act::Talk("mt_ember_exterior", w) if *w == who)), "{who} is talked to");
        }
    }

    /// P02.8 (BUG-4ef4e95e): the way back from the RUBY is walked a floor at a time, B3F, B2F, B1F, then sailed, never as one plan from B5F (the
    /// boulders pushed aside going down are back at their homes on a floor the player has left, so a plan across floors is shut at B3F and B2F),
    /// and on each of the first two the boulders are cleared where the way back needs it (`Clear` is done at once where the way is open: B3F's
    /// (15, 13) may stand in it). The two clears have a plan from where the way down leaves the player: B3F's from (5, 18) to (2, 4), B2F's
    /// from (13, 8) to (2, 7).
    #[test]
    fn the_way_back_from_the_ruby_goes_floor_by_floor_clearing_boulders_where_it_needs() {
        use firered_native_prototype::{Cell, route::{At, route}};
        let beat = BEATS.iter().find(|b| b.name == "The RAINBOW PASS from CELIO").expect("the beat");
        let maps: Vec<&str> = beat.acts.iter().filter_map(|a| match a { Act::Go(m, None) | Act::Sail(m, None) | Act::Clear(m, _) => Some(*m), _ => None }).collect();
        assert_eq!(maps, ["mt_ember_ruby_path_b3f", "mt_ember_ruby_path_b3f", "mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b1f", "one_island_center"]);
        let w = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (map, from, to) in [("mt_ember_ruby_path_b3f", Cell(5, 18), Cell(2, 4)), ("mt_ember_ruby_path_b2f", Cell(13, 8), Cell(2, 7))] {
            let at = At { map: map.into(), cell: from, elevation: w.map(map).elevation(from) };
            let open = route(&w, &at, map, Some(to)).is_some();
            let pushes = super::super::story_smoke_boulders::clear(&w, map, from, to).is_some();
            assert!(open || pushes, "{map}: from {from:?} to {to:?} the way is open or the boulders can be cleared");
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

    /// P07's proof is the flag the Tanoby Key's puzzle sets, so the beat that pushes the boulders is witnessed by that flag (a map witness passes on arrival, before the Push).
    #[test]
    fn the_tanoby_key_beat_is_witnessed_by_the_puzzle_s_flag_which_is_p07_s_proof() {
        let route: serde_json::Value = serde_json::from_str(include_str!("../playtest-route.json")).unwrap();
        let leg = route["legs"].as_array().unwrap().iter().find(|l| l["id"] == "P07").expect("P07");
        let proof = leg["proofs"].as_array().unwrap().iter().find(|p| p["name"] == "FLAG_SYS_UNLOCKED_TANOBY_RUINS").expect("the proof");
        assert_eq!(proof["number"], format!("0x{FLAG_SYS_UNLOCKED_TANOBY_RUINS:03X}"));
        let beat = BEATS.iter().find(|b| b.name == "The Tanoby Key's boulders on their switches").expect("the beat");
        assert!(beat.acts.iter().any(|a| matches!(a, Act::Push("tanoby_key"))), "it pushes the boulders");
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

    /// P03 smashes a rock (`Act::Smash`, new: before it no beat used ROCK SMASH in the field): the rock is Four Island's at (5, 11) (FourIsland map.json,
    /// EventScript_RockSmash), the beat comes after the ferry lands and before the Icefall Cave, a cell beside it is reached on foot from the harbor's door, and the
    /// move is on for a player holding HM06 and the MARSHBADGE (S03's and K15's), who do from P02 on.
    #[test]
    fn four_island_s_rock_is_smashed_on_the_way_through_p03() {
        use firered_native_prototype::{Cell, core::{Data, State}, field_move as fm, route::{At, route}};
        let names: Vec<&str> = BEATS.iter().map(|b| b.name).collect();
        let (ferry, smash, cave) = (
            names.iter().position(|n| *n == "The ferry from One Island to Four Island").expect("the ferry"),
            names.iter().position(|n| *n == "Four Island's breakable rock smashed").expect("the smash beat"),
            names.iter().position(|n| *n == "The Icefall Cave's back room, its Rockets beaten").expect("the cave"),
        );
        assert!(ferry < smash && smash < cave);
        assert!(matches!(BEATS[smash].acts, [Act::Smash("four_island", (5, 11))]));
        // A free-play load drops the objects FireRed hides behind a flag (a rock's is a temporary one); a Story game's people are the actors, so the rock is put back as they do.
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).unwrap()).unwrap();
        let island = raw["maps"].as_array().unwrap().iter().find(|m| m["id"] == "four_island").unwrap();
        let rocks: Vec<firered_native_prototype::Npc> = island["npcs"].as_array().unwrap().iter().filter(|n| n["script"].as_str().is_some_and(|s| s.ends_with("RockSmash"))).map(|n| serde_json::from_value(n.clone()).unwrap()).collect();
        world.maps.iter_mut().find(|m| m.id == "four_island").unwrap().npcs.extend(rocks);
        let map = world.map("four_island");
        assert!(map.npcs.iter().any(|n| n.script.ends_with("RockSmash") && n.at == Cell(5, 11)), "the rock stands at (5, 11)");
        let door = map.warps.iter().find(|x| x.map == "four_island_harbor").expect("the harbor's door").at;
        let from = At { map: "four_island".into(), cell: door, elevation: map.elevation(door) };
        let spot = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].iter().map(|d| Cell(5, 11).offset(*d)).find(|c| route(&world, &from, "four_island", Some(*c)).is_some());
        assert!(spot.is_some(), "a cell beside the rock is reached on foot from the harbor's door");
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        assert!(!fm::is_on(&data, &state, fm::ROCK_SMASH), "off without the badge and the HM");
        state.events.flag_set(0x825);
        state.bag.add(&data, &mut state.events, data.ids["ITEM_HM06"], 1);
        assert!(fm::is_on(&data, &state, fm::ROCK_SMASH), "on with the MARSHBADGE and HM06");
    }

    /// P04 climbs a waterfall (`Act::Waterfall`, new): the Icefall Cave's entrance has one (x 15 to 19, FourIsland_IcefallCave_Entrance), the beat comes after
    /// LORELEI's HM07 and before P04's ferry, the water at its foot is reached by sea from the back room, the climb (`start_waterfall`) ends on the pond above it
    /// with SURF still on, and from the pond a way by sea leads on to Four Island's harbor, where the ferry is.
    #[test]
    fn the_icefall_cave_s_waterfall_is_climbed_and_the_way_to_the_harbor_goes_on() {
        use super::super::story_smoke::waterfall_feet;
        use firered_native_prototype::{Cell, Game, NORTH, core::{Data, State}, field_move as fm, route::{At, route_surfing}, surf::Surfer};
        let names: Vec<&str> = BEATS.iter().map(|b| b.name).collect();
        let (hm07, fall, ferry) = (
            names.iter().position(|n| *n == "LORELEI's HM07 (WATERFALL)").expect("HM07"),
            names.iter().position(|n| n.starts_with("The Icefall Cave's HM07 taken over the ice")).expect("the waterfall beat"),
            names.iter().position(|n| *n == "The ferry from Four Island to Six Island").expect("the ferry"),
        );
        assert!(fall < hm07 && hm07 < ferry, "the climb comes before the back room (P03), the ferry after");
        assert!(matches!(BEATS[fall].acts, [.., Act::Take("ItemHM07"), Act::Waterfall("icefall_cave_entrance")]), "HM07 is taken over the ice, then the climb");
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = world.map("icefall_cave_entrance");
        let feet = waterfall_feet(map);
        assert!(!feet.is_empty(), "the entrance has a waterfall with water at its foot");
        let back = At { map: "icefall_cave_back".into(), cell: Cell(12, 22), elevation: world.map("icefall_cave_back").elevation(Cell(12, 22)) };
        let reached: Vec<Cell> = feet.iter().copied().filter(|f| route_surfing(&world, &back, "icefall_cave_entrance", Some(*f)).is_some()).collect();
        assert!(!reached.is_empty(), "a foot of the fall is reached by sea from the back room: {feet:?}");
        let foot = reached[0];
        let mut g = Game::new(&world, "icefall_cave_entrance");
        g.position = foot;
        g.elevation = map.elevation(foot);
        g.facing = NORTH;
        g.surf = Some(Surfer { species: 131, slot: fm::LENT_SLOT as u8, pid: 0 });
        assert!(g.start_waterfall(&world), "the climb starts from the foot, facing north");
        while g.busy() || g.climbing {
            g.tick(&world, firered_native_prototype::Input::default());
        }
        assert!(g.surf.is_some() && g.position.1 < foot.1 - 3, "the climb ends on the pond above, still on the water: {:?}", g.position);
        let top = At { map: "icefall_cave_entrance".into(), cell: g.position, elevation: map.elevation(g.position) };
        assert!(route_surfing(&world, &top, "four_island_harbor", None).is_some(), "from the pond above the fall a way by sea leads to the harbor");
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        state.events.flag_set(0x826);
        state.bag.add(&data, &mut state.events, data.ids["ITEM_HM07"], 1);
        assert!(fm::is_on(&data, &state, fm::WATERFALL), "on with the VOLCANOBADGE and HM07");
    }

    /// P03 takes HM07 by the walked way (`Act::ThinIce`, replacing the Grant): from the cave's door on 1F the thin ice at (8, 3) is reached (the way crosses other thin
    /// ice once, which only cracks it), it drops the player to the B1F's upper part (the fall keeps x and y), from which the ladder (12, 3) leads up to 1F's east pocket;
    /// its thin ice at (16, 9) drops him to B1F (16, 9), whose slide ends at the ladder (15, 16) up to the 1F's south part, where the HM07 ball stands at (12, 16).
    #[test]
    fn the_icefall_cave_s_hm07_is_taken_over_the_thin_ice_and_the_slide() {
        use firered_native_prototype::{Cell, route::{At, route, step}, specials_rest::{ICE_COORDS, ICEFALL_1F, IceStep, ice_step}};
        let beat = BEATS.iter().find(|b| b.name.starts_with("The Icefall Cave's HM07 taken over the ice")).expect("the beat");
        assert!(matches!(beat.acts, [Act::Sail("icefall_cave_1f", None), Act::ThinIce("icefall_cave_1f", (8, 3), "icefall_cave_b1f"), Act::Go("icefall_cave_1f", None), Act::ThinIce("icefall_cave_1f", (16, 9), "icefall_cave_b1f"), Act::Go("icefall_cave_1f", Some((15, 16))), Act::Take("ItemHM07"), Act::Waterfall("icefall_cave_entrance")]));
        assert!(ICE_COORDS.contains(&(8, 3)) && ICE_COORDS.contains(&(16, 9)));
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let at = |map: &str, c: Cell| At { map: map.into(), cell: c, elevation: world.map(map).elevation(c) };
        // The cave is across water from the town: on foot no way reaches the ice from where the beat before ends, so the beat sails there first.
        let town = at("four_island", Cell(5, 12));
        assert!(route(&world, &town, "icefall_cave_1f", Some(Cell(8, 3))).is_none(), "on foot the ice is not reached from the town");
        assert!(firered_native_prototype::route::route_surfing(&world, &town, "icefall_cave_1f", None).is_some(), "by sea the cave is reached from the town");
        // 1F: from the door to the first thin ice; and a plain cell beside each ice cell to step off to and back from.
        assert!(route(&world, &at("icefall_cave_1f", Cell(3, 17)), "icefall_cave_1f", Some(Cell(8, 3))).is_some(), "the thin ice at (8, 3) is reached from the door");
        for ice in [Cell(8, 3), Cell(16, 9)] {
            let on = at("icefall_cave_1f", ice);
            let off = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].iter().any(|d| step(&world, &on, *d).is_some_and(|n| n.map == on.map && !ICE_COORDS.contains(&(n.cell.0, n.cell.1))));
            assert!(off, "a step off the thin ice at {ice:?} onto a plain cell");
        }
        // The cave's own callback: the first step cracks the cell, the second breaks it.
        let data = firered_native_prototype::core::Data::source();
        let mut state = firered_native_prototype::core::State::new(&data, 1, 2);
        assert_eq!(ice_step(ICEFALL_1F, Cell(8, 3), &mut state).unwrap(), IceStep::Cracks(Cell(8, 3)));
        assert_eq!(ice_step(ICEFALL_1F, Cell(8, 3), &mut state).unwrap(), IceStep::Breaks(Cell(8, 3)));
        // B1F from the landing (8, 3): the ladder (12, 3) is reached on foot, and the way on is the 1F's east pocket, whose thin ice at (16, 9) is reached from the ladder.
        assert!(route(&world, &at("icefall_cave_b1f", Cell(8, 3)), "icefall_cave_b1f", Some(Cell(12, 3))).is_some(), "the ladder (12, 3) from the landing");
        assert!(route(&world, &at("icefall_cave_1f", Cell(12, 3)), "icefall_cave_1f", Some(Cell(16, 9))).is_some(), "the thin ice (16, 9) from the ladder");
        // B1F from the landing (16, 9): the slide and the ladder up to 1F, and from there the ball's side.
        let fall = at("icefall_cave_b1f", Cell(16, 9));
        assert!(route(&world, &fall, "icefall_cave_b1f", Some(Cell(15, 16))).is_some(), "the slide to the ladder (15, 16)");
        assert!(route(&world, &fall, "icefall_cave_1f", Some(Cell(15, 16))).is_some(), "the walk up to the 1F by that ladder");
        assert!([Cell(11, 16), Cell(13, 16), Cell(12, 15), Cell(12, 17)].iter().any(|c| route(&world, &at("icefall_cave_1f", Cell(15, 16)), "icefall_cave_1f", Some(*c)).is_some()), "a cell beside the ball from the ladder");
    }
}
