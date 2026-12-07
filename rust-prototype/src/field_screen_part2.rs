//! A part of `field_screen.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;

pub(crate) fn start_trainer_battle(
    field: &mut Field,
    battle: &mut super::super::battle_screen::Screen,
    session: &mut Session,
    trainer: u16,
) -> Result<(), String> {
    battle.follow_rules(session.state.rules().split);
    // 0.17.0: a trainer of mega_teams' table holds its stone under MODERN, once the player has the KEY STONE (the Hideout's GIOVANNI before).
    let key_stone = session.state.bag.has(&session.data, firered_native_prototype::mega::KEY_STONE_ITEM, 1);
    let rule_on = session.state.rules().mega_evolution() && battle.modern;
    // 0.21.0: LANCE (413) draws one of his three forms anew for each battle, never the one of his last (D-292, league::lance_draw), from the
    // save's own random numbers; so does his second team (738); every other trainer has its row (mega_teams::row_in_battle).
    let mega = firered_native_prototype::mega_teams::row_in_battle(&mut session.state, trainer, rule_on, key_stone)?;
    let (t, mut foes) = trainer_foes_with(&battle.data, &session.data, trainer, mega)?;
    let first = foes.pop_front().ok_or("Trainer has no Pokémon")?;
    // 0.25.0 MT-4: a Master Trainer's duel is one Pokemon each. The team is put aside and a healed copy of the first Pokemon of the kind
    // stands as the whole team (a held item has no effect: gone from the copy, a Mega Stone excepted); the real team comes back after.
    battle.duel = false;
    if let Some(kind) = firered_native_prototype::master_trainers::kind_of_trainer(trainer) {
        let copy = firered_native_prototype::master_trainers::duel_copy(&session.state, &session.data, kind)?;
        let real = std::mem::replace(&mut session.state.party, vec![copy]);
        // The real team is kept in the state itself, so it is in every save (State::duel_team).
        session.state.duel_team = Some(real);
        battle.duel = true;
    }
    // battle_main.c 712-713: a LEADER, ELITE FOUR or CHAMPION battle gives each Pokemon FRIENDSHIP_EVENT_LEAGUE_BATTLE as it begins.
    if matches!(t.cls.as_str(), "LEADER" | "ELITE FOUR" | "CHAMPION") {
        let Session { data, state, .. } = &mut *session;
        for mon in &mut state.party {
            mon.adjust_friendship(data, firered_native_prototype::core::FriendshipEvent::LeagueBattle);
        }
    }
    let (party_slot, player_mon) = first_usable(&battle.data, &session.data, &session.state.party)?;
    session.state.pokedex.set_seen(t.party[0].0, first.personality)?;
    battle.battle = firered_native_prototype::battle::Battle::from_matchup(
        &battle.data,
        player_mon,
        first,
        session.state.rng.state,
    );
    battle.battle.set_modern_rules(battle.modern);
    battle.battle.set_modern_abilities(session.state.rules().abilities() && battle.modern);
    set_ai(&mut battle.battle, &session.state, Some(t.cls.as_str()));
    set_mega(&mut battle.battle, &session.data, &session.state, battle.modern);
    if mega.is_some() {
        battle.battle.set_mega_opponent(&t.name);
    }
    battle.battle.set_badges(badge_bits(&session.state));
    battle.battle.set_obedience_badges(real_badge_bits(&session.state));
    battle.battle.set_owner(session.state.trainer_id, session.state.player_name());
    // The three Oak-lab rivals use the first-battle tutorial gates. Other
    // trainers use the ordinary accuracy and critical paths.
    if matches!(trainer, 326..=328) {
        battle.battle.flags = 0;
        battle.battle.first_battle = true;
    }
    battle.battle.begin()?;
    battle.active = true;
    battle.integrated = true;
    battle.party_slot = party_slot;
    field.trainer_party_slot = party_slot;
    field.wild_party_slot = party_slot;
    field.participants = 1 << party_slot;
    field.exp_credited = false;
    field.end_said = false;
    field.learned = false;
    field.trainer_party_len = foes.len() + 1;
    field.trainer_active_index = 0;
    field.trainer_bench_index = (1..field.trainer_party_len).collect();
    field.next_foe_pick = None;
    field.trainer_fainted.clear();
    field.trainer_bench = foes;
    field.trainer_label = t.label(session.state.rival_name());
    // TA-10, TA-13: the bench and the bag the battle's SMART trainer switches and uses items from.
    battle.battle.foe_bench = field.trainer_bench.iter().cloned().collect();
    battle.battle.foe_label = field.trainer_label.clone();
    battle.battle.foe_items = t
        .items
        .iter()
        .filter_map(|id| firered_native_prototype::battle::FoeItem::from_id(&session.data.ids, *id))
        .collect();
    battle.opening = super::super::battle_director::opening_lines(Some(&field.trainer_label), &battle.battle.mons[1].name);
    // The person the battle is with is drawn behind its Pokemon: the object the running script belongs to (the field's
    // selected object, one of the map the battle started on); a battle with no such person (a coordinate trigger, a script of
    // no object) draws the trainer's own picture (FireRed's trainerPic, people-models.json).
    battle.trainer_graphics = field
        .actors
        .actors
        .iter()
        .find(|a| a.present && a.object.local_id == field.selected && field.selected != 0)
        .map(|a| a.object.graphics.clone());
    battle.trainer_pic = Some(t.pic.clone()).filter(|p| !p.is_empty());
    battle.learn.clear();
    Ok(())
}
/// R-2 D-7 (C-6, B-1): a double trainer battle (trainerbattle mode 4: trainerbattle_double, one trainer with both Pokemon out). Each
/// side's first two able Pokemon in party order are the two places (`Battle::from_double`; SetBattlePartyIds,
/// battle_controllers.c 290-352): the player's from the team, the trainer's from its party. The rest of the trainer's party (none,
/// for every double trainer in the data: B-9) is not read. The player's whole team goes in as the battle's party order, so a
/// replacement can come from it (B-8). The battle's turns stop at each faint for the field (`Battle::exp_stops`: B-10's EXP, B-8's
/// replacement), which `double_in_battle` serves.
pub(crate) fn start_double_battle(
    field: &mut Field,
    battle: &mut super::super::battle_screen::Screen,
    session: &mut Session,
    trainer: u16,
) -> Result<(), String> {
    use firered_native_prototype::battle::{Battle, Mon};
    battle.follow_rules(session.state.rules().split);
    let (t, foes) = trainer_foes(&battle.data, &session.data, trainer)?;
    let foes: Vec<Mon> = foes.into_iter().collect();
    let count = foes.len();
    // The team in party order, an entry the battle cannot make standing in as a fainted copy so the slots keep their places
    // (keep_parties does the same).
    let made: Vec<Option<Mon>> = session.state.party.iter().take_while(|p| p.species != 0).map(|p| Mon::from_pokemon(&battle.data, &session.data, p).ok()).collect();
    let template = made.iter().flatten().next().cloned().ok_or("Trainer battle requires a usable party Pokémon")?;
    let mine: Vec<Mon> = made
        .into_iter()
        .map(|m| {
            m.unwrap_or_else(|| {
                let mut fainted = template.clone();
                fainted.hp = 0;
                fainted
            })
        })
        .collect();
    battle.battle = Battle::from_double(&battle.data, mine, foes, session.state.rng.state)?;
    battle.battle.set_modern_rules(battle.modern);
    battle.battle.set_modern_abilities(session.state.rules().abilities() && battle.modern);
    set_ai(&mut battle.battle, &session.state, Some(t.cls.as_str()));
    set_mega(&mut battle.battle, &session.data, &session.state, battle.modern);
    battle.battle.set_badges(badge_bits(&session.state));
    battle.battle.set_obedience_badges(real_badge_bits(&session.state));
    battle.battle.set_owner(session.state.trainer_id, session.state.player_name());
    battle.battle.exp_stops = true;
    battle.battle.begin()?;
    battle.active = true;
    battle.integrated = true;
    // Both of the trainer's places are seen.
    for b in [1usize, 3] {
        let at = battle.battle.party_active[b];
        if let Some((kind, ..)) = t.party.get(at) {
            session.state.pokedex.set_seen(*kind, battle.battle.mons[b].personality)?;
        }
    }
    let (left, right) = (battle.battle.party_active[0], battle.battle.party_active[2]);
    battle.party_slot = left;
    field.trainer_party_slot = left;
    field.wild_party_slot = left;
    field.participants = (1 << left) | (1 << right);
    field.exp_credited = false;
    field.end_said = false;
    field.learned = false;
    field.trainer_party_len = count;
    field.trainer_active_index = battle.battle.party_active[1];
    field.trainer_bench_index.clear();
    field.trainer_bench.clear();
    field.next_foe_pick = None;
    field.trainer_fainted.clear();
    field.double_fill = None;
    field.trainer_label = t.label(session.state.rival_name());
    // The rules' own lines for the trainer ("X withdrew Y!", "X sent out Z!", "X used a POTION!") say its label, as a single battle's do.
    battle.battle.foe_label = field.trainer_label.clone();
    // sText_Trainer1WantsToBattle and sText_Trainer1SentOutTwoPkmn (battle_message.c 388, 392, chosen at 1615).
    battle.opening = vec![
        format!("{}\nwould like to battle!", field.trainer_label),
        format!("{} sent\nout {} and {}!", field.trainer_label, battle.battle.mons[1].name.to_uppercase(), battle.battle.mons[3].name.to_uppercase()),
    ];
    battle.trainer_graphics = field
        .actors
        .actors
        .iter()
        .find(|a| a.present && a.object.local_id == field.selected && field.selected != 0)
        .map(|a| a.object.graphics.clone());
    // R-2 D-9: the other person on the map whose script names the same trainer (ELI and ANNE both name trainer 484) stands behind the
    // foe's right battler. With none (or no person talked to) the trainer's picture is drawn once.
    battle.trainer_graphics2 = battle.trainer_graphics.as_ref().and_then(|_| {
        field
            .actors
            .actors
            .iter()
            .find(|a| {
                a.present
                    && a.object.local_id != field.selected
                    && Vm::start(&field.data, &a.object.script).ok().and_then(|vm| vm.peek_trainer(&field.data)) == Some(trainer)
            })
            .map(|a| a.object.graphics.clone())
    });
    battle.trainer_pic = Some(t.pic.clone()).filter(|p| !p.is_empty());
    battle.learn.clear();
    battle.double_pick = None;
    Ok(())
}

