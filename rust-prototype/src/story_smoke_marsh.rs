//! The story smoke's sixth half (0.19.0, story stretch 6): from the Safari Zone's story items to SABRINA's MARSHBADGE. It starts from the
//! state the fifth half leaves (`FR3D_STORY_FROM=<the state>` with `FR3D_STORY_AFTER=the warden's HM04`), like every half, and plays as the
//! others do: each beat is known from what the game shows (the map the player stands on, the BAG, the team, a trainer beaten, a line the
//! game said), never from a variable, and nothing is set or placed by hand.
//!
//! The way is FireRed's: back to Celadon City for the TEA of the Condominiums' woman, the gate of Route 7 that takes it, Saffron City, its
//! Center, the Fighting Dojo (its four BLACK BELTS, MASTER KOICHI and FireRed's choice of HITMONLEE or HITMONCHAN: the one not taken waits for the League), MR.
//! PSYCHIC's TM29, then Silph Co.: the CARD KEY on 5F, the lift (a floor chosen from the list by the arrow keys, Act::Lift) to 7F for the
//! rival and the LAPRAS, to 11F for GIOVANNI and the president's MASTER BALL, and SABRINA's gym with its warp pads. The lead trains to the
//! level of what it meets by the one rule of G-2 (SABRINA's ALAKAZAM, 43, is the highest of the stretch), and heals at a Center.
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy};

/// SABRINA's highest Pokemon (43): the level the lead trains to before Saffron (G-2). The rival's partner (40) and GIOVANNI's NIDOQUEEN
/// (41) are below it.
const SABRINA: &str = "TRAINER_LEADER_SABRINA";

/// The team or the boxes hold a Pokemon of this kind (the Dojo's fighter, the LAPRAS: a full team sends the gift to a box).
fn owns(w: &Seen, kind: &str) -> bool {
    let data = &w.session.data;
    w.session.state.party.iter().any(|m| data.species_id_name(m.species) == kind)
        || w.session.state.storage.boxes.iter().flatten().flatten().any(|m| data.species_id_name(m.species) == kind)
}

/// Every trainer of the map (and there is one at least) is beaten.
fn all_beaten(w: &Seen, map: &str) -> bool {
    let trainers = w.field.stands_on(map, &w.session.state);
    !trainers.is_empty() && trainers.iter().all(|t| w.session.state.events.flag_get(0x500 + t.trainer))
}

/// A beat that is a way into a map, walked after the lead is healed and trained: the Center, the grass, the leader or the way.
macro_rules! into {
    ($name:expr, $map:expr) => {
        Beat { name: $name, reached: |w| w.s.game.map == $map, acts: &[Act::Go($map, None)] }
    };
}

/// FLAG_FOUGHT_ZAPDOS (flags.h 730, 0x2BF): PowerPlant scripts.inc 57 and 62 set it only once the battle is over (not when the bird was run from).
const FLAG_FOUGHT_ZAPDOS: u16 = 0x2BF;

