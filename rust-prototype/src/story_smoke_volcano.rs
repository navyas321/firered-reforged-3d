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
//! The Seafoam Islands' boulders are pushed as FireRed's solution has it (`Act::Push`, story_smoke_boulders.rs: the two boulders of each
//! floor into its two holes), so the current of B4F is plugged and ARTICUNO is reached on the water the player walks.
//!
//! What the smoke does NOT walk, and why (the unit tests and the proof pictures carry them): the second fossil and the second fighter come
//! after the League (own_scenes.rs tests), and the first Sevii visit is not in the game (BILL's YES ends at "not sailing yet").
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy};

/// BLAINE's highest Pokemon is 47 (CHARIZARD Y in place of ARCANINE, D-289); ARTICUNO is 50: the lead trains to 50 once, before the sea.
const ARTICUNO_LEVEL: u8 = 50;

/// The B4F's two boulders' hiding flags (include/constants/flags.h): a B3F boulder's fall clears one (its template's trainer-type field).
const FLAG_HIDE_SEAFOAM_B4F_BOULDER_1: u16 = 0x4C;
const FLAG_HIDE_SEAFOAM_B4F_BOULDER_2: u16 = 0x4D;

/// The Mansion's four floors, and the Gym: the maps whose switches and machines `Act::Unlock` reads.
const MANSION: &[&str] = &["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"];
const GYM: &[&str] = &["cinnabar_gym"];

/// The team or the boxes hold a Pokemon of this kind (the revived KABUTO: a full team sends the gift to a box).
fn owns(w: &Seen, kind: &str) -> bool {
    let data = &w.session.data;
    w.session.state.party.iter().any(|m| data.species_id_name(m.species) == kind)
        || w.session.state.storage.boxes.iter().flatten().flatten().any(|m| data.species_id_name(m.species) == kind)
}

/// The room the player stands in still has a boulder to push (one not yet through a hole).
fn boulders_left(w: &Seen, map: &str) -> bool {
    w.s.game.map == map && boulders_in(&w.field.actors, map)
}

