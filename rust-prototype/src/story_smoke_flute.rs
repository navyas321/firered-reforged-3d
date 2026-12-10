//! The story smoke's fourth half (0.16.0 R-12): from LT. SURGE's THUNDERBADGE to MR. FUJI's POKe FLUTE, ERIKA's RAINBOWBADGE and the two
//! SNORLAX. It starts from the state the third half leaves (`FR3D_STORY_FROM=<the state>` with `FR3D_STORY_AFTER=LT. SURGE's THUNDERBADGE
//! and TM34`), like every half, and plays as the others do: each beat is known from what the game shows (the map the player stands on,
//! the BAG, a person who is gone, a trainer beaten, a line the game said), never from a variable, and nothing is set or placed by hand.
//!
//! The way is FireRed's: the Cut tree on Route 9, Route 10 and the Rock Tunnel to Lavender Town; back by Route 8 and the Underground Path
//! to Celadon City; the Game Corner's poster, the Rocket Hideout down to GIOVANNI and the SILPH SCOPE; ERIKA (the gym's three trees cut
//! first); then the Pokemon Tower with the scope (the rival on 2F, the ghost on 6F, MR. FUJI on 7F), the FLUTE from his house, the SNORLAX
//! on Route 12 and the one on Route 16 woken with it. The lead trains to the level of what it meets by the one rule of G-2.
use super::story_smoke::{Act, Beat, Goal, Seen, has_item, healthy};

/// ERIKA's highest Pokemon (29), the Hideout's boss GIOVANNI (29) and the rival of the Tower (25): the levels the lead trains to (G-2).
const ERIKA: &str = "TRAINER_LEADER_ERIKA";
const GIOVANNI: &str = "TRAINER_BOSS_GIOVANNI";
const TOWER_RIVAL: &str = "TRAINER_RIVAL_POKEMON_TOWER_CHARMANDER";

/// A line the game said has these words in it (lower case).
fn said(w: &Seen, words: &str) -> bool {
    w.said.iter().any(|l| l.contains(words))
}

/// The person with a script ending so, on the map the player stands on, is gone (hidden or taken away).
fn gone(w: &Seen, map: &str, script: &str) -> bool {
    w.s.game.map == map && w.field.actors.map == map && w.field.actors.actors.iter().any(|a| a.object.script.ends_with(script) && !a.present)
}