pub(super) const BEATS: &[Beat] = &[
    // ---- The TEA (Celadon City's Condominiums), the lead trained, and the gate of Route 7 that takes the TEA (the four gates open together).
    Beat {
        name: "The TEA from the Condominiums' woman",
        reached: |w| has_item(w.session, "ITEM_TEA"),
        acts: &[Act::Go("celadon_condo_1f", None), Act::Talk("celadon_condo_1f", "TeaWoman")],
    },
    Beat {
        name: "Saffron City, through the gate that takes the TEA",
        reached: |w| w.s.game.map == "saffron",
        acts: &[Act::Heal("celadon_center"), Act::Train("route7", Goal::Leader(SABRINA), "celadon_center"), Act::Heal("celadon_center"), Act::Go("saffron", None)],
    },
    Beat { name: "Healed at Saffron's Center", reached: |w| w.s.game.map == "saffron_center" && healthy(w.session), acts: &[Act::Go("saffron_center", None), Act::Heal("saffron_center")] },
    // ---- The Fighting Dojo: four BLACK BELTS and MASTER KOICHI, then one of the two fighters (the second waits for the League).
    Beat { name: "The Fighting Dojo's five trainers beaten", reached: |w| all_beaten(w, "saffron_dojo"), acts: &[Act::Go("saffron_dojo", None), Act::Spar] },
    // FireRed's choice stays: the player takes HITMONLEE or HITMONCHAN (the script refuses the second ball, "better not get greedy"); the one
    // not taken is the second fighter that waits for the League (PX-4). The smoke takes the first ball's offer.
    Beat {
        name: "HITMONLEE or HITMONCHAN from the Dojo (one of the two)",
        reached: |w| owns(w, "HITMONLEE") || owns(w, "HITMONCHAN"),
        acts: &[Act::Answer(true), Act::Talk("saffron_dojo", "HitmonleeBall")],
    },
    Beat { name: "MR. PSYCHIC's TM29", reached: |w| has_item(w.session, "ITEM_TM29"), acts: &[Act::Go("saffron_mr_psychic", None), Act::Talk("saffron_mr_psychic", "MrPsychic")] },
    // ---- Silph Co.: 1F, the CARD KEY on 5F (a floor's trainers who see the player are fought on the way).
    into!("Silph Co.'s 1F", "silph_co_1f"),
    Beat { name: "The CARD KEY on 5F", reached: |w| has_item(w.session, "ITEM_CARD_KEY"), acts: &[Act::Go("silph_co_5f", None), Act::Take("ItemCardKey")] },
    // ---- The lift to 7F: the rival at the west end (his trigger cells are (2, 4) and (2, 5) while the floor is his), then the LAPRAS.
    // Out of the lift by its door (Act::LiftDoor), as the Rocket Hideout's lift: the way-finder has no way to a floor through the door, whose
    // warp goes where the floor chosen set it (K14.4, BUG-7500a0e8: the dynamic warp was 7F, and a Go to 7F stood at the panel).
    Beat {
        name: "The lift to 7F",
        reached: |w| w.s.game.map == "silph_co_7f",
        acts: &[Act::Go("silph_co_elevator", None), Act::Lift("silph_co_7f"), Act::LiftDoor],
    },
    // The rival's Mega row (E3, trainers 432 to 434) waits for work/mega-part-2 (#439) to merge into next/0.17.0; its rule is decided (D-289): his
    // partner at 40 is BLASTOISE (432), VENUSAUR (433) or CHARIZARD (434), and the CHARIZARD holds CHARIZARD X (distinct from Y, the best-looking).
    // His room at 7F's west end (x 0-5, y 4-9) has no walking way in: its ways in are the warp pads from 3F (13, 14) to (5, 4) and from 11F
    // (2, 5) to (5, 8) (SilphCo_3F, SilphCo_7F map.json). 3F's pad stands in the room between its CARD KEY doors (silphco_doors.inc 27-42):
    // Door2 opens it from the hall, and the way-finder walks 7F's stairs down to 3F, the pad and the room to (2, 4). 7F's own doors do not
    // lead there (K14.5, BUG-be766524: all three read, no way to (2, 4)).
    Beat {
        name: "The rival on 7F",
        reached: |w| super::story_smoke::won(w.session, "TRAINER_RIVAL_SILPH_CHARMANDER"),
        acts: &[Act::Read("silph_co_3f", "Door2"), Act::Go("silph_co_7f", Some((2, 4)))],
    },
    Beat { name: "LAPRAS from Silph Co.", reached: |w| owns(w, "LAPRAS"), acts: &[Act::Talk("silph_co_7f", "LaprasGuy")] },
    // ---- 11F: GIOVANNI at the two trigger cells behind the door, then the president's MASTER BALL. His boardroom's one way in is the CARD
    // KEY door at (5, 16) (silphco_doors.inc 173-177), from 11F's west strip, and that strip is reached only by 7F's pad (5, 8) to (2, 5):
    // the lift and the stairs open on 11F's east side, which leads to neither (SilphCo_11F map). From the rival's room the pad is beside him.
    Beat {
        name: "Into 11F by 7F's pad",
        reached: |w| w.s.game.map == "silph_co_11f",
        acts: &[Act::Go("silph_co_11f", Some((2, 6)))],
    },
    Beat {
        name: "GIOVANNI on 11F",
        reached: |w| super::story_smoke::won(w.session, "TRAINER_BOSS_GIOVANNI_2"),
        acts: &[Act::Read("silph_co_11f", "Door"), Act::Go("silph_co_11f", Some((5, 15)))],
    },
    Beat { name: "The president's MASTER BALL", reached: |w| has_item(w.session, "ITEM_MASTER_BALL"), acts: &[Act::Talk("silph_co_11f", "President")] },
    // ---- SABRINA's gym: seven trainers behind the warp pads, then the MARSHBADGE and TM04.
    Beat {
        name: "Into Saffron's Gym",
        reached: |w| w.s.game.map == "saffron_gym",
        acts: &[Act::Go("saffron", None), Act::Heal("saffron_center"), Act::Go("saffron_gym", None)],
    },
    Beat { name: "The Saffron Gym's seven trainers beaten", reached: |w| all_beaten_but_the_leader(w), acts: &[Act::Spar] },
    Beat {
        name: "SABRINA's MARSHBADGE and TM04",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 5) && has_item(w.session, "ITEM_TM04"),
        acts: &[Act::Buy("saffron_mart"), Act::Heal("saffron_center"), Act::Talk("saffron_gym", "Sabrina")],
    },
    into!("Out of the gym into Saffron City", "saffron"),
    // ---- The Power Plant (Route 10's far bank, over water: the way is `Act::Sail`, with SURF from the warden's HM03, K12): the two ELECTRODE static battles and ZAPDOS at level 50
    // (`special StartLegendaryBattle`); every battle is the smoke's own (first move), the lead trained to 50 first.
    Beat {
        name: "The Power Plant",
        reached: |w| w.s.game.map == "power_plant",
        acts: &[Act::Buy("saffron_mart"), Act::Heal("saffron_center"), Act::Train("route7", Goal::Level(50), "saffron_center"), Act::Heal("saffron_center"), Act::Go("route10", None), Act::Sail("power_plant", None)],
    },
    Beat {
        name: "The two ELECTRODE",
        reached: |w| gone_both(w, "power_plant", "Electrode"),
        acts: &[Act::Meet("power_plant", "Electrode1"), Act::Meet("power_plant", "Electrode2")],
    },
    Beat { name: "ZAPDOS at level 50", reached: |w| w.session.state.events.flag_get(FLAG_FOUGHT_ZAPDOS), acts: &[Act::Meet("power_plant", "Zapdos")] },
];

/// Both static battles of the map with scripts ending so were fought (their objects are gone, or the battle's lines were said).
fn gone_both(w: &Seen, map: &str, script: &str) -> bool {
    w.s.game.map == map
        && w.field.actors.map == map
        && w.field.actors.actors.iter().filter(|a| a.object.script.contains(script)).all(|a| !a.present)
}

/// Every trainer of the Saffron Gym but its leader is beaten (the leader is fought by his own beat).
fn all_beaten_but_the_leader(w: &Seen) -> bool {
    let trainers = w.field.stands_on("saffron_gym", &w.session.state);
    let others: Vec<_> = trainers.iter().filter(|t| !t.script.ends_with("Sabrina")).collect();
    !others.is_empty() && others.iter().all(|t| w.session.state.events.flag_get(0x500 + t.trainer))
}