/// A double battle's field work, each frame after the battle's controls and before the director (R-2 D-7), in the order
/// HandleFaintedMonActions does it (battle_util.c 1144-1222):
/// - a pick of the team chooser fills the empty place it was opened for (B-8, `fill_double_place`);
/// - the experience of each foe place that fell is given (B-10, `give_double_exp`: case 1);
/// - a turn that stopped at a faint goes on once its places are filled: the chooser opens for each of the player's empty places
///   (case 4's party screen, one place at a time: never a Pokemon already out, `Screen::pick`), a foe's place that is owed one is a
///   named error (B-9: no double trainer has a third Pokemon), and when nothing is owed `Battle::resume_double` runs the rest of the
///   turn, which runs case 6 (INTIMIDATE, TRACE, the items, FORECAST) once every place is filled;
/// - between turns the choices begin again (B-2).
pub(crate) fn double_in_battle(field: &mut Field, screen: &mut super::super::battle_screen::Screen, session: &mut Session) {
    if !screen.battle.double {
        return;
    }
    // Each pass does one step; a turn can stop at several faints in a row.
    for _ in 0..16 {
        if let Some((slot, _)) = screen.switch_to.take() {
            if let Some(b) = field.double_fill.take() {
                fill_double_place(screen, session, b, slot);
            }
        }
        if !screen.battle.exp_owed.is_empty() {
            give_double_exp(screen, session);
        }
        if screen.battle.winner.is_some() || !screen.battle.double_turn_waiting() {
            break;
        }
        // The questions of a level's new move come first, as a single battle's do; the chooser has the keys until it is answered.
        if !screen.learn.is_empty() || screen.team.is_some() {
            break;
        }
        let owed = |screen: &super::super::battle_screen::Screen, places: [usize; 2]| places.into_iter().find(|&b| screen.battle.replacement_owed.get(b).copied().unwrap_or(false));
        if let Some(b) = owed(screen, [1, 3]) {
            screen.error = format!("battler {b}'s trainer has another Pokemon to send in: a foe's replacement is not built (R-2 B-9, every double trainer has two)");
            break;
        }
        if owed(screen, [0, 2]).is_some() {
            // The first of the places is asked; the next is asked when this one is filled.
            let b = owed(screen, [0, 2]).unwrap_or(0);
            let first = screen.battle.reserve(0).first().copied().unwrap_or(0);
            field.double_fill = Some(b);
            screen.team = Some(super::super::battle_screen::TeamPick { forced: true, cursor: first, note: None, baton: None, item: None });
            break;
        }
        if let Err(e) = screen.battle.resume_double(&screen.data) {
            // A turn that stopped again (a faint that owes something) is not an error; any other is.
            if !screen.battle.double_turn_waiting() {
                screen.error = e;
                break;
            }
        }
    }
    if !screen.battle.double_turn_waiting()
        && screen.battle.winner.is_none()
        && screen.double_pick.is_none()
        && screen.team.is_none()
        && screen.learn.is_empty()
        && screen.battle.exp_owed.is_empty()
    {
        screen.double_begin();
    }
}

/// B-8: the team chooser's pick comes in for the empty place of battler `b` (BattleScript_FaintedMonSendOutNew, battle_scripts_1.s
/// 2866-2878). The one that fell goes back to its team place as it is (down), and the one coming in is the team's Pokemon as it
/// stands now, so experience it got from the bench is in it.
pub(crate) fn fill_double_place(screen: &mut super::super::battle_screen::Screen, session: &mut Session, b: usize, slot: usize) {
    use firered_native_prototype::battle::Mon;
    let Session { data, state, .. } = &mut *session;
    let out = screen.battle.party_active[b];
    if let Some(p) = state.party.get_mut(out) {
        screen.battle.mons[b].sync_to_pokemon(p);
    }
    if let (Some(p), Some(place)) = (state.party.get(slot), screen.battle.party_order[0].get_mut(slot)) {
        if let Ok(m) = Mon::from_pokemon(&screen.data, data, p) {
            *place = m;
        }
    }
    let name = screen.battle.party_order[0].get(slot).map_or_else(String::new, |m| m.name.to_uppercase());
    if let Err(e) = screen.battle.replace_double(&screen.data, b, slot, format!("Go! {name}!")) {
        screen.error = e;
        // The place is still owed: the chooser opens again.
        return;
    }
    screen.party_slot = screen.battle.party_active[0];
}

