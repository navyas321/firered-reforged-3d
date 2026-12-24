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