/// How many of the people with a script ending so, on the map the player stands on, are gone.
fn gone_count(w: &Seen, map: &str, script: &str) -> usize {
    if w.s.game.map != map || w.field.actors.map != map {
        return 0;
    }
    w.field.actors.actors.iter().filter(|a| a.object.script.ends_with(script) && !a.present).count()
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

pub(super) const BEATS: &[Beat] = &[
    // ---- Lavender Town: Route 9 (its Cut tree), Route 10, the Rock Tunnel.
    // A Cut tree is hidden by a temporary flag (FLAG_TEMP_12): it grows back at every map load, so the one before Vermilion's Gym is in the
    // way again on the way out, and a player cuts it again (FireRed's own rule).
    Beat { name: "Vermilion's Cut tree cut again", reached: |w| gone(w, "vermilion", "CutTree"), acts: &[Act::Talk("vermilion", "CutTree")] },
    // The BICYCLE is earned as the game gives it (D-1019): the chairman of Vermilion's Fan Club hears you out (YES) and hands over the BIKE VOUCHER
    // (VermilionCity_PokemonFanClub/scripts.inc: ChairmanStory sets FLAG_GOT_BIKE_VOUCHER), the clerk of Cerulean's bike shop exchanges it
    // (CeruleanCity_BikeShop/scripts.inc: ExchangeBikeVoucher sets FLAG_GOT_BICYCLE and adds ITEM_BICYCLE). Cycling Road needs it.
    Beat { name: "The BIKE VOUCHER from the Fan Club's chairman", reached: |w| w.session.state.events.flag_get(0x241) && has_item(w.session, "ITEM_BIKE_VOUCHER"), acts: &[Act::Answer(true), Act::Talk("vermilion_fan_club", "Chairman")] },
    Beat { name: "The BICYCLE from Cerulean's bike shop", reached: |w| w.session.state.events.flag_get(0x271) && has_item(w.session, "ITEM_BICYCLE"), acts: &[Act::Talk("cerulean_bike_shop", "Clerk")] },
    Beat { name: "Route 9", reached: |w| w.s.game.map == "route9", acts: &[Act::Buy("vermilion_mart"), Act::Heal("vermilion_center"), Act::Go("route9", None)] },
    Beat { name: "Route 9's Cut tree cut", reached: |w| gone(w, "route9", "CutTree"), acts: &[Act::Talk("route9", "CutTree")] },
    Beat {
        name: "The Rock Tunnel",
        reached: |w| w.s.game.map == "rock_tunnel_1f",
        acts: &[Act::Buy("cerulean_mart"), Act::Heal("cerulean_center"), Act::Train("route9", Goal::Way("lavender"), "cerulean_center"), Act::Heal("cerulean_center"), Act::Go("rock_tunnel_1f", None)],
    },
    // A battle lost in the tunnel sends the player back to train on Route 9 (by battles, two levels past the lead's), then through again.
    Beat { name: "Lavender Town", reached: |w| w.s.game.map == "lavender", acts: &[Act::Train("route9", Goal::Way("lavender"), "cerulean_center"), Act::Go("lavender", None)] },
    Beat { name: "Healed at Lavender's Center", reached: |w| w.s.game.map == "lavender_center" && healthy(w.session), acts: &[Act::Go("lavender_center", None), Act::Heal("lavender_center")] },
    // ---- Celadon City: Route 8 (its trainers, the TWINS), the Underground Path, Route 7.
    Beat {
        name: "Route 8",
        reached: |w| w.s.game.map == "route8",
        acts: &[Act::Train("route10", Goal::Way("celadon"), "lavender_center"), Act::Heal("lavender_center"), Act::Go("route8", None)],
    },
    into!("The Underground Path under Route 8 and Route 7", "underground_path_east_west_tunnel"),
    into!("Celadon City", "celadon"),
    Beat { name: "Healed at Celadon's Center", reached: |w| w.s.game.map == "celadon_center" && healthy(w.session), acts: &[Act::Go("celadon_center", None), Act::Heal("celadon_center")] },
    // A second Pokemon (EEVEE from the Condominiums' roof room, level 25), so that a trainer pair such as the TWINS on Route 8 fights as a double
    // battle (FireRed asks for two usable Pokemon); the nickname question is answered NO.
    Beat {
        name: "A second Pokemon: EEVEE from the roof room",
        reached: |w| w.session.state.party.len() >= 2,
        acts: &[Act::Answer(false), Act::Go("celadon_condo_roof_room", None), Act::Take("EeveeBall")],
    },
    // ---- The Rocket Hideout: the Game Corner's Rocket, the poster's switch, four floors, GIOVANNI, the SILPH SCOPE.
    Beat {
        name: "The Game Corner's Rocket",
        reached: |w| super::story_smoke::won(w.session, "TRAINER_TEAM_ROCKET_GRUNT_7"),
        acts: &[Act::Answer(true), Act::Go("celadon_game_corner", None), Act::Spar],
    },
    Beat { name: "The switch behind the poster", reached: |w| said(w, "switch behind the poster"), acts: &[Act::Read("celadon_game_corner", "Poster")] },
    Beat {
        name: "Down into the Rocket Hideout",
        reached: |w| w.s.game.map == "rocket_hideout_b1f",
        acts: &[Act::Go("celadon_center", None), Act::Heal("celadon_center"), Act::Train("route7", Goal::Leader(GIOVANNI), "celadon_center"), Act::Heal("celadon_center"), Act::Go("rocket_hideout_b1f", None)],
    },
    into!("The Hideout's second floor", "rocket_hideout_b2f"),
    into!("The Hideout's third floor", "rocket_hideout_b3f"),
    into!("The Hideout's fourth floor", "rocket_hideout_b4f"),
    // B4F's stairs side does not join the barrier side (FireRed's map): the grunt by the stairs drops the LIFT KEY, the lift from B1F goes
    // down to the barrier's side, where the two Rockets stand.
    Beat { name: "The LIFT KEY", reached: |w| has_item(w.session, "ITEM_LIFT_KEY"), acts: &[Act::Talk("rocket_hideout_b4f", "Grunt1"), Act::Take("LiftKey")] },
    Beat {
        name: "Down in the lift to the barrier",
        reached: |w| w.s.game.map == "rocket_hideout_b4f" && w.s.game.position.0 >= 16,
        acts: &[Act::Go("rocket_hideout_elevator", None), Act::Floor("B4F"), Act::LiftDoor],
    },
    Beat { name: "The two Rockets at the barrier", reached: |w| all_beaten(w, "rocket_hideout_b4f"), acts: &[Act::Spar] },
    Beat {
        name: "GIOVANNI's SILPH SCOPE",
        reached: |w| has_item(w.session, "ITEM_SILPH_SCOPE"),
        acts: &[Act::Talk("rocket_hideout_b4f", "Giovanni"), Act::Take("SilphScope")],
    },
    // ---- ERIKA: the gym's three trees, its trainers, the RAINBOWBADGE and TM19.
    Beat {
        name: "Into Celadon's Gym",
        reached: |w| w.s.game.map == "celadon_gym",
        acts: &[Act::Go("celadon", None), Act::Heal("celadon_center"), Act::Train("route7", Goal::Leader(ERIKA), "celadon_center"), Act::Heal("celadon_center"), Act::Go("celadon_gym", None)],
    },
    Beat {
        name: "The gym's three trees cut",
        reached: |w| gone_count(w, "celadon_gym", "CutTree") >= 3,
        acts: &[Act::Meet("celadon_gym", "CutTree"), Act::Meet("celadon_gym", "CutTree"), Act::Meet("celadon_gym", "CutTree")],
    },
    Beat { name: "The gym's trainers beaten", reached: |w| all_beaten(w, "celadon_gym"), acts: &[Act::Spar] },
    Beat {
        name: "ERIKA's RAINBOWBADGE and TM19",
        reached: |w| w.session.state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + 3) && has_item(w.session, "ITEM_TM19"),
        acts: &[Act::Talk("celadon_gym", "Erika")],
    },
    // ---- The Pokemon Tower with the scope; MR. FUJI; the FLUTE.
    Beat { name: "Back in Lavender Town", reached: |w| w.s.game.map == "lavender", acts: &[Act::Go("lavender", None)] },
    Beat {
        name: "Into the Pokemon Tower",
        reached: |w| w.s.game.map == "pokemon_tower_1f",
        acts: &[Act::Buy("lavender_mart"), Act::Heal("lavender_center"), Act::Train("route10", Goal::Leader(TOWER_RIVAL), "lavender_center"), Act::Heal("lavender_center"), Act::Go("pokemon_tower_1f", None)],
    },
    Beat { name: "The rival on the Tower's second floor", reached: |w| super::story_smoke::won(w.session, "TRAINER_RIVAL_POKEMON_TOWER_CHARMANDER"), acts: &[Act::Go("pokemon_tower_3f", None)] },
    into!("The Tower's sixth floor", "pokemon_tower_6f"),
    into!("The Tower's seventh floor, the GHOST fought with the scope", "pokemon_tower_7f"),
    Beat {
        name: "MR. FUJI is rescued and brings the player home",
        reached: |w| w.s.game.map == "lavender_volunteer_house",
        acts: &[Act::Spar, Act::Talk("pokemon_tower_7f", "MrFuji")],
    },
    Beat { name: "MR. FUJI's POKe FLUTE", reached: |w| has_item(w.session, "ITEM_POKE_FLUTE"), acts: &[Act::Talk("lavender_volunteer_house", "MrFuji")] },
    // ---- Both SNORLAX.
    Beat {
        name: "Route 12's SNORLAX woken and beaten",
        reached: |w| gone(w, "route12", "Snorlax"),
        acts: &[Act::Buy("lavender_mart"), Act::Heal("lavender_center"), Act::Train("route10", Goal::Level(32), "lavender_center"), Act::Heal("lavender_center"), Act::Go("route12", None), Act::Talk("route12", "Snorlax")],
    },
    Beat {
        name: "Route 16's SNORLAX woken and beaten",
        reached: |w| gone(w, "route16", "Snorlax"),
        acts: &[Act::Go("route16", None), Act::Talk("route16", "CutTree"), Act::Talk("route16", "Snorlax")],
    },
];
