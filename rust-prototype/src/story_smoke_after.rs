//! The story smoke's last half (0.18.0, play test piece 8, legs P09 to P15): what a player does after the Hall of Fame and the islands, from the
//! state the rainbow half leaves (`FR3D_STORY_AFTER=The SAPPHIRE handed to CELIO`). Keys only: each beat is known from what the game shows (the map
//! the player stands on, a trainer beaten, a line said, the team), plus the fixed battles' own flags as the witness where a battle leaves no line
//! (the same way story_smoke_volcano.rs knows ARTICUNO). Nothing is set or placed by hand.
//!
//! P09 MEWTWO in Cerulean Cave, P10 the League's second teams and the Hall of Fame again, P11 the Trainer Tower's roof, P12 ARTICUNO (its flag
//! may already be set by the first visit; the beat then passes at once and the leg proves the way back), P13 Navel Rock and Birth Island, P14 one
//! Master Trainer (master_trainers.rs, Route 4's), P15 MELTAN, the Power Plant's ball after the Hall of Fame (PR #458).
use super::story_smoke::{Act, Beat, Goal, Seen, healthy, won};
use firered_native_prototype::Cell;

/// The League's second teams are the first's level or more: the lead trains to this before the Plateau.
const SECOND_LEAGUE_LEVEL: u8 = 65;

/// FLAG_GAME_GIFT_MELTAN (game-flags.json): the Power Plant's ball taken.
const FLAG_GAME_GIFT_MELTAN: u16 = 0x0C5;

fn flag(w: &Seen, n: u16) -> bool {
    w.session.state.events.flag_get(n)
}

/// The player stands on the island or its harbour (the Seagallop lands at the harbour, seagallop.rs arrival_script).
fn landed(w: &Seen, island: &str) -> bool {
    w.s.game.map == island || w.s.game.map.strip_suffix("_harbor") == Some(island)
}

/// Birth Island's outside, where the triangle of stones stands (BirthIsland_Exterior_EventScript_Triangle, legend.rs touch).
pub(super) const TRIANGLE_MAP: &str = "birth_island_exterior";

/// The triangle of stones' person on Birth Island's outside (LOCALID_BIRTH_ISLAND_EXTERIOR_ROCK, legend.rs LOCALID_ROCK).
const TRIANGLE_LOCAL: u16 = firered_native_prototype::legend::LOCALID_ROCK;

/// Where each of the triangle's eleven touches is made from: a cell beside the stones' place at that stage (legend::COORDS) and the way to
/// face them. FireRed counts the steps taken on the island since the last touch (IncrementBirthIslandRockStepCount) and sends the stones back
/// to their start when a touch comes after more than that touch's cap (legend::STEP_CAPS, sDeoxysStepCaps), so the cells are chosen
/// together: the way from one to the next (the game's own `route`, with the stones standing at their next place as the field's people list
/// has them, actors.rs sync_fixture) is never longer than the cap of the touch before it; of the plans that fit, the shortest in all. The
/// first touch has no cap. An error, named, when no choice fits.
pub(super) fn triangle_plan(world: &firered_native_prototype::World) -> Result<Vec<(Cell, Cell)>, String> {
    use firered_native_prototype::legend::{COORDS, STEP_CAPS};
    use firered_native_prototype::route::{At, route};
    let place = |k: usize| Cell(i32::from(COORDS[k].0), i32::from(COORDS[k].1));
    let mut w = world.clone();
    let rock = w
        .maps
        .iter()
        .position(|m| m.id == TRIANGLE_MAP)
        .and_then(|i| w.maps[i].npcs.iter().position(|n| n.local_id == TRIANGLE_LOCAL).map(|j| (i, j)))
        .ok_or_else(|| format!("{TRIANGLE_MAP} has no triangle (local id {TRIANGLE_LOCAL})"))?;
    let m = world.map(TRIANGLE_MAP);
    let sides: Vec<Vec<(Cell, Cell)>> = (0..COORDS.len())
        .map(|k| [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().map(|d| (place(k).offset(d), Cell(-d.0, -d.1))).filter(|(c, _)| m.walkable(*c)).collect())
        .collect();
    // best[k][j]: the fewest steps over the touches up to k when touch k is made from side j, and the side of touch k - 1 it came from.
    let mut best: Vec<Vec<Option<(usize, usize)>>> = vec![sides[0].iter().map(|_| Some((0, 0))).collect()];
    for k in 1..COORDS.len() {
        let cap = usize::from(STEP_CAPS[k - 1]);
        w.maps[rock.0].npcs[rock.1].at = place(k);
        let row = sides[k]
            .iter()
            .map(|(to, _)| {
                sides[k - 1]
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (from, _))| {
                        let (total, _) = best[k - 1][i]?;
                        let at = At { map: TRIANGLE_MAP.into(), cell: *from, elevation: m.elevation(*from) };
                        let steps = route(&w, &at, TRIANGLE_MAP, Some(*to))?.len();
                        (steps <= cap).then_some((total + steps, i))
                    })
                    .min()
            })
            .collect();
        best.push(row);
    }
    let last = best.len() - 1;
    let (mut j, _) = best[last].iter().enumerate().filter_map(|(j, b)| b.map(|(t, _)| (j, t))).min_by_key(|(_, t)| *t).ok_or_else(|| {
        format!("no cells beside the triangle's eleven places on {TRIANGLE_MAP} fit its step caps {STEP_CAPS:?} (sides {:?})", sides.iter().map(Vec::len).collect::<Vec<_>>())
    })?;
    let mut plan = vec![sides[last][j]];
    for k in (1..=last).rev() {
        j = best[k][j].map(|(_, i)| i).ok_or("the plan's way back is broken")?;
        plan.push(sides[k - 1][j]);
    }
    plan.reverse();
    Ok(plan)
}

