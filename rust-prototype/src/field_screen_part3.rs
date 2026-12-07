//! A part of `field_screen.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;


/// ES-2's one line when the EXP. SHARE row shares with the rest of the team.
pub(crate) const TEAM_SHARE_LINE: &str = "The rest of your team gained EXP. Points thanks to the EXP. SHARE!";
/// Its line's id: a page that waits for A like FireRed's own "Foe fainted!" and "gained EXP. Points!" pages (the owner: it must not pass by
/// itself). A page id is any id that ends in the page mark (`engine::page_id`).
pub(crate) const TEAM_SHARE_ID: &str = "MODERN_TEAM_SHARE#";

/// The one in battle at a won battle's end: its levels from this battle are on its battle copy; the team
/// copy takes them, and the moves of those levels are learned, owed or asked (BL-2967, D-57).
pub(crate) fn learn_in_battle(
    screen: &mut super::super::battle_screen::Screen,
    state: &mut firered_native_prototype::core::State,
    data: &firered_native_prototype::core::Data,
    slot: usize,
) -> bool {
    let Some(m) = state.party.get_mut(slot) else { return false };
    let before = m.level;
    if u16::from(before) >= screen.battle.mons[0].level || screen.battle.mons[0].hp == 0 {
        return false;
    }
    screen.battle.mons[0].sync_to_pokemon(m);
    screen.evolve_after.push(slot);
    let runnable = super::super::battle_screen::runnable_moves(data, &screen.data, screen.modern);
    let name = screen.battle.mons[0].name.to_uppercase();
    match firered_native_prototype::learn::level_up(data, m, before, |id| runnable.contains(&id)) {
        Ok(steps) => {
            let lines = super::super::battle_screen::learn_lines(data, slot, &name, &steps, &mut screen.learn);
            screen.battle.say_all(lines);
            // Its battle copy keeps the same moves (the field copies PP back when the battle ends).
            if let Ok(fresh) = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, data, m) {
                screen.battle.mons[0].moves = fresh.moves;
                screen.battle.mons[0].pp = fresh.pp;
            }
        }
        Err(e) => screen.error = e,
    }
    true
}

/// The first waiting question's lines, once every level-up line has been added; the director then
/// brings up "Forget which move?" instead of ending the battle.
pub(crate) fn ask_first(screen: &mut super::super::battle_screen::Screen, data: &firered_native_prototype::core::Data) {
    let Some(ask) = screen.learn.front() else { return };
    let intro = super::super::battle_screen::learn_intro(&ask.name, &firered_native_prototype::learn::move_label(data, ask.move_id));
    screen.battle.say_all(intro);
}

/// The one healthy Pokémon left goes in by itself after a faint (D-42 3b), with "Go! Y!".
pub(crate) fn send_now(
    field: &mut Field,
    screen: &mut super::super::battle_screen::Screen,
    state: &mut firered_native_prototype::core::State,
    data: &firered_native_prototype::core::Data,
) {
    let Some((next, _)) = screen.switch_to.take() else { return };
    let Ok(incoming) = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, data, &state.party[next]) else {
        return;
    };
    let name = incoming.name.to_uppercase();
    if let Err(e) = screen.battle.send_in_saying(&screen.data, 0, incoming, format!("Go! {name}!"), "STRINGID_SWITCHINMON") {
        screen.error = e;
    }
    if let Err(e) = screen.battle.after_replacement(&screen.data) {
        screen.error = e;
    }
    field.wild_party_slot = next;
    screen.party_slot = next;
    field.participants |= 1 << next;
    let current = next;
    screen.battle.benched_standing = (0..state.party.len())
        .filter(|&slot| slot != current && field.participants & (1 << slot) != 0 && state.party[slot].hp > 0)
        .count() as u32;
}

/// How many Poke Balls a shop clerk tops the bag up to, for free, until the shop arrives (D-41).
pub(crate) const FREE_BALLS: u16 = 10;

/// Tops the bag's Poke Balls up to FREE_BALLS and returns the clerk's lines (D-41 wording).
/// The player's badges as the battle reads them (S-8): bit n set when FLAG_BADGE0{n+1}_GET is set (the flags the
/// TRAINER CARD reads, from trainer_card::FIRST_BADGE_FLAG).
pub(crate) fn badge_bits(state: &firered_native_prototype::core::State) -> u8 {
    // BADGE STAT BOOSTS off (today's games, MODERN's default): the badges boost nothing, so the battle is told of none.
    if !state.rules().badge_boost() {
        return 0;
    }
    (0..8u16).filter(|n| state.events.flag_get(super::super::trainer_card::FIRST_BADGE_FLAG + n)).fold(0, |bits, n| bits | (1 << n))
}

/// The badges the player holds, whatever the rules say about stat boosts: what a traded Pokemon's obedience reads (IsMonDisobedient), under both presets.
pub(crate) fn real_badge_bits(state: &firered_native_prototype::core::State) -> u8 {
    (0..8u16).filter(|n| state.events.flag_get(super::super::trainer_card::FIRST_BADGE_FLAG + n)).fold(0, |bits, n| bits | (1 << n))
}

/// MEGA EVOLUTION as a battle starts (MG-1, MG-4): the rules row (on only with MODERN BATTLES' numbers, as every Modern rule here)
/// and whether the bag holds the KEY STONE. The other side's Key Stone is the trainer logic's, never given here.
/// TRAINERS and WILD POKEMON (0.19.0 TA-1, TA-2): how this battle's foes choose their moves, from the rows and the trainer's class (`class`, None
/// for a wild Pokemon).
pub(crate) fn set_ai(battle: &mut firered_native_prototype::battle::Battle, state: &firered_native_prototype::core::State, class: Option<&str>) {
    let rules = state.rules();
    battle.smart_ai = firered_native_prototype::ai_smart::Rules {
        smart_trainers: rules.smart_trainers(),
        sensible_wild: rules.sensible_wild(),
        level: class.map(firered_native_prototype::ai_smart::level_of_class).unwrap_or_default(),
    };
}
pub(crate) fn set_mega(battle: &mut firered_native_prototype::battle::Battle, data: &firered_native_prototype::core::Data, state: &firered_native_prototype::core::State, modern: bool) {
    battle.set_mega_rule(state.rules().mega_evolution() && modern);
    battle.set_key_stone(0, state.bag.has(data, firered_native_prototype::mega::KEY_STONE_ITEM, 1));
}

pub(crate) fn top_up_balls(session: &mut Session) -> Vec<String> {
    let Session { data, state, .. } = session;
    let Some(&ball) = data.ids.get("ITEM_POKE_BALL") else {
        return vec!["Please come see us if you need\nPOKé BALLS for catching POKéMON.".into()];
    };
    let have = data
        .pocket(ball)
        .and_then(|p| state.bag.pockets[p].iter().find(|s| s.item == ball))
        .map_or(0, |s| s.quantity);
    if have >= FREE_BALLS {
        return vec!["You have plenty of POKé BALLS.\nCome back when you run low.".into()];
    }
    let firered_native_prototype::core::State { bag, events, .. } = state;
    if bag.add(data, events, ball, FREE_BALLS - have) {
        vec![format!("Here, take some POKé BALLS.\nYou have {FREE_BALLS} now.")]
    } else {
        vec!["Your BAG has no room for POKé BALLS.".into()]
    }
}

/// A map cell's encounter type for water (TILE_ENCOUNTER_WATER): the player surfing on it meets the map's water table.
pub(crate) const WATER_TERRAIN: u8 = 2;

/// What a throw at this wild kind needs of the game (CT-1, CT-6d, CT-6i): its types, whether it was caught before, and
/// the kinds caught, from the POKeDEX.
pub(crate) fn wild_catch_context(
    data: &firered_native_prototype::core::Data,
    state: &firered_native_prototype::core::State,
    species: u16,
) -> Result<firered_native_prototype::battle::CatchContext, String> {
    Ok(firered_native_prototype::battle::CatchContext {
        target_is_water_or_bug: data.species_has_type(species, 11)? || data.species_has_type(species, 6)?,
        // FireRed has no underwater map type, so Dive Ball remains x1.
        underwater: false,
        target_previously_caught: state.pokedex.caught(species),
        // CT-6i: "on the water": false here; a fished battle sets it (begin_wild_battle, Field::wild_on_water) and a surfing
        // one will; the DIVE BALL's Modern condition reads it.
        on_water: false,
        // CT-6d: the kinds caught, from the POKeDEX (the National list), for the critical capture's chance.
        kinds_caught: state.pokedex.count(true, true),
    })
}

/// CT-6a: the CATCH FORMULA row picks the battle's catch: MODERN's (the newest generation's way) or FireRed's own.
pub(crate) fn set_catch_rules(
    battle: &mut firered_native_prototype::battle::Battle,
    context: firered_native_prototype::battle::CatchContext,
    state: &firered_native_prototype::core::State,
) {
    battle.set_catch_context(context);
    battle.modern_catch = state.rules().catch_formula();
}

pub(crate) fn begin_wild_battle(
    species_name: &str,
    level: u8,
    party_slot: usize,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::super::battle_screen::Screen,
) -> Result<(), String> {
    begin_wild_battle_as(species_name, level, party_slot, Ghost::None, None, field, simulation, session, battle)
}

/// RM-5, RM-6 (StartRoamerBattle, battle_setup.c; CreateRoamerMonInstance): the battle with the player's roamer, from its saved record (its
/// personality, all six IVs, HP and status), fought as a legendary one (MUS_VS_LEGEND and the blur) in which it flees every turn
/// unless trapped (battle.rs `roamer`). The result goes back to the record when the battle ends (the end of `field_update`'s battle block).
pub(crate) fn begin_roamer_battle(
    party_slot: usize,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::super::battle_screen::Screen,
) -> Result<(), String> {
    // The pair of the Sevii Islands (roamer.rs) is met on its own maps, the three of Kanto on theirs.
    let sevii = session.state.lati.here(&simulation.game.map).is_some();
    let made = if sevii { session.state.lati.battle_mon(&session.data, session.state.trainer_id)? } else { session.state.roamers.battle_mon(&session.data, session.state.trainer_id)? };
    let name = session.data.species_label(made.species);
    let level = made.level;
    begin_wild_battle_as(&name, level, party_slot, Ghost::None, Some(made), field, simulation, session, battle)?;
    battle.battle.legendary = true;
    battle.battle.roamer = true;
    Ok(())
}

/// CreateMonWithGenderNatureLetter(gEnemyParty, SPECIES_MAROWAK, 30, 31, MON_FEMALE, NATURE_SERIOUS, 0): a personality drawn
/// again until its nature is SERIOUS (12) and its low byte is below the kind's gender ratio (female), perfect IVs.
pub(crate) fn marowak_with_scope(session: &mut Session) -> Result<firered_native_prototype::core::Pokemon, String> {
    let Session { data, state, .. } = &mut *session;
    let species = data.id("SPECIES_MAROWAK")?;
    let ratio: u32 = data.species.get(&species).and_then(|s| s.fields.get("genderRatio")).and_then(|r| r.trim().parse().ok()).ok_or("MAROWAK has no gender ratio")?;
    let personality = loop {
        let p = state.rng.next32();
        if p % 25 == 12 && ratio > (p & 0xFF) {
            break p;
        }
    };
    firered_native_prototype::core::Pokemon::create(data, &mut state.rng, species, 30, 31, Some(personality), firered_native_prototype::core::OtId::Player, state.trainer_id)
}

/// CheckBagHasItem(ITEM_SILPH_SCOPE, 1).
pub(crate) fn has_silph_scope(session: &Session) -> bool {
    session.data.ids.get("ITEM_SILPH_SCOPE").is_some_and(|&item| session.state.bag.has(&session.data, item, 1))
}

/// `begin_wild_battle` for a Pokemon Tower battle (battle_setup.c DoGhostBattle, StartMarowakBattle): `ghost` says which
/// kind, and `made` is the foe when a script made it (the MAROWAK of the scope's branch), else it is made from the kind's
/// land rules as any wild one.
pub(crate) fn begin_wild_battle_as(
    species_name: &str,
    level: u8,
    party_slot: usize,
    ghost: Ghost,
    made: Option<firered_native_prototype::core::Pokemon>,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::super::battle_screen::Screen,
) -> Result<(), String> {
    battle.follow_rules(session.state.rules().split);
    if !battle
        .data
        .species
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(&species_name))
    {
        return Err(format!("Battle species {species_name} is not ported"));
    }
    let mut player = firered_native_prototype::battle::Mon::from_pokemon(
        &battle.data,
        &session.data,
        &session.state.party[party_slot],
    )?;
    // The Safari Zone game's battle has none of the player's Pokemon in it (and writes nothing back to one), so a fainted team still begins
    // it: the stand-in copy is made fit so the battle does not end on it.
    let safari_game = session.state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG) && ghost == Ghost::None;
    if safari_game && player.hp == 0 {
        player.hp = player.stats[0].max(1);
    }
    let Session { data, state, .. } = &mut *session;
    let wild = match made {
        Some(wild) => wild,
        None => firered_native_prototype::encounter::create_land_mon(data, state, species_name, level)?,
    };
    let opponent =
        firered_native_prototype::battle::Mon::from_pokemon(&battle.data, data, &wild)?;
    let catch_rate = data
        .species
        .get(&wild.species)
        .and_then(|species| species.fields.get("catchRate"))
        .ok_or("Missing source catch rate")?
        .parse::<u16>()
        .map_err(|_| "Invalid source catch rate")?;
    // FireRed's StartWildBattle sets nothing for a fished battle (the terrain is the player's own tile as ever); the newest
    // games' DIVE BALL asks whether the battle is on water, which a fished one is.
    let mut catch_context = wild_catch_context(data, state, wild.species)?;
    catch_context.on_water = std::mem::take(&mut field.wild_on_water);
    // A GHOST is not seen (battle_main.c 2606-2630: BATTLE_TYPE_GHOST); the unveiled one is, and meets nowhere.
    if ghost != Ghost::Unknown {
        state.pokedex.set_seen(wild.species, wild.personality)?;
    }
    if ghost == Ghost::None {
        state.meet_here(&simulation.game.map, wild.species);
    }
    battle.battle = firered_native_prototype::battle::Battle::wild(
        &battle.data,
        player,
        opponent,
        catch_rate,
        state.rng.state,
    );
    set_catch_rules(&mut battle.battle, catch_context, state);
    battle.battle.ground = rule_ground(simulation);
    battle.battle.set_modern_rules(battle.modern);
    battle.battle.set_modern_abilities(state.rules().abilities() && battle.modern);
    set_ai(&mut battle.battle, state, None);
    set_mega(&mut battle.battle, data, state, battle.modern);
    battle.battle.set_badges(badge_bits(state));
    battle.battle.set_obedience_badges(real_badge_bits(state));
    battle.battle.set_owner(state.trainer_id, state.player_name());
    battle.battle.set_ghost(ghost);
    battle.battle.begin()?;
    // The Safari Zone game's battle (battle_setup.c DoSafariBattle, battle_main.c 2282-2287): the foe's flee and catch numbers come from its
    // species' row; no Pokemon of the player's takes part, and the balls left are the game's own.
    if state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG) && ghost == Ghost::None {
        let number = |name: &str| -> Result<u8, String> {
            let value = data.species.get(&wild.species).and_then(|species| species.fields.get(name)).ok_or_else(|| format!("Missing source {name}"))?;
            value.parse::<u16>().map(|n| n.min(255) as u8).map_err(|_| format!("Invalid source {name}"))
        };
        battle.battle.begin_safari(number("safariZoneFleeRate")?, number("catchRate")?, state.safari_balls);
    }
    battle.opening = if ghost == Ghost::None {
        super::super::battle_director::opening_lines(None, &battle.battle.mons[1].name)
    } else {
        super::super::battle_director::ghost_opening_lines(ghost == Ghost::Unveiled)
    };
    battle.trainer_graphics = None;
    battle.trainer_graphics2 = None;
    battle.trainer_pic = None;
    battle.active = true;
    battle.integrated = true;
    // Persistence must wait for the world-party battle result.
    simulation.game.script_locked = true;
    field.wild_mon = Some(wild);
    field.wild_party_slot = party_slot;
    field.participants = 1 << party_slot;
    field.exp_credited = false;
    field.end_said = false;
    field.learned = false;
    battle.learn.clear();
    battle.party_slot = party_slot;
    battle.team = None;
    battle.switch_to = None;
    field.waiting = Some(Host::WildBattle);
    Ok(())
}

/// A trainer as a map's own data places it (`Field::stands_on`).
pub(crate) struct Stand {
    pub script: String,
    pub trainer: u16,
    pub at: firered_native_prototype::Cell,
    pub looks: Vec<firered_native_prototype::Cell>,
    pub sight: u8,
}

/// A trainer that has seen the player (TRAINERS-who-see-you.md T-b, trainer_see.c): the "!" over it for a second,
/// then its walk to the tile beside the player at walking pace, then its own script (its first line, the battle).
#[derive(Clone, Debug)]
pub(crate) struct Sighting {
    pub(crate) id: u16,
    pub(crate) steps: u8,
    pub(crate) script: String,
    pub(crate) walking: bool,
}

impl Sighting {
    pub(crate) fn new(id: u16, steps: u8, script: String) -> Self {
        Self { id, steps, script, walking: false }
    }
    /// One frame of the scene (the actors tick after it): the walk starts when the "!" is gone; the trainer's script,
    /// once it has walked up.
    pub(crate) fn advance(&mut self, actors: &mut Actors) -> Option<String> {
        if !self.walking {
            if actors.emote_of(self.id) == 0 {
                actors.approach(self.id, self.steps);
                self.walking = true;
            }
            return None;
        }
        (!actors.moving(self.id)).then(|| self.script.clone())
    }
}

/// The first trainer in the map's order that sees the player at `player` (the design's facts, TS-1): the player on
/// the line it faces, 1 to its sight tiles away, every tile from the trainer to the one before the player free; a
/// beaten trainer (its mark, 0x500 + its number) and sight 0 never see. Its index and the distance.
pub(crate) fn first_seeing(actors: &Actors, data: &Data, world: &firered_native_prototype::World, map: &str, player: firered_native_prototype::Cell, state: &firered_native_prototype::core::State) -> Option<(usize, i32)> {
    for (i, actor) in actors.actors.iter().enumerate() {
        if !actor.present || actor.object.trainer_type == 0 {
            continue;
        }
        if let Ok(vm) = Vm::start(data, &actor.object.script) {
            if let Some(trainer_id) = vm.peek_trainer(data) {
                if state.events.flag_get(0x500 + trainer_id) {
                    continue;
                }
                // trainer_see.c CheckTrainer 111-115: a double trainer (the command's mode byte 4) does not see a player
                // without two usable Pokemon; talking to him still gives his own refusal line.
                if vm.peek_battle_mode(data) == Some(4) && firered_native_prototype::field::mons_state_to_doubles(&state.party) != 0 {
                    continue;
                }
            }
        }
        for d in 1..=actor.object.trainer_sight as i32 {
            let check = firered_native_prototype::Cell(actor.at.0 + actor.facing.0 * d, actor.at.1 + actor.facing.1 * d);
            if check == player {
                return Some((i, d));
            }
            let step = firered_native_prototype::Cell(actor.at.0 + actor.facing.0 * (d - 1), actor.at.1 + actor.facing.1 * (d - 1));
            if firered_native_prototype::collision(world, map, step, actor.object.elevation, actor.facing) != firered_native_prototype::Collision::None {
                break;
            }
        }
    }
    None
}

pub(crate) const STORY_END_LINE: &str =
    "This is as far as the story goes for now. It continues in a later version, and the world beyond is yours to walk.";

/// G-4 (ST-8): where the built story ends, a row per stretch, not a line of code: the badge that ends the stretch (1 the
/// BOULDERBADGE, 2 the CASCADEBADGE, 3 the THUNDERBADGE, 4 the RAINBOWBADGE), the map whose arrival says the line, the game's own flag that remembers it was
/// said, the line, and whether the stretch is in the game. Only the furthest built stretch is said (its rows: a stretch with
/// two far ends has a row for each, the same badge, a flag each), once a row, in a Story game; FireRed's own blocked ways do the rest.
pub(crate) struct StoryEnd {
    pub badge: u16,
    pub place: &'static str,
    pub said: &'static str,
    pub line: &'static str,
    pub built: bool,
}
pub(crate) const STORY_ENDS: [StoryEnd; 5] = [
    // 0.10.0 (S-9, Y-12): the first step onto Route 3, the road on from Pewter City.
    StoryEnd { badge: 1, place: "route3", said: "FLAG_GAME_STORY_END_SAID_BOULDER", line: STORY_END_LINE, built: true },
    // 0.12.0 (G-4): the story plays on to the CASCADEBADGE and Bill's scene (his S.S. TICKET), so the line moves to the first
    // step onto Route 5, the first map only the ticket opens (Cerulean's south exit); Route 3's row is no longer said.
    StoryEnd { badge: 2, place: "route5", said: "FLAG_GAME_STORY_END_SAID_CASCADE", line: STORY_END_LINE, built: true },
    // 0.13.0 (T-8): the story plays on through Route 5, the Underground Path, Route 6, Vermilion with the S.S. ANNE and its Gym to
    // the THUNDERBADGE, so Route 5's row is no longer said. The world of this stretch ends where its way on starts: Route 9,
    // the first map east of Cerulean City (the road to Rock Tunnel and Lavender Town). Its first CUT tree stands at (2, 8), two
    // cells in from the west edge, which a player holding HM01 (the S.S. ANNE's gift) and the CASCADEBADGE can cut: the way on is open, the story
    // after it is not in the game. The other way out, Route 11's east end onto Route 12, is FireRed's own blocked way (the
    // sleeping SNORLAX at its (14, 70), which only the POKe FLUTE of a later stretch wakes), so it needs no line.
    StoryEnd { badge: 3, place: "route9", said: "FLAG_GAME_STORY_END_SAID_THUNDER", line: STORY_END_LINE, built: true },
    // 0.15.0 (R-11): the CASCADEBADGE's Route 5 row went the same way for the THUNDERBADGE; this stretch (the Pokemon Tower, Lavender Town,
    // Rock Tunnel, Mr. Fuji and the POKe FLUTE, then the RAINBOWBADGE) is in the game, so Route 9's row is no longer said. The
    // world of this stretch ends where the two sleeping SNORLAX stood: the first map past each is the next stretch's (the Cycling
    // Road and the south). Route 12's SNORLAX at (14, 70) blocks the road south to Route 13 (Route 12's `down` connection); Route
    // 16's at (31, 13) blocks the road west of Celadon City to Route 17 (Route 16's `down` connection, the Cycling Road). Once
    // the FLUTE has woken a SNORLAX the way is open, so arriving on Route 13 or on Route 17 says the line once (a flag each).
    // Saffron City's four gates open to the TEA (0.19.0: SAFFRON_BUILT).
    StoryEnd { badge: 4, place: "route13", said: "FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE13", line: STORY_END_LINE, built: true },
    StoryEnd { badge: 4, place: "route17", said: "FLAG_GAME_STORY_END_SAID_RAINBOW_ROUTE17", line: STORY_END_LINE, built: true },
];