/// A boulder of `map` is still in the room: one of the field's own people, there (`present`), with the boulder's script. The field's
/// people are read, not the world's copy of the room: that copy is made again from them only while a script runs (field_screen.rs
/// `update`: with none running only the people's cells are synced, Actors::sync_fixture), so a boulder that fell through stays in it,
/// on its hole, until then (K16.3, BUG-08d25b3b: both of the 1F's boulders were down and the beat still saw them). Before the room's
/// people are made (`map` not yet theirs) none is known to be gone.
fn boulders_in(actors: &firered_native_prototype::actors::Actors, map: &str) -> bool {
    actors.map != map || actors.actors.iter().any(|a| a.present && a.object.script == "EventScript_StrengthBoulder")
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
    Beat { name: "SURF's and STRENGTH's HMs are in the BAG", reached: |w| has_item(w.session, "ITEM_HM03") && has_item(w.session, "ITEM_HM04"), acts: &[] },
    // K15 leaves the player in the Power Plant by ZAPDOS (story_smoke_marsh.rs), and its doors stand on Route 10's far bank (FireRed's
    // data/maps/PowerPlant/map.json warps to MAP_ROUTE10): a walk finds no way out, so the beat first sails back to Route 10's Center.
    Beat {
        name: "Fuchsia City, the lead trained for the sea",
        reached: |w| w.s.game.map == "fuchsia",
        acts: &[Act::Sail("route10_center", None), Act::Buy("saffron_mart"), Act::Heal("saffron_center"), Act::Train("route7", Goal::Level(ARTICUNO_LEVEL), "saffron_center"), Act::Heal("saffron_center"), Act::Go("fuchsia", None)],
    },
    Beat { name: "Healed at Fuchsia's Center", reached: |w| w.s.game.map == "fuchsia_center" && healthy(w.session), acts: &[Act::Go("fuchsia_center", None), Act::Heal("fuchsia_center")] },
    // ---- The sea: Route 19 (its swimmers see the player on the water), Route 20 and the cave in its cliff.
    sail!("Route 19 by sea", "route19"),
    sail!("Route 20 by sea", "route20"),
    sail!("The Seafoam Islands' 1F", "seafoam_islands_1f"),
    // FireRed's solution: on each floor the two boulders are pushed into the two holes; what falls from a floor shows a boulder on the one
    // below, and the last two, from B3F, plug B4F's current (SeafoamIslands_B4F_EventScript_CheckStoppedCurrent). Act::Push finds the pushes.
    Beat { name: "The 1F's boulders pushed into its holes", reached: |w| !boulders_left(w, "seafoam_islands_1f") && w.s.game.map == "seafoam_islands_1f", acts: &[Act::Push("seafoam_islands_1f")] },
    Beat { name: "Down to the Seafoam Islands' B1F", reached: |w| w.s.game.map == "seafoam_islands_b1f", acts: &[Act::Go("seafoam_islands_b1f", None)] },
    Beat { name: "The B1F's boulders pushed into its holes", reached: |w| !boulders_left(w, "seafoam_islands_b1f") && w.s.game.map == "seafoam_islands_b1f", acts: &[Act::Push("seafoam_islands_b1f")] },
    Beat { name: "Down to the Seafoam Islands' B2F", reached: |w| w.s.game.map == "seafoam_islands_b2f", acts: &[Act::Go("seafoam_islands_b2f", None)] },
    Beat { name: "The B2F's boulders pushed into its holes", reached: |w| !boulders_left(w, "seafoam_islands_b2f") && w.s.game.map == "seafoam_islands_b2f", acts: &[Act::Push("seafoam_islands_b2f")] },
    Beat { name: "Down to the Seafoam Islands' B3F", reached: |w| w.s.game.map == "seafoam_islands_b3f", acts: &[Act::Go("seafoam_islands_b3f", None)] },
    // B3F has four boulders and two holes, and only the two whose falls show the B4F's boulders count: B4F's current stops when both of
    // those are shown (SeafoamIslands_B4F_EventScript_CheckStoppedCurrent: FLAG_HIDE_SEAFOAM_B4F_BOULDER_1 and _2 clear, K16.6).
    Beat {
        name: "The B3F's boulders pushed into its holes",
        reached: |w| w.s.game.map == "seafoam_islands_b3f" && !w.session.state.events.flag_get(FLAG_HIDE_SEAFOAM_B4F_BOULDER_1) && !w.session.state.events.flag_get(FLAG_HIDE_SEAFOAM_B4F_BOULDER_2),
        acts: &[Act::Push("seafoam_islands_b3f")],
    },
    sail!("Down to the Seafoam Islands' B4F, its current plugged", "seafoam_islands_b4f"),
    // ARTICUNO (level 50, a fixed battle): its battle leaves no line and no trainer; its own flag (FLAG_FOUGHT_ARTICUNO, 0x2BE) is the witness.
    Beat {
        name: "ARTICUNO fought on B4F",
        reached: |w| w.session.state.events.flag_get(0x2BE),
        acts: &[Act::Sail("seafoam_islands_b4f", Some("Articuno")), Act::Talk("seafoam_islands_b4f", "Articuno")],
    },
    sail!("Cinnabar Island by sea", "cinnabar_island"),
    // "Cinnabar Island by sea" is reached on the island's water (K16.8: at 23,10, height 1, still surfing), where a walk finds no way
    // (route() has no water, BUG-3587b8d3): the way to the Center is sailed, the jump onto the land a step of it.
    Beat { name: "Healed at Cinnabar's Center", reached: |w| w.s.game.map == "cinnabar_center" && healthy(w.session), acts: &[Act::Sail("cinnabar_center", None), Act::Heal("cinnabar_center")] },
    // ---- The Pokemon Mansion: its trainers, its statues and the SECRET KEY on B1F.
    into!("Into the Pokemon Mansion's 1F", "pokemon_mansion_1f"),
    Beat {
        name: "The Mansion's SECRET KEY",
        reached: |w| has_item(w.session, "ITEM_SECRET_KEY"),
        acts: &[Act::Unlock(MANSION, "Statue", "pokemon_mansion_b1f", Some("ItemSecretKey")), Act::Take("ItemSecretKey")],
    },
    // ---- The Lab: the DOME FOSSIL from Mt. Moon is handed over (YES), the Lab is left and entered again, and KABUTO is given.
    // The way out runs through the same gates (K16.12 on 3d12dd7, BUG-60dd0f10: with the switch as the SECRET KEY's statue left it, B1F's
    // key room has no way to its stairs, and Act::Go stood): the statues are read again until a way out to the island is open.
    Beat {
        name: "Out to Cinnabar Island with the SECRET KEY",
        reached: |w| w.s.game.map == "cinnabar_island" && has_item(w.session, "ITEM_SECRET_KEY"),
        acts: &[Act::Unlock(MANSION, "Statue", "cinnabar_island", None)],
    },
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
    // His CHARIZARD Mega Evolves only for a player who holds the KEY STONE (mega_teams.rs row_for, MG-13b: BLAINE's row needs it); without
    // it he keeps FireRed's ARCANINE (K17.2 on 7c35224: the badge and TM38, no Mega line, from a made state with no KEY STONE).
    Beat {
        name: "BLAINE's VOLCANOBADGE and TM38 (his CHARIZARD Mega Evolves)",
        reached: |w| {
            w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 6)
                && has_item(w.session, "ITEM_TM38")
                && (said(w, "mega evolved into") || !has_item(w.session, "ITEM_KEY_STONE"))
        },
        acts: &[Act::Unlock(GYM, "Quiz", "cinnabar_gym", Some("Blaine")), Act::Heal("cinnabar_center"), Act::Talk("cinnabar_gym", "Blaine")],
    },
    // ---- BILL's scene as the player comes out (VAR_MAP_SCENE_CINNABAR_ISLAND 1): the offer is answered NO; he says he waits at the Center
    // (CinnabarIsland/scripts.inc DeclineSailToOneIsland sets the variable to 2 and shows him there). A YES would sail to One Island.
    Beat {
        name: "BILL's offer on Cinnabar Island: declined, he waits at the Center",
        reached: |w| said(w, "are you too busy"),
        acts: &[Act::Answer(false), Act::Go("cinnabar_island", None)],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::actors::{Actors, Data as ActorData};

    /// K16.3 (BUG-08d25b3b, on 8d80bf6 with #1160): both of the Seafoam Islands 1F's boulders went down their holes, and the beat "The 1F's
    /// boulders pushed into its holes" stood, because it read the world's copy of the room, which keeps a boulder that fell (only the
    /// people's cells are synced while no script runs). The field's own people say the boulders are gone.
    #[test]
    fn a_boulder_down_its_hole_is_gone_from_the_field_while_the_world_s_copy_keeps_it() {
        let core = firered_native_prototype::core::Data::source();
        let mut state = firered_native_prototype::core::State::new(&core, 42, 1234);
        // The imported world as it is, with every boulder (story_smoke_boulders.rs's test reads it so).
        let mut world: firered_native_prototype::World =
            serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).unwrap()).unwrap();
        let mut actors = Actors::default();
        assert!(boulders_in(&actors, "seafoam_islands_1f"), "before the room's people are made none is known gone");
        actors.load(&ActorData::source(), "seafoam_islands_1f", &state, &[]).unwrap();
        let ids: Vec<u16> = actors.actors.iter().filter(|a| a.present && a.object.script == "EventScript_StrengthBoulder").map(|a| a.object.local_id).collect();
        assert_eq!(ids.len(), 2, "the 1F has two boulders");
        assert!(boulders_in(&actors, "seafoam_islands_1f"));
        for id in &ids {
            actors.remove(*id, &mut state);
        }
        assert!(!boulders_in(&actors, "seafoam_islands_1f"), "both are down: none is left in the room");
        actors.sync_fixture(&mut world);
        let kept = world.map("seafoam_islands_1f").npcs.iter().filter(|n| n.pushable() && !n.invisible).count();
        assert_eq!(kept, 2, "the world's copy keeps them while no script runs, so the beat does not read it");
    }
}