/// B-10: the experience of every foe place that fell (`Battle::exp_owed`, HandleFaintedMonActions cases 1 and 2), as Cmd_getexp
/// gives it (battle_script_commands.c 3118-3265): the party members that were out against THAT place (`DoubleExp::sent`, its
/// flank's gSentPokesToOpponent) and still stand share its yield (engine_items::exp_shares: viaSentIn, viaExpShare), a holder of an
/// EXP SHARE and, with the EXP. SHARE row on, the rest of the team get theirs, and a Pokemon at level 100 gets none (3170-3176).
/// The same lines, level-ups and moves as a single battle's. A Pokemon on the field grows in the battle too.
pub(crate) fn give_double_exp(screen: &mut super::super::battle_screen::Screen, session: &mut Session) {
    use firered_native_prototype::{battle::Mon, core::Pokemon, engine_items};
    let owed = std::mem::take(&mut screen.battle.exp_owed);
    let Session { data, state, .. } = &mut *session;
    let engine = firered_native_prototype::engine::active().is_some();
    let team_share = state.rules().exp_share();
    let state_rules = state.rules();
    let runnable = super::super::battle_screen::runnable_moves(data, &screen.data, screen.modern);
    let mut taught = false;
    let mut grown: Vec<(usize, bool)> = Vec::new();
    for e in owed {
        // The team as the battle has it now: HP and the rest of what the battle changed.
        for b in [0usize, 2] {
            if b < screen.battle.mons.len() {
                if let Some(p) = state.party.get_mut(screen.battle.party_active[b]) {
                    screen.battle.mons[b].sync_to_pokemon(p);
                }
            }
        }
        let Some(kind) = screen.data.species.iter().find(|s| s.name.eq_ignore_ascii_case(&e.species)) else {
            screen.error = format!("{} is not in the battle data: its experience cannot be given", e.species);
            continue;
        };
        let (yield_exp, ev_yield) = (kind.exp_yield, kind.ev_yield);
        let calculated = yield_exp * u32::from(e.level) / 7;
        let standing = |p: &Pokemon| p.species != 0 && p.hp > 0;
        let held_of = |p: &Pokemon| if engine { engine_items::held_item(data, p.held_item) } else { None };
        let via_sent_in = state.party.iter().enumerate().filter(|(i, p)| standing(p) && e.sent & (1 << i) != 0).count() as u32;
        let via_exp_share = if team_share || !engine {
            0
        } else {
            state.party.iter().filter(|p| standing(p) && held_of(p).is_some_and(|h| h.effect == "HOLD_EFFECT_EXP_SHARE")).count() as u32
        };
        let (share, share_exp) = engine_items::exp_shares(calculated, via_sent_in, via_exp_share);
        let mut shared = false;
        for slot in 0..state.party.len() {
            if !standing(&state.party[slot]) || state.party[slot].level >= 100 {
                continue;
            }
            let sent_in = e.sent & (1 << slot) != 0;
            let held = held_of(&state.party[slot]).filter(|h| !(team_share && h.effect == "HOLD_EFFECT_EXP_SHARE"));
            let holder = share_exp > 0 && held.as_ref().is_some_and(|h| h.effect == "HOLD_EFFECT_EXP_SHARE");
            let by_team = team_share && !sent_in;
            if !sent_in && !holder && !by_team {
                continue;
            }
            let traded = state.is_other_trainer(&state.party[slot]);
            let gain = if by_team {
                engine_items::team_share_gain(share, held.as_ref(), true, traded, state.party[slot].level)
            } else {
                engine_items::exp_gained(share, share_exp, sent_in, held.as_ref(), true, traded)
            };
            if gain == 0 {
                continue;
            }
            let name = Mon::from_pokemon(&screen.data, data, &state.party[slot])
                .map_or_else(|_| super::super::battle_screen::party_name_of(data, &state.party[slot]), |m| m.name)
                .to_uppercase();
            let m = &mut state.party[slot];
            m.experience += gain;
            if engine {
                m.evs = engine_items::gain_evs(m.evs.map(u16::from), ev_yield, held.as_ref(), m.pokerus, engine_items::ev_stat_limit(state_rules.split)).map(|v| v.min(255) as u8);
            } else {
                for i in 0..6 {
                    m.evs[i] = m.evs[i].saturating_add((ev_yield[i] * firered_native_prototype::pokerus::ev_multiplier(m.pokerus)).min(255) as u8);
                }
            }
            if by_team {
                if !shared {
                    // MODERN BATTLES' own line, the same as the single battle's (no FireRed id).
                    screen.battle.say_all([(TEAM_SHARE_LINE.to_string(), Some(TEAM_SHARE_ID))]);
                    shared = true;
                }
            } else {
                screen.battle.say(firered_native_prototype::battle::gained_exp_line(&name, gain, traded), Some("STRINGID_PKMNGAINEDEXP"));
            }
            let before = m.level;
            let mut moves = false;
            if m.recalculate(data).is_ok() {
                for level in before + 1..=m.level {
                    screen.battle.show(firered_native_prototype::show::ShowEvent::Fanfare { song: "MUS_LEVEL_UP".into() });
                    screen.battle.say(firered_native_prototype::battle::grew_line(&name, u16::from(level)), Some("STRINGID_PKMNGREWTOLV"));
                    // Cmd_drawlvlupbox: the window of the gains and of the new stats, as the battle's own level-up shows it.
                    if let (Ok(was), Ok(now)) = (m.stats_at_level(data, level - 1), m.stats_at_level(data, level)) {
                        screen.battle.show(firered_native_prototype::show::ShowEvent::LevelUpStats { side: 0, before: was, after: now });
                    }
                }
                if m.level > before {
                    screen.evolve_after.push(slot);
                }
                match firered_native_prototype::learn::level_up(data, m, before, |id| runnable.contains(&id)) {
                    Ok(steps) => {
                        moves = !steps.is_empty();
                        let lines = super::super::battle_screen::learn_lines(data, slot, &name, &steps, &mut screen.learn);
                        screen.battle.say_all(lines);
                        taught |= moves;
                    }
                    Err(err) => screen.error = err,
                }
            }
            grown.push((slot, moves));
        }
    }
    // A Pokemon on the field that grew takes its new level, stats and experience into the battle (CalculateMonStats on the
    // battler, as Cmd_getexp's script does), and the moves it learned.
    for (slot, moves) in grown {
        for b in [0usize, 2] {
            if b >= screen.battle.mons.len() || screen.battle.party_active[b] != slot || screen.battle.mons[b].hp == 0 {
                continue;
            }
            if let Ok(fresh) = Mon::from_pokemon(&screen.data, data, &state.party[slot]) {
                let mon = &mut screen.battle.mons[b];
                (mon.level, mon.experience, mon.stats, mon.evs) = (fresh.level, fresh.experience, fresh.stats, fresh.evs);
                mon.hp = state.party[slot].hp;
                if moves {
                    mon.moves = fresh.moves;
                    mon.pp = fresh.pp;
                }
            }
        }
    }
    if taught {
        ask_first(screen, data);
    }
}