/// Saffron City is built (0.19.0, story stretch 6): its four gates (Route 5's south gate, Route 6's north, Route 7's east, Route 8's
/// west) run FireRed's own scripts: the guard refuses without the TEA ("Oh, wait there, the road's closed.") and, with it, takes it
/// and opens all four (VAR_MAP_SCENE_ROUTE5_ROUTE6_ROUTE7_ROUTE8_GATES 1). While it is false (a build without the city) each gate gives
/// the own refusal whatever the player holds. Each row: FireRed's three trigger scripts of the gate (the cells in front of the guard)
/// and the own script that says the refusal as FireRed's `GuardTrigger` does without the TEA.
pub(crate) const SAFFRON_BUILT: bool = true;
pub(crate) const SAFFRON_GATES: [([&str; 3], &str); 4] = [
    (["Route5_SouthEntrance_EventScript_GuardTriggerLeft", "Route5_SouthEntrance_EventScript_GuardTriggerMid", "Route5_SouthEntrance_EventScript_GuardTriggerRight"], "OwnScene_Route5Gate_Closed"),
    (["Route6_NorthEntrance_EventScript_GuardTriggerLeft", "Route6_NorthEntrance_EventScript_GuardTriggerMid", "Route6_NorthEntrance_EventScript_GuardTriggerRight"], "OwnScene_Route6Gate_Closed"),
    (["Route7_EastEntrance_EventScript_GuardTriggerTop", "Route7_EastEntrance_EventScript_GuardTriggerMid", "Route7_EastEntrance_EventScript_GuardTriggerBottom"], "OwnScene_Route7Gate_Closed"),
    (["Route8_WestEntrance_EventScript_GuardTriggerTop", "Route8_WestEntrance_EventScript_GuardTriggerMid", "Route8_WestEntrance_EventScript_GuardTriggerBottom"], "OwnScene_Route8Gate_Closed"),
];
/// The script to start for `label`: a Saffron gate's trigger gives its refusal while Saffron is not built, any other as it is.
pub(crate) fn saffron_gate_in(label: String, built: bool) -> String {
    if built {
        return label;
    }
    match SAFFRON_GATES.iter().find(|(triggers, _)| triggers.contains(&label.as_str())) {
        Some((_, closed)) => (*closed).to_string(),
        None => label,
    }
}

/// The row due on arriving on `map`, from `rows`: the furthest built row only, in a Story game, its badge won, its line
/// not said before.
pub(crate) fn story_end_in<'a>(rows: &'a [StoryEnd], map: &str, state: &firered_native_prototype::core::State) -> Option<&'a StoryEnd> {
    // The furthest built stretch: the highest badge among the built rows; its rows (one a far end) are the ones that speak.
    let furthest = rows.iter().filter(|r| r.built).map(|r| r.badge).max()?;
    let row = rows.iter().find(|r| r.built && r.badge == furthest && r.place == map)?;
    (map == row.place
        && state.play() == firered_native_prototype::core::Play::Story
        && state.events.flag_get(super::super::trainer_card::FIRST_BADGE_FLAG + row.badge - 1)
        && !state.events.flag_get(firered_native_prototype::game_flags::id(row.said)))
    .then_some(row)
}

/// Whether arriving on `map` is the moment for the story's end-for-now line (STORY_ENDS).
pub(crate) fn story_ends_here(map: &str, state: &firered_native_prototype::core::State) -> Option<&'static StoryEnd> {
    story_end_in(&STORY_ENDS, map, state)
}

/// The line a player reads when a script ends early (Y-11).
pub(crate) const ENDS_EARLY: &str = "This part of the story is not in the game yet, so it ends here.";

/// Y-11 (BL-2872-story-opening.md): a script that meets something the runner cannot do yet never strands the player.
/// It ends where it is; what it already did stays done (never discarded); the player is free again; one plain line
/// says so; the log names the script and what stopped it. The script does not start again on this map until the
/// map changes (Field::blocked), so a script that starts by itself cannot loop.
/// A script has ended. On the grid the player is on his cell. In free movement he stands where he stood when the
/// script took him, unless it moved him (a walk of his own, a warp, a new place): only then is he put on the cell it
/// left him on. Pressing A to talk or to read never moves him (BL-3200); he faces what the script left him facing.
pub(crate) fn free_after_script(field: &Field, simulation: &mut Simulation) {
    if simulation.free_active && field.stands_where_he_stood(&simulation.game) {
        let facing = simulation.game.facing;
        simulation.free.yaw = (facing.0 as f32).atan2(facing.1 as f32);
    } else {
        simulation.free = firered_native_prototype::free::Controller::new(&simulation.game);
        // A short walk can end before the gap is walked off: what is left of it is where he stands (off his cell's
        // centre by that much, as free movement allows), never a jump at the script's end.
        if simulation.free_active {
            simulation.free.position[0] += field.slide[0];
            simulation.free.position[1] += field.slide[1];
        }
    }
}

pub(crate) fn end_early(field: &mut Field, session: &Session, game: &mut firered_native_prototype::Game, error: &str) {
    let label = field.script_label.clone();
    field.ended_because = error.to_string();
    eprintln!("Original field script ended early (Y-11) at {label}: {error}");
    // A release build shows no console: the cause is kept in crash-log.txt beside the saves (the time, version, map and the last input
    // are the entry's own), so the next stop names it.
    firered_native_prototype::crash_log::record("script ended early", &format!("{label}: {error} (map {}, cell {}, {})", game.map, game.position.0, game.position.1));
    field.blocked.insert(label);
    field.stop();
    field.entering = false;
    mirror(session, game);
    game.script_locked = false;
    // A place that is reachable but closed for now says so (own_words::CLOSED_FOR_NOW); any other end says the story's line.
    let line = firered_native_prototype::own_words::closed_line(error).unwrap_or(ENDS_EARLY);
    game.dialogue = Some(("Original field script".into(), vec![line.into()], 0));
}

/// GetLeadMonFriendship's bands (field_specials.c:163).
pub(crate) fn friendship_band(f: u8) -> u16 {
    match f {
        255 => 6,
        200.. => 5,
        150.. => 4,
        100.. => 3,
        50.. => 2,
        1.. => 1,
        0 => 0,
    }
}

/// Daisy's massage (field_specials.c:2075): AdjustFriendship(FRIENDSHIP_EVENT_MASSAGE) as pokemon.c:5440-5506 has
/// it: +3 at every level, times 1.5 rounded down with a SOOTHE BELL (HOLD_EFFECT_FRIENDSHIP_UP), one more in a
/// LUXURY BALL, at most 255. FireRed's one more when it was met where it is now (MON_DATA_MET_LOCATION) is left
/// out: the save keeps no met place.
pub(crate) fn massage(data: &firered_native_prototype::core::Data, m: &mut firered_native_prototype::core::Pokemon) {
    m.adjust_friendship(data, firered_native_prototype::core::FriendshipEvent::Massage);
}

/// A party Pokemon's name as FireRed shows it: its nickname, else its kind's name.
pub(crate) fn mon_name(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    m.nickname.clone().unwrap_or_else(|| data.species_label(m.species))
}

pub(crate) fn mirror(session: &Session, game: &mut firered_native_prototype::Game) {
    if session.state.events.flag_get(0x230) {
        game.flags.insert("FLAG_GOT_POTION_ON_ROUTE_1".into());
    } else {
        game.flags.remove("FLAG_GOT_POTION_ON_ROUTE_1");
    }
    let id = session.data.ids["ITEM_POTION"];
    let quantity = session.state.bag.pockets[0]
        .iter()
        .find(|s| s.item == id)
        .map_or(0, |s| s.quantity);
    if quantity > 0 {
        game.inventory.insert("ITEM_POTION".into(), quantity);
    } else {
        game.inventory.remove("ITEM_POTION");
    }
}
/// FLDEFF_USE_CUT_ON_TREE (include/constants/field_effects.h): the field-move scene's effect (field_move.rs).
pub(crate) const FLDEFF_USE_CUT_ON_TREE: u16 = 2;
/// FLDEFF_USE_SURF: EventScript_UseSurf's effect (field_effect.c UseSurfEffect_1 to _5): the scene, then the jump (surf_field.rs).
pub(crate) const FLDEFF_USE_SURF: u16 = 9;
/// FLDEFF_USE_STRENGTH: EventScript_StrengthBoulder's effect (fldeff_strength.c): the scene, then the script's `waitstate` goes on.
pub(crate) const FLDEFF_USE_STRENGTH: u16 = 40;
/// FLDEFF_USE_ROCK_SMASH: the same scene, the rock's (fldeff_rocksmash.c).
pub(crate) const FLDEFF_USE_ROCK_SMASH: u16 = 37;
/// FLDEFF_USE_WATERFALL: FireRed's own script for the HM starts the climb with it (field_effect.c Task_UseWaterfall).
pub(crate) const FLDEFF_USE_WATERFALL: u16 = 43;

/// The field move's scene for the effect a script started (`dofieldeffect`): the Pokemon of the party slot `setfieldeffectargument`
/// stored (or the technique's lent default, field_move.rs FH-18, for LENT_SLOT) comes out beside RED; the script's `waitstate` waits
/// for its release. WATERFALL's script ends with it started (Task_UseWaterfall), so the player is held until the climb (surf_field.rs).
pub(crate) fn begin_field_move_scene(effect: u16, field: &mut Field, simulation: &mut Simulation, session: &Session) {
    use firered_native_prototype::field_move as fm;
    let slot = field.vm.as_ref().map_or(0, |v| usize::try_from(v.field_effect_arguments[0]).unwrap_or(0));
    let species = session.state.party.get(slot).map(|m| m.species).or_else(|| field.vm.as_ref().and_then(|v| v.lent).filter(|_| slot == fm::LENT_SLOT));
    let Some(species) = species else { return };
    let technique = match effect {
        FLDEFF_USE_ROCK_SMASH => fm::ROCK_SMASH,
        FLDEFF_USE_WATERFALL => fm::WATERFALL,
        _ => fm::CUT,
    };
    field.fx = Some(FieldMoveFx {
        slot,
        species,
        move_id: fm::move_id(&session.data, technique),
        target: simulation.game.position.offset(simulation.game.facing),
        frames: 0,
        released: false,
        flying: false,
        bird: None,
    });
    if effect == FLDEFF_USE_WATERFALL {
        field.waterfall_use = true;
        simulation.game.script_locked = true;
    }
}

/// A field move's scene under way (0.12.0 T-3): the party slot and kind of the Pokemon that came out, the move, the cell it
/// works on, and the frames played (sixtieths of a second, field_move.rs). models.rs draws it; the script waits for its release.
#[derive(Clone, Debug)]
pub(crate) struct FieldMoveFx {
    pub slot: usize,
    pub species: u16,
    pub move_id: u16,
    pub target: firered_native_prototype::Cell,
    pub frames: u32,
    pub(crate) released: bool,
    /// FLY: the Pokemon stays out and carries RED (escape_scene.rs); `frames` stops at the end of its coming out.
    pub flying: bool,
    /// The height in tiles of the Pokemon carrying RED up and away (and down again), None while it stands beside him.
    pub bird: Option<f32>,
}

/// Shows what the item storage asks now: a list (the field's list part, with the line FireRed prints under it in the text box), a line
/// to read, or the quantity (the text box says the question and the amount).
pub(crate) fn item_pc_show(field: &mut Field, simulation: &mut Simulation, session: &Session) {
    use firered_native_prototype::item_pc::{Out, SHOWN};
    let Some(flow) = field.item_pc.as_ref() else { return };
    let name = field.name.clone();
    match flow.out(&session.data, &session.state) {
        Out::List(l) => {
            let first_line = l.lines.get(l.start.min(l.lines.len().saturating_sub(1))).cloned().unwrap_or_default();
            // The menus stand at the top left as the PC's list does; an item list to its right (item_pc.c's window).
            let list = if l.scrolls {
                ChoiceList::scrolling(l.rows, l.start, l.back, SHOWN, (7, 1))
            } else {
                ChoiceList::from_rows(l.rows, l.start, l.back, firered_native_prototype::pc_menu::MENU_AT)
            };
            field.choice = Some(list);
            field.choice_answer = None;
            simulation.game.dialogue = Some((name, vec![first_line], 0));
        }
        Out::Message(line) => {
            field.choice = None;
            simulation.game.dialogue = Some((name, vec![line], 0));
        }
        Out::Ask { question, n } => {
            field.choice = None;
            simulation.game.dialogue = Some((name, vec![format!("{question}  \u{d7}{n:02}")], 0));
        }
        Out::Done => {
            field.choice = None;
            simulation.game.dialogue = None;
        }
    }
}

/// One frame of the item storage while its script waits: an answered list goes on, a read line is acknowledged, the quantity takes the
/// arrows (a held key repeats: menu_repeat.rs), and a list with a line for each row shows the one under the cursor. True when the
/// storage has been left.
pub(crate) fn item_pc_step(field: &mut Field, simulation: &mut Simulation, session: &mut Session, keys: &ButtonInput<KeyCode>) -> Result<bool, String> {
    use firered_native_prototype::item_pc::{Out, Press};
    let Some(mut flow) = field.item_pc.take() else { return Ok(true) };
    let Session { data, state, .. } = &mut *session;
    let pressed = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k));
    let before = flow.phase.clone();
    match flow.out(data, state) {
        Out::Done => {
            field.choice = None;
            simulation.game.dialogue = None;
            return Ok(true);
        }
        Out::List(l) => {
            if let Some((value, _)) = field.choice_answer.take() {
                field.choice = None;
                flow.answer(value, data, state);
            } else if l.lines.len() > 1 {
                // FireRed prints the description of the row under the cursor.
                if let (Some(list), Some(page)) = (field.choice.as_ref(), simulation.game.dialogue.as_mut()) {
                    if let Some(line) = l.lines.get(list.cursor()) {
                        page.1 = vec![line.clone()];
                    }
                }
            }
        }
        Out::Message(_) => {
            if pressed(&[KeyCode::Space, KeyCode::Enter, KeyCode::Escape, KeyCode::ShiftLeft, KeyCode::Backspace]) {
                flow.ack(state);
            }
        }
        Out::Ask { .. } => {
            let press = if pressed(&[KeyCode::Space, KeyCode::Enter]) {
                Some(Press::A)
            } else if pressed(&[KeyCode::Escape, KeyCode::ShiftLeft, KeyCode::Backspace]) {
                Some(Press::B)
            } else if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
                Some(Press::Up)
            } else if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
                Some(Press::Down)
            } else if pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]) {
                Some(Press::Left)
            } else if pressed(&[KeyCode::ArrowRight, KeyCode::KeyD]) {
                Some(Press::Right)
            } else {
                None
            };
            if let Some(press) = press {
                flow.ask_press(press, data, state);
            }
        }
    }
    // (an ask's amount is part of its phase, so a press that changes it shows it again)
    let changed = flow.phase != before;
    field.item_pc = Some(flow);
    if changed {
        item_pc_show(field, simulation, session);
    }
    Ok(false)
}

impl FieldMoveFx {
    /// The scene's first frame for the Pokemon of party slot `slot` (a kind `species`) working `move_id` on `target`.
    pub(crate) fn new(slot: usize, species: u16, move_id: u16, target: firered_native_prototype::Cell) -> Self {
        Self { slot, species, move_id, target, frames: 0, released: false, flying: false, bird: None }
    }
    /// FLY's scene: the same coming out, then the Pokemon stays and takes RED away.
    pub(crate) fn flying(slot: usize, species: u16, move_id: u16, target: firered_native_prototype::Cell) -> Self {
        Self { flying: true, ..Self::new(slot, species, move_id, target) }
    }
}
/// A stand-in for something the game does not have yet: one plain line, read before the script goes on.
pub(crate) fn stand_in(field: &mut Field, simulation: &mut Simulation, line: &str) {
    simulation.game.dialogue = Some((field.name.clone(), vec![line.into()], 0));
    field.message_ack = false;
    field.waiting = Some(Host::WaitButton);
}

/// FLDEFF_POKECENTER_HEAL (include/constants/field_effects.h).
pub(crate) const FLDEFF_POKECENTER_HEAL: u16 = 25;
/// FLDEFF_HALL_OF_FAME_RECORD (include/constants/field_effects.h): the Hall of Fame's own copy of the heal machine's glowing balls.
pub(crate) const FLDEFF_HALL_OF_FAME_RECORD: u16 = 62;
/// FLDEFF_PHOTO_FLASH (include/constants/field_effects.h): the Game Corner's photo printer.
pub(crate) const FLDEFF_PHOTO_FLASH: u16 = 69;
/// FLDEFF_DESTROY_DEOXYS_ROCK (include/constants/field_effects.h): the bursting of the rock of Birth Island.
pub(crate) const FLDEFF_DESTROY_DEOXYS_ROCK: u16 = 68;

/// The field takes the keys that act on it (field_control_avatar.c: input is not processed while a script's context is enabled): no script runs or waits
/// (a chooser, a naming screen, a shop, a message), no trainer has seen the player, no map is being entered, nothing holds the
/// player's body, and no line is up. Only then do the keys that act on the field act (quick save, the start menu, the team and
/// its shortcuts, the game speed, the practice battle); while it is not, they do nothing: no sound, no half-open menu. A player's
/// own step is not a hold (a key pressed mid-step is taken). OPTION (Tab) is the one way that stays: it only changes settings and
/// holds I'M STUCK, the way out of a script that never ends (BL-2932). Not main.rs's `field_free` (the HUD's: no script and nothing in the box): a hint or a save's notice in the box must not
/// stop the next key.
pub(crate) fn field_takes_keys(field: &Field, game: &firered_native_prototype::Game) -> bool {
    !field.active() && !field.sighting() && !field.entering() && !game.script_locked && game.dialogue.is_none()
}

/// MAY THE LIVE GAME BE SAVED NOW: the one answer every writer of it asks (quick save, the SAVE menu, RETURN TO TITLE's and QUIT's
/// YES, the autosave, the save on exit). FireRed saves from the start menu or a script's own `special` only, never in the middle of
/// another script; a save written while a script waits (a chooser, a pause, a line) or right after a script changed the map would
/// bring the player back into the middle of it. No battle, no fade back from one, no script, no trainer's sighting, no map being
/// entered, no step under way, no line up. What each writer does when the answer is no: quick save and the SAVE menu do nothing;
/// the autosave waits for the field to be free; RETURN TO TITLE and QUIT go on without saving (the last good save stays) and their
/// question says so.
pub(crate) fn may_save(field: &Field, game: &firered_native_prototype::Game, in_battle: bool, returning: bool) -> bool {
    !returning && field_takes_keys(field, game) && super::super::persistence::quiet(in_battle, game)
}

