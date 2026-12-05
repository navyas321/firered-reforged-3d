//! The story smoke's seventh half (0.19.0, story stretch 7): from SABRINA's MARSHBADGE over the sea to BLAINE's VOLCANOBADGE. It starts from
//! the state the sixth half leaves (`FR3D_STORY_FROM=<the state>` with `FR3D_STORY_AFTER=Out of the gym into Saffron City`), like every half,
//! and plays as the others do: each beat is known from what the game shows (the map the player stands on, the BAG, the team, a trainer
//! beaten, a line the game said or the battle's log), never from a variable, and nothing is set or placed by hand. The two exceptions are
//! named where they are: the flag of ARTICUNO's battle (a wild battle leaves nothing else to see) and the SURF the half starts with.
//!
//! The way is FireRed's: Fuchsia City, then SURF over Routes 19 and 20 (`Act::Sail`: face the water, A, the answer YES), the Seafoam
//! Islands down to ARTICUNO on B4F, Cinnabar Island, the Pokemon Mansion (its statues turned by `Act::Unlock` until a way to the B1F's
//! SECRET KEY is open), the Lab (the DOME FOSSIL taken at Mt. Moon is revived: the Lab is left and entered again, as the Entrance's
//! OnTransition wants), BLAINE's quiz (`Act::Unlock` reads the machines until a way to him is open; a right answer or the paired trainer
//! opens each door), the VOLCANOBADGE and TM38, and BILL's scene outside the Gym.
//!
//! What the smoke does NOT walk, and why (the unit tests and the proof pictures carry them): the boulders of the Seafoam Islands are not
//! pushed (a solver act is its own piece: the walk goes by the stairs and the water), the second fossil and the second fighter come after
//! the League (own_scenes.rs tests), and the first Sevii visit is not in the game (BILL's YES ends at "not sailing yet").
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy};

/// BLAINE's highest Pokemon is 47 (CHARIZARD Y in place of ARCANINE, D-289); ARTICUNO is 50: the lead trains to 50 once, before the sea.
const ARTICUNO_LEVEL: u8 = 50;

/// The Mansion's four floors, and the Gym: the maps whose switches and machines `Act::Unlock` reads.
const MANSION: &[&str] = &["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"];
const GYM: &[&str] = &["cinnabar_gym"];

/// The team or the boxes hold a Pokemon of this kind (the revived KABUTO: a full team sends the gift to a box).
fn owns(w: &Seen, kind: &str) -> bool {
    let data = &w.session.data;
    w.session.state.party.iter().any(|m| data.species_id_name(m.species) == kind)
        || w.session.state.storage.boxes.iter().flatten().flatten().any(|m| data.species_id_name(m.species) == kind)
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

pub(super) const BEATS: &[Beat] = &[
    // ---- The half starts with SURF (HM03 from the Safari Zone's secret house) and the SOULBADGE; the lead trains to ARTICUNO's level.
    Beat { name: "SURF's HM is in the BAG", reached: |w| has_item(w.session, "ITEM_HM03"), acts: &[] },
    Beat {
        name: "Fuchsia City, the lead trained for the sea",
        reached: |w| w.s.game.map == "fuchsia",
        acts: &[Act::Heal("saffron_center"), Act::Train("route7", Goal::Level(ARTICUNO_LEVEL), "saffron_center"), Act::Heal("saffron_center"), Act::Go("fuchsia", None)],
    },
    Beat { name: "Healed at Fuchsia's Center", reached: |w| w.s.game.map == "fuchsia_center" && healthy(w.session), acts: &[Act::Go("fuchsia_center", None), Act::Heal("fuchsia_center")] },
    // ---- The sea: Route 19 (its swimmers see the player on the water), Route 20 and the cave in its cliff.
    sail!("Route 19 by sea", "route19"),
    sail!("Route 20 by sea", "route20"),
    sail!("The Seafoam Islands' 1F", "seafoam_islands_1f"),
    sail!("Down to the Seafoam Islands' B4F", "seafoam_islands_b4f"),
    // ARTICUNO (level 50, a fixed battle): its battle leaves no line and no trainer; its own flag (FLAG_FOUGHT_ARTICUNO, 0x2BE) is the witness.
    Beat {
        name: "ARTICUNO fought on B4F",
        reached: |w| w.session.state.events.flag_get(0x2BE),
        acts: &[Act::Sail("seafoam_islands_b4f", Some("Articuno")), Act::Talk("seafoam_islands_b4f", "Articuno")],
    },
    sail!("Cinnabar Island by sea", "cinnabar_island"),
    Beat { name: "Healed at Cinnabar's Center", reached: |w| w.s.game.map == "cinnabar_center" && healthy(w.session), acts: &[Act::Go("cinnabar_center", None), Act::Heal("cinnabar_center")] },
    // ---- The Pokemon Mansion: its trainers, its statues and the SECRET KEY on B1F.
    into!("Into the Pokemon Mansion's 1F", "pokemon_mansion_1f"),
    Beat {
        name: "The Mansion's SECRET KEY",
        reached: |w| has_item(w.session, "ITEM_SECRET_KEY"),
        acts: &[Act::Unlock(MANSION, "Statue", "pokemon_mansion_b1f", Some("ItemSecretKey")), Act::Take("ItemSecretKey")],
    },
    // ---- The Lab: the DOME FOSSIL from Mt. Moon is handed over (YES), the Lab is left and entered again, and KABUTO is given.
    Beat { name: "Out to Cinnabar Island with the SECRET KEY", reached: |w| w.s.game.map == "cinnabar_island" && has_item(w.session, "ITEM_SECRET_KEY"), acts: &[Act::Go("cinnabar_island", None)] },
    Beat {
        name: "The DOME FOSSIL handed to the Lab",
        reached: |w| !has_item(w.session, "ITEM_DOME_FOSSIL") && said(w, "you go for walk a little while"),
        acts: &[Act::Answer(true), Act::Go("cinnabar_lab_experiment_room", None), Act::Talk("cinnabar_lab_experiment_room", "FossilScientist")],
    },
    Beat {
        name: "KABUTO given back by the Lab",
        reached: |w| owns(w, "KABUTO"),
        acts: &[Act::Go("cinnabar_island", None), Act::Go("cinnabar_lab_experiment_room", None), Act::Talk("cinnabar_lab_experiment_room", "FossilScientist")],
    },
    // ---- BLAINE's Gym: the door opens when Cinnabar is entered with the SECRET KEY; the machines are answered until a way to him is open.
    Beat { name: "Into Cinnabar's Gym", reached: |w| w.s.game.map == "cinnabar_gym", acts: &[Act::Go("cinnabar_island", None), Act::Heal("cinnabar_center"), Act::Go("cinnabar_gym", None)] },
    Beat {
        name: "BLAINE's VOLCANOBADGE and TM38 (his CHARIZARD Mega Evolves)",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 6) && has_item(w.session, "ITEM_TM38") && said(w, "mega evolved into"),
        acts: &[Act::Unlock(GYM, "Quiz", "cinnabar_gym", Some("Blaine")), Act::Heal("cinnabar_center"), Act::Talk("cinnabar_gym", "Blaine")],
    },
    // ---- BILL's scene as the player comes out (VAR_MAP_SCENE_CINNABAR_ISLAND 1): the YES ends at the line that the ferry is not sailing yet.
    Beat {
        name: "BILL's offer on Cinnabar Island: the ferry is not sailing yet",
        reached: |w| said(w, "sevii islands yet"),
        acts: &[Act::Answer(true), Act::Go("cinnabar_island", None)],
    },
];