/// Whether the second League's Champion fight has been won: the rematch trainer's flag (set by the battle where a script sets it), or the League's scene
/// variable (VAR_MAP_SCENE_POKEMON_LEAGUE) back at 0 with a Hall of Fame entry kept, which the Hall of Fame's script leaves after the win (the Champion's
/// script leaves the trainer flag clear; the variable stands at 4 in the rooms before it, round 144's saved states).
fn champion_seen(rematch_flag: bool, league_scene: Option<u16>, hall_entries: usize) -> bool {
    rematch_flag || (league_scene == Some(0) && hall_entries > 0)
}

pub(super) const BEATS: &[Beat] = &[
    // ---- P09: the Seagallop home from One Island, Cerulean City, then Cerulean Cave's three floors (the cave's mouth and its floors are
    // across water: SURF), MEWTWO at the bottom (level 70, a fixed battle: its own flag, 0x2BC, is the witness).
    Beat {
        name: "The ferry from One Island to Vermilion City after CELIO",
        reached: |w| w.s.game.map == "vermilion",
        acts: &[Act::Go("one_island_harbor", None), Act::Ferry("one_island_harbor", "Sailor", "Vermilion")],
    },
    Beat { name: "Cerulean City, the way to its cave", reached: |w| w.s.game.map == "cerulean", acts: &[Act::Fly("cerulean")] },
    // The state P08 leaves has the team fainted (MEWTWO 0 HP, the lead at level 54 and the others at 0; P09.3, 12-17): the cave's wild PARASECT (level 55, SPORE) whited the run out and
    // the way back from One Island's Center failed (BUG-35ff0440). The team is healed at Cerulean's Center first (a healthy lead at level 100 keeps the MAX REPEL's wilds away).
    Beat { name: "The team healed at Cerulean's Pokémon Center", reached: |w| w.s.game.map == "cerulean_center" && healthy(w.session), acts: &[Act::Heal("cerulean_center")] },
    Beat { name: "Cerulean Cave's 1F", reached: |w| w.s.game.map == "cerulean_cave_1f", acts: &[Act::Sail("cerulean_cave_1f", None)] },
    Beat { name: "Cerulean Cave's 2F", reached: |w| w.s.game.map == "cerulean_cave_2f", acts: &[Act::Sail("cerulean_cave_2f", None)] },
    Beat { name: "Cerulean Cave's B1F", reached: |w| w.s.game.map == "cerulean_cave_b1f", acts: &[Act::Sail("cerulean_cave_b1f", None)] },
    Beat {
        name: "MEWTWO fought (Cerulean Cave's three floors)",
        reached: |w| flag(w, 0x2BC),
        acts: &[Act::Sail("cerulean_cave_b1f", Some("Mewtwo")), Act::Talk("cerulean_cave_b1f", "Mewtwo")],
    },
    // ---- P10: out of the cave and on to Viridian City, Route 23 by SURF and Victory Road (its switches all at 0 in the saved state, so pressed again:
    // a boulder already on its switch is not pushed again, story_smoke_boulders.rs), the League again; its second teams (the Elite Four's
    // and the Champion's levels are higher), then the Hall of Fame.
    Beat { name: "Viridian City again, out of Cerulean Cave", reached: |w| w.s.game.map == "viridian", acts: &[Act::Sail("cerulean", None), Act::Fly("viridian")] },
    Beat {
        name: "The Indigo Plateau again, through Victory Road",
        reached: |w| w.s.game.map == "indigo_plateau" || w.s.game.map == "indigo_center",
        acts: &[
            Act::Heal("viridian_center"),
            Act::Sail("victory_road_1f", None),
            Act::Push("victory_road_1f"),
            Act::Go("victory_road_2f", None),
            Act::Push("victory_road_2f"),
            Act::Go("victory_road_3f", None),
            Act::Push("victory_road_3f"),
            // The way out is behind the 2F's second barrier: the 3F's (33, 18) down the hole, then the 2F's switch (story_smoke_league.rs; P10 round 112,
            // BUG-03a01da5: the saved state has all four switch variables at 0, so every switch is pressed again and the 2F's second one was left).
            Act::Go("victory_road_3f", Some((32, 17))),
            Act::Push("victory_road_3f"),
            Act::Push("victory_road_2f"),
            Act::Go("indigo_plateau", None),
        ],
    },
    Beat {
        name: "The lead trained for the League's second teams",
        reached: |w| w.s.game.map == "indigo_center" && healthy(w.session) && w.session.state.party.first().is_some_and(|m| m.level >= SECOND_LEAGUE_LEVEL),
        acts: &[Act::Go("indigo_center", None), Act::Heal("indigo_center"), Act::Train("victory_road_1f", Goal::Level(SECOND_LEAGUE_LEVEL), "indigo_center"), Act::Heal("indigo_center")],
    },
    // The bag holds no healing item (P10 round 115, 25 minutes lost in a lose-and-restart loop from Lorelei on): the Plateau's Mart (FULL RESTORE) is shopped
    // once per run (`shopped`), before the first of the rooms, and again on a resume that lands on a later room.
    Beat { name: "LORELEI beaten again", reached: |w| won(w.session, "TRAINER_ELITE_FOUR_LORELEI_2"), acts: &[Act::Buy("indigo_center"), Act::Go("league_lorelei", None), Act::Talk("league_lorelei", "Lorelei")] },
    Beat { name: "BRUNO beaten again", reached: |w| won(w.session, "TRAINER_ELITE_FOUR_BRUNO_2"), acts: &[Act::Buy("indigo_center"), Act::Go("league_bruno", None), Act::Talk("league_bruno", "Bruno")] },
    Beat { name: "AGATHA beaten again", reached: |w| won(w.session, "TRAINER_ELITE_FOUR_AGATHA_2"), acts: &[Act::Buy("indigo_center"), Act::Go("league_agatha", None), Act::Talk("league_agatha", "Agatha")] },
    Beat { name: "LANCE beaten again", reached: |w| won(w.session, "TRAINER_ELITE_FOUR_LANCE_2"), acts: &[Act::Buy("indigo_center"), Act::Go("league_lance", None), Act::Talk("league_lance", "Lance")] },
    // BUG-d8e47611 (P10 rounds 144 and 146): the Champion's script sets no trainer flag when the fight is won, and the Hall of Fame's map is dark and
    // scripted (the screen is never lit while the player stands in it) before the credits' warp to Pallet: the beat was never seen and the walk went back to the
    // League for ever. What the win leaves in the state: the League's scene variable back at 0 (the leg's own end proof) and a Hall of Fame entry.
    Beat { name: "The Champion fought again", reached: |w| champion_seen(won(w.session, "TRAINER_CHAMPION_REMATCH_CHARMANDER"), w.session.state.events.var_get(0x4068).ok(), w.session.state.hall_of_fame.len()), acts: &[Act::Buy("indigo_center"), Act::Go("league_champion", None)] },
    Beat { name: "The Hall of Fame again (the League's second teams)", reached: |w| w.s.game.map == "hall_of_fame" || champion_seen(false, w.session.state.events.var_get(0x4068).ok(), w.session.state.hall_of_fame.len()), acts: &[] },
    // ---- P11: the Seagallop from Vermilion City to Seven Island (the tickets' list first, then the islands' other page), the Trainer
    // Tower's roof, one mode (the lobby's challenge is taken, a floor after floor, to the roof).
    Beat {
        name: "The ferry from Vermilion City to Seven Island",
        reached: |w| landed(w, "seven_island"),
        acts: &[Act::Fly("vermilion"), Act::Heal("vermilion_center"), Act::Ferry("vermilion", "FerrySailor", "Seven Island")],
    },
    // The lobby is across the water from Seven Island's town (the static leg check, P11: a Go there crosses water, which needs SURF): it is sailed to.
    Beat { name: "The Trainer Tower's lobby", reached: |w| w.s.game.map == "trainer_tower_lobby", acts: &[Act::Sail("trainer_tower_lobby", None), Act::Heal("trainer_tower_lobby")] },
    Beat { name: "The Trainer Tower's roof, one mode", reached: |w| w.s.game.map == "trainer_tower_roof", acts: &[Act::Go("trainer_tower_roof", None)] },
    // ---- P12: the Seagallop home, Fuchsia City, ARTICUNO by SURF (the witness is the flag the first visit also sets; a state that has
    // it passes at once).
    Beat {
        name: "The ferry from Seven Island to Vermilion City",
        reached: |w| w.s.game.map == "vermilion",
        acts: &[Act::Sail("seven_island_harbor", None), Act::Ferry("seven_island_harbor", "Sailor", "Vermilion")],
    },
    Beat { name: "Fuchsia City, the way to the Seafoam Islands", reached: |w| w.s.game.map == "fuchsia", acts: &[Act::Fly("fuchsia")] },
    Beat {
        name: "ARTICUNO fought in the Seafoam Islands",
        reached: |w| flag(w, 0x2BE),
        acts: &[Act::Heal("fuchsia_center"), Act::Sail("seafoam_islands_b4f", Some("Articuno")), Act::Talk("seafoam_islands_b4f", "Articuno")],
    },
    // HO-OH, LUGIA and DEOXYS: a catch sets FLAG_FOUGHT_* (0x2F3, 0x2F2, 0x2E4), a win sets the flew-away flag instead (0x2F6, 0x2F5,
    // 0x2F7: NavelRock_Summit scripts.inc 70/75, NavelRock_Base 65/70, BirthIsland_Exterior 92/97); the smoke wins, so either is the beat.
    // ---- P13: Navel Rock (the MYSTIC TICKET's boat from Vermilion City: HO-OH at the summit's trigger, NavelRock_Summit map.json 9,12;
    // LUGIA at the base) and Birth Island (the AURORA TICKET's boat: the triangle of stones touched until DEOXYS wakes). The tickets
    // are the Hall of Fame's (added_items.rs); Vermilion's sailor shows their list once One Island's Center scene is 5 or more (VermilionCity 73).
    Beat { name: "Fuchsia City again, out of the Seafoam Islands", reached: |w| w.s.game.map == "fuchsia", acts: &[Act::Sail("fuchsia", None)] },
    Beat {
        name: "The ferry from Vermilion City to Navel Rock",
        reached: |w| landed(w, "navel_rock"),
        acts: &[Act::Fly("vermilion"), Act::Heal("vermilion_center"), Act::Ferry("vermilion", "FerrySailor", "Navel Rock")],
    },
    Beat { name: "HO-OH fought on Navel Rock's summit", reached: |w| flag(w, 0x2F3) || flag(w, 0x2F6), acts: &[Act::Go("navel_rock_summit", Some((9, 12)))] },
    Beat {
        name: "LUGIA fought at Navel Rock's base",
        reached: |w| flag(w, 0x2F2) || flag(w, 0x2F5),
        acts: &[Act::Go("navel_rock_base", None), Act::Talk("navel_rock_base", "Lugia")],
    },
    Beat {
        name: "The ferry from Navel Rock to Vermilion City",
        reached: |w| w.s.game.map == "vermilion",
        acts: &[Act::Go("navel_rock_harbor", None), Act::Ferry("navel_rock_harbor", "Sailor", "Vermilion")],
    },
    Beat { name: "The ferry from Vermilion City to Birth Island", reached: |w| landed(w, "birth_island"), acts: &[Act::Heal("vermilion_center"), Act::Ferry("vermilion", "FerrySailor", "Birth Island")] },
    Beat {
        name: "Navel Rock and Birth Island (the tickets as the game gives them: check first)",
        reached: |w| flag(w, 0x2E4) || flag(w, 0x2F7),
        acts: &[
            Act::Go("birth_island_exterior", None),
            Act::Triangle,
        ],
    },
    // ---- P14: the Seagallop home from Birth Island, one Master Trainer (Route 4's, the first kind), beaten.
    Beat {
        name: "The ferry from Birth Island to Vermilion City",
        reached: |w| w.s.game.map == "vermilion",
        acts: &[Act::Go("birth_island_harbor", None), Act::Ferry("birth_island_harbor", "Sailor", "Vermilion")],
    },
    Beat {
        name: "One Master Trainer beaten (the game's own, master_trainers.rs)",
        reached: |w| w.session.state.masters.won.contains_key(&1), // Route 4's MASTER_001 is kind 1 (master_trainers.rs): the Book takes only a win (record_win)
        acts: &[Act::Heal("vermilion_center"), Act::Go("route4", Some((21, 10))), Act::Talk("route4", "Master_001")],
    },
    // ---- P15: MELTAN, the Power Plant's ball after the Hall of Fame (Route 10 on foot, the plant's door by SURF).
    Beat {
        name: "MELTAN met (PR #458)",
        // The witness is the gift's own flag, not a party member: a team already of six (five kinds, the EGG, CELIO's starter) sends MELTAN to the PC
        // (OwnScene_PowerPlant_Meltan_ToPC), and both ways end at OwnScene_PowerPlant_Meltan_SetGiven, which sets FLAG_GAME_GIFT_MELTAN (0x0C5).
        reached: |w| flag(w, FLAG_GAME_GIFT_MELTAN) || w.session.data.ids.get("SPECIES_MELTAN").is_some_and(|id| w.session.state.party.iter().any(|m| m.species == *id)),
        acts: &[Act::Heal("route4_center"), Act::Go("route10", None), Act::Sail("power_plant", None), Act::Take("PowerPlant_Meltan")],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// P14 round 131 (BUG-74c0dfab): Route 4 is two halves with Mt. Moon's solid columns 22-29 between them; MASTER_001's talk cell (21, 10) is in the west half.
    /// `Go("route4", None)` meant "anywhere on Route 4" and the nearest cell from Vermilion is the EAST edge from Cerulean, so the Talk planned a way round by Route 2's
    /// Cut trees (hidden from the world's copy until Route 2 loads) and looped. The Go names the cell, as only the Go act opens a Cut tree on the way.
    #[test]
    fn the_master_trainer_beat_goes_to_the_west_half_of_route_4_by_name() {
        let beat = BEATS.iter().find(|b| b.name.starts_with("One Master Trainer beaten")).unwrap();
        let acts: Vec<String> = beat.acts.iter().map(|a| format!("{a:?}")).collect();
        assert!(acts.iter().any(|a| a.contains("Go(\"route4\", Some((21, 10)))")), "the walk names the talk cell (21, 10): {acts:?}");
    }

    /// P10 round 112 (BUG-03a01da5): the saved state has Victory Road's switches at 0, so the way out needs the 3F's boulder down the hole and the
    /// 2F's second switch pressed (as story_smoke_league.rs does) before the walk to the Plateau.
    #[test]
    fn the_second_victory_road_beat_presses_the_2f_s_second_switch_before_the_plateau() {
        let beat = BEATS.iter().find(|b| b.name == "The Indigo Plateau again, through Victory Road").unwrap();
        let acts: Vec<String> = beat.acts.iter().map(|a| format!("{a:?}")).collect();
        let last_2f_push = acts.iter().rposition(|a| a.contains("Push(\"victory_road_2f\")")).unwrap();
        let last_3f_push = acts.iter().rposition(|a| a.contains("Push(\"victory_road_3f\")")).unwrap();
        assert!(last_3f_push < last_2f_push, "the 3F's boulder goes down the hole first: {acts:?}");
        assert!(acts[last_2f_push + 1].contains("indigo_plateau"), "the walk to the Plateau follows: {acts:?}");
    }

    /// P10 round 115: every second-League room's beat shops at the Plateau's Mart first (the bag held no healing item and the walk lost in a loop).
    #[test]
    fn the_second_league_rooms_shop_at_the_plateau_first() {
        for name in ["LORELEI beaten again", "BRUNO beaten again", "AGATHA beaten again", "LANCE beaten again", "The Champion fought again"] {
            let beat = BEATS.iter().find(|b| b.name == name).unwrap();
            assert!(matches!(beat.acts.first(), Some(Act::Buy("indigo_center"))), "{name} buys first");
        }
    }

    /// BUG-d8e47611 (P10 round 144): the Champion was beaten and the beat was not seen, because the rematch's trainer flag stays clear; the beat reads
    /// the state the game really reaches (the Hall of Fame map), and after it the leg's beats walk to no League map (the credits end in Pallet Town).
    #[test]
    fn the_champion_beat_is_seen_in_the_state_the_game_reaches_and_nothing_goes_back_to_the_league() {
        assert!(champion_seen(false, Some(0), 1), "the scene variable back at 0 with a Hall of Fame entry and the trainer flag clear is the won fight (round 144's state)");
        assert!(champion_seen(true, Some(4), 0), "the flag set is the won fight");
        assert!(!champion_seen(false, Some(4), 0), "Lance beaten (the variable at 4, no entry) is not");
        assert!(!champion_seen(false, Some(0), 0), "the made state's variable at 0 with no entry is not");
        assert!(!champion_seen(false, None, 1), "an unreadable variable is not");
        let at = BEATS.iter().position(|b| b.name == "The Champion fought again").unwrap();
        assert_eq!(BEATS[at + 1].name, "The Hall of Fame again (the League's second teams)");
        assert!(BEATS[at + 1].acts.is_empty(), "the Hall of Fame beat walks nowhere: the credits take the player to Pallet Town");
        for beat in &BEATS[at + 1..] {
            for act in beat.acts {
                if let Act::Go(map, _) | Act::Talk(map, _) = act {
                    assert!(!map.starts_with("league_"), "{}: {map} goes back into the League after the Champion", beat.name);
                }
            }
            if beat.name.starts_with("The Hall of Fame again") {
                break;
            }
        }
    }

    #[test]
    fn the_beat_names_are_unique_and_none_is_empty() {
        let mut names: Vec<&str> = BEATS.iter().map(|b| b.name).collect();
        assert!(names.iter().all(|n| !n.is_empty()));
        names.sort_unstable();
        let total = names.len();
        names.dedup();
        assert_eq!(names.len(), total, "every beat name is its own");
    }

    /// The triangle's plan on the game's own Birth Island: eleven cells, each beside the stones' place at its stage and facing it, the way
    /// from each to the next (the stones standing at their next place) within the cap of the touch before; played through legend::touch with
    /// those steps, the eleventh touch wakes DEOXYS and no touch resets the puzzle.
    #[test]
    fn the_triangle_plan_wakes_deoxys_within_the_step_caps() {
        use firered_native_prototype::legend::{COORDS, STEP_CAPS, touch};
        use firered_native_prototype::route::{At, route};
        use firered_native_prototype::{actors::{Actors, Data as ActorData}, core::{Data as CoreData, State}};
        // The island's people as the field has them (Actors::sync): the stones are placed by their flag, which World::load alone leaves out.
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (core, actor_data) = (CoreData::source(), ActorData::source());
        let state = State::new(&core, 42, 1234);
        let mut actors = Actors::default();
        actors.load(&actor_data, TRIANGLE_MAP, &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let plan = triangle_plan(&world).unwrap();
        assert_eq!(plan.len(), COORDS.len());
        let mut w = world.clone();
        let rock = w.maps.iter_mut().find(|m| m.id == TRIANGLE_MAP).unwrap().npcs.iter().position(|n| n.local_id == TRIANGLE_LOCAL).unwrap();
        let (mut num, mut awakened) = (0u16, false);
        for (k, (spot, face)) in plan.iter().enumerate() {
            let stones = Cell(i32::from(COORDS[k].0), i32::from(COORDS[k].1));
            assert_eq!(spot.offset(*face), stones, "touch {k} is made facing the stones");
            w.maps.iter_mut().find(|m| m.id == TRIANGLE_MAP).unwrap().npcs[rock].at = stones;
            let steps = if k == 0 {
                0
            } else {
                let from = plan[k - 1].0;
                let at = At { map: TRIANGLE_MAP.into(), cell: from, elevation: world.map(TRIANGLE_MAP).elevation(from) };
                let n = route(&w, &at, TRIANGLE_MAP, Some(*spot)).unwrap().len();
                assert!(n <= usize::from(STEP_CAPS[k - 1]), "touch {k}: {n} steps over the cap {}", STEP_CAPS[k - 1]);
                n as u16
            };
            let t = touch(awakened, num, steps);
            assert_ne!(t.result, 0, "touch {k} resets the puzzle");
            (num, awakened) = (t.num, t.awakened);
        }
        assert!(awakened, "the eleventh touch wakes DEOXYS");
    }

    /// P11 (the static leg check): the Trainer Tower's lobby cannot be walked to from Seven Island's town; it takes SURF, so the beat sails there.
    #[test]
    fn the_trainer_towers_lobby_is_sailed_to_because_no_walk_reaches_it() {
        use firered_native_prototype::route::{route, route_surfing, At};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let from = |map: &str| {
            let cell = world.map(map).spawn;
            At { map: map.into(), cell, elevation: world.map(map).elevation(cell) }
        };
        let at = from("seven_island");
        assert!(route(&world, &at, "trainer_tower_lobby", None).is_none(), "no walk from Seven Island's town to the lobby");
        assert!(route_surfing(&world, &at, "trainer_tower_lobby", None).is_some(), "a player with SURF reaches it");
        let beat = BEATS.iter().find(|b| b.name == "The Trainer Tower's lobby").unwrap();
        assert!(beat.acts.iter().any(|a| matches!(a, Act::Sail("trainer_tower_lobby", None))));
        assert!(!beat.acts.iter().any(|a| matches!(a, Act::Go("trainer_tower_lobby", _))), "no Go over the water");
    }

    /// P15 (the pre-read): MELTAN goes to the PC when the team is full, so the beat's witness is the gift's flag, which both of the scene's ways set.
    #[test]
    fn the_meltan_beat_is_witnessed_by_the_gift_flag_because_a_full_team_sends_it_to_the_pc() {
        fn find<'a>(v: &'a serde_json::Value, key: &str, want: &str) -> Option<&'a serde_json::Value> {
            match v {
                serde_json::Value::Object(o) => if o.get(key).and_then(|x| x.as_str()) == Some(want) { Some(v) } else { o.values().find_map(|x| find(x, key, want)) },
                serde_json::Value::Array(a) => a.iter().find_map(|x| find(x, key, want)),
                _ => None,
            }
        }
        let scenes: serde_json::Value = serde_json::from_str(include_str!("../own-scenes.json")).unwrap();
        let commands = |label: &str| -> Vec<String> {
            find(&scenes, "label", label).map(|r| r["commands"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect()).unwrap_or_default()
        };
        assert!(commands("OwnScene_PowerPlant_Meltan_ToPC").iter().any(|c| c == "goto OwnScene_PowerPlant_Meltan_SetGiven"), "the PC way reaches the flag");
        assert!(commands("OwnScene_PowerPlant_Meltan_SetGiven").iter().any(|c| c == "setflag FLAG_GAME_GIFT_MELTAN"), "and it sets it");
        assert!(commands("OwnScene_PowerPlant_Meltan_Party").iter().any(|c| c.contains("SetGiven")), "the party way reaches it too");
        let flags: serde_json::Value = serde_json::from_str(include_str!("../game-flags.json")).unwrap();
        let row = find(&flags, "name", "FLAG_GAME_GIFT_MELTAN").expect("the flag is a flag of the game");
        assert_eq!(row["number"], format!("0x{FLAG_GAME_GIFT_MELTAN:03X}"), "the beat's number is the flag's own");
    }

    /// P10 to P15 each heal at a Center before their first wild area or trainer fight (P09.3: the state P08 leaves has the team fainted and the cave's wild
    /// PARASECT whited the run out). The Fly beats are reached on arrival, so a heal never follows a Fly in the same beat as the beat's only act: it is in the
    /// act list before the first act that walks to the fights, in the beat the name gives.
    #[test]
    fn every_leg_after_p09_heals_before_its_first_fights() {
        let first_heal_before = |beat: &str, fight_act: &dyn Fn(&Act) -> bool| {
            let b = BEATS.iter().find(|b| b.name == beat).unwrap_or_else(|| panic!("no beat {beat}"));
            let heal = b.acts.iter().position(|a| matches!(a, Act::Heal(_))).unwrap_or_else(|| panic!("{beat}: no Heal"));
            let fight = b.acts.iter().position(|a| fight_act(a)).unwrap_or_else(|| panic!("{beat}: no walk to the fights"));
            assert!(heal < fight, "{beat}: the heal comes after the walk");
        };
        first_heal_before("The Indigo Plateau again, through Victory Road", &|a| matches!(a, Act::Sail("victory_road_1f", _)));
        first_heal_before("The ferry from Vermilion City to Seven Island", &|a| matches!(a, Act::Ferry(..)));
        first_heal_before("ARTICUNO fought in the Seafoam Islands", &|a| matches!(a, Act::Sail("seafoam_islands_b4f", _)));
        first_heal_before("The ferry from Vermilion City to Navel Rock", &|a| matches!(a, Act::Ferry(..)));
        first_heal_before("The ferry from Vermilion City to Birth Island", &|a| matches!(a, Act::Ferry(..)));
        first_heal_before("One Master Trainer beaten (the game's own, master_trainers.rs)", &|a| matches!(a, Act::Go("route4", _)));
        first_heal_before("MELTAN met (PR #458)", &|a| matches!(a, Act::Go("route10", _)));
    }

    /// Every Act::Fly of this file's beats names a town of Kanto whose section the FLY map has a fly spot for, from any Kanto town's FLY map (the towns are visited by the
    /// time the leg reaches them), and the spot is a cell to stand on: the walker's Fly lands where the game's FLY does (town_map::fly_destination).
    #[test]
    fn every_fly_of_the_beats_lands_on_a_towns_fly_spot() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut seen = 0;
        for b in BEATS {
            for a in b.acts {
                let Act::Fly(to) = *a else { continue };
                seen += 1;
                let section = firered_native_prototype::town_map::section_of(&world, to).unwrap_or_else(|| panic!("{to} has no map section"));
                let from = firered_native_prototype::town_map::section_of(&world, "vermilion").unwrap();
                let dest = firered_native_prototype::town_map::fly_destination(&world, from, section, |_| true).unwrap_or_else(|e| panic!("FLY to {to} ({section}) from Vermilion: {e:?}"));
                assert!(world.map(&dest.map).terrain_walkable(dest.cell), "{to}: the fly spot {} {:?} is not a cell to stand on", dest.map, dest.cell);
                assert!(firered_native_prototype::town_map::allows_fly(&world, &dest.map), "{to}: the player flies to a map FLY works on");
            }
        }
        assert!(seen >= 5, "the beats hold {seen} Fly acts");
    }
}