pub(crate) fn update(
    mut field: ResMut<Field>,
    mut simulation: ResMut<Simulation>,
    mut session: ResMut<Session>,
    prefs: Res<Preferences>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    replay: Res<Replay>,
    mut battle: ResMut<super::super::battle_screen::Screen>,
    roamers: Res<super::super::roaming::Roamers>,
    mut team: ResMut<super::super::team_screen::Team>,
    mut evolution: ResMut<super::super::evolution_screen::Evolution>,
    mut shop: ResMut<super::super::shop_screen::ShopScreen>,
    mut sound: ResMut<super::super::sound_device::SoundPlayer>,
    mut script_music: ResMut<super::super::script_music::ScriptMusic>,
    mut boxes: ResMut<super::super::boxes_screen::BoxesScreen>,
    scenery: Option<Res<super::super::models::Scenery>>,
) {
    simulation.game.field_scripts = prefs.field_scripts;
    // The trainer's song ends where FireRed's does: the battle's own song takes over as it starts; a script that ended with no
    // battle (a trainer who could not battle) leaves none playing.
    if field.encounter.is_some() && (battle.active || (field.vm.is_none() && field.sighting.is_none() && simulation.game.pending_script.is_none())) {
        field.encounter = None;
    }
    // The song a map load (and the return from a battle) starts: the saved one, else the location's own (script_music.rs).
    {
        let default = simulation.world.map(&simulation.game.map).music;
        script_music.sync(&simulation.game.map.clone(), default, battle.active, session.state.saved_music);
    }
    // Y-6: the scripts' texts say the save's names.
    if field.names[0] != session.state.player_name() || field.names[1] != session.state.rival_name() {
        field.names = [session.state.player_name().into(), session.state.rival_name().into()];
    }
    if simulation.game.player_name != session.state.player_name() {
        simulation.game.player_name = session.state.player_name().into();
    }
    // The team screen as a chooser and a trade's scene hold the script (it waits as `waitstate` does); an evolution after a battle does not.
    if prefs.menu || team.open || evolution.run.as_ref().is_some_and(|r| r.trade.is_some()) || evolution.hatch.is_some() {
        return;
    }
    // Who waves for a rematch is who the save has a mark for (the people's own movement reads it).
    field.actors.set_waving(&session.state.vs_seeker.ready);
    // battle_setup.c resets immunity when entering any battle.
    if battle.active && !replay.active {
        // A battle's start ends the field poison's pulse (BL-3217): one that was asked for never begins (mosaic.rs ends
        // the one on screen as it sees the battle).
        field.poison_fx = false;
        field.encounters.reset_modifiers();
        return;
    }
    if let Err(e) = field.scene(
        &mut simulation,
        &mut session,
        prefs.actor_scenes && prefs.field_scripts,
    ) {
        session.error = format!("Original map scene unavailable: {e}");
        return;
    }
    // The after-whiteout scene starts once the whiteout's lines are read (BL-2959).
    if simulation.game.dialogue.is_none() && !simulation.game.busy() && simulation.game.pending_script.is_none() {
        if let Some(script) = field.after_whiteout.take() {
            // The healer speaks: her name on the text box, as when talking to her.
            let map = simulation.world.map(&simulation.game.map);
            let name = map.npcs.iter().find(|n| map.service(n) == Some(firered_native_prototype::Service::Heal)).map_or(String::new(), |n| n.name.clone());
            simulation.game.pending_script = Some((script, name));
        }
    }
    note_text_song(&mut field, &simulation, &mut script_music);
    // A shop clerk with story scripts off (BL-2861 T6, D-41): Poke Balls topped up to 10, free.
    if let Some(name) = simulation.game.pending_clerk.take() {
        let lines = top_up_balls(&mut session);
        simulation.game.dialogue = Some((name, lines, 0));
    }
    // FLASH is a technique (field_move.rs FH-6, FH-15): in a dark cave, once it is on, its Pokemon comes out and lights the cave by itself;
    // nothing is chosen. The same scene a card's FLASH starts (below, `flash_use`), with FH-17's Pokemon.
    if field.vm.is_none()
        && field.fx.is_none()
        && !field.flash_use
        && simulation.game.pending_script.is_none()
        && field_takes_keys(&field, &simulation.game)
        && firered_native_prototype::flash::due(simulation.world.map(&simulation.game.map), &session.data, &session.state)
    {
        // D-585: its line first ("A wild STARYU came to help!" / "{MON} used FLASH!"), then the scene (field_move_use.rs).
        if let Some(who) = firered_native_prototype::field_move::doer(&session.data, &session.state, firered_native_prototype::field_move::FLASH, None) {
            super::super::field_move_use::begin(&mut field, &mut simulation, &session, firered_native_prototype::field_move::FLASH, who, super::super::field_move_use::Then::Flash);
        }
    }
    // D-583 / D-585 (Modern): A at a tree, a breakable rock or a boulder: the technique is used at once, no question, and its line is said first
    // (field_move_use.rs). FireRed original runs the tree's own script from its top, as before.
    if field.hm_use.is_none() && field.fx.is_none() && field.vm.is_none() {
        use firered_native_prototype::field_move as fm;
        let ahead = simulation.game.position.offset(simulation.game.facing);
        let label = simulation.game.pending_script.as_ref().map(|(l, _)| l.clone());
        let visit = match label.as_deref() {
            Some("EventScript_CutTree") => fm::tree_visit(&session.data, &session.state).map(|(e, w)| (fm::CUT, e, w)),
            Some("EventScript_RockSmash") => fm::rock_visit(&session.data, &session.state).map(|(e, w)| (fm::ROCK_SMASH, e, w)),
            _ => None,
        };
        if let (Some((k, effect, who)), Some(label)) = (visit, label.as_ref()) {
            if let Some(object) = field.actors.actors.iter().find(|a| a.present && a.at == ahead && a.object.script == *label).map(|a| a.object.local_id) {
                if super::super::field_move_use::begin(&mut field, &mut simulation, &session, k, who, super::super::field_move_use::Then::Script { effect, object }) {
                    simulation.game.pending_script = None;
                }
            }
        } else if label.as_deref() == Some("EventScript_StrengthBoulder") && fm::is_on(&session.data, &session.state, fm::STRENGTH) && simulation.game.surf.is_none() {
            if let Some(who) = fm::doer(&session.data, &session.state, fm::STRENGTH, None) {
                // FH-6: the flag FireRed's boulder script and its push read stays set for good.
                session.state.events.flag_set(fm::FLAG_SYS_USE_STRENGTH);
                if super::super::field_move_use::begin(&mut field, &mut simulation, &session, fm::STRENGTH, who, super::super::field_move_use::Then::Strength) {
                    simulation.game.pending_script = None;
                }
            }
        }
    }
    let started = if let Some((script, name)) = simulation.game.pending_script.take().map(|(script, name)| (saffron_gate_in(script, SAFFRON_BUILT), name)) {
        field.before = Some(session.state.clone());
        field.before_game = Some(simulation.game.clone());
        field.before_actors = Some(field.actors.clone());
        // FH-6 (Modern): STRENGTH is on by itself: the flag FireRed's boulder script reads (and says "STRENGTH made it possible ..." for) is set.
        if script == "EventScript_StrengthBoulder" && firered_native_prototype::field_move::is_on(&session.data, &session.state, firered_native_prototype::field_move::STRENGTH) {
            session.state.events.flag_set(firered_native_prototype::field_move::FLAG_SYS_USE_STRENGTH);
        }
        let script = script.clone();
        // The object a script is about: the one chosen (a field move in the party card), else the one of this script standing in
        // front of the player (two trees share a script), else the first.
        let ahead = simulation.game.position.offset(simulation.game.facing);
        field.selected = field.field_move.map(|(id, _)| id).unwrap_or_else(|| {
            let with_script = |a: &&firered_native_prototype::actors::Actor| a.object.script == script && a.present;
            field.actors.actors.iter().filter(with_script).find(|a| a.at == ahead).or_else(|| field.actors.actors.iter().find(with_script)).map_or(0, |a| a.object.local_id)
        });
        if script.starts_with("EventScript_AfterWhiteOut") {
            // field_specials.c SetWhiteoutRespawnHealerNpc: the nurse or Mom is the one talked to.
            let map = simulation.world.map(&simulation.game.map);
            if let Some(n) = map.npcs.iter().find(|n| map.service(n) == Some(firered_native_prototype::Service::Heal)) {
                field.selected = n.local_id;
            }
        }
        let face = match simulation.game.facing {
            firered_native_prototype::Cell(0, 1) => 1,
            firered_native_prototype::Cell(0, -1) => 2,
            firered_native_prototype::Cell(-1, 0) => 3,
            _ => 4,
        };
        let _ = session.state.events.var_set(0x800c, face);
        let _ = session.state.events.var_set(0x800f, field.selected);
        // A hidden item pressed: its flag, item and quantity where EventScript_HiddenItemScript reads them.
        if let Some(h) = simulation.game.pending_hidden.take() {
            let Session { data, state, .. } = &mut *session;
            if let Err(e) = firered_native_prototype::field::hidden_item_vars(&h, data, state) {
                eprintln!("{e}");
            }
        }
        field.script_label = script.clone();
        field.name_auto = name == SPEAKER_FROM_SCRIPT;
        field.name = if field.name_auto { person_name(simulation.world.map(&simulation.game.map), field.selected).unwrap_or_default() } else { name };
        match Vm::start(&field.data, &script) {
            Ok(mut vm) => {
                // InitScriptContext clears locals/stack, but preserves comparisonResult.
                vm.comparison = field.comparison;
                // gFieldEffectArguments[0] = GetCursorSelectionMonId() (fldeff_cut.c FieldCallback_CutTree).
                if let Some((_, slot)) = field.field_move.take() {
                    vm.field_effect_arguments[0] = slot as i16;
                    vm.lent = field.field_lent.take();
                }
                field.vm = Some(vm);
                field.stood = Some((simulation.game.map.clone(), simulation.game.position));
                field.player_walked = false;
                field.slide = [0.; 2];
                field.waiting = None;
                field.message_ack = false;
            }
            Err(e) => {
                eprintln!("Original script unavailable: {e}");
                simulation.game.script_locked = false;
                simulation.game.dialogue = Some(("Original field script".into(), vec!["This event is not in the game yet.".into()], 0));
                field.stop();
                return;
            }
        }
        true
    } else {
        false
    };
    let delta = if replay.active && replay.scene {
        1. / firered_native_prototype::TICK_HZ
    } else {
        time.delta_secs_f64().min(0.25) * f64::from(prefs.game_speed)
    };
    field.actor_time += delta;
    // The frames that went by, for the music's fades and the screen's (a script waits for them as FireRed's does).
    let frames = (delta * firered_native_prototype::TICK_HZ) as f32;
    script_music.tick(frames, sound.sounds.fanfare_waiting());
    field.fade.tick(frames);
    // The ship's second horn (Task_SSAnneRun) is asked for inside the frames' loop and sounded after it.
    let mut ship_horn = false;
    let mut lift_bell = false;
    let tick_result = (|| -> Result<(), String> {
        while field.actor_time >= 1. / firered_native_prototype::TICK_HZ {
            field.actor_time -= 1. / firered_native_prototype::TICK_HZ;
            ship_horn |= field.departure.tick().horn;
            // The lift's ride ends with its bell (Task_ElevatorShake: PlaySE(SE_DING_DONG)).
            if field.elevator_frames == 1 {
                lift_bell = true;
            }
            field.elevator_elapsed = if field.elevator_frames > 1 { field.elevator_elapsed + 1 } else { 0 };
            // Task_RunPokemonLeagueLightingEffect: FLAG_TEMP_2 (walked in), FLAG_TEMP_5 (a speech or battle holds the room), FLAG_TEMP_4 (the door is open).
            if let Some(light) = field.league_light.as_mut() {
                let flag = |n: u16| session.state.events.flag_get(n);
                light.tick(flag(0x2), flag(0x5));
                if flag(0x4) {
                    light.end();
                }
            }
            field.elevator_frames = field.elevator_frames.saturating_sub(1);
            field.ferry_frames = field.ferry_frames.saturating_sub(1);
            // Navel Rock's and Birth Island's scenes (legend.rs): the wing beats, the thunder of the rock bursting, the rock taken away and
            // the triangle set down where its journey ends.
            let beat = field.legend.tick();
            if beat.flap {
                sound.sounds.effect("SE_M_WING_ATTACK");
            }
            if beat.thunder2 {
                sound.sounds.effect("SE_THUNDER2");
            }
            if beat.thunder {
                // BlendPalettes to white and a fade back (DestroyDeoxysRockEffect_RockFragments), as the photo's flash.
                sound.sounds.effect("SE_THUNDER");
                field.fade.start(2, -1);
            }
            if beat.hide_rock {
                field.actors.command(&mut session.state, "hideobjectat", firered_native_prototype::legend::LOCALID_ROCK, &[])?;
            }
            if beat.burst_done {
                field.actors.command(&mut session.state, "removeobject", firered_native_prototype::legend::LOCALID_ROCK, &[])?;
            }
            if let Some(stage) = beat.arrived {
                // ShiftStillObjectEventCoords and SetObjEventTemplateCoords: the triangle stands at its new place, and is made there again.
                let (x, y) = firered_native_prototype::legend::COORDS[stage];
                for command in ["setobjectxy", "setobjectxyperm"] {
                    field.actors.command(&mut session.state, command, firered_native_prototype::legend::LOCALID_ROCK, &[x, y])?;
                }
            }
            // A script or words on screen hold everyone still (lock / lockall).
            let frozen = simulation.game.script_locked || simulation.game.dialogue.is_some() || field.vm.is_some();
            let (selected, hold) = (field.selected, field.hold);
            field.pc.tick();
            field.teleporter.tick();
            let flash_scene = field.flash_use;
            field.fx_shake = field.fx.as_ref().and_then(|fx| firered_native_prototype::field_move::index_of(&session.data, fx.move_id).map(|k| firered_native_prototype::field_fx::shake(k, fx.frames))).unwrap_or(0.);
            if let Some(fx) = field.fx.as_mut().filter(|fx| fx.flying) {
                // FLY: out and standing; the escape scene ends it (escape_scene.rs).
                fx.frames = (fx.frames + 1).min(firered_native_prototype::field_move::BACK_AT - 1);
            } else if let Some(fx) = field.fx.as_mut() {
                fx.frames += 1;
                if !fx.released && firered_native_prototype::field_move::released(fx.frames) {
                    // FieldMoveCallback_CutTree: PlaySE(SE_M_CUT), then the script goes on. (FLASH's own sound is below.)
                    fx.released = true;
                    if !flash_scene {
                        // The scene's sound by the technique's table (field_move.rs `sound`): CUT's cut, the rock's throw, STRENGTH's; SURF, WATERFALL
                        // and FLY have none of their own here (they no longer play CUT's).
                        let cue = firered_native_prototype::field_move::index_of(&session.data, fx.move_id).and_then(firered_native_prototype::field_move::technique).and_then(|t| t.sound);
                        if let Some(cue) = cue {
                            sound.sounds.effect(cue);
                        }
                    }
                }
                if firered_native_prototype::field_move::over(fx.frames) {
                    field.fx = None;
                }
            }
            // FLASH: once the Pokemon has done its move, FldEff_UseFlash: PlaySE(SE_M_REFLECT), FlagSet(FLAG_SYS_FLASH_ACTIVE) and
            // the script EventScript_FldEffFlash (animateflash 0, setflashlevel 0), which opens the circle.
            if flash_scene && field.fx.as_ref().map_or(true, |f| f.released) {
                field.flash_use = false;
                sound.sounds.effect("SE_M_REFLECT");
                firered_native_prototype::flash::light(&mut session.state);
                simulation.game.pending_script = Some(("EventScript_FldEffFlash".into(), String::new()));
            }
            // AnimateFlash's task (UpdateFlashLevelEffect), a call a frame.
            if let Some(o) = field.flash_open.as_mut() {
                o.tick();
                if o.done() {
                    field.flash_open = None;
                }
            }
            let Field { data, actors, .. } = &mut *field;
            let sim = &mut *simulation;
            let around = hold.around(&sim.world, frozen, selected);
            actors.tick(data, &mut sim.game, &around)?;
        }
        Ok(())
    })();
    if ship_horn {
        sound.sounds.effect_number(firered_native_prototype::ss_anne_scene::SE_SS_ANNE_HORN);
    }
    if lift_bell {
        sound.sounds.effect("SE_DING_DONG");
    }
    // PlaySpinSound: each step the spinner floor carries him.
    if std::mem::take(&mut simulation.game.spun) {
        sound.sounds.effect("SE_M_RAZOR_WIND2");
    }
    if let Some(Host::WildBattle) = field.waiting.clone() {
        if battle.active {
            return;
        }
        if let Some(winner) = battle.battle.winner {
            let Session {
                data: core_data,
                state,
                ..
            } = &mut *session;
            // random.c exposes one global RNG. The bounded battle engine records how
            // many calls it made so the persistent field stream can resume exactly
            // where the resolved battle left it.
            state.rng.state = battle.battle.rng.state;
            // E-1b (#97's read): a HEAL BELL on the battle's last turn still reaches the team.
            party_heal_back(&mut field, &mut battle.battle, state);
            // RM-6, RM-7 (ReturnFromBattleToOverworld): the roamer keeps the HP and status it ended with and moves to another set at
            // once; only a win or a catch retires it (a run, a white-out, a ROAR or its own flight do not).
            if battle.battle.roamer {
                if let Some(mut seen) = field.wild_mon.clone() {
                    battle.battle.mons[1].sync_to_pokemon(&mut seen);
                    let outcome = firered_native_prototype::roamer::Outcome::of(winner, battle.battle.caught);
                    // The Sevii pair's record when the one fought is its (LATIAS or LATIOS), else the three's.
                    let sevii = state.lati.current.as_ref().is_some_and(|r| r.active && core_data.ids.get(&format!("SPECIES_{}", r.species)) == Some(&seen.species));
                    if sevii {
                        state.lati.after_battle_in(&firered_native_prototype::roamer::SEVII_SETS, &mut state.rng, outcome, seen.hp, seen.status);
                    } else {
                        state.roamers.after_battle(&mut state.rng, outcome, seen.hp, seen.status);
                    }
                }
            }
            state.rng.calls = state
                .rng
                .calls
                .wrapping_add(u64::from(battle.battle.rng.calls));
            if winner == 0 {
                // PAY DAY's coins at a won battle (BattleScript_PayDayMoneyAndPickUpItems); a catch ends by the ball's
                // own script, which gives none.
                if !battle.battle.caught {
                    let coins = battle.battle.give_payday();
                    state.add_money(coins);
                }
                if let Some(pmon) = state.party.get_mut(field.wild_party_slot) {
                    battle.battle.mons[0].sync_to_pokemon(pmon);
                }
                // Then pickup (BattleScript_PayDayMoneyAndPickUpItems), on the party as it leaves the battle.
                if !battle.battle.caught {
                    state.pickup(core_data);
                }
                if battle.battle.caught {
                    if let Some(mut captured) = field.wild_mon.take() {
                        battle.battle.mons[1].sync_to_pokemon(&mut captured);
                        // CT-3: the nickname the player gave it after the catch.
                        if let Some(nick) = battle.caught_nick.take() {
                            captured.nickname = Some(nick);
                        }
                        let caught_species = captured.species;
                        let caught_personality = captured.personality;
                        match state.give_mon(core_data, captured) {
                            Ok(firered_native_prototype::core::GiveMonResult::Party) => {
                                if let Err(e) =
                                    state.pokedex.set_caught(caught_species, caught_personality)
                                {
                                    session.error = format!("Pokédex update unavailable: {e}");
                                }
                            }
                            Ok(firered_native_prototype::core::GiveMonResult::Pc {
                                box_id,
                                ..
                            }) => {
                                // Where it went is said in FireRed's words while the battle is still on screen (the director,
                                // from the same rule); the once-per-box flag that message sets is set here, as FireRed's does.
                                let name = super::super::team_screen::species_name(core_data, caught_species);
                                let strings = firered_native_prototype::engine::active();
                                let _ = state.sent_to_pc_pages(box_id, &name, &|id| strings.and_then(|b| b.strings.get(id).cloned()));
                                if let Err(e) =
                                    state.pokedex.set_caught(caught_species, caught_personality)
                                {
                                    session.error = format!("Pokédex update unavailable: {e}");
                                }
                            }
                            Ok(firered_native_prototype::core::GiveMonResult::Full) => {
                                session.error =
                                    "Capture unavailable: Pokémon storage is full".into();
                            }
                            Err(e) => session.error = format!("Capture unavailable: {e}"),
                        }
                    }
                }
            } else if winner == 1 {
                let (pages, problem) = white_out(&mut simulation, state, core_data, &mut field);
                simulation.game.dialogue = Some(("Whiteout".into(), pages, 0));
                if let Some(e) = problem {
                    session.error = e;
                }
            } else if winner == 2 && battle.battle.safari.is_none() {
                if let Some(pmon) = state.party.get_mut(field.wild_party_slot) {
                    battle.battle.mons[0].sync_to_pokemon(pmon);
                }
            }
            // ReturnFromBattleToOverworld (battle_main.c 3915-3921): POKeRUS, after the battle (JE-5: Modern's; FireRed's own is a stub).
            if session.state.rules().modern_extras() {
                let st = &mut session.state;
                firered_native_prototype::pokerus::after_battle(&mut st.party, &mut st.rng);
            }
        }
        field.waiting = None;
        field.wild_mon = None;
        if field.vm.is_some() {
            // A battle a script started (special StartMarowakBattle, CB2_EndMarowakBattle, battle_setup.c 447-464): a whiteout
            // ends the script; else VAR_RESULT says whether the player did not win (TRUE: run, or the like), and the script,
            // still holding the player, goes on with it.
            let outcome = battle.battle.winner;
            field.battle_outcome = battle_outcome(&battle.battle);
            // The map's OnResume script (Route12_OnResume, Route16_OnResume: battle-return, field_control and the static Pokemon's maps
            // all the same): with FLAG_SYS_SPECIAL_WILD_BATTLE set it takes the object the player talked to out of the map
            // (`removeobject VAR_LAST_TALKED`), which also sets that object's own hide flag. A whiteout leaves the map instead.
            if outcome != Some(1) && session.state.events.flag_get(FLAG_SYS_SPECIAL_WILD_BATTLE) {
                let last = field.selected;
                field.actors.remove(last, &mut session.state);
            }
            if outcome == Some(1) {
                field.stop();
                simulation.game.script_locked = false;
            } else if let Err(e) = session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, u16::from(outcome != Some(0))) {
                session.error = format!("The battle's answer was not kept: {e}");
            }
        } else {
            simulation.game.script_locked = false;
        }
        // CB2_EndSafariBattle (safari_zone.c 60-81): the balls left stay the game's; with none left, a throw that did not catch ends the
        // game by SafariZone_EventScript_OutOfBallsMidBattle (the way back to the gate), a catch by SafariZone_EventScript_OutOfBalls.
        if let Some(safari) = battle.battle.safari.take() {
            session.state.safari_balls = safari.balls;
            let script = if safari.out_of_balls {
                Some(firered_native_prototype::safari::OUT_OF_BALLS_MID_BATTLE_SCRIPT)
            } else if battle.battle.caught && safari.balls == 0 {
                Some(firered_native_prototype::safari::OUT_OF_BALLS_SCRIPT)
            } else {
                None
            };
            if let Some(script) = script {
                simulation.game.pending_script = Some((script.into(), "Safari".into()));
                simulation.game.script_locked = true;
            }
        }
    }
    let cur_cell = (simulation.game.map.clone(), simulation.game.position);
    // FL-11: in the sky no step is a step of the ground's (no poison, no Repel, no wild Pokemon, no step counts): where he is is only
    // remembered, so that the first frame on the ground again is no step from where he rose.
    if simulation.game.sky.is_some() {
        field.last_step_cell = Some(cur_cell.clone());
    }
    if simulation.game.motion.is_none() && simulation.game.sky.is_none() && field.last_step_cell.as_ref() != Some(&cur_cell) {
        let previous = field.last_step_cell.replace(cur_cell.clone());
        // Initial placement, map loads and scripted warps are not walking steps.
        // Map entry resets immunity but preserves the private RNG and previous behavior.
        let map_changed = previous.as_ref().is_none_or(|(map, _)| map != &cur_cell.0);
        // RM-3 (F-73): the roamer moves when the player changes maps. A game placed or loaded on a map (no map before it) is not a change,
        // so a loaded game does not reshuffle it (RM-4).
        if previous.as_ref().is_some_and(|(map, _)| map != &cur_cell.0) {
            let moved = {
                let Session { data, state, .. } = &mut *session;
                firered_native_prototype::roamer::map_changed(data, state, &cur_cell.0).and_then(|()| {
                    // The Sevii Islands' pair (Modern and Custom, once Hoenn is linked).
                    if state.rules().extra_legends() {
                        firered_native_prototype::roamer::lati_map_changed(data, state, &cur_cell.0)
                    } else {
                        Ok(())
                    }
                })
            };
            if let Err(e) = moved {
                session.error = format!("The roamer's move was not kept: {e}");
            }
        }
        if map_changed {
            field.encounters.reset_modifiers();
            field.pc.clear();
            field.teleporter.clear();
            field.departure.clear();
            // S-9 (Y-12): where this release's story ends, the game says so, once.
            if let Some(row) = story_ends_here(&cur_cell.0, &session.state).filter(|_| simulation.game.dialogue.is_none()) {
                session.state.events.flag_set(firered_native_prototype::game_flags::id(row.said));
                simulation.game.dialogue = Some((String::new(), vec![row.line.into()], 0));
            }
        }
        // One step: a cell on, or a finished ledge jump (FireRed counts the jump as one step: two cells straight over a
        // ledge tile). Every step counter below goes through this one detection.
        let walked = previous.is_some_and(|(map, cell)| {
            if map != cur_cell.0 {
                return false;
            }
            let (dx, dy) = (cur_cell.1 .0 - cell.0, cur_cell.1 .1 - cell.1);
            if dx.abs() <= 1 && dy.abs() <= 1 {
                return true;
            }
            let jump = (dx == 0) != (dy == 0) && dx.abs().max(dy.abs()) == 2;
            let d = firered_native_prototype::Cell(dx.signum(), dy.signum());
            let over = firered_native_prototype::Cell(cell.0 + d.0, cell.1 + d.1);
            jump && firered_native_prototype::ledge_jump(simulation.world.map(&cur_cell.0).behavior(over), d)
        });
        // The step poison is FireRed's step rule, not a script: it runs in Story and in Free Play alike.
        if walked
            && !field.active()
            && !started
            && simulation.game.dialogue.is_none()
            && !simulation.game.script_locked
            && field.waiting.is_none()
            && !replay.active
        {
            let map = simulation.world.map(&simulation.game.map);
            let behavior = map.behavior(simulation.game.position);
            let secret_base = map.source.contains("SecretBase_");
            let birth_island = map.source == "BirthIsland_Exterior";
            if prefs.field_scripts {
                if let Err(e) = session.state.massage_step() {
                    session.error = format!("Original step counter unavailable: {e}");
                    return;
                }
                // IncrementBirthIslandRockStepCount: the steps on Birth Island's outside since the triangle was touched (legend.rs).
                if birth_island {
                    use firered_native_prototype::legend as lg;
                    let events = &mut session.state.events;
                    if let Err(e) = events.var_get(lg::VAR_STEP_COUNTER).and_then(|n| events.var_set(lg::VAR_STEP_COUNTER, lg::count_step(n))) {
                        session.error = format!("Original step counter unavailable: {e}");
                        return;
                    }
                }
                // The happiness steps (UpdateHappinessStepCounter): every 128 steps, a chance of FRIENDSHIP_EVENT_WALKING for each Pokemon.
                let Session { data, state, .. } = &mut *session;
                if let Err(e) = state.happiness_step(data) {
                    session.error = format!("Original step counter unavailable: {e}");
                    return;
                }
            }
            // The VS SEEKER's steps (UpdateVsSeekerStepCounter, field_control_avatar.c 649-668): before the poison count, never on a
            // forced-move tile. The end of an offer runs FireRed's own script and counts no poison for the step.
            if !firered_native_prototype::encounter::forced_movement(behavior) {
                let has_item = session.data.ids.get("ITEM_VS_SEEKER").is_some_and(|&item| session.state.bag.has(&session.data, item, 1));
                let waving: Vec<u16> = session.state.vs_seeker.ready.iter().map(|(id, _)| *id).collect();
                if firered_native_prototype::vs_seeker::count_step(&mut session.state, has_item) {
                    field.seeker_waved = waving;
                    simulation.game.pending_script = Some(("EventScript_VsSeekerChargingDone".into(), String::new()));
                    simulation.game.script_locked = true;
                    return;
                }
            }
            // POISON IN THE FIELD (BL-3217): off, walking never hurts and nothing is shown or played.
            let forced = firered_native_prototype::encounter::forced_movement(behavior);
            let mut poison_script = false;
            if session.state.rules().poison_in_field() && !forced {
                let poison = match {
                    let Session { data, state, .. } = &mut *session;
                    state.field_poison_step(data, secret_base)
                } {
                    Ok(result) => result,
                    Err(e) => {
                        session.error = format!("Original field poison unavailable: {e}");
                        return;
                    }
                };
                // DoPoisonFieldEffect: FldEffPoison_Start, its sound and its mosaic, whenever a Pokémon was poisoned.
                if poison.poisoned > 0 {
                    field.poison_fx = true;
                    sound.sounds.hook("field.poison");
                    poison_script = true;
                }
                if !poison.fainted.is_empty() {
                    // Task_TryFieldPoisonWhiteOut: gText_PkmnFainted3 for each, in the team's order, then the whiteout.
                    let mut pages: Vec<String> = poison
                        .fainted
                        .iter()
                        .map(|&i| format!("{} fainted…", mon_name(&session.data, &session.state.party[i])))
                        .collect();
                    if session.state.party.iter().all(|mon| mon.hp == 0) {
                        let (more, problem) = {
                            let Session { data, state, .. } = &mut *session;
                            white_out(&mut simulation, state, data, &mut field)
                        };
                        pages.extend(more);
                        if let Some(e) = problem {
                            session.error = e;
                        }
                    }
                    simulation.game.dialogue = Some(("Poison".into(), pages, 0));
                    // EventScript_FieldPoison preempts Repel and encounter checks.
                    return;
                }
            }
            // TryStartStepCountScript (field_control_avatar.c 649-675): a step on a forced-movement tile, and a step that started the
            // poison script, never reach ShouldEggHatch, whose first line (daycare.c 1187) counts the step for the Route 5 Day Care.
            // IncrementResortGorgeousStepCounter (field_control_avatar.c 221, field_specials.c 661): every step counts toward Selphy's wish.
            if let Err(e) = firered_native_prototype::sevii_story::resort_step(&mut session.state) {
                session.error = e;
                return;
            }
            if !forced && !poison_script {
                firered_native_prototype::day_care::walk_step(&mut session.state);
                // Four Island's Day Care (breeding.rs; daycare.c ShouldEggHatch -> TryProduceOrHatchEgg): the egg roll and the egg cycles. An egg that
                // hatches starts FireRed's script (field_control_avatar.c 664-675) in place of any encounter.
                let hatching = {
                    let Session { data, state, .. } = &mut *session;
                    firered_native_prototype::breeding::walk_step(data, state)
                };
                if let Some(slot) = hatching {
                    if let Err(e) = session.state.events.var_set(0x8004, slot as u16) {
                        session.error = e;
                        return;
                    }
                    simulation.game.pending_script = Some(("EventScript_EggHatch".into(), String::new()));
                    simulation.game.script_locked = true;
                    return;
                }
            }
            // SafariZoneTakeStep (safari_zone.c 42-53; field_control_avatar.c 676, after the poison and the egg): in the Safari Zone
            // game each step counts down, and at 0 SafariZone_EventScript_TimesUp runs (the PA, then the way back to the gate).
            if session.state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG) {
                let (left, up) = firered_native_prototype::safari::take_step(session.state.safari_steps);
                session.state.safari_steps = left;
                if up {
                    simulation.game.pending_script = Some((firered_native_prototype::safari::TIMES_UP_SCRIPT.into(), "Safari".into()));
                    simulation.game.script_locked = true;
                    return;
                }
            }
        }
        // Wild encounters are their own setting (on by default), not part of the partial original
        // field scripts or the rival-battle shortcut (BL-2864).
        if walked
            && prefs.wild_encounters
            && !field.active()
            && !started
            && simulation.game.dialogue.is_none()
            && !simulation.game.script_locked
            && field.waiting.is_none()
            && !replay.active
        {
            let map = simulation.world.map(&simulation.game.map);
            let behavior = map.behavior(simulation.game.position);
            let terrain = map.encounter_type(simulation.game.position);
            let tower = map.source.contains("PokemonTower_");
            let step_result = (|| -> Result<(), String> {
                // field_control_avatar.c: Repel expires before the encounter test.
                // Union Room/playback and forced-avatar movement are not native modes yet.
                if !firered_native_prototype::encounter::forced_movement(behavior)
                    && session.state.events.update_repel_counter(false, false)?
                {
                    let script = firered_native_prototype::item_use::repel_again_script(&session.data, &session.state).unwrap_or("EventScript_RepelWoreOff");
                    simulation.game.pending_script = Some((script.into(), "Repel".into()));
                    simulation.game.script_locked = true;
                    return Ok(());
                }
                // In the Safari Zone game no Pokemon of the player's takes part (DoSafariBattle), so a fainted team does not stop the
                // encounter: the battle needs only a slot to stand on.
                let safari_game = session.state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG);
                let Some(party_slot) = session.state.party.iter().position(|p| p.hp > 0).or(if safari_game && !session.state.party.is_empty() { Some(0) } else { None }) else {
                    return Ok(());
                };
                // Where wild Pokémon roam the grass, a battle starts only by touching one (BL-2866):
                // Repel counting and poison above still run on every step, the hidden roll does not.
                // (Grass that holds none keeps FireRed's step roll at the map's rate: `covers`.)
                if roamers.applies && terrain != WATER_TERRAIN && roamers.state.covers(&cur_cell.0, cur_cell.1) {
                    return Ok(());
                }
                // DoWildEncounterRateTest: 80 percent of the rate while on the bike (here: ridden).
                let modifiers = firered_native_prototype::encounter::RateModifiers {
                    cycling: simulation.game.mount.is_some(),
                    ..firered_native_prototype::encounter::RateModifiers::from_party(&session.data, &session.state)
                };
                let step = firered_native_prototype::encounter::LandStep {
                    behavior,
                    eligible_terrain: terrain == 1 || terrain == WATER_TERRAIN,
                    repel_steps: session.state.events.var_get(0x4020)?,
                    repel_lead_level: Some(session.state.party[party_slot].level),
                    modifiers,
                    // RM-5: FireRed's invisible roll for the roamer on this map (land with visible roaming off, and water always).
                    roamer_level: firered_native_prototype::roamer::on_map(&session.state, &cur_cell.0).map(|(r, _)| r.level),
                    ..Default::default()
                };
                let Field {
                    encounter_data,
                    encounters,
                    ..
                } = &mut *field;
                // StandardWildEncounter: a water tile (the encounter type of the player's own tile) draws from the map's water table.
                // The map's tables are found by its FireRed name (fishing::table_key), as every wild lookup does; the Tanoby chambers
                // give no header until FLAG_SYS_UNLOCKED_TANOBY_RUINS (wild_encounter.c UnlockedTanobyOrAreNotInTanoby).
                let key = firered_native_prototype::fishing::table_key(&simulation.world, &cur_cell.0);
                let step = firered_native_prototype::encounter::LandStep {
                    disabled: step.disabled || encounter_data.locked(&key, |flag| session.state.events.flag_get(flag)),
                    // SV-11: Modern, once Hoenn is linked, a map on the design's list gains its Hoenn visitors (visitors.rs).
                    visitors: firered_native_prototype::visitors::of(&session.state, &key, if terrain == WATER_TERRAIN { firered_native_prototype::visitors::Way::Water } else { firered_native_prototype::visitors::Way::Land }),
                    // PX-9: the ALTERING CAVE holds the table the boat trips have stepped to (Modern, after the National Pokedex).
                    variant: firered_native_prototype::encounter::altering_variant(&session.state),
                    // PX-1: Modern takes both versions' Pokemon, half each where a slot differs.
                    both: session.state.rules().beyond_kanto(),
                    ..step
                };
                let draw = || u32::from(session.state.rng.next16());
                let selected = if terrain == WATER_TERRAIN {
                    encounter_data.water_step(&key, encounters, step, draw)
                } else {
                    encounter_data.land_step(&key, encounters, step, draw)
                };
                let Some((species_name, level)) = selected else {
                    return Ok(());
                };
                // RM-5, RM-6 (StartRoamerBattle): the roamer took the encounter.
                if std::mem::take(&mut field.encounters.roamer_hit) {
                    field.wild_on_water = terrain == WATER_TERRAIN;
                    begin_roamer_battle(party_slot, &mut field, &mut simulation, &mut session, &mut battle)?;
                    return Ok(());
                }
                let last_slot = field.encounters.last_slot;
                // In the Safari Zone game the encounter is the Safari battle (StartWildBattle: DoSafariBattle), begun below.
                // StartWildBattle (battle_setup.c 222-248): in the Pokemon Tower without the SILPH SCOPE the wild Pokemon is a
                // GHOST; with it, it is an ordinary one.
                let ghost = if tower && !has_silph_scope(&session) { Ghost::Unknown } else { Ghost::None };
                // CT-6i: a Pokemon met on the water is "on the water" for the DIVE BALL.
                field.wild_on_water = terrain == WATER_TERRAIN;
                // GenerateWildMon for UNOWN (wild_encounter.c): in a Tanoby chamber its personality is drawn until its letter is the one the
                // slot gives (`fr_forms::unown`); anywhere else it has no chamber and is made as any wild kind (an error, as before).
                let made = match firered_native_prototype::fr_forms::unown::chamber_of(&key) {
                    Some(chamber) if species_name.eq_ignore_ascii_case("unown") && terrain != WATER_TERRAIN => {
                        let Session { data, state, .. } = &mut *session;
                        Some(firered_native_prototype::fr_forms::unown::wild(data, state, chamber, last_slot, level)?)
                    }
                    _ => None,
                };
                begin_wild_battle_as(&species_name, level, party_slot, ghost, made, &mut field, &mut simulation, &mut session, &mut battle)?;
                Ok(())
            })();
            if let Err(e) = step_result {
                session.error = format!("Original wild encounter unavailable: {e}");
                eprintln!("{}", session.error);
            }
            if battle.active || simulation.game.pending_script.is_some() {
                return;
            }
        }
    }
    if !field.active() {
        // With the map's scenes on, a person who walked is where the world's data says only once this puts them there: the
        // cell the player talks to is the one the person stands on (as the fixture's people have it, every frame).
        if !field.actors.fixture && !field.actors.map.is_empty() {
            field.actors.sync_fixture(&mut simulation.world);
        }
        if let Err(e) = tick_result {
            session.error = format!("Actor update failed: {e}");
        }
        return;
    }
    let advance =
        !started && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter));
    let result = (|| -> Result<(), String> {
        tick_result?;
        // D-570(2): the card of the end credits holds the script until its time is up and the player presses on.
        if let Some(t) = field.card {
            let t = t + delta as f32;
            if !crate::closing_card::done(t, advance) {
                field.card = Some(t);
                return Ok(());
            }
            field.card = None;
        }
        if let Some(wait) = field.waiting.clone() {
            match wait {
                Host::WaitMovement { id, map } => {
                    field.target(map)?;
                    if !field.actors.finished(id) {
                        return Ok(());
                    }
                }
                Host::WaitMessage | Host::WaitButton => {
                    if !advance {
                        return Ok(());
                    }
                    if let Some((_, pages, index)) = &mut simulation.game.dialogue {
                        if *index + 1 < pages.len() {
                            *index += 1;
                            return Ok(());
                        }
                        field.last_page = pages[*index].clone();
                    }
                    simulation.game.dialogue = None;
                    if std::mem::take(&mut field.card_armed) {
                        field.card = Some(0.);
                        return Ok(());
                    }
                    if wait == Host::WaitMessage {
                        field.message_ack = true;
                    }
                }
                Host::Delay(_) => {
                    field.remaining -= delta;
                    if field.remaining > 0. {
                        return Ok(());
                    }
                }
                // A list a script asked for (LP-12): choice_screen::controls takes the player's presses and leaves the
                // answer; the script goes on with it in VAR_RESULT. A list that stays open (BADGES) is suspended, not closed.
                Host::Choice(_) => {
                    let Some((value, closes)) = field.choice_answer.take() else {
                        return Ok(());
                    };
                    session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, value)?;
                    simulation.game.dialogue = None;
                    if closes {
                        field.choice = None;
                    }
                }
                Host::TrainerBattle {
                    mode,
                    trainer,
                    flags,
                } => {
                    if battle.active {
                        if replay.active && !battle.battle.double {
                            let screen = &mut *battle;
                            while screen.battle.winner.is_none() {
                                let _ = screen.battle.play(&screen.data, 0);
                            }
                            screen.active = false;
                        } else {
                            return Ok(());
                        }
                    }
                    if let Some(winner) = battle.battle.winner.filter(|_| mode == firered_native_prototype::master_trainers::DUEL_MODE) {
                        // 0.25.0 MT-4, MT-9: a Master Trainer's duel. The team comes back as it was (nothing gained or lost: no EXP, money,
                        // trainer flag or white-out); a win goes in the Book, a loss may be tried again at once.
                        session.state.rng.state = battle.battle.rng.state;
                        session.state.restore_duel_team();
                        battle.duel = false;
                        battle.learn.clear();
                        battle.evolve_after.clear();
                        if winner == 0 {
                            let kind = firered_native_prototype::master_trainers::kind_of_trainer(trainer).ok_or("A duel's trainer is a master's")?;
                            firered_native_prototype::master_trainers::record_win(&mut session.state, kind, firered_native_prototype::master_trainers::today());
                            session.state.events.var_set(0x800d, 1)?;
                        } else if winner == 1 {
                            session.state.events.var_set(0x800d, 0)?;
                        } else {
                            return Err(format!("Invalid trainer battle outcome {winner}"));
                        }
                    } else if let Some(winner) = battle.battle.winner {
                        session.state.rng.state = battle.battle.rng.state;
                        // ClearRematchStateByTrainerId (battle_main.c 3848): the end of any trainer battle clears the marks of the
                        // opponent's row, his pair's too; a rematch won also clears the mark of the object talked to
                        // (ClearRematchStateOfLastTalked, battle_setup.c 954-979; its flag is the rematch trainer's own, set below).
                        {
                            let near: Vec<(u16, u16)> = firered_native_prototype::vs_seeker::gather(&field.actors, &field.data).iter().map(|s| (s.local_id, s.trainer)).collect();
                            let Session { data, state, .. } = &mut *session;
                            firered_native_prototype::vs_seeker::clear_after_battle(&data.rematches, state, trainer, &near);
                            if winner == 0 && matches!(mode, 5 | 7) {
                                state.vs_seeker.clear(field.selected);
                            }
                        }
                        // E-1b (#97's read): a HEAL BELL on the battle's last turn still reaches the team.
                        party_heal_back(&mut field, &mut battle.battle, &mut session.state);
                        session.state.rng.calls = session
                            .state
                            .rng
                            .calls
                            .wrapping_add(u64::from(battle.battle.rng.calls));
                        if battle.battle.double {
                            // Both of the player's places go back to their team entries (the one that came in for a fallen place
                            // is in the place's slot; the fallen one went back when it was replaced).
                            for b in [0usize, 2] {
                                let slot = battle.battle.party_active[b];
                                let pmon = session.state.party.get_mut(slot).ok_or("Trainer battle party slot disappeared")?;
                                battle.battle.mons[b].sync_to_pokemon(pmon);
                            }
                        } else {
                            let pmon = session
                                .state
                                .party
                                .get_mut(field.trainer_party_slot)
                                .ok_or("Trainer battle party slot disappeared")?;
                            battle.battle.mons[0].sync_to_pokemon(pmon);
                        }
                        // ReturnFromBattleToOverworld: POKeRUS after the battle (JE-5, Modern).
                        if session.state.rules().modern_extras() {
                            let st = &mut session.state;
                            firered_native_prototype::pokerus::after_battle(&mut st.party, &mut st.rng);
                        }
                        if winner == 0 {
                            let base = session.data.trainer(trainer).map_or(0, |t| t.prize());
                            // gBattleStruct->moneyMultiplier: an AMULET COIN that came in at any point, either side.
                            let prize = if battle.battle.prize_doubled { base * 2 } else { base };
                            session.state.add_money(prize);
                            // Then PAY DAY's coins (BattleScript_LocalTrainerBattleWon -> PayDayMoneyAndPickUpItems).
                            let coins = battle.battle.give_payday();
                            session.state.add_money(coins);
                            // Then pickup, the script's next command.
                            if mode != TOWER_MODE {
                                let Session { data, state, .. } = &mut *session;
                                state.pickup(data);
                            }
                            // ReturnFromBattle stores B_OUTCOME_WON; the early-rival
                            // callback replaces it with FALSE for its script branch.
                            session
                                .state
                                .events
                                .var_set(0x800d, if mode == 9 { 0 } else { 1 })?;
                            if mode != TOWER_MODE {
                                session.state.events.flag_set(0x500 + trainer);
                            }
                        } else if winner == 1 {
                            session
                                .state
                                .events
                                .var_set(0x800d, if mode == 9 { 1 } else { 2 })?;
                            // battle_setup.c:CB2_EndTrainerBattle only lets an early
                            // rival loss continue when RIVAL_BATTLE_HEAL_AFTER is set.
                            if mode == TOWER_MODE {
                                // The Tower's loss is no whiteout: VAR_RESULT is B_OUTCOME_LOST and the script warps to the lobby.
                            } else if mode == 9 && flags & 1 != 0 {
                                let sess = &mut *session;
                                sess.state.heal_party(&sess.data)?;
                                sess.state.events.flag_set(0x500 + trainer);
                            } else {
                                let (pages, problem) = {
                                    let Session { data, state, .. } = &mut *session;
                                    white_out(&mut simulation, state, data, &mut field)
                                };
                                if let Some(e) = problem {
                                    session.error = e;
                                }
                                simulation.game.dialogue = Some(("Whiteout".into(), pages, 0));
                                field.stop();
                                simulation.game.script_locked = false;
                                mirror(&session, &mut simulation.game);
                                return Ok(());
                            }
                        } else {
                            return Err(format!("Invalid trainer battle outcome {winner}"));
                        }
                    }
                }
                Host::WildBattle => {}
                // The old man's lesson (special StartOldManTutorialBattle, then waitstate): the script goes on when it is over.
                Host::OldManLesson => {
                    if battle.active {
                        return Ok(());
                    }
                    battle.demo = None;
                }
                // `waitfanfare`: the table's length of the fanfare, on the sound player's clock (Z-3).
                Host::WaitSound(_) => {
                    if sound.sounds.fanfare_waiting() {
                        return Ok(());
                    }
                }
                Host::WaitFieldEffect(FLDEFF_POKECENTER_HEAL | FLDEFF_HALL_OF_FAME_RECORD) => {
                    if sound.sounds.heal_effect_waiting() {
                        return Ok(());
                    }
                    // The effect is over: the line that stayed up through it goes with it (the next line is the script's).
                    simulation.game.dialogue = None;
                }
                // A field move's scene: the script (`waitstate`, `waitfieldeffect`) goes on when the effect is released.
                // The rock of Birth Island is bursting (FLDEFF_DESTROY_DEOXYS_ROCK): the script (`waitfieldeffect`) goes on when it is gone.
                Host::WaitFieldEffect(FLDEFF_DESTROY_DEOXYS_ROCK) => {
                    if field.legend.burst.is_some() {
                        return Ok(());
                    }
                }
                Host::WaitState | Host::WaitFieldEffect(FLDEFF_USE_CUT_ON_TREE | FLDEFF_USE_ROCK_SMASH) => {
                    if field.town_map != 0 || field.hall_of_fame != 0 || field.legend.busy() || field.fx.as_ref().is_some_and(|f| !firered_native_prototype::field_move::released(f.frames)) {
                        return Ok(());
                    }
                }
                // `waitmoncry`: until the cry has sounded.
                Host::WaitCry => {
                    if sound.sounds.cry_waiting() {
                        return Ok(());
                    }
                }
                // `fadeoutbgm`: until the song is paused or stopped (scrcmd.c IsBGMPausedOrStopped).
                Host::WaitMusicPause => {
                    if !script_music.paused_or_stopped() {
                        return Ok(());
                    }
                }
                // `animateflash`: until the circle has grown (Task_WaitForFlashUpdate: ScriptContext_Enable).
                Host::AnimateFlash(_) => {
                    if field.flash_open.is_some() {
                        return Ok(());
                    }
                }
                // `fadescreen`: until the palette fade is over (IsPaletteNotActive).
                Host::WaitScreenFade => {
                    if field.fade.active() {
                        return Ok(());
                    }
                }
                // The shop is open: the script waits for it (shop_screen.rs); its close lets the script go on.
                // The PC's storage (the boxes) is open: the script waits for it to close (`waitstate`).
                Host::Special { ref name, .. } if name == "ShowPokemonStorageSystemPC" => {
                    if boxes.blocks_field() {
                        return Ok(());
                    }
                    // The boxes closed: what the player moved in them is his work, kept if the script is abandoned (core.rs).
                    if let Some(before) = field.before.as_mut() {
                        before.keep_players_work(&session.state, firered_native_prototype::core::PlayersScreen::Boxes);
                    }
                }
                // The player's PC (item_pc.rs): its lists are asked one after another, each answered by the player, until TURN OFF.
                Host::Special { ref name, .. } if name == "BedroomPC" || name == "PlayerPC" => {
                    if !item_pc_step(&mut field, &mut simulation, &mut session, &keys)? {
                        return Ok(());
                    }
                    // TURN OFF: what the player did in it (the items he stored or took) is his work, kept if the script is abandoned.
                    if let Some(before) = field.before.as_mut() {
                        before.keep_players_work(&session.state, firered_native_prototype::core::PlayersScreen::ItemStorage);
                    }
                    // The bedroom's TURN OFF takes the script over (player_pc.c Task_PlayerPcTurnOff: ScriptContext_SetupScript); {PLAYER}'s
                    // PC in a Center goes on with the script, which asks its menu again.
                    if name == "BedroomPC" {
                        field.vm = Some(Vm::start(&field.data, "EventScript_PalletTown_PlayersHouse_2F_ShutDownPC")?);
                    }
                }
                // The ship is leaving (special DoSSAnneDepartureCutscene, then waitstate): the script goes on when its task ends.
                Host::Special { ref name, .. } if name == "DoSSAnneDepartureCutscene" => {
                    if field.departure.active() {
                        return Ok(());
                    }
                }
                // The lift is riding (special AnimateElevator, then waitstate).
                Host::Special { ref name, .. } if name == "AnimateElevator" => {
                    if field.elevator_frames > 0 {
                        return Ok(());
                    }
                }
                // The Seagallop is crossing (special DoSeagallopFerryScene, then waitstate): when it lands, the script goes on at the
                // arrival of the place it sailed to (the warp there).
                Host::Special { ref name, .. } if name == "DoSeagallopFerryScene" => {
                    if field.ferry_frames > 0 {
                        return Ok(());
                    }
                    let arrival = firered_native_prototype::seagallop::arrival_script(field.ferry_to).ok_or("The Seagallop sails to a place this game does not have")?;
                    let Field { data, vm, .. } = &mut *field;
                    vm.as_mut().ok_or("Missing script VM")?.call_label(data, arrival)?;
                }
                Host::Pokemart(_) => {
                    if shop.shop.open {
                        return Ok(());
                    }
                }
                Host::Lock(all) => {
                    if !all && field.actors.stepping(field.selected) {
                        return Ok(());
                    }
                }
                Host::PlaySlotMachine(_) => {
                    if field.slots.is_some() {
                        return Ok(());
                    }
                }
                _ => return Err("Unimplemented field wait adapter".into()),
            }
            field.waiting = None;
        }
        for _ in 0..128 {
            // A person whose hide flag the script just cleared is made again at its template.
            if field.actors.spawn_cleared(&session.state) {
                simulation.dirty = true;
            }
            let Field { data, vm, .. } = &mut *field;
            let Session {
                data: core, state, ..
            } = &mut *session;
            match vm
                .as_mut()
                .ok_or("Missing script VM")?
                .run(data, core, state, 256)?
            {
                Step::End => {
                    // Keep the adapter locked until parallel movement reaches a save boundary.
                    if field.actors.busy() {
                        return Ok(());
                    }
                    field.comparison = field
                        .vm
                        .as_ref()
                        .map_or(field.comparison, |vm| vm.comparison);
                    // FireRed makes a map's people after its OnTransition script: what it set decides who stands where.
                    if std::mem::take(&mut field.transition) {
                        field.actors.make_from_templates(&session.state);
                        simulation.dirty = true;
                        // The map's song is picked after its OnTransition script (a `savebgm` there decides it).
                        script_music.settle();
                    }
                    // setwarp's destination, taken when its script is over (FireRed's WarpIntoMap).
                    if let Some((map, x, y)) = field.vm.as_mut().and_then(|vm| vm.set_warp.take()) {
                        warp_by_script(&mut field, &mut simulation, &mut session, map, x, y)?;
                        return Ok(());
                    }
                    field.stop();
                    // The player stays held while a map's entry scripts and scenes are still to be looked at.
                    simulation.game.script_locked = field.entering;
                    simulation.game.dialogue = None;
                    mirror(&session, &mut simulation.game);
                    if prefs.actor_scenes {
                        session
                            .actors
                            .insert(field.actors.map.clone(), field.actors.templates());
                        field.actors.sync(&mut simulation.world, &session.state);
                        free_after_script(&field, &mut simulation);
                    }
                    return Ok(());
                }
                Step::Budget => return Ok(()),
                Step::Host(host) => match host {
                    Host::ApplyMovement { id, address, map } => {
                        field.target(map)?;
                        if field.name_auto {
                            if let Some(who) = host_speaker(simulation.world.map(&simulation.game.map), &Host::ApplyMovement { id, address, map }) {
                                field.name = who;
                            }
                        }
                        field.count_bows(id, address);
                        if !field.actors.scripted() {
                            // With the story scripts off only service scripts run (a nurse, Mom:
                            // BL-2861 T6, D-41) and the original actors are not loaded: their turns
                            // and bows are left out. With the scripts on, movement is the story.
                            if prefs.field_scripts {
                                return Err("Turn on MAP SCENES in OPTION (ADVANCED)".into());
                            }
                        } else {
                            field.actors.apply(id, address, &simulation.game);
                        }
                    }
                    Host::WaitMovement { id, map } => {
                        field.target(map)?;
                        if !(!field.actors.scripted() && !prefs.field_scripts) {
                            field.waiting = Some(Host::WaitMovement { id, map });
                            return Ok(());
                        }
                    }
                    Host::PlayerGender => {
                        session.state.events.var_set(0x800d, 0)?;
                    } // Existing RED fixture.
                    Host::Object {
                        command,
                        id,
                        values,
                        map,
                    } => {
                        field.target(map)?;
                        if !field.actors.scripted() {
                            return Err("Original actor subsystem disabled".into());
                        }
                        if field.name_auto {
                            if let Some(who) = host_speaker(simulation.world.map(&simulation.game.map), &Host::Object { command: command.clone(), id, values: values.clone(), map }) {
                                field.name = who;
                            }
                        }
                        if id == 0xff && command == "turnobject" {
                            simulation.game.facing =
                                firered_native_prototype::actors::direction(values[0] as u8)?;
                        } else {
                            // The object commands, each as FireRed does it (Actors::command): a person's template
                            // and its place on screen are two things.
                            if !field.actors.command(&mut session.state, &command, id, &values)? {
                                return Err("Unsupported actor operation".into());
                            }
                            simulation.dirty = true;
                        }
                    }
                    Host::FacePlayer => {
                        let facing = simulation.game.facing;
                        let selected = field.selected;
                        if let Some(a) = field.actors.object(selected) {
                            a.facing = firered_native_prototype::Cell(-facing.0, -facing.1);
                        }
                    }
                    Host::Lock(all) => {
                        field.hold = firered_native_prototype::actors::Hold { all, released: false };
                        // FreezeObjects_WaitForPlayerAndSelected: the person spoken to ends its step first; lockall
                        // (FreezeObjects_WaitForPlayer) waits for no one and freezes everyone where they are.
                        if !all && field.actors.stepping(field.selected) {
                            field.waiting = Some(Host::Lock(all));
                            return Ok(());
                        }
                    }
                    // UnfreezeObjectEvents: everyone moves again from this command on.
                    Host::Release(_) => field.hold.released = true,
                    // The scripts' sounds (W-3, Z3): FireRed's own number, played by the sound player. A fanfare holds
                    // the music and is waited for by `waitfanfare`; `waitse` does not wait (Z-7).
                    Host::Sound(song, fanfare) => {
                        if fanfare {
                            sound.sounds.fanfare(song);
                        } else {
                            sound.sounds.effect_number(song);
                        }
                    }
                    Host::WaitSound(fanfare) => {
                        if fanfare && sound.sounds.fanfare_waiting() {
                            field.waiting = Some(Host::WaitSound(true));
                            return Ok(());
                        }
                    }
                    Host::PlayCry { species, mode } => {
                        sound.sounds.cry(species, firered_native_prototype::sound::CryMode::from_number(mode), 0);
                    }
                    Host::WaitCry => {
                        if sound.sounds.cry_waiting() {
                            field.waiting = Some(Host::WaitCry);
                            return Ok(());
                        }
                    }
                    // The Pokemon Center's heal (FLDEFF_POKECENTER_HEAL): a ball sound for each Pokemon, then the heal
                    // fanfare; the nurse's script waits for it. Every other effect is read and left.
                    Host::DoFieldEffect(FLDEFF_POKECENTER_HEAL) => {
                        sound.sounds.heal_effect(session.state.party.len().max(1));
                        // FireRed's script closes no message before the effect: the line said last stays in the box through it.
                        if !field.last_page.is_empty() {
                            simulation.game.dialogue = Some((field.speaker.clone(), vec![field.last_page.clone()], 0));
                        }
                    }
                    Host::WaitFieldEffect(effect @ (FLDEFF_POKECENTER_HEAL | FLDEFF_HALL_OF_FAME_RECORD)) => {
                        if sound.sounds.heal_effect_waiting() {
                            field.waiting = Some(Host::WaitFieldEffect(effect));
                            return Ok(());
                        }
                    }
                    // The Hall of Fame's record (Task_HallOfFameRecord, field_effect.c 857): the same glowing balls and sounds as the heal
                    // machine's, one for each of the team's Pokemon (at most six) that the record (`EnterHallOfFame`) is about to keep.
                    Host::DoFieldEffect(FLDEFF_HALL_OF_FAME_RECORD) => {
                        sound.sounds.heal_effect(session.state.party.len().clamp(1, 6));
                    }
                    // The field move's scene (field_move.rs): the Pokemon of the party slot `setfieldeffectargument` stored comes out beside
                    // RED; the script's `waitstate` waits for its release.
                    Host::DoFieldEffect(FLDEFF_USE_CUT_ON_TREE) => begin_field_move_scene(FLDEFF_USE_CUT_ON_TREE, &mut field, &mut simulation, &session),
                    Host::DoFieldEffect(FLDEFF_USE_ROCK_SMASH) => begin_field_move_scene(FLDEFF_USE_ROCK_SMASH, &mut field, &mut simulation, &session),
                    Host::DoFieldEffect(FLDEFF_USE_WATERFALL) => begin_field_move_scene(FLDEFF_USE_WATERFALL, &mut field, &mut simulation, &session),
                    // FireRed original's STRENGTH: the Pokemon of the party slot the script stored comes out; the script's `waitstate` waits for its
                    // release and its next lines set FLAG_SYS_USE_STRENGTH.
                    Host::DoFieldEffect(FLDEFF_USE_STRENGTH) => {
                        let slot = field.vm.as_ref().map_or(0, |v| usize::try_from(v.field_effect_arguments[0]).unwrap_or(0));
                        if let Some(species) = session.state.party.get(slot).map(|m| m.species) {
                            let target = simulation.game.position.offset(simulation.game.facing);
                            field.fx = Some(FieldMoveFx::new(slot, species, firered_native_prototype::field_move::move_id(&session.data, firered_native_prototype::field_move::STRENGTH), target));
                        }
                    }
                    // FireRed original's SURF: the Pokemon of the party slot the script stored comes out; its release is the jump onto the water.
                    Host::DoFieldEffect(FLDEFF_USE_SURF) => {
                        let slot = field.vm.as_ref().map_or(0, |v| usize::try_from(v.field_effect_arguments[0]).unwrap_or(0));
                        let who = firered_native_prototype::field_move::Doer::Team(slot);
                        if let (Some(species), Some(surfer)) = (session.state.party.get(slot).map(|m| m.species), firered_native_prototype::surf::Surfer::of(who, &session.state.party)) {
                            let target = simulation.game.position.offset(simulation.game.facing);
                            field.fx = Some(FieldMoveFx::new(slot, species, firered_native_prototype::field_move::move_id(&session.data, firered_native_prototype::field_move::SURF), target));
                            field.surf_use = Some(surfer);
                            simulation.game.script_locked = true;
                        }
                    }
                    Host::WaitFieldEffect(effect @ (FLDEFF_USE_CUT_ON_TREE | FLDEFF_USE_ROCK_SMASH)) => {
                        if field.fx.as_ref().is_some_and(|f| !firered_native_prototype::field_move::released(f.frames)) {
                            field.waiting = Some(Host::WaitFieldEffect(effect));
                            return Ok(());
                        }
                    }
                    // FldEff_PhotoFlash (field_effect.c 4028): the screen is white at once and fades back (BlendPalettes, then a fade from
                    // white); the photo printer's script waits with its own `delay 60`.
                    Host::DoFieldEffect(FLDEFF_PHOTO_FLASH) => {
                        field.fade.start(2, -1);
                    }
                    // FldEff_DestroyDeoxysRock (field_effect.c 3846): the screen shakes, the rock bursts in white and thunder, and the script's
                    // `waitfieldeffect` goes on when it has been taken away (legend.rs).
                    Host::DoFieldEffect(FLDEFF_DESTROY_DEOXYS_ROCK) => {
                        field.legend.burst = Some(0);
                    }
                    Host::WaitFieldEffect(FLDEFF_DESTROY_DEOXYS_ROCK) => {
                        if field.legend.burst.is_some() {
                            field.waiting = Some(Host::WaitFieldEffect(FLDEFF_DESTROY_DEOXYS_ROCK));
                            return Ok(());
                        }
                    }
                    Host::DoFieldEffect(_) | Host::WaitFieldEffect(_) => {}
                    Host::Message(address) => {
                        let pages = field.text(address)?;
                        field.text_song = field.song_of_text(address);
                        // A system text ("It was placed in BOX ...") is the game's, not the person's whose script shows it: no name tag.
                        field.speaker = if field.data.is_system_text(address) { String::new() } else { field.name.clone() };
                        simulation.game.dialogue = Some((field.speaker.clone(), pages, 0));
                        field.message_ack = false;
                    }
                    Host::CloseMessage => {
                        simulation.game.dialogue = None;
                        field.last_page.clear();
                    }
                    Host::WaitMessage => {
                        field.waiting = Some(Host::WaitMessage);
                        return Ok(());
                    }
                    Host::WaitButton => {
                        if field.message_ack {
                            field.message_ack = false;
                        } else {
                            field.waiting = Some(Host::WaitButton);
                            return Ok(());
                        }
                    }
                    Host::Delay(frames) => {
                        field.remaining = f64::from(frames) / firered_native_prototype::TICK_HZ;
                        field.waiting = Some(Host::Delay(frames));
                        return Ok(());
                    }
                    // The lists a script asks (LP-12): one part for all of them. The page that is open stays shown under it,
                    // unchanged (the last page a script's message left, when the box was closed to wait for a key).
                    Host::Choice(Request::ReturnToListMenu) => {
                        // Task_SuspendListMenu gives the list its input back at the same row and scroll; with no list
                        // suspended the script just goes on (ReturnToListMenu, field_specials.c 1469-1482).
                        if field.choice.as_mut().is_some_and(ChoiceList::resume) {
                            field.choice_answer = None;
                            if simulation.game.dialogue.is_none() && !field.last_page.is_empty() {
                                simulation.game.dialogue = Some((field.speaker.clone(), vec![field.last_page.clone()], 0));
                            }
                            field.waiting = Some(Host::Choice(Request::ReturnToListMenu));
                            return Ok(());
                        }
                    }
                    Host::Choice(request) => {
                        if !matches!(request, Request::ListMenu { .. }) {
                            // gSpecialVar_Result = SCR_MENU_UNSET (script_menu.c 700, 727).
                            session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, 255)?;
                        }
                        match ChoiceList::open(&request, &session.data.choice_lists)? {
                            // A list FireRed does not know answers 127 at once (Task_CreateScriptListMenu's default).
                            Opened::Answer(value) => {
                                session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, value)?;
                            }
                            Opened::List(list) => {
                                if simulation.game.dialogue.is_none() && !field.last_page.is_empty() {
                                    simulation.game.dialogue = Some((field.speaker.clone(), vec![field.last_page.clone()], 0));
                                }
                                field.choice = Some(list);
                                field.choice_answer = None;
                                field.waiting = Some(Host::Choice(request));
                                return Ok(());
                            }
                        }
                    }
                    // The Sea Cottage's teleporter doors slide (field_door.c: SE_SLIDING_DOOR as it opens, 20 frames): the script's
                    // waitdooranim follows at once, so the wait is made here. Every other door is the field's own, as before.
                    Host::Door { open, x, y } => {
                        let here = simulation.world.map(&simulation.game.map);
                        let cell = firered_native_prototype::Cell(i32::from(x), i32::from(y));
                        if let Some(frames) = field.teleporter.door(open, cell, here) {
                            if open {
                                sound.sounds.effect("SE_SLIDING_DOOR");
                            }
                            field.remaining = f64::from(frames) / firered_native_prototype::TICK_HZ;
                            field.waiting = Some(Host::Delay(frames as u16));
                            return Ok(());
                        }
                    }
                    Host::ShowMonPic { species, .. } => {
                        field.mon_pic = Some(species);
                        mon_pic_cry(&mut sound, species);
                    }
                    Host::HideMonPic => field.mon_pic = None,
                    Host::MoneyBox(shown) => field.money_box = shown,
                    Host::CoinsBox(shown) => field.coins_box = shown,
                    Host::PowderBox(shown) => field.powder_box = shown,
                    // The slot machine: played on its own screen (slot_screen.rs) until the player leaves it.
                    Host::PlaySlotMachine(machine) => {
                        field.slots = Some(firered_native_prototype::slots::Game::new(usize::from(machine)));
                        field.waiting = Some(Host::PlaySlotMachine(machine));
                        return Ok(());
                    }
                    Host::SetMetatile { x, y, metatile, impassable } => {
                        let here = simulation.game.map.clone();
                        if let Some(m) = simulation.world.maps.iter_mut().find(|m| m.id == here) {
                            m.set_metatile(firered_native_prototype::Cell(i32::from(x), i32::from(y)), metatile, impassable);
                            simulation.dirty = true;
                        }
                    }
                    // setmaplayoutindex: the Seafoam Islands' B3F and B4F take the layout their stopped current leaves (their OnTransition
                    // runs at every entry, as FireRed's does, after the map was made from its first layout).
                    Host::SetMapLayout(layout) => {
                        let here = simulation.game.map.clone();
                        if let Some(m) = simulation.world.maps.iter_mut().find(|m| m.id == here) {
                            if m.set_layout(layout) {
                                simulation.dirty = true;
                            }
                        }
                    }
                    // The clerk's shop (S-6, BL-2964 E3, E-3, E-4): a Story game opens FireRed's shop on the list the command
                    // names, whichever mart it is, and the script goes on when the shop closes. Free play keeps the clerk's
                    // free top-up (Service::Balls) as it was, said and waited for as the shop would be.
                    Host::Pokemart(address) => {
                        if session.state.play() == firered_native_prototype::core::Play::Story {
                            let label = shop
                                .shops
                                .mart_at(&field.data, address)
                                .map(str::to_string)
                                .ok_or_else(|| format!("No mart's list at script address {address}"))?;
                            shop.open(&session, &label)?;
                            field.waiting = Some(Host::Pokemart(address));
                            return Ok(());
                        }
                        let lines = top_up_balls(&mut session);
                        simulation.game.dialogue = Some((field.name.clone(), lines, 0));
                        field.message_ack = false;
                        field.waiting = Some(Host::WaitButton);
                        return Ok(());
                    }
                    Host::WaitState => {
                        if field.town_map != 0 || field.hall_of_fame != 0 || field.legend.busy() || field.fx.as_ref().is_some_and(|f| !firered_native_prototype::field_move::released(f.frames)) {
                            field.waiting = Some(Host::WaitState);
                            return Ok(());
                        }
                    }
                    // scrcmd.c ScrCmd_animateflash: AnimateFlash(level) from the level the map itself is at (the flag FldEff_UseFlash set
                    // does not change the level until setflashlevel), then ScriptContext_Stop until the circle has grown.
                    Host::AnimateFlash(to) => {
                        let from = firered_native_prototype::flash::default_level(simulation.world.map(&simulation.game.map).requires_flash, false);
                        field.flash_open = Some(firered_native_prototype::flash::Opening::animate(from, to));
                        field.waiting = Some(Host::AnimateFlash(to));
                        return Ok(());
                    }
                    Host::PlayerXy { x, y } => {
                        let at = simulation.game.position;
                        session.state.events.var_set(x, at.0 as u16)?;
                        session.state.events.var_set(y, at.1 as u16)?;
                    }
                    // Waits the field makes itself after the two below; the script never asks for them.
                    Host::WaitMusicPause | Host::WaitScreenFade => {}
                    // The music a script asks for (script_music.rs): at the command, through the one path every song takes.
                    Host::Music(cmd) => {
                        let default = simulation.world.map(&simulation.game.map).music;
                        script_music.command(cmd, default);
                        // The saved song is the save's (gSaveBlock1.savedMusic).
                        session.state.saved_music = script_music.saved();
                        eprintln!("{}", script_music.log.last().map_or("", String::as_str));
                        if matches!(cmd, firered_native_prototype::field::MusicCmd::FadeOut(_)) {
                            field.waiting = Some(Host::WaitMusicPause);
                            return Ok(());
                        }
                    }
                    Host::FadeScreen { mode, delay } => {
                        field.fade.start(mode, delay);
                        eprintln!("{}", field.fade.log.last().map_or("", String::as_str));
                        field.waiting = Some(Host::WaitScreenFade);
                        return Ok(());
                    }
                    Host::Warp {
                        map: number,
                        warp_id: _,
                        x,
                        y,
                    } => {
                        warp_by_script(&mut field, &mut simulation, &mut session, number, x, y)?;
                        return Ok(());
                    }
                    Host::TrainerBattle {
                        mode,
                        trainer,
                        flags,
                    } => {
                        // Mode 4 is a double battle (trainerbattle_double, R-2 C-6): two places a side; mode 7 is the rematch's double.
                        if mode == 4 || mode == 7 {
                            start_double_battle(&mut field, &mut battle, &mut session, trainer)?;
                        } else {
                            start_trainer_battle(&mut field, &mut battle, &mut session, trainer)?;
                        }
                        battle.battle.ground = rule_ground(&simulation);
                        field.waiting = Some(Host::TrainerBattle {
                            mode,
                            trainer,
                            flags,
                        });
                        return Ok(());
                    }
                    Host::WildBattle => return Ok(()),
                    // dowildbattle (scrcmd.c 1945-1950, battle_setup.c 310-318): the Pokemon `setwildbattle` made (CreateScriptedWildMon,
                    // pokemon.c: random IVs, the player as its trainer, the held item as written) is fought with the first able Pokemon
                    // of the team; the script goes on when the battle is over, the outcome kept for `GetBattleOutcome`.
                    Host::DoWildBattle => {
                        let (species, level, item) = field.vm.as_ref().and_then(|vm| vm.wild).ok_or("dowildbattle with no setwildbattle before it")?;
                        let slot = session.state.party.iter().position(|p| p.hp > 0).ok_or("No able Pokemon for the battle")?;
                        let name = session.data.species_label(species);
                        let mut made = {
                            let Session { data, state, .. } = &mut *session;
                            firered_native_prototype::core::Pokemon::create(data, &mut state.rng, species, level, 32, None, firered_native_prototype::core::OtId::Player, state.trainer_id)?
                        };
                        if item != 0 {
                            made.held_item = item;
                        }
                        begin_wild_battle_as(&name, level, slot, Ghost::None, Some(made), &mut field, &mut simulation, &mut session, &mut battle)?;
                        return Ok(());
                    }
                    Host::OldManLesson => return Ok(()),
                    // setdynamicwarp: where the lift's doors lead now (the map by FireRed's group and number, as `warp` has it).
                    Host::DynamicWarp { map: number, x, y } => {
                        let target_map = field.actor_data.map_id(number)?.to_string();
                        simulation.game.dynamic_warp = Some((target_map, firered_native_prototype::Cell(x as i32, y as i32)));
                    }
                    // setescapewarp: where the ESCAPE ROPE and DIG lead from here on (the map by FireRed's group and number, as `warp` has it).
                    Host::EscapeWarp { map: number, x, y } => {
                        let target_map = field.actor_data.map_id(number)?.to_string();
                        simulation.game.escape_warp = Some((target_map, firered_native_prototype::Cell(x as i32, y as i32)));
                    }
                    Host::Special { name, destination } => match name.as_str() {
                        // GetPlayerFacingDirection (field_specials.c): DIR_SOUTH 1, DIR_NORTH 2, DIR_WEST 3, DIR_EAST 4, as VAR_FACING has them.
                        "GetPlayerFacingDirection" => {
                            let face = match simulation.game.facing {
                                firered_native_prototype::Cell(0, 1) => 1,
                                firered_native_prototype::Cell(0, -1) => 2,
                                firered_native_prototype::Cell(-1, 0) => 3,
                                _ => 4,
                            };
                            session.state.events.var_set(destination.unwrap_or(0x800d), face)?;
                        }
                        // RockSmashWildEncounter (wild_encounter.c 446-462): once the rock is gone, the map's rock smash table is tried once
                        // (the rate test, a slot, a level, the Repel's check); VAR_RESULT says whether a battle began, and it does at once.
                        "RockSmashWildEncounter" => {
                            session.state.events.var_set(0x800d, 0)?;
                            let Some(party_slot) = session.state.party.iter().position(|p| p.hp > 0) else { return Ok(()) };
                            let key = firered_native_prototype::fishing::table_key(&simulation.world, &simulation.game.map);
                            let step = firered_native_prototype::encounter::LandStep {
                                disabled: field.encounter_data.locked(&key, |flag| session.state.events.flag_get(flag)),
                                repel_steps: session.state.events.var_get(0x4020)?,
                                repel_lead_level: Some(session.state.party[party_slot].level),
                                modifiers: firered_native_prototype::encounter::RateModifiers {
                                    cycling: simulation.game.mount.is_some(),
                                    ..firered_native_prototype::encounter::RateModifiers::from_party(&session.data, &session.state)
                                },
                                both: session.state.rules().beyond_kanto(),
                                ..Default::default()
                            };
                            let Field { encounter_data, encounters, .. } = &mut *field;
                            let draw = || u32::from(session.state.rng.next16());
                            if let Some((species_name, level)) = encounter_data.rock_smash_step(&key, encounters, step, draw) {
                                session.state.events.var_set(0x800d, 1)?;
                                begin_wild_battle_as(&species_name, level, party_slot, Ghost::None, None, &mut field, &mut simulation, &mut session, &mut battle)?;
                                return Ok(());
                            }
                        }
                        // The PC (pc.inc, B-17): the list of PCs the flags give, the storage (the boxes, the script waits for them),
                        // and the screen coming on and going off.
                        "CreatePCMenu" => {
                            session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, 255)?;
                            if simulation.game.dialogue.is_none() && !field.last_page.is_empty() {
                                simulation.game.dialogue = Some((field.speaker.clone(), vec![field.last_page.clone()], 0));
                            }
                            field.choice = Some(firered_native_prototype::pc_menu::menu(&session.state));
                            field.choice_answer = None;
                            field.waiting = Some(Host::Choice(Request::PcMenu));
                            return Ok(());
                        }
                        "ShowPokemonStorageSystemPC" => {
                            boxes.open_keeping(session.state.rules().boxes_from_menu);
                            field.waiting = Some(Host::Special { name, destination });
                            return Ok(());
                        }
                        // The player's PC: the bedroom's and the Center's open the item storage and the script waits for it.
                        "BedroomPC" | "PlayerPC" => {
                            field.item_pc = Some(firered_native_prototype::item_pc::Flow::new(name == "BedroomPC"));
                            field.waiting = Some(Host::Special { name, destination });
                            item_pc_show(&mut field, &mut simulation, &session);
                            return Ok(());
                        }
                        // The PC's HALL OF FAME row (only after the game is cleared): the teams recorded, newest first (hall_of_fame_screen.rs), then its
                        // own exit's answer, 4 (LOG OFF); with none recorded one line stands in. tools/test_script_coverage.py lists the stand-in.
                        "HallOfFamePCBeginFade" => {
                            session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, 4)?;
                            if session.state.hall_of_fame.is_empty() {
                                stand_in(&mut field, &mut simulation, "No team is recorded in the HALL OF FAME yet.");
                            } else {
                                // The record screen (hall_of_fame_screen.rs); the script's waitstate holds until it is closed.
                                field.hall_of_fame = 1;
                                field.hof_pc = true;
                            }
                            return Ok(());
                        }
                        // FireRed's DoSSAnneDepartureCutscene (ss_anne.c): the horn at once, then the ship slides out on the task's frames
                        // (ss_anne_scene.rs); the script's waitstate holds it. The boat is the map's object 1 (LOCALID_SS_ANNE), and its place
                        // on the screen is where a camera on the player puts it.
                        "DoSSAnneDepartureCutscene" => {
                            sound.sounds.effect_number(firered_native_prototype::ss_anne_scene::SE_SS_ANNE_HORN);
                            let player = simulation.game.position.0;
                            let boat = field.actors.actors.iter().find(|a| a.object.local_id == 1).map_or(player, |a| a.at.0);
                            field.departure.start(firered_native_prototype::ss_anne_scene::boat_screen_x(boat, player));
                            field.waiting = Some(Host::Special { name, destination });
                            return Ok(());
                        }
                        // The lifts (lift.rs): the floor the doors lead to is the game's dynamic warp.
                        "GetElevatorFloor" | "InitElevatorFloorSelectMenuPos" => {
                            let map = simulation.game.dynamic_warp.as_ref().map(|(m, _)| m.as_str());
                            firered_native_prototype::lift::special(&name, destination, map, &mut session.state)?;
                        }
                        // The current-floor window (field_hud draws it while `lift_floor` is set): "Now on:" and the floor VAR_0x8005 names.
                        "DrawElevatorCurrentFloorWindow" => {
                            field.lift_floor = Some(firered_native_prototype::lift::floor_name(session.state.events.var_get(0x8005)?));
                        }
                        "CloseElevatorCurrentFloorWindow" => field.lift_floor = None,
                        "AnimateElevator" => {
                            let (from, to) = (session.state.events.var_get(0x8005)?, session.state.events.var_get(0x8006)?);
                            field.elevator_frames = firered_native_prototype::lift::ride_frames(from, to);
                            field.elevator_elapsed = 0;
                            sound.sounds.effect("SE_ELEVATOR");
                            field.waiting = Some(Host::Special { name, destination });
                            return Ok(());
                        }
                        // The ferry (seagallop.c): the screen is black already (the script faded it); the boat runs its crossing and the
                        // script goes on at the other shore.
                        // A place the game has no map for (FOUR ISLAND on, NAVEL ROCK, BIRTH ISLAND) is not sailed to: its special falls to the
                        // unported ones below and answers as closed for now.
                        "DoSeagallopFerryScene" if firered_native_prototype::seagallop::arrival_script(session.state.events.var_get(0x8006).unwrap_or(u16::MAX)).is_some() => {
                            let (origin, to) = (session.state.events.var_get(0x8004)?, session.state.events.var_get(0x8006)?);
                            field.ferry_to = to;
                            field.ferry_east = firered_native_prototype::seagallop::eastbound(origin, to);
                            field.ferry_frames = firered_native_prototype::seagallop::TOTAL_FRAMES;
                            sound.sounds.effect("SE_SHIP");
                            field.waiting = Some(Host::Special { name, destination });
                            return Ok(());
                        }
                        // The ferry's own specials (seagallop.c, script_menu.c): the number of the boat, which side of the pier the player is on
                        // in Vermilion, and the RAINBOW PASS's list of places with the answer it gives.
                        "GetSeagallopNumber" => {
                            let n = firered_native_prototype::seagallop::number(session.state.events.var_get(0x8004)?, session.state.events.var_get(0x8006)?);
                            session.state.events.var_set(destination.unwrap_or(firered_native_prototype::choice_list::VAR_RESULT), n)?;
                        }
                        "IsPlayerLeftOfVermilionSailor" => {
                            let left = firered_native_prototype::seagallop::left_of_vermilion_sailor(&simulation.game.map, simulation.game.position.0);
                            session.state.events.var_set(destination.unwrap_or(firered_native_prototype::choice_list::VAR_RESULT), u16::from(left))?;
                        }
                        "DrawSeagallopDestinationMenu" => {
                            let (origin, page) = (session.state.events.var_get(0x8004)?, session.state.events.var_get(0x8005)?);
                            session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, 255)?;
                            let (rows, top) = firered_native_prototype::seagallop::destination_rows(origin, page);
                            let rows = rows.into_iter().map(|left| firered_native_prototype::choice_list::Row { left, right: String::new() }).collect();
                            // CreateWindowFromRect(17, top, ...) sets the window one tile in; B is SCR_MENU_CANCEL.
                            field.choice = Some(ChoiceList::from_rows(rows, 0, Some(firered_native_prototype::choice_list::SCR_MENU_CANCEL), (18, top + 1)));
                            field.choice_answer = None;
                            field.waiting = Some(Host::Choice(Request::PcMenu));
                            return Ok(());
                        }
                        "GetSelectedSeagallopDestination" => {
                            let events = &mut session.state.events;
                            let (origin, page, result) = (events.var_get(0x8004)?, events.var_get(0x8005)?, events.var_get(firered_native_prototype::choice_list::VAR_RESULT)?);
                            events.var_set(destination.unwrap_or(firered_native_prototype::choice_list::VAR_RESULT), firered_native_prototype::seagallop::selected_destination(origin, page, result))?;
                        }
                        "AnimatePcTurnOn" => field.pc.turn_on(simulation.game.position, simulation.game.facing),
                        "AnimatePcTurnOff" => field.pc.turn_off(),
                        // Bill's teleporter scene (teleporter_scene.rs): the machines' lights, the cable's ball, the camera object.
                        "AnimateTeleporterHousing" | "AnimateTeleporterCable" | "SpawnCameraObject" | "RemoveCameraObject" => {
                            let which = session.state.events.var_get(0x8004)?;
                            let at = simulation.game.position;
                            let Field { teleporter, actors, .. } = &mut *field;
                            teleporter.special(&name, simulation.world.map(&simulation.game.map), actors, at, which)?;
                        }
                        "HealPlayerParty" => {
                            let Session { data, state, .. } = &mut *session;
                            state.heal_party(data)?;
                            // A Pokémon Center sets the wake-up place on entry in FireRed (its
                            // OnTransition script, which the story-scripts-off game does not run);
                            // here healing at its nurse sets it (D-41), and healing at home with Mom
                            // makes home the wake-up place (BL-2959, owner review).
                            let here = simulation.game.map.clone();
                            if let Some(i) = simulation.world.respawns.iter().position(|r| r.map.as_deref() == Some(here.as_str())) {
                                state.respawn = i as u16 + 1;
                            }
                        }
                        "GetQuestLogState" => {
                            let dest = destination.unwrap_or(0x800d);
                            session.state.events.var_set(dest, 0)?;
                        }
                        "GetPokedexCount" => {
                            let dest = destination.unwrap_or(0x800d);
                            let national = session.state.events.var_get(0x8004)? != 0;
                            let seen = session.state.pokedex.count(false, national);
                            let caught = session.state.pokedex.count(true, national);
                            let enabled = u16::from(session.state.national_pokedex_enabled());
                            session.state.events.var_set(0x8005, seen)?;
                            session.state.events.var_set(0x8006, caught)?;
                            session.state.events.var_set(dest, enabled)?;
                        }
                        "IsNationalPokedexEnabled" => {
                            let dest = destination.unwrap_or(0x800d);
                            let enabled = u16::from(session.state.national_pokedex_enabled());
                            session.state.events.var_set(dest, enabled)?;
                        }
                        "EnableNationalPokedex" => {
                            session.state.enable_national_pokedex()?;
                        }
                        "SetSeenMon" => {
                            let species = session.state.events.var_get(0x8004)?;
                            session.state.pokedex.set_seen(species, 0)?;
                        }
                        // IsPlayerNotInTrainerTowerLobby (field_specials.c): FALSE in the Tower's lobby, TRUE anywhere else.
                        // ShowBattleRecords (battle_records.c 83-87, 129-137): the lobby's board (TrainerTower_Lobby_EventScript_ShowRecords sets
                        // VAR_0x8004 to 1) is the TIME BOARD, a row for each mode's best time (PrintTrainerTowerRecords); the script's waitstate
                        // holds until the player closes it. The cable club's records (VAR_0x8004 0) are not in the game.
                        "ShowBattleRecords" => {
                            if session.state.events.var_get(0x8004)? == 0 {
                                return Err("The battle records of the cable club are not in the game".into());
                            }
                            let rows = session.state.tower.board(firered_native_prototype::trainer_tower::sets());
                            let page = format!("TIME BOARD\n{}", firered_native_prototype::trainer_tower::board_text(&rows));
                            simulation.game.dialogue = Some(("TIME BOARD".into(), vec![page], 0));
                            field.waiting = Some(Host::WaitButton);
                            return Ok(());
                        }
                        "IsPlayerNotInTrainerTowerLobby" => {
                            let dest = destination.unwrap_or(0x800d);
                            let not_lobby = simulation.game.map != "trainer_tower_lobby";
                            session.state.events.var_set(dest, u16::from(not_lobby))?;
                        }
                        // CallTrainerTowerFunc (trainer_tower.c, 0.22.0 TT-1): VAR_0x8004 the function, VAR_0x8005 and VAR_0x8006 its
                        // arguments, VAR_TEMP_1 and VAR_TEMP_3 the trainer in front and the person speaking; trainer_tower.rs answers, and the
                        // field sets what it gives back (VAR_RESULT, the strings, gStringVar4 and VAR_TEXT_COLOR, the people's pictures, the
                        // floor's layout, the encounter song). A battle it starts is not hooked yet (HOOK(battle start)) and says so.
                        "CallTrainerTowerFunc" => {
                            use firered_native_prototype::trainer_tower as tower;
                            let map = simulation.game.map.clone();
                            let layout_offset = tower::layout_offset(&map).ok_or_else(|| format!("CallTrainerTowerFunc on {map}, which is not one of the Trainer Tower's maps"))?;
                            let call = {
                                let events = &session.state.events;
                                tower::Call {
                                    func: events.var_get(0x8004)?,
                                    arg5: events.var_get(0x8005)?,
                                    arg6: events.var_get(0x8006)?,
                                    temp1: events.var_get(0x4001)?,
                                    temp3: events.var_get(0x4003)?,
                                    layout_offset,
                                }
                            };
                            let out = {
                                let Session { data, state, .. } = &mut *session;
                                tower::call(&tower::Env { data: &*data, sets: tower::sets(), ec: tower::easy_chat() }, state, call)?
                            };
                            if let Some(result) = out.result {
                                session.state.events.var_set(0x800d, result)?;
                            }
                            if let Some(vm) = field.vm.as_mut() {
                                for (slot, text) in out.strings.iter().enumerate() {
                                    if let Some(text) = text {
                                        vm.strings[slot] = text.clone();
                                    }
                                }
                                if let Some(text) = &out.text {
                                    vm.string4 = Some(text.clone());
                                }
                            }
                            if let Some(color) = out.text_color {
                                session.state.events.var_set(0x8012, u16::from(color))?;
                            }
                            for (var, picture) in &out.gfx {
                                let table = firered_native_prototype::people_models::table();
                                let number = table
                                    .number(picture)
                                    .or_else(|| table.number(firered_native_prototype::tower_sets::FALLBACK_OBJ_GFX))
                                    .ok_or_else(|| format!("The Tower's picture {picture} has no number"))?;
                                let index = var.strip_prefix("VAR_OBJ_GFX_ID_").and_then(|n| u16::from_str_radix(n, 16).ok()).ok_or_else(|| format!("The Tower sets {var}, which is no picture variable"))?;
                                session.state.events.var_set(0x4010 + index, number)?;
                            }
                            if let Some(layout) = &out.layout {
                                if let Some(m) = simulation.world.maps.iter_mut().find(|m| m.id == map) {
                                    if m.set_layout_named(tower::alt_layout_name(layout)) {
                                        simulation.dirty = true;
                                    }
                                }
                            }
                            if let Some(song) = out.song.as_deref().and_then(firered_native_prototype::sound::song_number) {
                                let default = simulation.world.map(&simulation.game.map).music;
                                script_music.command(firered_native_prototype::field::MusicCmd::Play { song, save: false }, default);
                            }
                            // The results board: the four modes' best times, in a box; the script's close takes it down.
                            if let Some(rows) = &out.board {
                                simulation.game.dialogue = Some(("Trainer Tower".into(), vec![tower::board_text(rows)], 0));
                            }
                            if out.close_board {
                                simulation.game.dialogue = None;
                            }
                            // DoTrainerTowerBattle: the battle is a trainer's (the script's `waitstate` holds until it is over, and its end
                            // sets VAR_RESULT to the outcome). The loser's speech is the opponent's line when the player wins.
                            if let Some(encounter) = &out.battle {
                                let at = field.data.imports.iter().find(|(_, n)| n.as_str() == "gStringVar4").map(|(a, _)| *a);
                                if let (Some(at), Some(vm), Some(last)) = (at, field.vm.as_mut(), encounter.speeches.last()) {
                                    vm.battle_defeat_text = at;
                                    vm.string4 = Some(last.lose.clone());
                                }
                                start_tower_battle(&mut field, &mut battle, &mut session, encounter)?;
                                battle.battle.ground = rule_ground(&simulation);
                                field.waiting = Some(Host::TrainerBattle { mode: TOWER_MODE, trainer: TOWER_TRAINER, flags: 0 });
                                return Ok(());
                            }
                        }
                        "BufferUnionRoomPlayerName" => {
                            let dest = destination.unwrap_or(0x800d);
                            session.state.events.var_set(dest, 0)?;
                        }
                        // The FAME CHECKER's two specials (fame_checker.rs; fame_checker.c 1222-1244): VAR_0x8004 the person, VAR_0x8005 the
                        // fact (SetFlavorTextFlagFromSpecialVars, which leaves VAR_0x8005 at FCPICKSTATE_SILHOUETTE as FireRed does) or the
                        // pick state (UpdatePickStateFromSpecialVar8005).
                        "SetFlavorTextFlagFromSpecialVars" => {
                            let (who, fact) = (session.state.events.var_get(0x8004)?, session.state.events.var_get(0x8005)?);
                            let fame = session.state.fame_checker.get_or_insert_with(firered_native_prototype::fame_checker::FameChecker::new);
                            if fame.set_flavor(who, fact) {
                                session.state.events.var_set(0x8005, u16::from(firered_native_prototype::fame_checker::SILHOUETTE))?;
                            }
                        }
                        "UpdatePickStateFromSpecialVar8005" => {
                            let (who, state) = (session.state.events.var_get(0x8004)?, session.state.events.var_get(0x8005)?);
                            session.state.fame_checker.get_or_insert_with(firered_native_prototype::fame_checker::FameChecker::new).update_pick(who, state);
                        }
                        "SetVermilionTrashCans" => {
                            let first = ((session.state.rng.next16() % 15) + 1) as i16;
                            let mut second = first;
                            match first {
                                1 => {
                                    if session.state.rng.next16() % 2 == 0 {
                                        second += 1;
                                    } else {
                                        second += 5;
                                    }
                                }
                                2 | 3 | 4 => match session.state.rng.next16() % 3 {
                                    0 => second += 1,
                                    1 => second += 5,
                                    _ => second -= 1,
                                },
                                5 => {
                                    if session.state.rng.next16() % 2 == 0 {
                                        second += 5;
                                    } else {
                                        second -= 1;
                                    }
                                }
                                6 => match session.state.rng.next16() % 3 {
                                    0 => second -= 5,
                                    1 => second += 1,
                                    _ => second += 5,
                                },
                                7 | 8 | 9 => match session.state.rng.next16() % 4 {
                                    0 => second -= 5,
                                    1 => second += 1,
                                    2 => second += 5,
                                    _ => second -= 1,
                                },
                                10 => match session.state.rng.next16() % 3 {
                                    0 => second -= 5,
                                    1 => second += 5,
                                    _ => second -= 1,
                                },
                                11 => {
                                    if session.state.rng.next16() % 2 == 0 {
                                        second -= 5;
                                    } else {
                                        second += 1;
                                    }
                                }
                                12 | 13 | 14 => match session.state.rng.next16() % 3 {
                                    0 => second -= 5,
                                    1 => second += 1,
                                    _ => second -= 1,
                                },
                                15 => {
                                    if session.state.rng.next16() % 2 == 0 {
                                        second -= 5;
                                    } else {
                                        second -= 1;
                                    }
                                }
                                _ => {}
                            }
                            session.state.events.var_set(0x8004, first as u16)?;
                            session.state.events.var_set(0x8005, second as u16)?;
                        }
                        // S-2: the party specials of the first part (FireRed's src/field_specials.c, party_menu_specials.c).
                        // ChoosePartyMon (party_menu_specials.c:14, PARTY_ACTION_CHOOSE_AND_CLOSE) opens the party screen as a
                        // chooser and the script waits (`waitstate`): the team screen's Choose mode answers in VAR_0x8004
                        // (the slot, or SLOT_CANCEL: team_screen::answer_choice) when it closes, and the script goes on.
                        // ChooseSendDaycareMon (daycare.c 1555, ChooseMonForDaycare party_menu.c 6315) is the same chooser with the same line
                        // (PARTY_MSG_CHOOSE_MON_2, gText_ChoosePokemon2 "Choose a POKéMON.") and the same answer in VAR_0x8004.
                        "ChoosePartyMon" | "ChooseSendDaycareMon" => {
                            // D-566: a trade's chooser also offers the boxes where the rules have them (X / Y on the chooser).
                            let trade = std::mem::take(&mut field.trade_pending);
                            field.trade_from = None;
                            if session.state.party.is_empty() {
                                session.state.events.var_set(0x8004, super::super::team_screen::CHOOSE_CANCEL)?;
                            } else {
                                team.open_for_choice();
                                team.trade_boxes = trade && session.state.rules().boxes_from_menu;
                                return Ok(());
                            }
                        }
                        // TakePokemonFromRoute5Daycare (daycare.c 1588, day_care::take): the Pokemon left at Route 5 comes back, grown by the steps
                        // walked since and taught what it passed; its kind is the answer and its nickname goes in the first string.
                        "TakePokemonFromRoute5Daycare" => {
                            let runnable = super::super::battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
                            let Session { data, state, .. } = &mut *session;
                            let species = firered_native_prototype::day_care::take(data, state, &|m| runnable.contains(&m))?;
                            state.events.var_set(destination.unwrap_or(0x800d), species)?;
                            let name = state.party.last().map(|m| mon_name(data, m)).unwrap_or_default();
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = name;
                            }
                        }
                        // TakePokemonFromDaycare (daycare.c 546): the same for the Pokemon of Four Island's Day Care slot VAR_0x8004; the other
                        // one moves up (breeding::take).
                        "TakePokemonFromDaycare" => {
                            let runnable = super::super::battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let Session { data, state, .. } = &mut *session;
                            let species = firered_native_prototype::breeding::take(data, state, slot, &|m| runnable.contains(&m))?;
                            state.events.var_set(destination.unwrap_or(0x800d), species)?;
                            let name = state.party.last().map(|m| mon_name(data, m)).unwrap_or_default();
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = name;
                            }
                        }
                        // ShowDaycareLevelMenu (daycare.c 1531): the two Pokemon and the levels they would be, and EXIT; its answer is the row (0, 1) or
                        // DAYCARE_EXITED_LEVEL_MENU (2, B too), in VAR_RESULT.
                        "ShowDaycareLevelMenu" => {
                            session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, 255)?;
                            if simulation.game.dialogue.is_none() && !field.last_page.is_empty() {
                                simulation.game.dialogue = Some((field.speaker.clone(), vec![field.last_page.clone()], 0));
                            }
                            field.choice = Some(firered_native_prototype::breeding::level_menu(&session.data, &session.state)?);
                            field.choice_answer = None;
                            field.waiting = Some(Host::Choice(Request::DaycareMenu));
                            return Ok(());
                        }
                        // SelectMoveDeleterMove (party_menu_specials.c 44): the Pokemon VAR_0x8004's moves open to choose the one to forget
                        // (PSS_MODE_FORGET_MOVE); VAR_0x8005 is the slot chosen, MAX_MON_MOVES when the player backs out. The script goes
                        // on when the screen closes.
                        "SelectMoveDeleterMove" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            if session.state.party.get(slot).is_none() {
                                return Err(format!("The Move Deleter has no Pokemon in slot {slot}"));
                            }
                            session.state.events.var_set(0x8005, firered_native_prototype::day_care::MAX_MON_MOVES)?;
                            team.open_for_deleter(slot);
                            return Ok(());
                        }
                        // The in-game trades (trade_scene.c; the script's VAR_0x8004 is the trade's number, VAR_0x8005 the party slot offered).
                        // IsMonOTIDNotPlayers (field_specials.c 1677): VAR_RESULT is whether the original trainer's NUMBER of the party Pokemon in
                        // slot 0x8004 is not the player's (the Name Rater's refusal of a traded Pokemon, LavenderTown_House2).
                        "IsMonOTIDNotPlayers" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let other = session.state.party.get(slot).is_some_and(|m| m.ot_id != session.state.trainer_id);
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(other))?;
                        }
                        // IsMonOTNameNotPlayers (529): whether the original trainer's NAME of slot 0x8004 is not the player's.
                        "IsMonOTNameNotPlayers" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let player = session.state.player_name().to_string();
                            let other = session.state.party.get(slot).is_some_and(|m| m.ot_name_or(&player) != player);
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(other))?;
                        }
                        // GetInGameTradeSpeciesInfo (2434): the requested kind's name and the offered kind's into the first two strings,
                        // and the requested kind is the answer.
                        "GetInGameTradeSpeciesInfo" => {
                            let index = usize::from(session.state.events.var_get(0x8004)?);
                            let row = session.data.in_game_trades.get(index).ok_or_else(|| format!("There is no in-game trade {index}"))?;
                            field.trade_pending = true;
                            let (asked, offered) = (session.data.species_label(row.requested_species), session.data.species_label(row.species));
                            let requested = row.requested_species;
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = asked;
                                vm.strings[1] = offered;
                            }
                            session.state.events.var_set(destination.unwrap_or(0x800d), requested)?;
                        }
                        // GetTradeSpecies (2514): the kind of the party slot offered (SPECIES_NONE for an egg, which the game has none of).
                        // FV-3: an Alolan trader asks for the Kanto form of its kind: a Pokemon of another form is not the kind asked for
                        // (SPECIES_NONE), as FireRed's own nine (all asking for the Kanto form) never see an Alolan one as theirs.
                        "GetTradeSpecies" => {
                            let slot = usize::from(session.state.events.var_get(0x8005)?);
                            let index = usize::from(session.state.events.var_get(0x8008)?);
                            let wanted = session.data.in_game_trades.get(index).map_or(0, |row| row.requested_form);
                            let sent = trade_sent(&field, &session, slot);
                            let species = sent.filter(|m| m.form == wanted && !m.is_egg).map_or(0, |m| m.species);
                            session.state.events.var_set(destination.unwrap_or(0x800d), species)?;
                        }
                        // CreateInGameTradePokemon (2522): the trade's Pokemon at the offered one's level (Pokemon::from_in_game_trade).
                        "CreateInGameTradePokemon" => {
                            let (index, slot) = (usize::from(session.state.events.var_get(0x8004)?), usize::from(session.state.events.var_get(0x8005)?));
                            let Session { data, state, .. } = &mut *session;
                            let level = trade_sent_in(field.trade_from, data, state, slot).ok_or_else(|| format!("No Pokemon in slot {slot} to trade"))?.level;
                            field.trade_mon = Some(firered_native_prototype::core::Pokemon::from_in_game_trade(data, &mut state.rng, index, level, state.trainer_id)?);
                        }
                        // DoInGameTradeScene (2774) with BufferInGameTradeMonName (2445): the sent one's nickname and the offered kind's name
                        // into the first two strings, then the scene (evolution_screen.rs, a trade's run); the script waits for it.
                        "DoInGameTradeScene" => {
                            let (index, slot) = (usize::from(session.state.events.var_get(0x8004)?), usize::from(session.state.events.var_get(0x8005)?));
                            let mon = field.trade_mon.take().ok_or("DoInGameTradeScene before CreateInGameTradePokemon")?;
                            let sent = trade_sent(&field, &session, slot).ok_or_else(|| format!("No Pokemon in slot {slot} to trade"))?;
                            let sent = &sent;
                            let row = session.data.in_game_trades.get(index).ok_or_else(|| format!("There is no in-game trade {index}"))?;
                            let name = sent.nickname.clone().unwrap_or_else(|| session.data.species_label(sent.species));
                            let offered = session.data.species_label(row.species);
                            let ball_poke = session.data.ids.get("ITEM_POKE_BALL").copied().unwrap_or(4);
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = name.clone();
                                vm.strings[1] = offered;
                            }
                            evolution.run = Some(super::super::evolution_screen::Run {
                                slot,
                                name,
                                into: mon.species,
                                phase: super::super::evolution_screen::Phase::Hold(0.),
                                trade: Some(super::super::evolution_screen::Trade { ot_name: row.ot_name.clone(), new_name: row.nickname.clone(), balls: [sent.poke_ball, ball_poke], into_form: mon.form, boxed: field.trade_from.map(|(b, i)| (b, i, sent.clone())), mode: super::super::trade_scene::mode() }),
                            });
                            evolution.incoming = Some(mon);
                            return Ok(());
                        }
                        // DoesPlayerPartyContainSpecies (field_specials.c 1767): whether a Pokemon of the kind in VAR_0x8004 is in the team
                        // (the game has no eggs, so FireRed's species-or-egg is the kind).
                        "DoesPlayerPartyContainSpecies" => {
                            let wanted = session.state.events.var_get(0x8004)?;
                            let any = session.state.party.iter().any(|m| m.species == wanted);
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(any))?;
                        }
                        // The size records (pokemon_size_record.c, size_record.rs): the man's record is a variable; GetXSizeRecordInfo puts
                        // the kind's name in the first string and the record's length in the third.
                        "GetMagikarpSizeRecordInfo" | "GetHeracrossSizeRecordInfo" => {
                            let (kind, var) = firered_native_prototype::size_record::record_of(&name).ok_or("no size record")?;
                            let species = session.data.ids[kind];
                            let length = firered_native_prototype::size_record::describe(&session.data, species, session.state.events.var_get(var)?);
                            let label = session.data.species_label(species);
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = label;
                                vm.strings[2] = length;
                            }
                        }
                        // CompareMagikarpSize / CompareHeracrossSize (CompareMonSize): the party slot in VAR_RESULT; the answer goes back in
                        // VAR_RESULT, the lengths in the third (the old record's) and second (the one shown) strings.
                        "CompareMagikarpSize" | "CompareHeracrossSize" => {
                            let (kind, var) = firered_native_prototype::size_record::record_of(&name).ok_or("no size record")?;
                            let species = session.data.ids[kind];
                            let slot = session.state.events.var_get(0x800d)?;
                            let record = session.state.events.var_get(var)?;
                            let (answer, keep, old, new) = firered_native_prototype::size_record::compare(&session.data, &session.state.party, slot, species, record);
                            session.state.events.var_set(var, keep)?;
                            if answer >= firered_native_prototype::size_record::SMALLER {
                                if let Some(vm) = field.vm.as_mut() {
                                    vm.strings[2] = old;
                                    vm.strings[1] = new;
                                }
                            }
                            session.state.events.var_set(0x800d, answer)?;
                        }
                        // InitRoamer (roamer.c): FireRed's roamer by the player's starter (RM-1, roamer.rs), at the end of Celio's scene.
                        "InitRoamer" => {
                            let Session { data, state, .. } = &mut *session;
                            firered_native_prototype::roamer::init(data, state)?;
                        }
                        // EggHatch (daycare.c): the egg in party slot VAR_0x8004 hatches (hatch_screen.rs); the script waits for the scene.
                        "EggHatch" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            super::super::hatch_screen::start(&mut evolution, &mut session, slot)?;
                            return Ok(());
                        }
                        // GetPartyMonSpecies (field_specials.c:524): the species of party slot 0x8004.
                        "GetPartyMonSpecies" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let species = session.state.party.get(slot).map_or(0, |m| m.species);
                            session.state.events.var_set(destination.unwrap_or(0x800d), species)?;
                        }
                        // S-7 pick-ups: FireRed's item specials, in the one place the tests run too.
                        "BufferTMHMMoveName" | "SetHiddenItemFlag" => {
                            let mut strings = field.vm.as_ref().map(|vm| vm.strings.clone()).unwrap_or_default();
                            let Session { data, state, .. } = &mut *session;
                            firered_native_prototype::field::item_special(&name, destination, &mut strings, data, state).unwrap_or(Ok(()))?;
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings = strings;
                            }
                        }
                        // The Pokemon Trainer Fan Club's four specials (trainer_fan_club.c), in the one place the test runs too.
                        "Script_IsFanClubMemberFanOfPlayer" | "Script_GetNumFansOfPlayerInTrainerFanClub" | "Script_TryLoseFansFromPlayTime" | "Script_BufferFanClubTrainerName" => {
                            let mut strings = field.vm.as_ref().map(|vm| vm.strings.clone()).unwrap_or_default();
                            firered_native_prototype::fan_club::special(&name, destination, &mut strings, &mut session.state).unwrap_or(Ok(()))?;
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings = strings;
                            }
                        }
                        // StartOldManTutorialBattle (battle_setup.c 301): the old man's lesson, a battle the script waits for.
                        "StartOldManTutorialBattle" => {
                            // A lesson that cannot be set up is skipped and the script goes on: it always ends.
                            match super::super::scripted_battle::start(&mut battle, &session, field.lesson_row.unwrap_or(&super::super::scripted_battle::OLD_MAN)) {
                                Ok(()) => {
                                    field.waiting = Some(Host::OldManLesson);
                                    return Ok(());
                                }
                                Err(e) => eprintln!("[scripted-battle] not started: {e}"),
                            }
                        }
                        // StartMarowakBattle (battle_setup.c 316-337): the Pokemon Tower's 6F ghost, a battle the script waits for
                        // (waitstate), its outcome left in VAR_RESULT by the end of the battle (CB2_EndMarowakBattle).
                        "StartMarowakBattle" => {
                            let slot = session.state.party.iter().position(|p| p.hp > 0).ok_or("No able Pokemon for the MAROWAK battle")?;
                            let level = field.vm.as_ref().and_then(|vm| vm.wild).map_or(30, |(_, level, _)| level);
                            let (ghost, made) = if has_silph_scope(&session) {
                                (Ghost::Unveiled, Some(marowak_with_scope(&mut session)?))
                            } else {
                                (Ghost::Unknown, None)
                            };
                            begin_wild_battle_as("MAROWAK", level, slot, ghost, made, &mut field, &mut simulation, &mut session, &mut battle)?;
                            return Ok(());
                        }
                        // StartLegendaryBattle (battle_setup.c 349-378): the Pokemon `setwildbattle` made (ARTICUNO, ZAPDOS and MOLTRES at level 50;
                        // the script has set FLAG_SYS_SPECIAL_WILD_BATTLE, so the map's OnResume removes it when it is caught) is fought with the first
                        // able Pokemon of the team, the script's `waitstate` holds until the battle is over, and its outcome is kept for
                        // `GetBattleOutcome`. The battle is BATTLE_TYPE_LEGENDARY: the blur transition (battle_blur.rs) and MUS_VS_LEGEND.
                        "StartLegendaryBattle" => {
                            let (species, level, item) = field.vm.as_ref().and_then(|vm| vm.wild).ok_or("StartLegendaryBattle with no setwildbattle before it")?;
                            let slot = session.state.party.iter().position(|p| p.hp > 0).ok_or("No able Pokemon for the battle")?;
                            let name = session.data.species_label(species);
                            let mut made = {
                                let Session { data, state, .. } = &mut *session;
                                firered_native_prototype::core::Pokemon::create(data, &mut state.rng, species, level, 32, None, firered_native_prototype::core::OtId::Player, state.trainer_id)?
                            };
                            if item != 0 {
                                made.held_item = item;
                            }
                            begin_wild_battle_as(&name, level, slot, Ghost::None, Some(made), &mut field, &mut simulation, &mut session, &mut battle)?;
                            // BATTLE_TYPE_LEGENDARY with B_TRANSITION_BLUR and MUS_VS_LEGEND (battle_blur.rs, music.rs LEGEND_SONG).
                            battle.battle.legendary = true;
                            // MEWTWO's battle has its own song (battle_setup.c StartLegendaryBattle: MUS_VS_MEWTWO, 340).
                            if session.data.ids.get("SPECIES_MEWTWO") == Some(&species) {
                                battle.battle.legendary_song = 340;
                            }
                            return Ok(());
                        }
                        // ForcePlayerToStartSurfing (field_specials.c 1513): the avatar is SURFING (SetPlayerAvatarTransitionFlags) with FH-17's
                        // Pokemon under him; the Seafoam Islands' B4F does it for a player who came down the current from B3F.
                        "ForcePlayerToStartSurfing" => {
                            if simulation.game.surf.is_none() {
                                let who = firered_native_prototype::field_move::pick(&session.data, &session.state, firered_native_prototype::field_move::SURF, None, &|_| true);
                                simulation.game.surf = who.and_then(|who| firered_native_prototype::surf::Surfer::of(who, &session.state.party));
                                simulation.game.mount = None;
                            }
                        }
                        // SeafoamIslandsB4F_CurrentDumpsPlayerOnLand (field_player_avatar.c 1603): CreateStopSurfingTask(DIR_NORTH): the jump north
                        // onto the land at the end of the current. Where the land is not north of him he is simply on foot (no Pokemon under him).
                        "SeafoamIslandsB4F_CurrentDumpsPlayerOnLand" => {
                            let sim = &mut *simulation;
                            if !sim.game.stop_surfing(&sim.world, firered_native_prototype::NORTH) {
                                sim.game.surf = None;
                            }
                        }
                        // ShakeScreen (field_specials.c 462-476): the camera is panned to one side and the other, 0x8006 times, each 0x8007 frames,
                        // by 0x8005 pixels across and 0x8004 up and down, with SE_M_STRENGTH; the script goes on at once (it has its own `delay`).
                        "ShakeScreen" => {
                            let events = &session.state.events;
                            let (y, x, times, duration) = (events.var_get(0x8004)?, events.var_get(0x8005)?, events.var_get(0x8006)?, events.var_get(0x8007)?);
                            field.legend.shake = Some(firered_native_prototype::legend::ScreenShake::new(y, x, times, duration));
                            sound.sounds.effect("SE_M_STRENGTH");
                        }
                        // LoopWingFlapSound (field_specials.c 2535-2555): 0x8004 wing beats, one each 0x8005 frames, the first at once.
                        "LoopWingFlapSound" => {
                            let events = &session.state.events;
                            field.legend.flaps = Some(firered_native_prototype::legend::WingFlaps::new(events.var_get(0x8004)?, events.var_get(0x8005)?));
                            sound.sounds.effect("SE_M_WING_ATTACK");
                        }
                        // DoDeoxysTriangleInteraction (field_specials.c 2360-2410): a touch of the triangle of stones, its answer in VAR_RESULT; the
                        // triangle goes on (or back) to a place of the table, and the script's `waitstate` holds until it has arrived (legend.rs).
                        "DoDeoxysTriangleInteraction" => {
                            use firered_native_prototype::legend as lg;
                            let events = &mut session.state.events;
                            let was = events.var_get(lg::VAR_NUM)?;
                            let touch = lg::touch(events.flag_get(lg::FLAG_DEOXYS_AWAKENED), was, events.var_get(lg::VAR_STEP_COUNTER)?);
                            if touch.result != 3 {
                                events.var_set(lg::VAR_STEP_COUNTER, 0)?;
                                events.var_set(lg::VAR_NUM, touch.num)?;
                            }
                            if touch.awakened {
                                events.flag_set(lg::FLAG_DEOXYS_AWAKENED);
                            }
                            events.var_set(destination.unwrap_or(0x800d), touch.result)?;
                            if let Some(stage) = touch.moves_to {
                                let total = if stage == 0 { lg::RESET_FRAMES } else { lg::MOVE_FRAMES };
                                field.legend.rock = Some(lg::RockMove { left: total, total, from: lg::COORDS[usize::from(was).min(10)], stage });
                                sound.sounds.effect(if stage == 0 { "SE_M_CONFUSE_RAY" } else { "SE_DEOXYS_MOVE" });
                            }
                        }
                        // SetDeoxysTrianglePalette (field_specials.c 2451-2456): the colours of the triangle's stones by the touches done: the
                        // triangle's pieces take them from VAR_DEOXYS_INTERACTION_NUM every frame (legend_look.rs), so there is nothing to load.
                        "SetDeoxysTrianglePalette" => {}
                        // ShowTownMap (field_specials.c 182-186): the wall map's screen; the script's `waitstate` holds until it is closed.
                        "ShowTownMap" => {
                            field.town_map = 1;
                        }
                        // GetBattleOutcome (field_specials.c 153-156): gBattleOutcome of the battle that just ended.
                        "GetBattleOutcome" => {
                            session.state.events.var_set(destination.unwrap_or(0x800d), field.battle_outcome)?;
                        }
                        // BufferMonNickname (field_specials.c:1671): slot 0x8004's name into the first string.
                        "BufferMonNickname" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let name = session.state.party.get(slot).map(|m| mon_name(&session.data, m)).unwrap_or_default();
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = name;
                            }
                        }
                        // GetLeadMonFriendship (field_specials.c:163): the lead's friendship in seven bands.
                        "GetLeadMonFriendship" => {
                            let band = friendship_band(session.state.party.first().map_or(0, |m| m.friendship));
                            session.state.events.var_set(destination.unwrap_or(0x800d), band)?;
                        }
                        // DaisyMassageServices (field_specials.c:2075): FRIENDSHIP_EVENT_MASSAGE on slot 0x8004
                        // (pokemon.c AdjustFriendship: +3 at every level, half again with a SOOTHE BELL, one more in
                        // a LUXURY BALL) and the massage's step counter back to 0.
                        "DaisyMassageServices" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let Session { data, state, .. } = &mut *session;
                            if let Some(m) = state.party.get_mut(slot) {
                                massage(data, m);
                            }
                            // VAR_MASSAGE_COOLDOWN_STEP_COUNTER (include/constants/vars.h).
                            session.state.events.var_set(0x4025, 0)?;
                        }
                        // The fossil's picture (script_menu.c:1151, 1184): FireRed opens a window with the species named in VAR_0x8004 at
                        // the command and closes it at the second; the game shows the exhibit itself (exhibit.rs) over exactly that span.
                        "OpenMuseumFossilPic" => {
                            let species = session.state.events.var_get(0x8004)?;
                            let table = firered_native_prototype::people_models::table();
                            field.exhibit = session.data.ids.iter().find(|(name, id)| **id == species && table.exhibit_key(name).is_some()).and_then(|(name, _)| table.exhibit_key(name));
                        }
                        "CloseMuseumFossilPic" => field.exhibit = None,
                        // Named no-ops (O-17, Y-11): known and harmless, each said in FireRed's file.
                        // DisableMsgBoxWalkaway, SetWalkingIntoSignVars (script.c:245, 260): the message box's walk-away
                        // rule, not drawn here. SetHelpContextForMap, Script_SetHelpContext (help_system.c:1859, 1790):
                        // the help system (O-17). AnimatePcTurnOn/Off (field_specials.c:212, 286): the PC
                        // screen's light. BedroomPC (player_pc.c:151): the bedroom's item PC, "not yet" in 0.10.0's
                        // notes. ChangeBoxPokemonNickname (field_specials.c:1629): the naming screen; the name stays.
                        "DisableMsgBoxWalkaway"
                        | "SetWalkingIntoSignVars"
                        | "SetHelpContextForMap"
                        | "Script_SetHelpContext"
                        // FireRed's help system (help_system.c: Backup/RestoreHelpContext keep and give back its context id;
                        // HelpSystem_Disable/Enable switch its L button off and on). The game has no help system, so they
                        // change nothing, as Script_SetHelpContext above.
                        | "BackupHelpContext"
                        | "RestoreHelpContext"
                        | "HelpSystem_Disable"
                        | "HelpSystem_Enable"
                        // Every Center's 1F resumes into CableClub_OnResume's InitUnionRoom (union_room.c 3515): the wireless
                        // union room's task, and the game has no link play. The quest log's deferred event: the game keeps no
                        // quest log (as the other QuestLog_ specials here).
                        | "InitUnionRoom"
                        | "QuestLog_StartRecordingInputsAfterDeferredEvent"
                        | "ChangeBoxPokemonNickname" => {}
                        // The naming screen of a Pokemon of the team (field_specials.c ChangePokemonNickname): VAR_0x8004
                        // is its slot. It opens over the field; the script goes on when it closes (the name is kept on
                        // the Pokemon, or its own name stays: team_screen). The question after a catch is another piece.
                        "ChangePokemonNickname" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            if let Some(mon) = session.state.party.get(slot) {
                                // The name before the naming screen goes in the third string (GetMonData NICKNAME into gStringVar3), for
                                // NameRaterWasNicknameChanged to compare with.
                                let before = mon_name(&session.data, mon);
                                if let Some(vm) = field.vm.as_mut() {
                                    vm.strings[2] = before;
                                }
                                team.open_for_nickname(slot);
                                return Ok(());
                            }
                        }
                        // NameRaterWasNicknameChanged (field_specials.c 1619): whether slot 0x8004's name is no longer the one
                        // ChangePokemonNickname kept in the third string.
                        "NameRaterWasNicknameChanged" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            let now = session.state.party.get(slot).map(|m| mon_name(&session.data, m)).unwrap_or_default();
                            let before = field.vm.as_ref().map(|vm| vm.strings[2].clone()).unwrap_or_default();
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(before != now))?;
                        }
                        // UpdateTrainerCardPhotoIcons (field_specials.c 1710): the kinds of the team's six places (none where there is no
                        // Pokemon; Unown's letters are not in this game) in the trainer card's six icon variables, and VAR_0x8004, the
                        // print's tint, in the seventh. The game has no trainer card page that draws them yet.
                        "UpdateTrainerCardPhotoIcons" => {
                            for place in 0..6u16 {
                                let species = session.state.party.get(usize::from(place)).map_or(0, |m| m.species);
                                session.state.events.var_set(0x4043 + place, species)?;
                            }
                            let tint = session.state.events.var_get(0x8004)?;
                            session.state.events.var_set(0x4042, tint)?;
                        }
                        // ShowDiploma (field_specials.c 90, diploma.c): the document's words (strings.c 963-967) in the box; its picture is not
                        // drawn. Reached only with the Kanto POKEDEX complete (the Condominiums' designer).
                        "ShowDiploma" => {
                            // diploma.c tests HasAllMons for the dex it names, never the National Dex flag.
                            let all = firered_native_prototype::field::has_all_mons(|n| session.state.pokedex.caught_national(n));
                            let pages = firered_native_prototype::diploma::pages(session.state.player_name(), all);
                            simulation.game.dialogue = Some((field.name.clone(), pages, 0));
                            field.message_ack = false;
                            field.waiting = Some(Host::WaitButton);
                            return Ok(());
                        }
                        // ChooseMonForMoveTutor (party_menu.c 5793): the team opens to teach the move of tutor number VAR_0x8005
                        // ("Teach which POKéMON?", item_flow.rs); VAR_RESULT is FALSE until a move is learned, and the script goes on
                        // when the screen closes. The Cape Brink tutor (15 to 17, party_menu.c 5793-5815) names his Pokemon himself: under FireRed
                        // original the lesson goes straight to the slot in VAR_0x8007 (the lead); under Modern the party menu asks, and the move
                        // is the chosen kind's (item_flow.rs tutor_begin).
                        "ChooseMonForMoveTutor" => {
                            let tutor = usize::from(session.state.events.var_get(0x8005)?);
                            session.state.events.var_set(0x800d, 0)?;
                            let brink = (firered_native_prototype::core::MOVETUTOR_FRENZY_PLANT..=firered_native_prototype::core::MOVETUTOR_HYDRO_CANNON).contains(&tutor);
                            if tutor >= session.data.tutor_moves.len() && !brink {
                                return Err(format!("Move tutor {tutor} is not in this game"));
                            }
                            if !session.state.party.is_empty() {
                                if brink && !session.state.rules().ultimate_finals() {
                                    let slot = usize::from(session.state.events.var_get(0x8007)?).min(session.state.party.len() - 1);
                                    team.open_for_tutor_slot(tutor, slot);
                                } else {
                                    team.open_for_tutor(tutor);
                                }
                                return Ok(());
                            }
                        }
                        // ForcePlayerOntoBike (field_specials.c 97-103): on foot, he is put on the bicycle (a rider already on a Pokemon stays on it, as
                        // RIDE stands for the bike); the Cycling Road's song, MUS_CYCLING (282), plays while he rides (music.rs).
                        "ForcePlayerOntoBike" => {
                            if simulation.game.mount.is_none() {
                                simulation.game.mount = Some(firered_native_prototype::riding::Mount::bicycle());
                            }
                        }
                        // The end of an offer on a step (data/event_scripts.s 1228-1233): everyone is held already (a script runs); then each
                        // trainer who was waving turns to a random facing (vs_seeker.c 598-662: GetRandomFaceDirectionMovementType).
                        "VsSeekerFreezeObjectsAfterChargeComplete" => {}
                        "VsSeekerResetObjectMovementAfterChargeComplete" => {
                            use firered_native_prototype::{EAST, NORTH, SOUTH, WEST};
                            for id in std::mem::take(&mut field.seeker_waved) {
                                let face = [NORTH, SOUTH, WEST, EAST][usize::from(session.state.rng.next16() % 4)];
                                if let Some(a) = field.actors.object(id) {
                                    a.facing = face;
                                    a.original = face;
                                }
                            }
                        }
                        "PlayTrainerEncounterMusic" => {
                            let (trainer, mode) = field.vm.as_ref().map_or((0, 0), |vm| (vm.battle_trainer, vm.battle_mode));
                            field.start_encounter_music(&session.data, trainer, mode);
                        }
                        // The trainer's walk to the player (trainer_see.c): the one talked to stands beside him already,
                        // and one who saw him has walked up (field_screen's sighting).
                        // GetStarterSpecies (field_specials.c 1525): the species of the player's own starter (VAR_STARTER_MON), which the
                        // Champion's scene has OAK say.
                        "GetStarterSpecies" => {
                            let var = session.state.events.var_get(firered_native_prototype::starter::VAR_STARTER_MON)?;
                            let species = session.data.id(&format!("SPECIES_{}", firered_native_prototype::league::starter_species_name(var)))?;
                            session.state.events.var_set(destination.unwrap_or(0x800d), species)?;
                        }
                        // DoPokemonLeagueLightingEffect (field_specials.c 2133): the room's lighting begins (league.rs); with FLAG_TEMP_3 set (the room's
                        // battle is being fought) it only waits for the door. The Champion's room has its own, shorter ring.
                        "DoPokemonLeagueLightingEffect" => {
                            let champion = simulation.game.map == "league_champion";
                            field.league_light = Some(if session.state.events.flag_get(0x3) {
                                firered_native_prototype::league::Lighting::cancel_task(champion)
                            } else {
                                firered_native_prototype::league::Lighting::new(champion)
                            });
                        }
                        // Script_UpdateTrainerFanClubGameClear (trainer_fan_club.c 54-70): the first time the game is cleared the Club has its first
                        // fans (fan_club.rs), the four members' hiding flags clear and the Club's scene is 1.
                        "Script_UpdateTrainerFanClubGameClear" => {
                            if firered_native_prototype::fan_club::first_fans(&mut session.state)? {
                                for flag in ["FLAG_HIDE_SAFFRON_FAN_CLUB_BLACK_BELT", "FLAG_HIDE_SAFFRON_FAN_CLUB_ROCKER", "FLAG_HIDE_SAFFRON_FAN_CLUB_WOMAN", "FLAG_HIDE_SAFFRON_FAN_CLUB_BEAUTY"] {
                                    let id = session.data.id(flag)?;
                                    session.state.events.flag_clear(id);
                                }
                                let scene = session.data.id("VAR_MAP_SCENE_SAFFRON_CITY_POKEMON_TRAINER_FAN_CLUB")?;
                                session.state.events.var_set(scene, 1)?;
                            }
                        }
                        // Script_TryGainNewFanFromCounter (trainer_fan_club.c 77-92, 344): once the Club is open (its scene is 2) the counter VAR_0x8004
                        // names counts toward a new fan (fan_club.rs).
                        "Script_TryGainNewFanFromCounter" => {
                            let scene = session.data.id("VAR_MAP_SCENE_SAFFRON_CITY_POKEMON_TRAINER_FAN_CLUB")?;
                            if session.state.events.var_get(scene)? == 2 {
                                firered_native_prototype::fan_club::try_gain_new_fan(&mut session.state)?;
                            }
                        }
                        // EnterHallOfFame (hall_of_fame.c): the game is cleared (FLAG_SYS_GAME_CLEAR), the team's six are shown in the HALL OF FAME, one
                        // page each, and then SetWarpsToRollCredits: the Plateau's scene is 1 and the player is warped to its door (the own script
                        // OwnScene_HallOfFame_Warp), where the credits' scene runs. The record in the PC and the screen's own picture are not in the game.
                        "EnterHallOfFame" => {
                            session.state.events.flag_set(0x82c);
                            session.state.events.var_set(0x4085, 1)?;
                            session.state.enter_hall_of_fame();
                            field.hall_of_fame = 1;
                            field.hof_pc = false;
                            field.waiting = Some(Host::WaitState);
                            if let Field { vm: Some(vm), data, .. } = &mut *field {
                                vm.call_label(data, "OwnScene_HallOfFame_Warp")?;
                            }
                            return Ok(());
                        }
                        // DoCredits (credits.c): the roll is the game's own words (not FireRed's staff list), one page each; the end is FireRed's
                        // soft reset, which here is the player's own door in Pallet Town (the HEAL_LOCATION_PALLET_TOWN of the Hall of Fame's setrespawn).
                        "DoCredits" => {
                            let player = session.state.player_name().to_string();
                            let pages = vec![
                                "THE END".to_string(),
                                format!("{player} is the POKéMON LEAGUE CHAMPION!"),
                                "POKéMON FIRERED REFORGED 3D, a fan-made game with FireRed's own world, people and rules.".to_string(),
                                "The world is read from the pret/pokefirered decompilation.".to_string(),
                                format!("Thank you for playing, {player}!"),
                            ];
                            simulation.game.dialogue = Some((field.name.clone(), pages, 0));
                            field.message_ack = false;
                            field.card_armed = true;
                            field.waiting = Some(Host::WaitButton);
                            if let Field { vm: Some(vm), data, .. } = &mut *field {
                                vm.call_label(data, "OwnScene_Credits_End")?;
                            }
                            return Ok(());
                        }
                        "NullFieldSpecial"
                        | "SetUpTrainerMovement"
                        | "ShowTrainerIntroSpeech"
                        | "QuestLog_CutRecording"
                        | "SetUsedPkmnCenterQuestLogEvent"
                        | "DrawWholeMapView"
                        | "SetUnlockedPokedexFlags" => {}
                        _ => return Err(format!("Unported original special: {name}")),
                    },
                },
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        end_early(&mut field, &session, &mut simulation.game, &error);
    }
    // A fade to black or white keeps the screen that colour until a fade from it, or until the script is over.
    if field.vm.is_none() && field.waiting.is_none() {
        field.fade.release();
    }
    if field.actors.fixture {
        // Words with no script (story scripts off): the person spoken to turns to the player.
        if simulation.game.dialogue.is_some() && field.vm.is_none() {
            let game = simulation.game.clone();
            let ahead = game.position.offset(game.facing);
            let counter = simulation.world.map(&game.map).behavior(ahead) == firered_native_prototype::MB_COUNTER;
            field.actors.face_talker(&game, counter);
        }
        field.actors.sync_fixture(&mut simulation.world);
    } else if !field.actors.map.is_empty() {
        let old: Vec<_> = simulation
            .world
            .map(&simulation.game.map)
            .npcs
            .iter()
            .map(|n| (n.local_id, n.invisible, n.graphics.clone()))
            .collect();
        field.actors.sync(&mut simulation.world, &session.state);
        let new: Vec<_> = simulation
            .world
            .map(&simulation.game.map)
            .npcs
            .iter()
            .map(|n| (n.local_id, n.invisible, n.graphics.clone()))
            .collect();
        if old != new {
            simulation.dirty = true;
        }
        // What the script's own movement of the player shows, on the grid. A movement that has not taken him off the cell
        // it found him on (a turn, a wait, an emote) has not moved him: he stays where he stands.
        let task = field.actors.player_display(&simulation.game);
        if !field.player_walked {
            let started = field.stood.as_ref().map(|(_, cell)| [cell.0 as f32, cell.1 as f32]);
            let left_his_cell = match (task, started) {
                (Some(at), Some(from)) => (at[0] - from[0]).hypot(at[1] - from[1]) > 0.0001,
                _ => false,
            };
            if left_his_cell {
                field.player_walked = true;
                // The script's walk starts him from his cell's centre: the gap to where he stood is walked off.
                if simulation.free_active {
                    let (at, from) = (simulation.free.position, started.unwrap_or_default());
                    let gap = [at[0] - from[0], at[1] - from[1]];
                    // (A gap of more than a cell is not a place he stood: no slide.)
                    field.slide = if gap[0].hypot(gap[1]) < 1.0 { gap } else { [0.; 2] };
                }
            }
        }
        if field.player_walked {
            // A walk's pace: a sixteenth of a cell a tick, until the gap is gone, whether or not his walk has ended.
            let left = field.slide[0].hypot(field.slide[1]);
            let step = simulation.ticks as f32 / 16.;
            field.slide = if left <= step { [0.; 2] } else { [field.slide[0] * (1. - step / left), field.slide[1] * (1. - step / left)] };
        }
        let walking = task.filter(|_| field.player_walked || !simulation.free_active);
        if let Some(position) = walking {
            // On the ground the map draws there and over a jump's arc, as when he walks himself (super::super::drawn_y).
            let (x, z) = (position[0] + field.slide[0], position[1] + field.slide[1]);
            simulation.displayed = Vec3::new(x, super::super::drawn_y(scenery.as_deref(), prefs.letsgo_scenery, &simulation.game.map, x, z, field.actors.player_rise()), z);
        } else if simulation.game.script_locked && !(simulation.free_active && field.stands_where_he_stood(&simulation.game)) {
            let (x, z) = (simulation.game.position.0 as f32 + field.slide[0], simulation.game.position.1 as f32 + field.slide[1]);
            simulation.displayed = Vec3::new(x, super::super::drawn_y(scenery.as_deref(), prefs.letsgo_scenery, &simulation.game.map, x, z, 0.), z);
        }
        if !field.active() {
            free_after_script(&field, &mut simulation);
        }
    }
}
