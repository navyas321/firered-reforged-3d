//! The story smoke's eighth half (0.21.0, story stretch 8): from BLAINE's VOLCANOBADGE to the credits. It starts from the state the seventh half
//! leaves (`FR3D_STORY_FROM=<the state>` with `FR3D_STORY_AFTER=BILL's offer on Cinnabar Island: declined, he waits at the Center`), like every half,
//! and plays as the others do: each beat is known from what the game shows (the map the player stands on, the BAG, a trainer beaten, a line the
//! game said), never from a variable, and nothing is set or placed by hand.
//!
//! The way is FireRed's: by sea to Pallet Town and on foot to Viridian City, whose Gym opens once seven badges are held, GIOVANNI's EARTHBADGE and
//! TM26 (his KANGASKHAN Mega Evolves), Route 22's second fight with the rival (VAR_MAP_SCENE_ROUTE22 is 3 after GIOVANNI), Route 22's gate and Route 23
//! (its seven guards let a player with the seven first badges by, `Act::Sail`: the way crosses water), Victory Road's three floors (a boulder is
//! pushed onto each floor switch, `Act::Push`: it opens the rock barrier or shows the boulder of the floor), the Indigo Plateau and the League: the door
//! guard, LORELEI, BRUNO (his PINSIR), AGATHA, LANCE (one of his three Megas) and the Champion, OAK, the Hall of Fame, the credits at the Plateau's door and
//! the walk home to Pallet Town.
//!
//! What the smoke does NOT walk, and why (the unit tests carry them): the Fan Club's fans (their specials are the timer only), the Hall of Fame's record in
//! the PC, the National Pokedex scene at Pallet Town (outside stretch 8), and the room lighting's picture (league.rs tests carry its timeline).
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy, won};

/// The Champion's highest Pokemon is 63 and LANCE's 60: the lead trains to this at the Plateau before the League.
const LEAGUE_LEVEL: u8 = 60;

/// The League's rooms in their order, who stands in each, and the flag his defeat sets (include/constants/flags.h 1244-1248:
/// FLAG_DEFEATED_LORELEI 0x4B8 to FLAG_DEFEATED_LANCE 0x4BB; each room's door opens on it, PokemonLeague_LoreleisRoom scripts.inc 15).
const ROOMS: [(&str, &str, u16); 4] = [("league_lorelei", "Lorelei", 0x4b8), ("league_bruno", "Bruno", 0x4b9), ("league_agatha", "Agatha", 0x4ba), ("league_lance", "Lance", 0x4bb)];
const CHAMPION_ROOM: &str = "league_champion";

/// The League walked again after a loss in it. A white-out in the League wakes the player at the Plateau's Center (FireRed's DoWhiteOut,
/// overworld.c 250-252, also clears the four's defeat flags: EventScript_ResetEliteFour, hall_of_fame.inc 24-36), and the act in hand is
/// still the room the fight was lost in (K20.2 on f7d0450, LANCE: "on the way to league_lance ... first steps None", for the rest of the
/// clock): no way leads there at once, the rooms are walked one after another. From `here`, toward the room the act names (`act_map`):
/// the next room in order, or the one who stands in this room while his defeat flag is not set. None when the act's own room is the
/// next one (the act plays as written), or the act is not in the League.
pub(super) fn league_detour(here: &str, act_map: &str, defeated: impl Fn(u16) -> bool) -> Option<Act> {
    let order = |m: &str| ROOMS.iter().position(|r| r.0 == m).or_else(|| (m == CHAMPION_ROOM).then_some(ROOMS.len()));
    let target = order(act_map)?;
    let next = match ROOMS.iter().position(|r| r.0 == here) {
        Some(h) if !defeated(ROOMS[h].2) => return (h < target).then_some(Act::Talk(ROOMS[h].0, ROOMS[h].1)),
        Some(h) => h + 1,
        None if here == CHAMPION_ROOM => return None,
        None => 0,
    };
    (next < target).then(|| Act::Go(ROOMS[next].0, None))
}

/// A line the game (or a battle) said, lower case, a line break a space.
fn said(w: &Seen, words: &str) -> bool {
    w.said.iter().any(|l| l.contains(words))
}