/// Starts a wild battle with `species_name` at `level` against the party Pokémon in `party_slot`
/// (step encounters and roaming Pokémon, BL-2866). Same rules as the original encounter path.
/// The team in a world battle (BL-2861 T4, design section 4.1 and 15, decisions D-39 and D-42). Runs
/// after the battle controls and before the director, which then plays the new lines and brings the
/// buttons (or the chooser) back.
/// - A switch the player chose: "X, come back!", "Go! Y!", and the foe moves against the newcomer (a
///   switch costs the turn). Stat changes and confusion stay behind with the old battle state; bad
///   poison stays (FireRed's SwitchInClearSetData does not touch it).
/// - Yours faints with others healthy: "X fainted!" and the battle goes on. With two or more healthy:
///   the chooser asks "Who will you send in?", no way back, its cursor on the first healthy one. With
///   exactly one: it goes in by itself. A whiteout only when the whole team has fainted.
/// - The foe faints: the experience is shared between the participants still standing (Cmd_getexp);
///   the benched ones are credited here.
pub(crate) fn send_in(
    mut field: ResMut<Field>,
    mut battle: ResMut<super::super::battle_screen::Screen>,
    mut session: ResMut<Session>,
    prefs: Res<Preferences>,
    director: Res<super::super::battle_director::Director>,
) {
    if !battle.active || !battle.integrated {
        return;
    }
    // A trainer battle takes the team path of a wild one (BL-2951): send-in, switching, shared experience.
    let trainer = matches!(field.waiting, Some(Host::TrainerBattle { .. }));
    if !trainer && !matches!(field.waiting, Some(Host::WildBattle)) {
        return;
    }
    // R-2 D-7: a double battle is served by its own steps (the places, the experience, the replacements).
    if battle.battle.double {
        if trainer {
            double_in_battle(&mut field, &mut battle, &mut session);
        }
        say_battle_end(&mut field, &mut battle, &session);
        return;
    }
    if trainer {
        field.wild_party_slot = field.trainer_party_slot;
        sync_trainer_bench(&mut field, &mut battle.battle, &mut session);
    }
    team_in_battle(&mut field, &mut battle, &mut session);
    // A locked move, a recharge, ENCORE or STRUGGLE chooses the turn: the menu is skipped and the move is used (battle_main.c 3118-3160).
    battle.auto_move(&mut session, director.choosing());
    if trainer {
        field.trainer_party_slot = field.wild_party_slot;
        next_foe(&mut field, &mut battle, &mut session, !prefs.battle_set);
    }
    say_battle_end(&mut field, &mut battle, &session);
}

