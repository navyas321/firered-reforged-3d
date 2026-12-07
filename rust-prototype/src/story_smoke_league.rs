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
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy};

/// The Champion's highest Pokemon is 63 and LANCE's 60: the lead trains to this at the Plateau before the League.
const LEAGUE_LEVEL: u8 = 60;

/// How many trainer battles the map has seen (the smoke's own list of the maps trainer battles were fought on).
fn fights(w: &Seen, map: &str) -> usize {
    w.fought.iter().filter(|m| m.as_str() == map).count()
}

/// A line the game (or a battle) said, lower case, a line break a space.
fn said(w: &Seen, words: &str) -> bool {
    w.said.iter().any(|l| l.contains(words))
}

/// A beat that is a way into a map, walked on foot.
macro_rules! into {
    ($name:expr, $map:expr) => {
        Beat { name: $name, reached: |w| w.s.game.map == $map, acts: &[Act::Go($map, None)] }
    };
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
    ($name:expr, $map:expr, $who:expr) => {
        Beat { name: $name, reached: |w| fights(w, $map) > 0, acts: &[Act::Talk($map, $who)] }
    };
}

pub(super) const BEATS: &[Beat] = &[
    // ---- Viridian City and the EARTHBADGE: seven badges open the Gym; GIOVANNI's KANGASKHAN Mega Evolves (the Key Stone is held).
    sail!("Pallet Town by sea", "pallet"),
    into!("Viridian City", "viridian"),
    Beat {
        name: "GIOVANNI's EARTHBADGE and TM26 (his KANGASKHAN Mega Evolves)",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 7) && has_item(w.session, "ITEM_TM26"),
        acts: &[Act::Go("viridian_gym", None), Act::Heal("viridian_center"), Act::Talk("viridian_gym", "Giovanni")],
    },
    // ---- Route 22: GIOVANNI's defeat makes the rival wait at the gate (his second fight, after the first on the way to Viridian's Forest).
    Beat { name: "Route 22's rival, the second fight", reached: |w| fights(w, "route22") >= 2, acts: &[Act::Go("route22", Some((33, 5)))] },
    // ---- Route 23: the seven guards, then Victory Road. The way crosses water: SURF.
    Beat { name: "Victory Road's 1F (the seven guards of Route 23 passed)", reached: |w| w.s.game.map == "victory_road_1f", acts: &[Act::Sail("victory_road_1f", None)] },
    Beat { name: "Victory Road's 2F (the 1F's boulder on its switch)", reached: |w| w.s.game.map == "victory_road_2f", acts: &[Act::Push("victory_road_1f"), Act::Go("victory_road_2f", None)] },
    Beat { name: "Victory Road's 3F (the 2F's boulders on their switches)", reached: |w| w.s.game.map == "victory_road_3f", acts: &[Act::Push("victory_road_2f"), Act::Go("victory_road_3f", None)] },
    Beat { name: "The Indigo Plateau (the 3F's boulder on its switch)", reached: |w| w.s.game.map == "indigo_plateau", acts: &[Act::Push("victory_road_3f"), Act::Go("indigo_plateau", None)] },
    // ---- The Plateau's Center: healed, the lead trained for the League (LANCE's highest is 60, the Champion's 63).
    Beat { name: "The Indigo Plateau's Center", reached: |w| w.s.game.map == "indigo_center" && healthy(w.session), acts: &[Act::Go("indigo_center", None), Act::Heal("indigo_center")] },
    Beat {
        name: "The lead trained for the League",
        reached: |w| w.s.game.map == "indigo_center" && healthy(w.session) && w.session.state.party.first().is_some_and(|m| m.level >= LEAGUE_LEVEL),
        acts: &[Act::Train("victory_road_1f", Goal::Level(LEAGUE_LEVEL), "indigo_center"), Act::Heal("indigo_center")],
    },
    // ---- The League: the door guard lets a player with eight badges through; each room's door opens on its beaten trainer.
    enter!("LORELEI's room", "league_lorelei"),
    beaten!("LORELEI beaten", "league_lorelei", "Lorelei"),
    enter!("BRUNO's room", "league_bruno"),
    beaten!("BRUNO beaten (his PINSIR Mega Evolves)", "league_bruno", "Bruno"),
    enter!("AGATHA's room", "league_agatha"),
    beaten!("AGATHA beaten", "league_agatha", "Agatha"),
    enter!("LANCE's room", "league_lance"),
    beaten!("LANCE beaten (one of his three Megas)", "league_lance", "Lance"),
    // ---- The Champion: the room's scene walks the player in and the rival fights at once; OAK comes in, and the way goes on to the Hall of Fame.
    Beat { name: "The Champion's room, the rival fought", reached: |w| fights(w, "league_champion") > 0, acts: &[Act::Go("league_champion", None)] },
    Beat { name: "The Hall of Fame", reached: |w| w.s.game.map == "hall_of_fame", acts: &[] },
    // ---- The Hall of Fame's pages, the warp to the Plateau's door, the credits' scene there, and the walk home.
    Beat { name: "The HALL OF FAME's words", reached: |w| said(w, "hall of fame"), acts: &[] },
    Beat { name: "The credits at the Plateau's door", reached: |w| w.s.game.map == "indigo_plateau" && said(w, "thank you for playing"), acts: &[] },
    Beat { name: "Home in Pallet Town after the credits", reached: |w| w.s.game.map == "pallet", acts: &[] },
];