/// A beat that is a way into a map, sailed with SURF.
macro_rules! sail {
    ($name:expr, $map:expr) => {
        Beat { name: $name, reached: |w| w.s.game.map == $map, acts: &[Act::Sail($map, None)] }
    };
}

/// A room of the League: the way in.
macro_rules! enter {
    ($name:expr, $map:expr) => {
        Beat { name: $name, reached: |w| w.s.game.map == $map, acts: &[Act::Go($map, None)] }
    };
}

/// A room of the League: the one who stands in it, beaten (a trainer battle on the room's map).
macro_rules! beaten {
    ($name:expr, $map:expr, $who:expr, $key:expr) => {
        Beat { name: $name, reached: |w| won(w.session, $key), acts: &[Act::Talk($map, $who)] }
    };
}

pub(super) const BEATS: &[Beat] = &[
    // ---- Viridian City and the EARTHBADGE: seven badges open the Gym; GIOVANNI's KANGASKHAN Mega Evolves (the Key Stone is held).
    // The leg starts here in a process of its own (K18): the Heal names the Center a weak player goes back to, which no later act of the leg did.
    Beat { name: "Pallet Town by sea", reached: |w| w.s.game.map == "pallet", acts: &[Act::Heal("cinnabar_center"), Act::Sail("pallet", None)] },
    // "Pallet Town by sea" is reached on Pallet's water (K18.1 on b2f8131, BUG-d8e47611: at (10, 19), height 1, still surfing), where no
    // way on foot begins: the way on to Viridian lands first.
    sail!("Viridian City", "viridian"),
    Beat {
        name: "GIOVANNI's EARTHBADGE and TM26 (his KANGASKHAN Mega Evolves)",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 7) && has_item(w.session, "ITEM_TM26"),
        acts: &[Act::Go("viridian_gym", None), Act::Heal("viridian_center"), Act::Talk("viridian_gym", "Giovanni")],
    },
    // ---- Route 22: GIOVANNI's defeat makes the rival wait at the gate (his second fight, after the first on the way to Viridian's Forest).
    Beat { name: "Route 22's rival, the second fight", reached: |w| won(w.session, "TRAINER_RIVAL_ROUTE22_LATE_CHARMANDER"), acts: &[Act::Heal("viridian_center"), Act::Go("route22", Some((33, 5)))] },
    // ---- Route 23: the seven guards, then Victory Road. The way crosses water: SURF.
    Beat { name: "Victory Road's 1F (the seven guards of Route 23 passed)", reached: |w| w.s.game.map == "victory_road_1f", acts: &[Act::Sail("victory_road_1f", None)] },
    Beat { name: "Victory Road's 2F (the 1F's boulder on its switch)", reached: |w| w.s.game.map == "victory_road_2f", acts: &[Act::Push("victory_road_1f"), Act::Go("victory_road_2f", None)] },
    Beat { name: "Victory Road's 3F (the 2F's boulders on their switches)", reached: |w| w.s.game.map == "victory_road_3f", acts: &[Act::Push("victory_road_2f"), Act::Go("victory_road_3f", None)] },
    // The way out is behind the 2F's second barrier (VictoryRoad_2F scripts.inc: FloorSwitch2 at (14, 19) opens (33, 16) and (33, 17)), and
    // its boulder is the 3F's (33, 18) pushed down the hole at (34, 18): it falls to the 2F's (33, 19) (FLAG_HIDE_VICTORY_ROAD_2F_BOULDER),
    // from where it is pushed west onto the switch. K19.2 on 7e8fc02 (BUG-a8d01daf) pushed only the 3F's (32, 5) onto its switch (7, 7),
    // found no push of (33, 18) from there and stood at (5, 7) with no way. That boulder's part of the floor (x 19 to 34, y 16 to 19) is
    // reached only through the 3F's own barrier at (12, 12) and (12, 13), which its switch opens (K19.3 on dc40289, BUG-be27cf00, walking
    // there first, found no way from (34, 9)): so the 3F's switch first, then beside (33, 18), its push down the hole, then the 2F's switch.
    Beat {
        name: "The Indigo Plateau (the 3F's boulder on its switch)",
        reached: |w| w.s.game.map == "indigo_plateau",
        acts: &[
            Act::Push("victory_road_3f"),
            Act::Go("victory_road_3f", Some((32, 17))),
            Act::Push("victory_road_3f"),
            Act::Push("victory_road_2f"),
            Act::Go("indigo_plateau", None),
        ],
    },
    // ---- The Plateau's Center: healed, the lead trained for the League (LANCE's highest is 60, the Champion's 63).
    Beat { name: "The Indigo Plateau's Center", reached: |w| w.s.game.map == "indigo_center" && healthy(w.session), acts: &[Act::Go("indigo_center", None), Act::Heal("indigo_center")] },
    Beat {
        name: "The lead trained for the League",
        reached: |w| w.s.game.map == "indigo_center" && healthy(w.session) && w.session.state.party.first().is_some_and(|m| m.level >= LEAGUE_LEVEL),
        acts: &[Act::Train("victory_road_1f", Goal::Level(LEAGUE_LEVEL), "indigo_center"), Act::Heal("indigo_center")],
    },
    // ---- The League: the door guard lets a player with eight badges through; each room's door opens on its beaten trainer.
    enter!("LORELEI's room", "league_lorelei"),
    beaten!("LORELEI beaten", "league_lorelei", "Lorelei", "TRAINER_ELITE_FOUR_LORELEI"),
    enter!("BRUNO's room", "league_bruno"),
    beaten!("BRUNO beaten (his PINSIR Mega Evolves)", "league_bruno", "Bruno", "TRAINER_ELITE_FOUR_BRUNO"),
    enter!("AGATHA's room", "league_agatha"),
    beaten!("AGATHA beaten", "league_agatha", "Agatha", "TRAINER_ELITE_FOUR_AGATHA"),
    enter!("LANCE's room", "league_lance"),
    beaten!("LANCE beaten (one of his three Megas)", "league_lance", "Lance", "TRAINER_ELITE_FOUR_LANCE"),
    // ---- The Champion: the room's scene walks the player in and the rival fights at once; OAK comes in, and the way goes on to the Hall of Fame.
    // The rival's win is read with the game-clear flag too: EnterHallOfFame's EventScript_SetDefeatedEliteFourFlagsVars calls
    // EventScript_ResetEliteFour (hall_of_fame.inc 1-3, 24-36), which clears TRAINER_CHAMPION_FIRST_*, and the HALL OF FAME's script runs on to
    // Pallet Town with no free frame between, so the trainer flag alone was never seen (K20.5 on 7b2f8a9: the Champion beaten, the credits rolled,
    // and the run stood at Pallet Town on this beat).
    Beat { name: "The Champion's room, the rival fought", reached: |w| won(w.session, "TRAINER_CHAMPION_FIRST_CHARMANDER") || w.session.state.events.flag_get(0x82c), acts: &[Act::Go("league_champion", None)] },
    // A beat is reached only on a frame with no line, script or fade (`story_smoke::beat_is_reached`), and EnterHallOfFame's script runs on through the
    // HALL OF FAME's pages and the warp to the Plateau's door, and DoCredits' through the roll and the warp to Pallet Town, with no such frame on the Hall's
    // or the Plateau's map: so these two beats name what the game keeps, FLAG_SYS_GAME_CLEAR (0x82C, set by EnterHallOfFame) and the credits' last line
    // said, and are reached on the first free frame after, at Pallet Town (the beat after them names that map).
    Beat { name: "The Hall of Fame", reached: |w| w.session.state.events.flag_get(0x82c), acts: &[] },
    // ---- The Hall of Fame's pages, the warp to the Plateau's door, the credits' scene there, and the walk home.
    Beat { name: "The HALL OF FAME's words", reached: |w| said(w, "hall of fame"), acts: &[] },
    Beat { name: "The credits at the Plateau's door", reached: |w| said(w, "thank you for playing"), acts: &[] },
    Beat { name: "Home in Pallet Town after the credits", reached: |w| w.s.game.map == "pallet", acts: &[] },
];