/// The battle's end in FireRed's words, said while the battle is still on screen (the field settles the money and the
/// whiteout after it closes), once per battle:
/// - Won against a trainer, its last Pokémon down (BattleScript_LocalTrainerBattleWon, battle_scripts_1.s 2911-2923):
///   STRINGID_PLAYERDEFEATEDTRAINER1 ("Player defeated\n{class} {name}!", sText_PlayerDefeatedLinkTrainerTrainer1, as
///   FireRed's own text has it), the trainer's loss text (B_TRAINER1_LOSE_TEXT: the script's trainerbattle text),
///   STRINGID_PLAYERGOTMONEY ("{player} got ¥{prize}\nfor winning!") and, in the first battle, OAK's lesson; then, for a
///   wild win too, givepaydaymoney's line (BattleScript_PayDayMoneyAndPickUpItems).
/// - Lost (BattleScript_LocalBattleLost 2925-2937): an early rival (trainerbattle mode 9) says its victory text
///   (STRINGID_TRAINER1WINTEXT) and, in the first battle, OAK pays; any other loss says "{player} is out of\nusable
///   POKéMON!" (STRINGID_PLAYERWHITEOUT) and, against a trainer, "Player lost against\n{class} {name}!"
///   (sText_PlayerWhiteoutAgainstTrainer); the field's whiteout follows with its own lines.
pub(crate) fn say_battle_end(field: &mut Field, battle: &mut super::super::battle_screen::Screen, session: &Session) {
    if field.end_said || !battle.learn.is_empty() || battle.battle.caught || battle.battle.fled {
        return;
    }
    let (trainer, mode) = match field.waiting {
        Some(Host::TrainerBattle { trainer, mode, .. }) => (Some(trainer), mode),
        Some(Host::WildBattle) => (None, 0),
        _ => return,
    };
    let player = session.state.player_name();
    // Each line with the id of FireRed's string it is, where it has one: the director waits for a button after the lines
    // whose string says so (a page break in its text), and starts the win music at the trainer's defeat line.
    let script_text = |field: &Field, address: u32| -> Vec<(String, Option<&'static str>)> {
        if address == 0 { Vec::new() } else { field.text(address).unwrap_or_default().into_iter().map(|l| (l, Some(firered_native_prototype::engine::SPEECH_ID))).collect() }
    };
    let oak = |id: &'static str| firered_native_prototype::engine::string_pages(id, player).into_iter().map(move |l| (l, Some(id)));
    let mut lines: Vec<(String, Option<&'static str>)> = Vec::new();
    match battle.battle.winner {
        Some(0) => {
            // A trainer's next Pokemon is still to come (next_foe sends it in).
            if trainer.is_some() && !field.trainer_bench.is_empty() {
                return;
            }
            if let Some(trainer) = trainer {
                lines.push((firered_native_prototype::engine::trainer_end_line(true, player, &field.trainer_label), Some("STRINGID_PLAYERDEFEATEDTRAINER1")));
                lines.extend(script_text(field, field.vm.as_ref().map_or(0, |vm| vm.battle_defeat_text)));
                let base = session.data.trainer(trainer).map_or(0, |t| t.prize());
                let prize = if battle.battle.prize_doubled { base * 2 } else { base };
                if mode != firered_native_prototype::master_trainers::DUEL_MODE {
                    lines.push((format!("{player} got {}\nfor winning!", firered_native_prototype::money(prize)), Some("STRINGID_PLAYERGOTMONEY")));
                }
                if battle.battle.first_battle {
                    lines.extend(oak("gText_WinEarnsPrizeMoney"));
                }
            }
            lines.extend(battle.battle.payday_line(player).map(|l| (l, None)));
        }
        Some(1) => {
            // Still the winner after team_in_battle: no one is left to send in (it clears the winner otherwise).
            if trainer.is_some() && mode == 9 {
                lines.extend(script_text(field, field.vm.as_ref().map_or(0, |vm| vm.battle_victory_text)));
                if battle.battle.first_battle {
                    lines.extend(oak("gText_HowDissapointing"));
                }
            } else {
                if mode != firered_native_prototype::master_trainers::DUEL_MODE {
                    lines.push((format!("{player} is out of\nusable POKéMON!"), Some("STRINGID_PLAYERWHITEOUT")));
                }
                if trainer.is_some() {
                    lines.push((firered_native_prototype::engine::trainer_end_line(false, player, &field.trainer_label), Some("STRINGID_PLAYERLOSTAGAINSTENEMYTRAINER")));
                }
            }
        }
        _ => return,
    }
    field.end_said = true;
    battle.battle.say_all(lines);
}

/// The battle-flow smoke's trainer battle (BL-2951): started as a script's trainerbattle would start it
/// (single battle, the script waiting), each of the trainer's Pokémon on 1 HP when `weak`.
pub(crate) fn begin_trainer_battle_for_smoke(
    trainer: u16,
    weak: bool,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::super::battle_screen::Screen,
) -> Result<(), String> {
    begin_trainer_battle_from_person_for_smoke(trainer, 0, weak, field, simulation, session, battle)
}

/// The same, started as the script of the person `person` (a map object's local id; 0 none) would start it: the person stands in the
/// battle as the foe's trainer does (the battle scene's own run, 0.16.0).
pub(crate) fn begin_trainer_battle_from_person_for_smoke(
    trainer: u16,
    person: u16,
    weak: bool,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::super::battle_screen::Screen,
) -> Result<(), String> {
    field.vm = Some(Vm::start(&field.data, "EventScript_Return")?);
    field.selected = person;
    field.waiting = Some(Host::TrainerBattle { mode: 0, trainer, flags: 0 });
    field.last_step_cell = Some((simulation.game.map.clone(), simulation.game.position));
    simulation.game.script_locked = true;
    start_trainer_battle(field, battle, session, trainer)?;
    battle.battle.ground = rule_ground(simulation);
    if weak {
        battle.battle.mons[1].hp = 1;
        for m in &mut field.trainer_bench {
            m.hp = 1;
        }
    }
    Ok(())
}

/// The battle-flow smoke's double battle (R-2 D-8's pictures): started as the trainerbattle of mode 4 would start it, the left foe on
/// 1 HP so the first move empties its place.
pub(crate) fn begin_double_battle_for_smoke(
    trainer: u16,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::super::battle_screen::Screen,
) -> Result<(), String> {
    field.vm = Some(Vm::start(&field.data, "EventScript_Return")?);
    field.selected = 0;
    field.waiting = Some(Host::TrainerBattle { mode: 4, trainer, flags: 0 });
    field.last_step_cell = Some((simulation.game.map.clone(), simulation.game.position));
    simulation.game.script_locked = true;
    start_double_battle(field, battle, session, trainer)?;
    battle.battle.ground = rule_ground(simulation);
    battle.battle.mons[1].hp = 1;
    Ok(())
}

/// The old man's lesson smoke (BL-3248): a script started as an object's script is, the player where he stands.
pub(crate) fn begin_script_for_smoke(label: &str, field: &mut Field, simulation: &mut Simulation) -> Result<(), String> {
    field.vm = Some(Vm::start(&field.data, label)?);
    field.selected = 0;
    field.waiting = None;
    field.last_step_cell = Some((simulation.game.map.clone(), simulation.game.position));
    simulation.game.script_locked = true;
    Ok(())
}

/// A trainer's Pokémon fainted and the trainer has another (BL-2951): once its experience and moves are
/// done, "X fainted!" and "BUG CATCHER RICK sent out CATERPIE!", and the battle goes on against it.
/// With BATTLE STYLE SHIFT and another healthy Pokémon on the team, FireRed's question comes first
/// ("BUG CATCHER RICK is about to use CATERPIE. Will RED change POKéMON?") with the team chooser: a pick
/// switches without costing a turn, B keeps the one in battle; then the next one comes in.
pub(crate) fn next_foe(field: &mut Field, battle: &mut super::super::battle_screen::Screen, session: &mut Session, shift: bool) {
    if field.shift_pending {
        if battle.team.is_none() && battle.switch_to.is_none() && battle.use_next.is_none() {
            field.shift_pending = false;
            battle.about = None;
            bring_next_foe(field, battle, session);
        }
        return;
    }
    if battle.battle.winner != Some(0) || field.trainer_bench.is_empty() || !battle.learn.is_empty() {
        return;
    }
    let current = field.wild_party_slot;
    let healthy = session.state.party.iter().enumerate().find(|(i, m)| *i != current && m.hp > 0).map(|(i, _)| i);
    let pick = foe_pick(field, battle);
    field.next_foe_pick = Some(pick);
    let b = &mut battle.battle;
    if let (true, Some(first), Some(next)) = (shift, healthy, field.trainer_bench.get(pick)) {
        // One string of two pages (sText_EnemyAboutToSwitchPkmn): the first is followed by "\p" and waits for the button
        // (its id carries the page mark), the question, the string's last page, does not: the chooser opens at once.
        let [about, question] = super::super::battle_screen::shift_pages(&field.trainer_label, &next.name, &session.state.player_name());
        b.say(about, Some("STRINGID_ENEMYABOUTTOSWITCHPKMN#"));
        b.say(question, Some("STRINGID_ENEMYABOUTTOSWITCHPKMN"));
        b.winner = None;
        // The first page stays up above the question while the chooser is open (the owner: which Pokemon is coming next).
        battle.about = Some(super::super::battle_screen::shift_pages(&field.trainer_label, &next.name, &session.state.player_name())[0].clone());
        field.shift_pending = true;
        // The party screen is not opened yet: the fainted line waits for its button, the two lines follow, then the YES/NO box
        // (Cmd_yesnobox); YES opens the party screen (team_in_battle), NO lets the foe's next Pokémon come in.
        battle.use_next = Some(super::super::battle_screen::UseNext { cursor: 0, answer: None, first, single: false, shift: true });
        return;
    }
    bring_next_foe(field, battle, session);
}

/// BL-3150: which of the trainer's Pokémon still to come it sends in: FireRed's choice (engine::most_suitable_switch_in,
/// the one in battle leaving); the first in party order when the engine's data is not there.
pub(crate) fn foe_pick(field: &Field, battle: &super::super::battle_screen::Screen) -> usize {
    let Some(all) = firered_native_prototype::engine::active() else { return 0 };
    let mons: Vec<&firered_native_prototype::battle::Mon> = field.trainer_bench.iter().collect();
    let smart = battle.battle.smart_ai;
    if smart.smart_trainers && smart.level != firered_native_prototype::ai_smart::Level::Beginner && !mons.is_empty() {
        return firered_native_prototype::battle::smart_switch_in(&battle.data, battle.battle.split, smart.level, &battle.battle.mons[0], &mons);
    }
    match firered_native_prototype::engine::most_suitable_switch_in(&battle.battle, all, 1, &mons) {
        Ok(pick) => pick.unwrap_or(0),
        Err(e) => {
            eprintln!("[battle] the trainer's choice: {e}");
            0
        }
    }
}

/// TA-10: a SMART trainer that switched in the turn just played (`Battle::foe_swap`) changed places with a Pokemon of its bench: the field's bench
/// and party places follow, and the battle's copy of the bench is kept equal to the field's.
pub(crate) fn sync_trainer_bench(field: &mut Field, b: &mut firered_native_prototype::battle::Battle, session: &mut Session) {
    if let Some(pick) = b.foe_swap.take() {
        // The newcomer is seen, and the experience of the fight is shared afresh (as for a replacement, bring_next_foe).
        let kind = session.data.ids.get(&format!("SPECIES_{}", b.mons[1].species.to_ascii_uppercase())).copied();
        if let Some(kind) = kind {
            let _ = session.state.pokedex.set_seen(kind, b.mons[1].personality);
        }
        field.participants = 1 << field.wild_party_slot;
        if pick < field.trainer_bench.len() && pick < b.foe_bench.len() {
            field.trainer_bench[pick] = b.foe_bench[pick].clone();
            if let Some(index) = field.trainer_bench_index.get_mut(pick) {
                std::mem::swap(index, &mut field.trainer_active_index);
            }
        }
    }
    // The bench the battle reads is always the field's (ROAR, WHIRLWIND and HEAL BELL change a Pokemon without changing the count).
    b.foe_bench = field.trainer_bench.iter().cloned().collect();
}

/// The trainer's next Pokémon comes in: the one it chose (foe_pick).
pub(crate) fn bring_next_foe(field: &mut Field, battle: &mut super::super::battle_screen::Screen, session: &mut Session) {
    let pick = field.next_foe_pick.take().unwrap_or_else(|| foe_pick(field, battle));
    let Some(next) = field.trainer_bench.remove(pick) else { return };
    field.trainer_fainted.push((field.trainer_active_index, battle.battle.mons[1].clone()));
    if let Some(index) = field.trainer_bench_index.remove(pick) {
        field.trainer_active_index = index;
    }
    let b = &mut battle.battle;
    let kind = session.data.ids.get(&format!("SPECIES_{}", next.species.to_ascii_uppercase())).copied();
    if let Some(kind) = kind {
        let _ = session.state.pokedex.set_seen(kind, next.personality);
    }
    // The faint before is resolved; a newcomer that faints on SPIKES as it comes in is a faint again (E-1b).
    b.winner = None;
    let line = format!("{} sent out {}!", field.trainer_label, next.shown_name());
    if let Err(e) = b.send_in_saying(&battle.data, 1, next, line, "STRINGID_SWITCHINMON") {
        battle.error = e;
    }
    // The rest of the turn a faint ended (BL-3144): FUTURE SIGHT and the turn's number, now the newcomer is in.
    if let Err(e) = b.after_replacement(&battle.data) {
        battle.error = e;
    }
    b.exp_share = 0;
    let current = field.wild_party_slot;
    field.participants = 1 << current;
    field.exp_credited = false;
    field.learned = false;
}

/// The team in a world battle, wild or trainer (see `send_in`).
/// The rest of each side's party for the trainers' decisions (Battle::party_others): the player's party but the
/// one in battle, the trainer's bench (empty for a wild Pokémon).
pub(crate) fn keep_parties(field: &Field, battle: &mut firered_native_prototype::battle::Battle, party: &[firered_native_prototype::core::Pokemon], data: &firered_native_prototype::core::Data, battle_data: &firered_native_prototype::battle::Data, rules_exp_share: bool) {
    let current = field.wild_party_slot;
    // Each side's party in party order for ROAR and WHIRLWIND (Battle::party_order): the player's team as battle-ready
    // Mons (one that cannot be made stands in as a fainted copy, so the slots keep their places), and the trainer's
    // party with its fainted ones at HP 0 in their places. The entry of the one in battle is not read.
    let fainted_copy = |b: &firered_native_prototype::battle::Battle, side: usize| {
        let mut m = b.mons[side].clone();
        m.hp = 0;
        m
    };
    battle.party_order[0] = party
        .iter()
        .take_while(|p| p.species != 0)
        .map(|p| firered_native_prototype::battle::Mon::from_pokemon(battle_data, data, p).unwrap_or_else(|_| fainted_copy(battle, 0)))
        .collect();
    battle.set_active(0, current);
    if battle.is_wild || field.trainer_party_len == 0 {
        battle.party_order[1].clear();
        battle.set_active(1, 0);
    } else {
        battle.party_order[1] = (0..field.trainer_party_len)
            .map(|i| match field.trainer_bench_index.iter().position(|&x| x == i) {
                Some(p) => field.trainer_bench[p].clone(),
                // The one in battle as it came in (Battle::came_in): the order never holds what the battle changed.
                None if i == field.trainer_active_index => battle.came_in[1].clone().unwrap_or_else(|| battle.mons[1].clone()),
                None => field.trainer_fainted.iter().find(|(x, _)| *x == i).map_or_else(|| fainted_copy(battle, 1), |(_, m)| m.clone()),
            })
            .collect();
        battle.set_active(1, field.trainer_active_index);
    }
    // Who shares the next foe's experience (Cmd_getexp): participants on the bench still standing, and standing team
    // members holding an EXP SHARE (D-275), as the team stands now.
    let bench = || party.iter().enumerate().filter(|(i, p)| *i != current && p.species != 0 && p.hp > 0);
    battle.benched_standing = bench().filter(|(i, _)| field.participants & (1 << i) != 0).count() as u32;
    // The EXP. SHARE row ON (D-297): the whole team shares, and the item does nothing (ES-2, ES-4).
    battle.team_share = rules_exp_share;
    battle.bench_exp_shares = if rules_exp_share { 0 } else {
        bench()
            .filter(|(_, p)| firered_native_prototype::engine_items::held_item(data, p.held_item).is_some_and(|h| h.effect == "HOLD_EFFECT_EXP_SHARE"))
            .count() as u32
    };
    battle.party_others[0] = party.iter().enumerate().filter(|(i, p)| *i != current && p.species != 0).map(|(_, p)| (p.hp, p.status)).collect();
    battle.party_others[1] = if battle.is_wild { Vec::new() } else { field.trainer_bench.iter().map(|m| (m.hp, m.status)).collect() };
}

/// A forced switch the engine made this turn (ROAR, WHIRLWIND; Battle::forced_switch). The player's side: the one that
/// left goes back to its party slot by the write-back a chosen switch uses (Mon::sync_to_pokemon: HP, status, PP, the
/// held item as it is now, experience and EVs; nothing FireRed resets on a switch), and the one dragged in is the one in
/// battle and a participant. The trainer's side: the one that left goes back on the bench in its party place, the one
/// dragged in leaves it (and is seen). Not called for the rival practice battle: it has both parties in order
/// (practice_rival), so ROAR and WHIRLWIND switch there inside the battle (the engine's switchindataupdate), and nothing
/// is written back (RB-3); its battle has no team chooser, and the next battle starts with no switch drawn.
pub(crate) fn forced_switch_back(field: &mut Field, battle: &mut firered_native_prototype::battle::Battle, state: &mut firered_native_prototype::core::State, data: &firered_native_prototype::core::Data) {
    if let Some(slot) = battle.forced_switch[0].take() {
        let old = field.wild_party_slot;
        if let (Some(out), Some(pmon)) = (battle.party_order[0].get(old), state.party.get_mut(old)) {
            out.sync_to_pokemon(pmon);
        }
        field.wild_party_slot = slot;
        field.participants |= 1 << slot;
    }
    if let Some(slot) = battle.forced_switch[1].take() {
        let old = field.trainer_active_index;
        if let Some(p) = field.trainer_bench_index.iter().position(|&x| x == slot) {
            field.trainer_bench.remove(p);
            field.trainer_bench_index.remove(p);
        }
        if let Some(out) = battle.party_order[1].get(old).cloned().filter(|m| m.hp != 0) {
            let at = field.trainer_bench_index.iter().position(|&x| x > old).unwrap_or(field.trainer_bench_index.len());
            field.trainer_bench.insert(at, out);
            field.trainer_bench_index.insert(at, old);
        }
        field.trainer_active_index = slot;
        let kind = data.ids.get(&format!("SPECIES_{}", battle.mons[1].species.to_ascii_uppercase())).copied();
        if let Some(kind) = kind {
            let _ = state.pokedex.set_seen(kind, battle.mons[1].personality);
        }
    }
}

/// E-1b HEAL BELL and AROMATHERAPY (Cmd_healpartystatus): the party slots the engine cured this turn
/// (Battle::party_healed, by party index) lose their status in the team, the player's and the trainer's bench; the one
/// in battle goes back with the battle's own state. Then the record is cleared.
/// FLAG_SYS_SPECIAL_WILD_BATTLE (include/constants/flags.h 1334: SYS_FLAGS + 0x7): set by a script around the battle of a static
/// Pokemon (the SNORLAX, the legendary birds) so the map's OnResume script removes it.
pub(crate) const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;

/// gBattleOutcome for a script's `GetBattleOutcome` (include/constants/battle.h 76-85): B_OUTCOME_WON 1, B_OUTCOME_LOST 2,
/// B_OUTCOME_RAN 4, B_OUTCOME_CAUGHT 7; 0 while no battle has ended.
/// A script's warp (`warp`, and the warp `setwarp` set up once its script is over: FireRed's WarpIntoMap): the map by FireRed's group and number, the
/// tile, and the map's entry scripts that follow as with any warp.
pub(crate) fn warp_by_script(field: &mut Field, simulation: &mut Simulation, session: &mut Session, number: [u8; 2], x: u16, y: u16) -> Result<(), String> {
    let target_map = field.actor_data.map_id(number)?.to_string();
    field.league_light = None;
    // The one move function (BL-2935): tile, facing, height and free movement together.
    simulation.place(&target_map, firered_native_prototype::Cell(x as i32, y as i32), Some(firered_native_prototype::Cell(0, -1)));
    simulation.went_through = true;
    {
        let Field {
            actors, actor_data, ..
        } = &mut *field;
        // A script's warp is a map load as any other, also onto the map it started on (LoadMapFromWarp).
        begin_map_load(session, &simulation.world, &target_map);
        actors.send_home(&mut simulation.world);
        actors.load(
            actor_data,
            &target_map,
            &session.state,
            session.actors.get(&target_map).map_or(&[], Vec::as_slice),
        )?;
    }
    field.actors.sync(&mut simulation.world, &session.state);
    // A screen held white goes on into the map: it lifts from white (fade.rs), not from black.
    let white = field.fade.white_now();
    field.stop();
    field.fade.hand_white_to_warp(white);
    // A warp a script makes enters the map as any warp does: its map scripts run (OnTransition
    // first), and then its people are made (FireRed's LoadMapFromWarp).
    field.entry = std::collections::VecDeque::from([3, 1, 4, 5]);
    field.blocked.clear();
    field.coord_cell = None;
    field.entering = true;
    simulation.game.script_locked = true;
    simulation.game.dialogue = None;
    Ok(())
}

pub(crate) fn battle_outcome(battle: &firered_native_prototype::battle::Battle) -> u16 {
    match battle.winner {
        Some(0) if battle.caught => 7,
        Some(0) => 1,
        Some(1) => 2,
        Some(2) => 4,
        _ => 0,
    }
}

pub(crate) fn party_heal_back(field: &mut Field, battle: &mut firered_native_prototype::battle::Battle, state: &mut firered_native_prototype::core::State) {
    let healed = std::mem::take(&mut battle.party_healed);
    for (i, p) in state.party.iter_mut().enumerate() {
        if healed[0] & (1 << i) != 0 && i != field.wild_party_slot {
            p.status = 0;
        }
    }
    for (m, i) in field.trainer_bench.iter_mut().zip(field.trainer_bench_index.iter()) {
        if healed[1] & (1 << i) != 0 {
            m.status = 0;
        }
    }
}

pub(crate) fn team_in_battle(field: &mut Field, battle: &mut super::super::battle_screen::Screen, session: &mut Session) {
    let screen = &mut *battle;
    let Session { data, state, .. } = &mut *session;
    forced_switch_back(field, &mut screen.battle, state, data);
    party_heal_back(field, &mut screen.battle, state);
    screen.party_slot = field.wild_party_slot;
    keep_parties(field, &mut screen.battle, &state.party, data, &screen.data, state.rules().exp_share());
    let current = field.wild_party_slot;
    if let Some((next, forced)) = screen.switch_to.take() {
        if let Some(incoming) = state
            .party
            .get(next)
            .and_then(|m| firered_native_prototype::battle::Mon::from_pokemon(&screen.data, data, m).ok())
        {
            // A switch by choice costs the turn, and the foe has decided its move by then: FireRed's opponent
            // chooses while the player does, against the Pokemon still in (a trainer's decision scripts read it).
            if !forced && !field.shift_pending {
                if let Err(e) = screen.battle.foe_decides(&screen.data) {
                    screen.error = e;
                }
            }
            // A switch by choice or SHIFT's runs switchoutabilities first (NATURAL CURE), a forced one does not.
            if !forced {
                screen.battle.switch_out_abilities(0);
            }
            if let Some(pmon) = state.party.get_mut(current) {
                screen.battle.mons[0].sync_to_pokemon(pmon);
            }
            let name = incoming.name.to_uppercase();
            if !forced {
                let out = screen.battle.mons[0].name.to_uppercase();
                screen.battle.say(format!("{out}, come back!"), Some("STRINGID_RETURNMON"));
                // Cmd_returnatktoball: it goes back into its ball after the line.
                let ball = screen.battle.mons[0].poke_ball;
                screen.battle.show(firered_native_prototype::show::ShowEvent::ReturnToBall { side: 0, ball });
            }
            // A switch by choice that costs the turn comes before this turn's countdown of isFirstTurn
            // (Battle::switch_in); a forced one or BATTLE STYLE SHIFT's is between turns.
            // WS-13: the line first, then the send-out (battle_scripts_1.s 2868-2870, 2879-2881).
            let line = format!("Go! {name}!");
            let sent = if !forced && !field.shift_pending {
                screen.battle.switch_in_saying(&screen.data, 0, incoming, line, "STRINGID_SWITCHINMON")
            } else {
                screen.battle.send_in_saying(&screen.data, 0, incoming, line, "STRINGID_SWITCHINMON")
            };
            if let Err(e) = sent {
                screen.error = e;
            }
            // The rest of the turn a faint ended (BL-3144), now the newcomer is in; nothing after a chosen switch.
            if let Err(e) = screen.battle.after_replacement(&screen.data) {
                screen.error = e;
            }
            field.wild_party_slot = next;
            screen.party_slot = next;
            field.participants |= 1 << next;
            // A switch by choice costs the turn: the foe moves, against the newcomer. Not from BATTLE STYLE
            // SHIFT's question: the foe's next Pokémon is not in yet.
            if !forced && !field.shift_pending {
                keep_parties(field, &mut screen.battle, &state.party, data, &screen.data, state.rules().exp_share());
                if let Err(e) = screen.battle.enemy_turn(&screen.data) {
                    screen.error = e;
                }
            }
        }
    }
    let current = field.wild_party_slot;
    // "Will X change POKéMON?" (BattleScript_FaintedMonTryChoose): waits for its answer; YES opens the party screen, which may be left
    // again (PARTY_SCREEN_OPTIONAL), NO goes on to the foe's next Pokémon (next_foe, once nothing is open).
    if let Some(ask) = screen.use_next.clone().filter(|u| u.shift) {
        let Some(yes) = ask.answer else { return };
        screen.use_next = None;
        if yes {
            screen.team = Some(super::super::battle_screen::TeamPick { forced: false, cursor: ask.first, note: None, baton: None, item: None });
        }
    }
    // "Use next POKéMON?" (BattleScript_HandleFaintedMon): waits for its answer; YES goes on to the party screen, NO tries to run
    // (Cmd_jumpifplayerran): away, the battle ends; not, "Can't escape!" and the party screen follows.
    if let Some(ask) = screen.use_next.clone() {
        let Some(yes) = ask.answer else { return };
        screen.use_next = None;
        let ran = !yes && screen.battle.run_after_faint() == firered_native_prototype::battle::RunResult::Escaped;
        if !ran {
            if ask.single {
                screen.switch_to = Some((ask.first, true));
                return send_now(field, screen, state, data);
            }
            screen.team = Some(super::super::battle_screen::TeamPick { forced: true, cursor: ask.first, note: None, baton: None, item: None });
        }
    }
    if screen.battle.winner == Some(1) {
        let healthy: Vec<usize> = state
            .party
            .iter()
            .enumerate()
            .filter(|(i, m)| {
                *i != current && m.hp > 0 && firered_native_prototype::battle::Mon::from_pokemon(&screen.data, data, m).is_ok()
            })
            .map(|(i, _)| i)
            .collect();
        // Nobody left (or only kinds the battle code cannot run yet): the whiteout follows, as before.
        if let Some(&first) = healthy.first() {
            // The fainted one goes back to the team as it is (HP 0, experience kept).
            if let Some(pmon) = state.party.get_mut(current) {
                screen.battle.mons[0].sync_to_pokemon(pmon);
            }
            // The faint ended the battle (winner 1): with someone left to send in, it goes on instead.
            let b = &mut screen.battle;
            b.winner = None;
            // A wild battle asks first, whether one or several are left (the question is FireRed's; a trainer's never is).
            if b.is_wild && !b.double && screen.integrated {
                b.say(super::super::battle_screen::USE_NEXT_LINE, Some("STRINGID_USENEXTPKMN"));
                screen.use_next = Some(super::super::battle_screen::UseNext { cursor: 0, answer: None, first, single: healthy.len() == 1, shift: false });
                return;
            }
            if healthy.len() == 1 {
                screen.switch_to = Some((first, true));
                // Sent in at once, below, in this same frame.
                return send_now(field, screen, state, data);
            }
            screen.team = Some(super::super::battle_screen::TeamPick { forced: true, cursor: first, note: None, baton: None, item: None });
        }
    }
    // The foe fainted: the one in battle is offered its level-up moves (BL-2967), then the benched
    // participants still standing get their share too, and theirs.
    let mut taught = false;
    if screen.battle.winner == Some(0) && !screen.battle.caught && !field.learned {
        field.learned = true;
        taught = learn_in_battle(screen, state, data, current);
    }
    if screen.battle.winner == Some(0) && !screen.battle.caught && !field.exp_credited && screen.battle.exp_share > 0 {
        field.exp_credited = true;
        let (share, share_exp, items) = (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items);
        let trainer = !screen.battle.is_wild;
        let team_share = state.rules().exp_share();
        let state_rules = state.rules();
        let runnable = super::super::battle_screen::runnable_moves(data, &screen.data, screen.modern);
        let mut shared = false;
        for slot in 0..state.party.len() {
            if slot == current || state.party[slot].hp == 0 {
                continue;
            }
            // Cmd_getexp case 2: a benched participant gets its share, a holder of an EXP SHARE (sent in or not) gets
            // gExpShareExp; LUCKY EGG and MACHO BRACE count for its own item (D-275, the engine's battles only). Under
            // the EXP. SHARE row ON (D-297 ES-2) every other one gets half, and the held EXP. SHARE does nothing.
            let sent_in = field.participants & (1 << slot) != 0;
            let held = if items { firered_native_prototype::engine_items::held_item(data, state.party[slot].held_item) } else { None };
            let held = held.filter(|h| !(team_share && h.effect == "HOLD_EFFECT_EXP_SHARE"));
            let holder = share_exp > 0 && held.as_ref().is_some_and(|h| h.effect == "HOLD_EFFECT_EXP_SHARE");
            let by_team = team_share && !sent_in;
            if !sent_in && !holder && !by_team {
                continue;
            }
            let gain = if by_team {
                firered_native_prototype::engine_items::team_share_gain(share, held.as_ref(), trainer, state.is_other_trainer(&state.party[slot]), state.party[slot].level)
            } else {
                firered_native_prototype::engine_items::exp_gained(share, share_exp, sent_in, held.as_ref(), trainer, state.is_other_trainer(&state.party[slot]))
            };
            if gain == 0 {
                continue;
            }
            let name = firered_native_prototype::battle::Mon::from_pokemon(&screen.data, data, &state.party[slot])
                .map_or_else(|_| super::super::battle_screen::party_name_of(data, &state.party[slot]), |m| m.name)
                .to_uppercase();
            let traded = state.is_other_trainer(&state.party[slot]);
            let m = &mut state.party[slot];
            m.experience += gain;
            // Effort values as for the one in battle (MonGainEVs for each Pokemon that gains experience).
            let foe = screen.battle.mons[1].species.clone();
            if let Some(kind) = screen.data.species.iter().find(|s| s.name.eq_ignore_ascii_case(&foe)) {
                if items {
                    let limit = firered_native_prototype::engine_items::ev_stat_limit(state_rules.split);
                    let evs = firered_native_prototype::engine_items::gain_evs(m.evs.map(u16::from), kind.ev_yield, held.as_ref(), m.pokerus, limit);
                    m.evs = evs.map(|e| e.min(255) as u8);
                } else {
                    for i in 0..6 {
                        m.evs[i] = m.evs[i].saturating_add((kind.ev_yield[i] * firered_native_prototype::pokerus::ev_multiplier(m.pokerus)).min(255) as u8);
                    }
                }
            }
            if by_team {
                // One line for the rest of the team (ES-2), before the first of them grows.
                if !shared {
                    // MODERN BATTLES' own (the EXP. SHARE row for the whole team).
                    screen.battle.say(TEAM_SHARE_LINE, Some(TEAM_SHARE_ID));
                    shared = true;
                }
            } else {
                screen.battle.say(firered_native_prototype::battle::gained_exp_line(&name, gain, traded), Some("STRINGID_PKMNGAINEDEXP"));
            }
            // Plain levelling (D-44): the level from experience, stats and HP with it; then its new
            // moves (BL-2967).
            let before = m.level;
            if m.recalculate(data).is_ok() {
                for level in before + 1..=m.level {
                    // BattleScript_LevelUp: the level-up fanfare, then the line.
                    screen.battle.show(firered_native_prototype::show::ShowEvent::Fanfare { song: "MUS_LEVEL_UP".into() });
                    screen.battle.say(firered_native_prototype::battle::grew_line(&name, u16::from(level)), Some("STRINGID_PKMNGREWTOLV"));
                    if let (Ok(was), Ok(now)) = (m.stats_at_level(data, level - 1), m.stats_at_level(data, level)) {
                        screen.battle.show(firered_native_prototype::show::ShowEvent::LevelUpStats { side: 0, before: was, after: now });
                    }
                }
                if m.level > before {
                    screen.evolve_after.push(slot);
                }
                match firered_native_prototype::learn::level_up(data, m, before, |id| runnable.contains(&id)) {
                    Ok(steps) => {
                        let lines = super::super::battle_screen::learn_lines(data, slot, &name, &steps, &mut screen.learn);
                        screen.battle.say_all(lines);
                        taught = true;
                    }
                    Err(e) => screen.error = e,
                }
            }
        }
    }
    if taught {
        ask_first(screen, data);
    }
    // Who shares the next foe's experience: participants on the bench still standing.
    screen.battle.benched_standing = (0..state.party.len())
        .filter(|&slot| slot != current && field.participants & (1 << slot) != 0 && state.party[slot].hp > 0)
        .count() as u32;
}
