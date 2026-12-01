//! Native UI adapter. World wild battles update only the native session state.
use super::{Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::battle::{Battle, Data};

#[derive(Resource)]
pub(super) struct Screen {
    pub active: bool,
    pub integrated: bool,
    pub battle: Battle,
    pub data: Data,
    pub error: String,
    /// The team chooser is open (BL-2861, D-42): by choice, or after a faint ("Who will you send in?").
    pub team: Option<TeamPick>,
    /// The team slot the player picked, and whether a faint forced the choice; the field does the swap.
    pub switch_to: Option<(usize, bool)>,
    /// The team slot of the Pokémon in battle (kept by the field).
    pub party_slot: usize,
    /// "Forget which move?" questions left at the end of a battle, asked one at a time (BL-2967).
    pub learn: std::collections::VecDeque<LearnAsk>,
    /// Team slots that gained a level in this battle: each is looked at for evolution once the battle has
    /// ended (evolution_screen, BL-3010).
    pub evolve_after: Vec<usize>,
    /// The world battle's opening lines before "Go! {mon}!" in FireRed's words (battle_director::opening_lines), set where
    /// the field starts it. Empty for the practice battle, which is not directed.
    pub opening: Vec<String>,
    /// E-2 (D-308 point 2): `data` holds Modern's numbers (the battle under the Modern rules), and the other set,
    /// made the first time it is needed, waits here for the next battle under the other rules.
    pub modern: bool,
    other: Option<Data>,
    /// The BAG's list is open (0.10.0 S-7): the items a battle can use.
    pub bag: Option<BagPick>,
    /// A PP item waits for the move it restores (FireRed's "Restore which move?").
    pub item_move: Option<ItemMove>,
    /// BL-3150: the battle as the turn began, while the player chooses who BATON PASS (or U-TURN) brings in: the turn was
    /// played on a copy up to Cmd_openpartyscreen, whose lines are on screen; the pick plays it again from here.
    baton_turn: Option<Battle>,
}

/// The open BAG in a battle: the highlighted item, and FireRed's answer to the last refused use.
#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct BagPick {
    pub cursor: usize,
    pub note: Option<String>,
}

/// A PP item and who it goes to, waiting for the move.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ItemMove {
    pub item: u16,
    pub slot: usize,
    pub cursor: usize,
}

/// How many items the BAG's buttons show at a time.
pub(super) const BAG_PAGE: usize = 6;

/// The items a battle's BAG offers, as (item, how many): what FireRed lets you use in a battle (the item's own
/// battleUseFunc: medicine, PP items and the stat boosters), from the ITEMS pocket, in the bag's order.
pub(super) fn battle_items(session: &super::persistence::Session) -> Vec<(u16, u16)> {
    let data = &session.data;
    super::bag_screen::items(session, 0)
        .into_iter()
        .filter(|(id, _)| matches!(firered_native_prototype::item_use::battle_use(data, *id), "BattleUseFunc_Medicine" | "BattleUseFunc_Ether" | "BattleUseFunc_StatBooster"))
        .collect()
}

/// A move a team member can learn only by forgetting one (team design C5, decision D-57).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LearnAsk {
    /// The team slot of the Pokémon learning, and its name as the battle text shows it.
    pub slot: usize,
    pub name: String,
    pub move_id: u16,
    /// 0-3: the move to forget; 4: "Do not learn".
    pub cursor: usize,
}

/// The core move ids the battles can run under the rules (`split`: MODERN BATTLES), a move outside this set owed
/// (D-57). E-1c (D-362 point 1): one gate, the engine's own claim (engine::claims: its whole script built, and
/// under the split a category), never a list by name; so a move opens for players the day its script is built.
/// Without the engine's data (a test that loads none) the battle data's own moves.
pub(super) fn runnable_moves(core: &firered_native_prototype::core::Data, battle: &Data, split: bool) -> std::collections::HashSet<u16> {
    let engine = firered_native_prototype::engine::active();
    core.ids
        .iter()
        .filter(|(k, _)| k.starts_with("MOVE_") && *k != "MOVE_NONE")
        .filter(|(k, _)| match engine {
            Some(all) => firered_native_prototype::engine::claims(all, k, split),
            None => battle.moves.contains_key(k.as_str()),
        })
        .map(|(_, &v)| v)
        .collect()
}

/// A move on the battle's move menu by its constant: an added move by its own name ("U-TURN", MA-W), any other
/// as the battle text writes it ("THUNDER WAVE").
pub(super) fn battle_move_label(id: &str) -> String {
    firered_native_prototype::added_moves::name(id).map_or_else(|| id.trim_start_matches("MOVE_").replace('_', " "), str::to_string)
}

/// FireRed's lines before the question.
pub(super) fn learn_intro(name: &str, move_name: &str) -> [(String, Option<&'static str>); 2] {
    [
        (format!("{name} is trying to learn {move_name}."), Some("STRINGID_TRYTOLEARNMOVE1")),
        (format!("But {name} can't learn more than four moves."), Some("STRINGID_TRYTOLEARNMOVE2")),
    ]
}

/// The lines for one Pokémon's level-up moves; questions go to `asks`, in order (BL-2967).
pub(super) fn learn_lines(
    core: &firered_native_prototype::core::Data,
    slot: usize,
    name: &str,
    steps: &[firered_native_prototype::learn::Step],
    asks: &mut std::collections::VecDeque<LearnAsk>,
) -> Vec<(String, Option<&'static str>)> {
    use firered_native_prototype::learn::{Step, move_label};
    let mut lines = Vec::new();
    for step in steps {
        match *step {
            Step::Learned { move_id, .. } => lines.push((format!("{name} learned {}!", move_label(core, move_id)), Some("STRINGID_PKMNLEARNEDMOVE"))),
            Step::Owed { move_id, first: true } => lines.push((
                format!("{name} can't learn {} in this version yet. It will be offered later.", move_label(core, move_id)),
                None, // battle-line-without-id: this game's own (a move not in the engine yet)
            )),
            Step::Owed { .. } => {}
            Step::Ask { move_id } => asks.push_back(LearnAsk { slot, name: name.to_string(), move_id, cursor: 0 }),
        }
    }
    lines
}

/// The open team chooser.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TeamPick {
    /// A faint: no way back, and no trap check.
    pub forced: bool,
    pub cursor: usize,
    /// FireRed's answer to the last refused pick ("X has no energy left to battle!").
    pub note: Option<String>,
    /// E-1b: the chooser opened by choosing BATON PASS (its move slot): the pick is who it passes to, then the move is
    /// played. FireRed opens its party screen during the move (Cmd_openpartyscreen); the choice is the same.
    pub baton: Option<usize>,
    /// The chooser opened by an item of the BAG ("Use on which POKéMON?"): the pick is who it goes to.
    pub item: Option<u16>,
}

/// A team member's name as the battle shows it: the nickname, or the kind ("PIDGEY").
pub(super) fn party_name(session: &super::persistence::Session, slot: usize) -> String {
    session.state.party.get(slot).map_or_else(String::new, |m| party_name_of(&session.data, m))
}

/// A Pokémon's name as the battle shows it: the nickname, or the kind ("PIDGEY").
pub(super) fn party_name_of(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    m.nickname.clone().unwrap_or_else(|| {
        data.ids
            .iter()
            .find(|(k, v)| **v == m.species && k.starts_with("SPECIES_"))
            .map_or_else(|| format!("#{}", m.species), |(k, _)| k.trim_start_matches("SPECIES_").replace('_', " "))
    })
}

/// The team slots the player can switch to now: healthy and not the one in battle.
pub(super) fn switch_targets(screen: &Screen, session: &super::persistence::Session) -> Vec<usize> {
    session
        .state
        .party
        .iter()
        .enumerate()
        .filter(|(i, m)| *i != screen.party_slot && m.hp > 0)
        .map(|(i, _)| i)
        .collect()
}
impl Screen {
    /// The rival practice battle ("Rival battle", B / Y; BL-3113, D-296 RB-1 to RB-3): opened from the save, a practice
    /// one (not integrated: nothing gained or lost, RESTART and RETURN). With no team Pokémon able to battle it does not
    /// open and the line to show comes back.
    pub fn practice(session: &super::persistence::Session) -> Result<Self, String> {
        let mut screen = Self::new(false);
        screen.follow_rules(session.state.rules().split);
        screen.battle = super::field_screen::practice_rival(&screen.data, &session.data, &session.state)?;
        screen.active = true;
        Ok(screen)
    }
    pub fn new(active: bool) -> Self {
        let data = Data::source();
        let battle = Battle::none(&data);
        Self {
            active,
            integrated: false,
            battle,
            data,
            error: String::new(),
            baton_turn: None,
            team: None,
            switch_to: None,
            party_slot: 0,
            learn: Default::default(),
            evolve_after: Vec::new(),
            opening: Vec::new(),
            modern: false,
            other: None,
            bag: None,
            item_move: None,
        }
    }
    /// Where a battle starts, before its Pokémon are made (E-2, D-308 point 2): the battle's data and the engine's
    /// follow the save's rules, Modern's (`modern`: its MODERN BATTLES row) or FireRed's; the battle made from them
    /// then takes `self.modern` (Battle::set_modern_rules). Modern's numbers come from FireRed's data the first time; if
    /// they cannot be made (the screen's or the engine's), the battle screen says so and the battle is FireRed's, rules
    /// and numbers alike (E-2b: never a silent fallback).
    pub fn follow_rules(&mut self, modern: bool) {
        if self.modern != modern {
            let other = match self.other.take() {
                Some(d) => Ok(d),
                None if modern => self.data.with_modern_numbers(),
                None => Ok(Data::source()),
            };
            match other {
                Ok(d) => {
                    self.other = Some(std::mem::replace(&mut self.data, d));
                    self.modern = modern;
                }
                Err(e) => self.error = format!("Modern's numbers could not be made ({e}): this battle is FireRed's."),
            }
        }
        // E-2b (D-360): never a silent fallback. The engine's Modern numbers too, or the battle is FireRed's whole, said.
        if self.modern {
            if let Some(e) = firered_native_prototype::engine::modern_error() {
                self.error = format!("Modern's numbers could not be made ({e}): this battle is FireRed's.");
                if let Some(d) = self.other.take() {
                    self.other = Some(std::mem::replace(&mut self.data, d));
                    self.modern = false;
                }
            }
        }
        // The rules go with the numbers the battle has: never Modern's rules on FireRed's numbers (D-308 point 2).
        firered_native_prototype::engine::set_modern(self.modern);
    }
    /// The answer to "Forget which move?": 0-3 forgets that move, 4 is "Do not learn". FireRed's lines
    /// follow, then the next question's lines, if any (BL-2967).
    fn answer_learn(&mut self, choice: usize, session: &mut super::persistence::Session) {
        let Some(ask) = self.learn.pop_front() else { return };
        let super::persistence::Session { data, state, .. } = &mut *session;
        let Some(mon) = state.party.get_mut(ask.slot) else { return };
        let new = firered_native_prototype::learn::move_label(data, ask.move_id);
        let name = &ask.name;
        let forget = (choice < 4 && mon.moves[choice] != 0).then_some(choice);
        match firered_native_prototype::learn::answer(data, mon, ask.move_id, forget) {
            Ok(Some(old)) => {
                let old = firered_native_prototype::learn::move_label(data, old);
                self.battle.say_all([
                    ("1, 2, and... ... ... Poof!".to_string(), Some("STRINGID_123POOF")),
                    (format!("{name} forgot {old}."), Some("STRINGID_PKMNFORGOTMOVE")),
                    ("And...".to_string(), Some("STRINGID_ANDELLIPSIS")),
                    (format!("{name} learned {new}!"), Some("STRINGID_PKMNLEARNEDMOVE")),
                ]);
            }
            Ok(None) => self.battle.say(format!("{name} did not learn {new}."), Some("STRINGID_DIDNOTLEARNMOVE")),
            Err(e) => self.error = e,
        }
        // The one in battle keeps its battle copy's moves in step (the field copies PP back at the end).
        if ask.slot == self.party_slot {
            if let Ok(fresh) = firered_native_prototype::battle::Mon::from_pokemon(&self.data, data, mon) {
                self.battle.mons[0].moves = fresh.moves;
                self.battle.mons[0].pp = fresh.pp;
                // VARIOUS_UPDATE_CHOICE_MOVE_ON_LVL_UP: a CHOICE BAND's hold ends with the move it held to.
                self.battle.update_choice_after_learning(0);
            }
        }
        if let Some(next) = self.learn.front() {
            let next_move = firered_native_prototype::learn::move_label(data, next.move_id);
            self.battle.say_all(learn_intro(&next.name, &next_move));
        }
    }
    /// A BAG item chosen in a battle (HandleAction_UseItem's menu side, item_use.c): the ones for a Pokemon open the team
    /// chooser, the stat boosters act on the one in battle at once.
    fn choose_item(&mut self, item: u16, session: &mut super::persistence::Session) {
        use firered_native_prototype::item_use as iu;
        match iu::battle_use(&session.data, item) {
            "BattleUseFunc_Medicine" | "BattleUseFunc_Ether" => {
                self.team = Some(TeamPick { forced: false, cursor: self.party_slot, note: None, baton: None, item: Some(item) });
            }
            "BattleUseFunc_StatBooster" => self.use_item_now(item, self.party_slot, 0, session),
            _ => {
                if let Some(b) = self.bag.as_mut() {
                    b.note = Some(super::bag_screen::NOT_YET.into());
                }
            }
        }
    }
    /// A Pokemon picked for the item: a PP item asks which move first (party_menu.c ItemUseCB_TryRestorePP).
    fn pick_for_item(&mut self, slot: usize, session: &mut super::persistence::Session) {
        use firered_native_prototype::item_use as iu;
        let Some(item) = self.team.as_ref().and_then(|t| t.item) else { return };
        if session.state.party.get(slot).is_none_or(|m| m.species == 0) {
            return;
        }
        self.team = None;
        if iu::row(&session.data, item).is_some_and(iu::asks_move) {
            self.item_move = Some(ItemMove { item, slot, cursor: 0 });
        } else {
            self.use_item_now(item, slot, 0, session);
        }
    }
    /// The item is used (ItemUseCB_MedicineStep, BattleUseFunc_StatBooster): it does nothing, and says so, with the turn
    /// kept; or its effect is worked out on the party's Pokemon and on the one in battle, it is used up, and the use takes the
    /// turn through the engine (Battle::use_item: HandleAction_UseItem, BattleScript_PlayerUseItem), then the foe's.
    fn use_item_now(&mut self, item: u16, slot: usize, mv: usize, session: &mut super::persistence::Session) {
        use firered_native_prototype::item_use as iu;
        let super::persistence::Session { data, state, .. } = session;
        let Some(row) = iu::row(data, item) else { return };
        let kind = iu::kind(row);
        if state.party.get(slot).is_none() {
            return;
        }
        let active = slot == self.party_slot;
        // The party's data and the battle's: the one in battle is written to its party slot first (FireRed keeps them
        // in step all the time), and what the item changes is changed in both.
        if active {
            self.battle.mons[0].sync_to_pokemon(&mut state.party[slot]);
        }
        let name = party_name_of(data, &state.party[slot]);
        let mut battler = active.then(|| iu::Battler::of(&self.battle.mons[0], self.battle.mist_turns[0], self.battle.split));
        let shedinja = data.ids.get("SPECIES_SHEDINJA") == Some(&state.party[slot].species);
        let wont = (kind == iu::Kind::HpEv && shedinja) || iu::would_do_nothing(data, item, &state.party[slot], mv, battler.as_ref());
        // X items and GUARD SPEC act on the battler: with none (a Pokemon on the bench) they do nothing.
        if wont {
            if let Some(b) = self.bag.as_mut() {
                b.note = Some(iu::wont_have_effect(data));
            }
            self.team = None;
            return;
        }
        let hp_before = state.party[slot].hp;
        let hp_full = hp_before == state.party[slot].stats[0];
        let out = iu::apply(data, item, &mut state.party[slot], mv, battler.as_mut());
        if let Some(b) = battler {
            b.write_to(&mut self.battle.mons[0]);
            self.battle.mist_turns[0] = b.mist_turns;
        }
        if !iu::is_flute(data, item) {
            state.bag.remove(data, item, 1);
        }
        let mon = &state.party[slot];
        let lines: Vec<String> = if kind == iu::Kind::XItem {
            iu::stat_booster_lines(data, item, &name, if self.battle.split { 2 } else { 1 })
        } else if iu::heals_hp(row) && !hp_full && mon.hp != out.hp_before {
            vec![iu::hp_line(data, &name, mon.hp - hp_before)]
        } else {
            let who = if matches!(kind, iu::Kind::HealPp | iu::Kind::PpUp | iu::Kind::PpMax) { super::pokemon_screen::move_name(data, mon.moves[mv]) } else { name.clone() };
            vec![iu::medicine_line(data, kind, &who)]
        };
        self.bag = None;
        self.team = None;
        self.item_move = None;
        self.error.clear();
        self.battle.log.extend(lines);
        if let Err(e) = self.battle.use_item(&self.data) {
            self.error = e;
            return;
        }
        if let Err(e) = self.battle.enemy_turn(&self.data) {
            self.error = e;
        }
    }
    /// A pick in the open chooser: FireRed's refusals, else the switch is asked of the field.
    fn pick(&mut self, slot: usize, session: &super::persistence::Session) {
        let Some(team) = self.team.as_mut() else { return };
        let Some(m) = session.state.party.get(slot) else { return };
        team.cursor = slot;
        let name = party_name(session, slot);
        team.note = if m.hp == 0 {
            Some(format!("{name} has no energy left to battle!"))
        } else if slot == self.party_slot {
            Some(format!("{name} is already in battle!"))
        } else if firered_native_prototype::battle::Mon::from_pokemon(&self.data, &session.data, m).is_err() {
            Some(format!("{name} can't battle yet."))
        } else if !team.forced && team.baton.is_none() {
            // BATON PASS passes whatever traps the user (SWITCH_IGNORE_ESCAPE_PREVENTION): no trap check for it.
            self.battle.switch_blocked()
        } else {
            None
        };
        if team.note.is_none() {
            if let Some(move_slot) = team.baton {
                self.team = None;
                // BL-3150: the turn again from its start (its rolls are the battle's own, so up to the chooser it is the
                // same), the pick now known.
                if let Some(start) = self.baton_turn.take() {
                    self.battle = start;
                }
                self.battle.baton_target[0] = Some(slot);
                if let Err(e) = self.battle.play(&self.data, move_slot) {
                    self.error = e;
                }
                return;
            }
            self.switch_to = Some((slot, team.forced));
            self.team = None;
        }
    }
    fn act(&mut self, action: Action, session: &mut super::persistence::Session) {
        self.error.clear();
        match action {
            // The "Pokémon" button: the chooser, when there is someone to switch to (D-42).
            // Wild battles only for now: trainer battles (story scripts on) don't use the team yet.
            Action::Team => {
                if self.integrated && self.battle.is_wild && self.battle.winner.is_none() && self.team.is_none() {
                    if let Some(&first) = switch_targets(self, session).first() {
                        self.team = Some(TeamPick { forced: false, cursor: first, note: None, baton: None, item: None });
                    }
                }
            }
            Action::Bag => {
                if self.integrated && self.battle.winner.is_none() && self.team.is_none() {
                    self.bag = Some(BagPick::default());
                }
            }
            Action::BagBack => self.bag = None,
            Action::BagItem(i) => {
                let Some(pick) = self.bag.clone() else { return };
                let list = battle_items(session);
                let at = pick.cursor.min(list.len().saturating_sub(1)) / BAG_PAGE * BAG_PAGE + i;
                if let Some(&(item, _)) = list.get(at) {
                    self.choose_item(item, session);
                }
            }
            Action::Slot(slot) if self.team.as_ref().is_some_and(|t| t.item.is_some()) => self.pick_for_item(slot, session),
            Action::Slot(slot) => self.pick(slot, session),
            Action::Forget(choice) if self.item_move.is_some() => {
                let Some(m) = self.item_move.take() else { return };
                // The fifth button is CANCEL: back to the BAG, nothing used.
                if choice < 4 {
                    self.use_item_now(m.item, m.slot, choice, session);
                }
            }
            Action::Forget(choice) => self.answer_learn(choice, session),
            Action::Move(slot) => {
                // BL-3150 BATON PASS: who it passes to is chosen in the middle of the move, as FireRed's openpartyscreen asks
                // (after "used BATON PASS!", only when the move gets there): in a world battle the turn is played on a copy
                // that stops there (Battle::ask_mid_move), its lines are shown and the chooser opens; the pick plays the
                // turn again from its start (pick). A turn that never gets there is the turn. The practice battle, with no
                // chooser, passes to the first one able. D-374 (MM-5): a move after which the user leaves (U-TURN) asks
                // the same way.
                let leaves = self.battle.mons[0].moves.get(slot).is_some_and(|m| {
                    m == "MOVE_BATON_PASS" || firered_native_prototype::engine::active().and_then(|d| d.moves.get(m)).is_some_and(|mv| mv.self_switch)
                });
                if leaves && self.battle.winner.is_none() {
                    let first = switch_targets(self, session).first().copied();
                    if self.integrated {
                        if let Some(first) = first.filter(|_| self.team.is_none()) {
                            let start = self.battle.clone();
                            self.battle.ask_mid_move = true;
                            let played = self.battle.play(&self.data, slot);
                            self.battle.ask_mid_move = false;
                            if self.battle.awaiting_pick {
                                self.battle.awaiting_pick = false;
                                self.baton_turn = Some(start);
                                // FireRed's PARTY_ACTION_SEND_OUT: no backing out.
                                self.team = Some(TeamPick { forced: true, cursor: first, note: None, baton: Some(slot), item: None });
                            } else if let Err(e) = played {
                                self.error = e;
                            }
                            return;
                        }
                    } else {
                        self.battle.baton_target[0] = first;
                    }
                }
                if let Err(e) = self.battle.play(&self.data, slot) {
                    self.error = e;
                }
            }
            Action::Reset => {
                if self.integrated {
                    self.error = "A world battle cannot be restarted.".into();
                } else {
                    // RESTART: the same pairing again, from the save as it stands (unchanged by the practice battle).
                    self.follow_rules(session.state.rules().split);
                    match super::field_screen::practice_rival(&self.data, &session.data, &session.state) {
                        Ok(battle) => self.battle = battle,
                        Err(e) => self.error = e,
                    }
                }
            }
            Action::Close => {
                if self.integrated && self.battle.winner.is_none() {
                    self.error = "Finish this world battle before returning.".into();
                } else {
                    self.active = false;
                }
            }
            Action::Run => {
                if !self.battle.is_wild {
                    // FireRed's lines (battle_message.c 332, 513): OAK's in the first battle (STRINGID_DONTLEAVEBIRCH).
                    self.error = if self.battle.first_battle {
                        "OAK: No! There's no running away from a TRAINER POKéMON battle!"
                    } else {
                        "No! There's no running from a TRAINER battle!"
                    }
                    .into();
                } else if self.battle.winner.is_some() {
                    self.active = false;
                } else {
                    // A forbidden RUN (the new engine's) costs no turn: the player chooses again.
                    if self.battle.run() == firered_native_prototype::battle::RunResult::Failed {
                        if let Err(e) = self.battle.enemy_turn(&self.data) {
                            self.error = e;
                        }
                    }
                }
            }
            Action::Catch => {
                if !self.battle.is_wild {
                    self.error = "The trainer blocked the BALL!".into();
                } else if self.battle.winner.is_some() {
                    self.error = "The battle has already ended!".into();
                } else if session.state.player_and_storage_full() {
                    self.error = "The Pokémon Boxes are full!".into();
                } else {
                    let ball = session.data.ids["ITEM_POKE_BALL"];
                    if !session.state.bag.remove(&session.data, ball, 1) {
                        self.error = "No POKE BALLS are available.".into();
                    } else {
                        match self.battle.catch(ball) {
                            Ok(false) => {
                                if let Err(e) = self.battle.enemy_turn(&self.data) {
                                    self.error = e;
                                }
                            }
                            Ok(true) => {}
                            Err(e) => {
                                // Unsupported ball logic must not consume the item.
                                let super::persistence::Session { data, state, .. } = &mut *session;
                                let firered_native_prototype::core::State { bag, events, .. } =
                                    state;
                                let _ = bag.add(data, events, ball, 1);
                                self.error = e;
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn sprite_path(name: &str, is_foe: bool) -> String {
    let lower = name.to_lowercase();
    if is_foe {
        if lower == "squirtle" {
            "battle/squirtle.png".into()
        } else {
            format!("battle/{lower}_front.png")
        }
    } else {
        if lower == "squirtle" {
            "battle/squirtle_back.png".into()
        } else {
            format!("battle/{lower}.png")
        }
    }
}
#[derive(Component)]
pub(super) struct Header;
#[derive(Component)]
pub(super) struct Subtitle;
#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) struct Status;
#[derive(Component)]
pub(super) struct Log;
/// The box around the battle text: it carries the fill and the padding (0.6.1).
#[derive(Component)]
pub(super) struct LogBox;
#[derive(Component)]
pub(super) struct MonLabel(usize);
#[derive(Component)]
pub(super) struct HpBar(usize);
#[derive(Component)]
pub(super) struct MonImage(usize);
#[derive(Component)]
pub(super) struct ButtonLabel(Action);
/// The key or controller button a battle button answers to, drawn as a glyph at its start (0.6.1): round
/// for one letter, a pill for a longer name. Not drawn when the button has no key of its own.
#[derive(Component)]
pub(super) struct KeyCap(Action);
#[derive(Component)]
pub(super) struct KeyText(Action);
/// What a battle button says, key and words together ("A  TACKLE  PP 35"): what the controller smoke reads.
#[derive(Component, Default)]
pub(super) struct ButtonSpoken(pub String);
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Move(usize),
    Catch,
    Run,
    Reset,
    Close,
    /// "Pokémon": open the team chooser (D-42).
    Team,
    /// A slot in the team chooser.
    Slot(usize),
    /// "Forget which move?": 0-3 a move, 4 "Do not learn" (BL-2967).
    Forget(usize),
    /// The BAG (0.10.0 S-7): its button, a row of its list (one page of BAG_PAGE), and BACK.
    Bag,
    BagItem(usize),
    BagBack,
}
/// What the battle's buttons say besides a move's or a Pokémon's name: in capitals, as FireRed writes its
/// own choices (owner: "Do what pkmn actual uses", D-185; FireRed's own lower-case e with an accent kept).
const CHOICES: [&str; 6] = ["POKéMON", "POKé BALL", "RUN", "RESTART", "RETURN", "DO NOT LEARN"];
/// The four moves and "Do not learn", shown instead of the actions while a move waits (BL-2967).
#[derive(Component)]
pub(super) struct LearnRow;
/// The row of team slots shown instead of the actions while the chooser is open.
#[derive(Component)]
pub(super) struct SlotRow;
/// The BAG's list, shown instead of the actions while it is open.
#[derive(Component)]
pub(super) struct BagRow;
/// The row of battle actions.
#[derive(Component)]
pub(super) struct ActionRow;

/// A battle button: its key as a glyph, then its words.
fn battle_button(row: &mut ChildSpawnerCommands, action: Action, label: &str) {
    use super::ui_tokens as t;
    row.spawn((
        Button,
        action,
        Node { height: px(t::BATTLE_BUTTON_HEIGHT), padding: UiRect::axes(px(14), px(12)), column_gap: px(10), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(t::BATTLE_BUTTON),
        BorderRadius::all(px(t::BATTLE_BUTTON_RADIUS)),
    ))
    .with_children(|button| {
        button
            .spawn((
                KeyCap(action),
                Node { min_width: px(t::GLYPH), height: px(t::GLYPH), align_items: AlignItems::Center, justify_content: JustifyContent::Center, display: Display::None, ..default() },
                BackgroundColor(t::ON_ACCENT),
                BorderRadius::all(px(t::GLYPH / 2.)),
            ))
            .with_child((KeyText(action), Text::new(""), TextFont { font_size: 14., ..default() }, TextColor(t::INK)));
        button.spawn((ButtonLabel(action), ButtonSpoken::default(), Text::new(label), TextFont { font_size: 18., ..default() }, TextColor(t::BATTLE_INK)));
    });
}
pub(super) fn setup(mut c: Commands, server: Res<AssetServer>) {
    c.spawn((Panel,GlobalZIndex(200),Node {
        position_type:PositionType::Absolute,width:percent(100),height:percent(100),
        flex_direction:FlexDirection::Column,padding:UiRect::all(px(28)),row_gap:px(12),
        display:Display::None,..default()
    },BackgroundColor(super::ui_tokens::BATTLE_GROUND)))
    .with_children(|panel| {
        panel.spawn((Header,Text::new("FIRST RIVAL BATTLE"),TextFont{font_size:28.,..default()},TextColor(super::ui_tokens::BATTLE_INK)));
        panel.spawn((Subtitle,Text::new("Original FireRed trainer AI and four opening moves. Fixed test starter and random seed."),TextFont{font_size:17.,..default()},TextColor(super::ui_tokens::BATTLE_INK_SOFT)));
        panel.spawn(Node{width:percent(100),height:px(255),column_gap:px(24),..default()}).with_children(|row| {
            for (index,name) in [(0,"charmander"),(1,"squirtle")] {
                row.spawn((Node{width:percent(50),padding:UiRect::all(px(16)),column_gap:px(16),align_items:AlignItems::Center,..default()},BackgroundColor(super::ui_tokens::BATTLE_CARD_FILL),BorderRadius::all(px(super::ui_tokens::BATTLE_CARD_RADIUS)))).with_children(|card| {
                    card.spawn((MonImage(index),ImageNode::new(server.load(format!("battle/{name}.png"))),Node{width:px(192),height:px(192),..default()}));
                    card.spawn(Node{flex_direction:FlexDirection::Column,flex_grow:1.,row_gap:px(12),..default()}).with_children(|info| {
                        info.spawn((MonLabel(index),Text::new(""),TextFont{font_size:22.,..default()},TextColor(super::ui_tokens::BATTLE_CARD_INK)));
                        info.spawn((Node{width:percent(100),height:px(12),..default()},BackgroundColor(super::ui_tokens::BATTLE_CARD_TRACK),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS)))).with_children(|track| {
                            track.spawn((HpBar(index),Node{width:percent(100),height:percent(100),..default()},BackgroundColor(super::ui_tokens::HP_OK),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS))));
                        });
                        // WS-7: your own Pokemon's experience bar (the fill is HpBar(2), drawn with the HP bars).
                        if index == 0 {
                            info.spawn((Node{width:percent(100),height:px(super::ui_tokens::EXP_BAR_H),..default()},BackgroundColor(super::ui_tokens::BATTLE_CARD_TRACK),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS)))).with_children(|track| {
                                track.spawn((HpBar(2),Node{width:percent(0),height:percent(100),..default()},BackgroundColor(super::ui_tokens::SKY),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS))));
                            });
                        }
                    });
                });
            }
        });
        panel.spawn((Status,Text::new(""),TextFont{font_size:17.,..default()},TextColor(super::ui_tokens::BATTLE_INK_SOFT)));
        panel.spawn((LogBox,Node{flex_grow:1.,..default()},BackgroundColor(Color::NONE),BorderRadius::all(px(super::ui_tokens::BATTLE_BOX_RADIUS)))).with_children(|b| {
            b.spawn((Log,Text::new(""),TextFont{font_size:21.,..default()},TextColor(super::ui_tokens::BATTLE_INK_LOG)));
        });
        panel.spawn((ActionRow,Node{column_gap:px(10),height:px(super::ui_tokens::BATTLE_BUTTON_HEIGHT),flex_wrap:FlexWrap::Wrap,row_gap:px(8),..default()})).with_children(|row| {
            for (action,label) in [
                (Action::Move(0),"1 Move 1"),
                (Action::Move(1),"2 Move 2"),
                (Action::Move(2),"3 Move 3"),
                (Action::Move(3),"4 Move 4"),
                (Action::Catch,"C POKé BALL"),
                (Action::Run,"5 RUN"),
                (Action::Team,"6 POKéMON"),
                (Action::Bag,"7 BAG"),
                (Action::Reset,"R RESTART"),
                (Action::Close,"Esc RETURN"),
            ] {
                battle_button(row, action, label);
            }
        });
        // The team chooser (D-42): one button per slot, in two rows of three.
        panel.spawn((SlotRow,Node{column_gap:px(10),flex_wrap:FlexWrap::Wrap,row_gap:px(8),display:Display::None,..default()})).with_children(|row| {
            for slot in 0..6 {
                let action = Action::Slot(slot);
                battle_button(row, action, "");
            }
        });
        // The BAG (0.10.0 S-7): one page of its list, then BACK.
        panel.spawn((BagRow,Node{column_gap:px(10),flex_wrap:FlexWrap::Wrap,row_gap:px(8),display:Display::None,..default()})).with_children(|row| {
            for i in 0..BAG_PAGE {
                battle_button(row, Action::BagItem(i), "");
            }
            battle_button(row, Action::BagBack, "");
        });
        // "Forget which move?" (BL-2967): the four moves, then "Do not learn".
        panel.spawn((LearnRow,Node{column_gap:px(10),flex_wrap:FlexWrap::Wrap,row_gap:px(8),display:Display::None,..default()})).with_children(|row| {
            for choice in 0..5 {
                let action = Action::Forget(choice);
                battle_button(row, action, "");
            }
        });
    });
}

pub(super) fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    p: Res<Preferences>,
    director: Res<super::battle_director::Director>,
    mut session: ResMut<super::persistence::Session>,
    mut interactions: Query<
        (&Interaction, &Action, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>),
    >,
) {
    if !screen.active || p.menu {
        return;
    }
    // A world battle takes a choice only while its buttons are up (W2: nothing before the opening
    // lines are over, nothing while a turn's lines play).
    if screen.integrated && !director.choosing() {
        return;
    }
    // "Forget which move?" has the keys while a move waits (BL-2967): 1-4 forget that move, 5 does not
    // learn; or arrows and Space (D-pad and A). Shift or Esc (B) moves the cursor to "Do not learn". A
    // controller's direct buttons (X, Y, LB, RB) highlight a move, and the same button again forgets it.
    if !screen.learn.is_empty() {
        const DIGITS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        let jumped = super::gamepad::FORGET_JUMP.iter().position(|k| keys.just_pressed(*k));
        if let (Some(ask), Some(to)) = (screen.learn.front_mut(), jumped) {
            let (cursor, forget) = forget_jump(ask.cursor, to);
            ask.cursor = cursor;
            if forget {
                chosen = Some(to);
            }
        }
        if let Some(ask) = screen.learn.front_mut() {
            if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowLeft) {
                ask.cursor = (ask.cursor + 4) % 5;
            } else if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowRight) {
                ask.cursor = (ask.cursor + 1) % 5;
            }
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
                ask.cursor = 4;
            }
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                chosen = Some(ask.cursor);
            }
        }
        if let Some(choice) = chosen {
            screen.act(Action::Forget(choice), &mut session);
        }
    } else if let Some(pick) = screen.item_move.clone() {
        // A PP item's move (0.10.0 S-7): 1-4 choose it, 5 or Shift cancels; or arrows and Space.
        const DIGITS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        if let Some(m) = screen.item_move.as_mut() {
            if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowLeft) {
                m.cursor = (m.cursor + 4) % 5;
            } else if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowRight) {
                m.cursor = (m.cursor + 1) % 5;
            }
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
                chosen = Some(4);
            }
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                chosen = Some(m.cursor);
            }
        }
        let _ = pick;
        if let Some(choice) = chosen {
            screen.act(Action::Forget(choice), &mut session);
        }
    } else if let Some(team) = screen.team.clone() {
        let len = session.state.party.len().max(1);
        const DIGITS: [KeyCode; 6] =
            [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        let step = if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowLeft) {
            len - 1
        } else if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowRight) {
            1
        } else {
            0
        };
        if step > 0 {
            if let Some(t) = screen.team.as_mut() {
                t.cursor = (t.cursor + step) % len;
                t.note = None;
            }
        }
        if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
            chosen = screen.team.as_ref().map(|t| t.cursor);
        }
        if !team.forced && (keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft)) {
            screen.team = None;
            return;
        }
        if let Some(slot) = chosen {
            screen.act(Action::Slot(slot), &mut session);
        }
    } else if screen.bag.is_some() {
        // The BAG's list (0.10.0 S-7): 1-6 use the item on that row of the page, arrows move through the whole list,
        // Space uses the highlighted one, Shift or Esc goes back.
        const DIGITS: [KeyCode; BAG_PAGE] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
        let len = battle_items(&session).len();
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        if let Some(b) = screen.bag.as_mut() {
            b.cursor = b.cursor.min(len.saturating_sub(1));
            let before = b.cursor;
            if len > 0 && (keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowLeft)) {
                b.cursor = (b.cursor + len - 1) % len;
            } else if len > 0 && (keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowRight)) {
                b.cursor = (b.cursor + 1) % len;
            }
            if b.cursor != before {
                b.note = None;
            }
            if (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter)) && len > 0 {
                chosen = Some(b.cursor % BAG_PAGE);
            }
        }
        if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
            screen.act(Action::BagBack, &mut session);
        } else if let Some(i) = chosen {
            screen.act(Action::BagItem(i), &mut session);
        }
    } else {
        let action = if keys.just_pressed(KeyCode::Digit6) {
            Some(Action::Team)
        } else if keys.just_pressed(KeyCode::Digit7) {
            Some(Action::Bag)
        } else {
            battle_key(&keys, &screen)
        };
        if let Some(a) = action {
            screen.act(a, &mut session);
        }
    }
    for (interaction, action, mut color) in &mut interactions {
        color.0 = match interaction {
            Interaction::Hovered => super::ui_tokens::BATTLE_BUTTON_PICKED,
            _ => super::ui_tokens::BATTLE_BUTTON,
        };
        if *interaction == Interaction::Pressed {
            screen.act(*action, &mut session);
        }
    }
}

/// A direct button on "Forget which move?" (CB-4): the first press moves the highlight to that move; the
/// same button again, with the highlight already there, forgets it. Returns the highlight and whether to
/// forget now.
pub(super) fn forget_jump(cursor: usize, to: usize) -> (usize, bool) {
    (to, cursor == to)
}

/// The action a key asks for outside the team chooser.
fn battle_key(keys: &ButtonInput<KeyCode>, screen: &Screen) -> Option<Action> {
    if keys.just_pressed(KeyCode::Digit1) {
        Some(Action::Move(0))
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(Action::Move(1))
    } else if keys.just_pressed(KeyCode::Digit3) {
        if screen
            .battle
            .mons
            .first()
            .map_or(false, |m| m.moves.len() > 2)
        {
            Some(Action::Move(2))
        } else {
            Some(Action::Run)
        }
    } else if keys.just_pressed(KeyCode::Digit4) {
        Some(Action::Move(3))
    } else if keys.just_pressed(KeyCode::Digit5) {
        Some(Action::Run)
    } else if keys.just_pressed(KeyCode::KeyC) {
        Some(Action::Catch)
    } else if keys.just_pressed(KeyCode::KeyR) {
        Some(Action::Reset)
    } else if keys.just_pressed(KeyCode::Escape) {
        Some(Action::Close)
    } else {
        None
    }
}
/// Whether this battle has the thing a button stands for: a move in that slot, a ball and running only
/// against a wild Pokémon, the team in a world battle, and Restart and Return only in the rival's own
/// battle. A button without it is not drawn at all (0.6.1: no "-" pills).
pub(super) fn button_exists(action: Action, own_moves: usize, is_wild: bool, integrated: bool, party: usize) -> bool {
    match action {
        Action::Move(slot) => slot < own_moves,
        Action::Catch | Action::Run => is_wild,
        Action::Team => integrated,
        Action::Reset | Action::Close => !integrated,
        // The chooser has a button for each Pokémon in the team, and no empty ones.
        Action::Slot(slot) => slot < party,
        Action::Forget(_) => true,
        Action::Bag | Action::BagItem(_) | Action::BagBack => integrated,
    }
}
pub(super) fn draw(
    screen: Res<Screen>,
    p: Res<Preferences>,
    pad: Res<super::gamepad::Pad>,
    mut shown: Local<Option<(bool, super::gamepad::Style)>>,
    mut panels: Query<&mut Node, (With<Panel>, Without<Button>)>,
    mut labels: Query<(&MonLabel, &mut Text)>,
    mut bars: Query<(&HpBar, &mut Node, &mut BackgroundColor), (Without<Panel>, Without<Button>)>,
    mut log: Query<
        &mut Text,
        (
            With<Log>,
            Without<MonLabel>,
            Without<Status>,
            Without<ButtonLabel>,
        ),
    >,
    mut status: Query<
        &mut Text,
        (
            With<Status>,
            Without<MonLabel>,
            Without<Log>,
            Without<ButtonLabel>,
        ),
    >,
    server: Res<AssetServer>,
    mut images: Query<(&MonImage, &mut ImageNode)>,
    portraits: (Res<super::models::Previews>, Query<&super::models::Character>),
    // The director's lines and buttons (W2), grouped to stay within Bevy's parameter limit.
    directed: (
        Res<super::battle_director::Director>,
        Local<(usize, bool)>,
        Query<(&Action, &mut Visibility, &mut BackgroundColor, &mut Node), With<Button>>,
        Res<super::persistence::Session>,
        Query<(&mut Node, Has<SlotRow>, Has<LearnRow>, Has<BagRow>), (Or<(With<SlotRow>, With<ActionRow>, With<LearnRow>, With<BagRow>)>, Without<Panel>, Without<HpBar>, Without<Button>)>,
        Query<(&KeyText, &mut Text), (Without<ButtonLabel>, Without<MonLabel>, Without<Log>, Without<Status>, Without<Header>, Without<Subtitle>)>,
        Query<(&KeyCap, &mut Node), (Without<Button>, Without<Panel>, Without<HpBar>, Without<SlotRow>, Without<ActionRow>, Without<LearnRow>, Without<BagRow>)>,
    ),
    mut buttons: Query<
        (&ButtonLabel, &mut Text, &mut TextColor, &mut ButtonSpoken),
        (
            Without<MonLabel>,
            Without<Log>,
            Without<Status>,
            Without<Header>,
            Without<Subtitle>,
        ),
    >,
    mut headers: Query<
        &mut Text,
        (
            With<Header>,
            Without<Subtitle>,
            Without<MonLabel>,
            Without<Log>,
            Without<Status>,
            Without<ButtonLabel>,
        ),
    >,
    mut subtitles: Query<
        &mut Text,
        (
            With<Subtitle>,
            Without<Header>,
            Without<MonLabel>,
            Without<Log>,
            Without<Status>,
            Without<ButtonLabel>,
        ),
    >,
) {
    let (director, mut played, mut button_vis, session, mut rows, mut key_texts, mut key_caps) = directed;
    // The team chooser (D-42), shown while the buttons are up.
    let picking = if screen.integrated && director.choosing() { screen.team.clone() } else { None };
    // "Forget which move?" (BL-2967), shown while the buttons are up.
    let learning = if screen.integrated && director.choosing() { screen.learn.front().cloned() } else { None };
    let can_switch = screen.integrated && screen.battle.is_wild && !switch_targets(&screen, &session).is_empty();
    // The BAG's list, and a PP item's move (0.10.0 S-7), shown while the buttons are up.
    let bagging = if screen.integrated && director.choosing() { screen.bag.clone() } else { None };
    let moving = if screen.integrated && director.choosing() { screen.item_move.clone() } else { None };
    let bag_list = if bagging.is_some() { battle_items(&session) } else { Vec::new() };
    let bag_start = bagging.as_ref().map_or(0, |b| b.cursor.min(bag_list.len().saturating_sub(1)) / BAG_PAGE * BAG_PAGE);
    for (mut node, slots, learn_row, bag_row) in &mut rows {
        let row = if learning.is_some() || moving.is_some() {
            (false, true, false)
        } else if picking.is_some() {
            (true, false, false)
        } else if bagging.is_some() {
            (false, false, true)
        } else {
            (false, false, false)
        };
        let want = if (slots, learn_row, bag_row) == row { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }
    let (previews, models) = portraits;
    // Prompts name controller buttons while a controller is the last input used.
    use bevy::input::gamepad::GamepadButton as Gb;
    let ui = pad.shows_pad();
    let n = |b: Gb| pad.name(b);
    let moves = super::gamepad::MOVE_BUTTONS.map(|b| pad.name(b)).join("/");
    let swap = |s: String| -> String {
        if ui {
            s.replace("[1-4]", &format!("[{moves}]"))
                .replace("[C]", &format!("[{}]", n(super::gamepad::BATTLE_BALL_BUTTON)))
                .replace("[5]", &format!("[{}]", n(super::gamepad::BATTLE_RUN_BUTTON)))
        } else {
            s
        }
    };
    // Scene loading completes independently of turn changes. Update portraits
    // when ready while retaining stable text shaping between actions.
    if screen.active {
        for (img, mut node) in &mut images {
            let name = &screen.battle.mons[img.0].species;
            let image = if p.pokemon_models && super::models::preview_ready(&models, img.0, name) {
                previews.images[img.0].clone()
            } else { server.load(sprite_path(name, img.0 == 1)) };
            if node.image != image { node.image = image; }
        }
    }
    // Keep text shaping stable between actions; this screen is turn-driven.
    // Also redraw when prompts switch between keyboard and controller.
    let mode = (ui, pad.style);
    let mode_changed = *shown != Some(mode);
    *shown = Some(mode);
    // A world battle's text and buttons follow the director (W2): redraw when a line is added or the
    // buttons come up or go.
    let now = (director.player.shown.len(), director.choosing());
    let played_changed = *played != now;
    *played = now;
    // A button for something this battle does not have (a fifth move slot, a ball against a trainer, the
    // rival battle's own two keys in a world battle) takes no room at all: no "-" pills (0.6.1).
    let own_moves = screen.battle.mons[0].moves.len();
    if screen.active {
        for (action, _, _, mut node) in &mut button_vis {
            let want = if button_exists(*action, own_moves, screen.battle.is_wild, screen.integrated, session.state.party.len()) { Display::Flex } else { Display::None };
            if node.display != want {
                node.display = want;
            }
        }
    }
    if screen.active && screen.integrated {
        let up = director.choosing();
        let party = session.state.party.len();
        for (action, mut v, mut bg, _) in &mut button_vis {
            // A world battle returns by itself and cannot restart: no Return or Restart button.
            let shown = match action {
                Action::Close | Action::Reset => false,
                Action::Slot(slot) => up && *slot < party,
                Action::Forget(_) => up && (learning.is_some() || moving.is_some()),
                Action::BagItem(i) => up && bagging.is_some() && bag_start + *i < bag_list.len(),
                Action::BagBack => up && bagging.is_some(),
                _ => up,
            };
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
            // The chooser's cursor.
            if let (Action::Slot(slot), Some(team)) = (action, &picking) {
                let c = if *slot == team.cursor { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            if let (Action::BagItem(i), Some(b)) = (action, &bagging) {
                let c = if bag_start + *i == b.cursor { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            if let (Action::Forget(choice), Some(m)) = (action, &moving) {
                let c = if *choice == m.cursor { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            if let (Action::Forget(choice), Some(ask)) = (action, &learning) {
                let c = if *choice == ask.cursor { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
        }
    } else {
        for (_, mut v, _, _) in &mut button_vis {
            if *v != Visibility::Inherited {
                *v = Visibility::Inherited;
            }
        }
    }
    if !screen.is_changed() && !p.is_changed() && !mode_changed && !played_changed {
        return;
    }
    for mut panel in &mut panels {
        panel.display = if screen.active && !p.menu {
            Display::Flex
        } else {
            Display::None
        };
    }
    if !screen.active {
        return;
    }
    for mut text in &mut headers {
        text.0 = if screen.battle.is_wild {
            "WILD POKÉMON BATTLE".into()
        } else {
            "FIRST RIVAL BATTLE".into()
        };
    }
    for mut text in &mut subtitles {
        text.0 = if screen.battle.is_wild {
            if ui {
                format!(
                    "Wild battle. Throw Poké Balls with [{}], fight with [{moves}], switch with [{}], or flee with [{}].",
                    n(super::gamepad::BATTLE_BALL_BUTTON),
                    n(Gb::RightTrigger2),
                    n(super::gamepad::BATTLE_RUN_BUTTON)
                )
            } else {
                "Wild battle. Throw Poké Balls with [C], fight with [1-4], switch with [6], or flee with [5].".into()
            }
        } else {
            "Original FireRed trainer AI and four opening moves. Fixed test starter and random seed.".into()
        };
    }
    // FireRed's battle boxes (D-51): name, level and status; your own Pokémon also shows its HP numbers,
    // the foe only its bar. Stats and stat stages are not shown: the battle text says when they change.
    // The box shows what the director has played so far (the bar and the number run down at FireRed's pace, the status
    // icon changes at its script's update, a switch shows its newcomer as it comes out); a battle it does not direct
    // shows the battle's own.
    let shown = |side: usize| {
        let m = &screen.battle.mons[side];
        match director.player.box_of(side).filter(|_| director.directing()) {
            Some(b) => (b.name.clone(), b.level, b.hp, b.max, firered_native_prototype::battle::status_label_of(b.status)),
            None => (m.name.clone(), m.level, m.hp, m.stats[0], m.status_label()),
        }
    };
    for (label, mut text) in &mut labels {
        let (name, level, hp, max, label_status) = shown(label.0);
        let status = label_status.map(|s| format!("  {s}")).unwrap_or_default();
        text.0 = if label.0 == 0 {
            format!("{name}  Lv. {level}{status}\nHP  {hp} / {max}")
        } else {
            format!("{name}  Lv. {level}{status}")
        };
    }
    // The experience bar: the director's fill while it plays one, else your Pokemon's own.
    let exp = director.player.exp_bar.filter(|_| director.directing()).unwrap_or_else(|| {
        let m = &screen.battle.mons[0];
        screen.data.species.iter().position(|s| s.name.eq_ignore_ascii_case(&m.species)).map_or((0, 1), |i| m.exp_bar(&screen.data, i))
    });
    for (bar, mut node, mut colour) in &mut bars {
        if bar.0 == 2 {
            node.width = percent(100. * exp.0 as f32 / exp.1.max(1) as f32);
            continue;
        }
        let (_, _, hp, max, _) = shown(bar.0);
        node.width = percent(100. * hp as f32 / max.max(1) as f32);
        // Green, yellow, red as on the menu cards (ui_parts::hp_colours).
        let want = super::ui_parts::hp_colours(hp, max).1;
        if colour.0 != want {
            colour.0 = want;
        }
    }
    // The chooser's question, or FireRed's answer to a refused pick, and its keys: the last line of the
    // battle text, which both the panel and the 3D battle view show.
    let forget = learning.as_ref().map(|_| {
        let help = if ui { format!("D-pad + {}: Choose   or a move's own button twice", n(Gb::South)) } else { "1-5, or arrows + Space: Choose".into() };
        format!("Forget which move?   {help}")
    });
    let words = |w: &str| firered_native_prototype::item_use::expand(firered_native_prototype::item_use::word(&session.data, w), "", "");
    let restoring = moving.as_ref().map(|m| {
        let boost = firered_native_prototype::item_use::row(&session.data, m.item).is_some_and(|r| firered_native_prototype::item_use::kind(r) != firered_native_prototype::item_use::Kind::HealPp);
        let help = if ui { format!("D-pad + {}: Choose   {}: Back", n(Gb::South), n(Gb::East)) } else { "1-4, or arrows + Space: Choose   5 or Shift: Back".into() };
        format!("{}   {help}", words(if boost { "gText_BoostPp" } else { "gText_RestoreWhichMove" }))
    });
    let bag_prompt = bagging.as_ref().filter(|_| picking.is_none()).map(|b| {
        let help = if ui { format!("D-pad + {}: Use   {}: Back", n(Gb::South), n(Gb::East)) } else { "1-6, or arrows + Space: Use   Shift: Back".into() };
        let ask = if bag_list.is_empty() { "There is nothing to use.".to_string() } else { "Use which item?".to_string() };
        format!("{}   {help}", b.note.clone().unwrap_or(ask))
    });
    let prompt = forget.or(restoring).or_else(|| picking.as_ref().map(|team| {
        if team.item.is_some() {
            let help = if ui { format!("D-pad + {}: Use   {}: Back", n(Gb::South), n(Gb::East)) } else { "1-6, or arrows + Space: Use   Shift: Back".into() };
            return format!("{}   {help}", team.note.as_deref().map_or_else(|| words("gText_UseOnWhichPokemon"), str::to_string));
        }
        let help = match (ui, team.forced) {
            (true, true) => format!("D-pad + {}: Send in", n(Gb::South)),
            (true, false) => format!("D-pad + {}: Send in   {}: Back", n(Gb::South), n(Gb::East)),
            (false, true) => "1-6, or arrows + Space: Send in".into(),
            (false, false) => "1-6, or arrows + Space: Send in   Shift: Back".into(),
        };
        let ask = if team.forced { "Who will you send in?" } else { "Choose a POKéMON." };
        format!("{}   {help}", team.note.as_deref().unwrap_or(ask))
    })).or(bag_prompt);
    for mut text in &mut log {
        text.0 = if screen.integrated {
            // The lines played so far, the last six.
            let shown = &director.player.shown;
            shown[shown.len().saturating_sub(6)..].join("\n")
        } else {
            screen.battle.log.join("\n")
        };
        if let Some(p) = &prompt {
            text.0.push_str(&format!("\n{p}"));
        }
        if !screen.error.is_empty() {
            text.0.push_str(&format!("\n{}", screen.error));
        }
    }
    for mut text in &mut status {
        text.0 = if picking.is_some() || learning.is_some() || bagging.is_some() || moving.is_some() {
            String::new()
        } else if screen.integrated && !director.choosing() {
            // The director plays the lines and returns by itself.
            String::new()
        } else if screen.battle.winner.is_some() {
            if screen.battle.caught {
                if ui { format!("Pokémon caught! Press {} to return to field", n(Gb::South)) } else { "Pokémon caught! Press Esc to return to field".into() }
            } else if screen.battle.fled {
                if ui { format!("Got away safely! Press {} to return to field", n(Gb::South)) } else { "Got away safely! Press Esc to return to field".into() }
            } else if screen.battle.winner == Some(0) {
                if ui { format!("Battle ended - You won! Press {} or {} to return", n(Gb::South), n(Gb::Select)) } else { "Battle ended - You won! Press Esc or R to return".into() }
            } else {
                if ui { format!("Battle ended - Defeated! Press {} or {} to return", n(Gb::South), n(Gb::Select)) } else { "Battle ended - Defeated! Press Esc or R to return".into() }
            }
        } else if let Some(_ai) = &screen.battle.last_ai {
            swap(format!(
                "Turn {}   |   Enemy move used   |   Choose your move [1-4], Catch [C], or Run [5]",
                screen.battle.turn,
            ))
        } else if screen.battle.is_wild {
            swap(format!(
                "Wild {} appeared! Lv. {}. Catch with [C] or attack with [1-4].",
                screen.battle.mons[1].name, screen.battle.mons[1].level
            ))
        } else {
            // The practice battle's two Pokémon (BL-3113, D-296): the player's own, and the lab rival's.
            let [mine, rival] = [&screen.battle.mons[0], &screen.battle.mons[1]];
            format!(
                "Your {} Lv. {} against RIVAL's {} Lv. {}. A practice battle: nothing is won or lost.",
                mine.species.to_uppercase(),
                mine.level,
                rival.species.to_uppercase(),
                rival.level
            )
        };
    }
    let grey = super::ui_tokens::BATTLE_INK_OFF;
    // Each button's key (a glyph at its start) and its words. A button with no key of its own (the chooser
    // and the learning prompt on a controller, which use the D-pad) has no glyph.
    let mut keys: Vec<(Action, String)> = Vec::new();
    let none = || (String::new(), String::from("-"));
    for (label, mut text, mut color, mut spoken) in &mut buttons {
        let mut c = super::ui_tokens::BATTLE_INK;
        let (key, words): (String, String) = match label.0 {
            Action::Team => {
                // Greyed, not hidden, when there is nobody to switch to: the row does not jump.
                if !can_switch {
                    c = grey;
                }
                if screen.integrated { ((if ui { n(Gb::RightTrigger2) } else { "6" }).to_string(), CHOICES[0].into()) } else { none() }
            }
            Action::Bag => {
                if screen.integrated { ((if ui { n(Gb::LeftTrigger2) } else { "7" }).to_string(), "BAG".into()) } else { none() }
            }
            Action::BagBack => (if ui { n(Gb::East).to_string() } else { "Shift".to_string() }, "BACK".into()),
            Action::BagItem(i) => {
                let Some(&(item, count)) = bagging.as_ref().and_then(|_| bag_list.get(bag_start + i)) else {
                    text.0.clear();
                    spoken.0.clear();
                    keys.push((label.0, String::new()));
                    continue;
                };
                if bagging.as_ref().is_some_and(|b| b.cursor == bag_start + i) {
                    c = super::ui_tokens::ON_ACCENT;
                }
                let key = if ui { super::gamepad::CHOICE_BUTTONS.get(i).map(|b| n(*b).to_string()).unwrap_or_default() } else { (i + 1).to_string() };
                (key, format!("{}  x{count}", super::bag_screen::item_name(&session.data, item)))
            }
            Action::Slot(slot) => {
                let Some(m) = session.state.party.get(slot) else {
                    text.0.clear();
                    spoken.0.clear();
                    keys.push((label.0, String::new()));
                    continue;
                };
                let health = if m.hp == 0 { "fainted".to_string() } else { format!("HP {}/{}", m.hp, m.stats[0]) };
                // The one in battle and fainted ones cannot be picked (an item can go to any of them).
                if picking.as_ref().is_some_and(|t| t.item.is_some()) {
                    if picking.as_ref().is_some_and(|t| t.cursor == slot) {
                        c = super::ui_tokens::ON_ACCENT;
                    }
                } else if m.hp == 0 || slot == screen.party_slot {
                    c = grey;
                } else if picking.as_ref().is_some_and(|t| t.cursor == slot) {
                    c = super::ui_tokens::ON_ACCENT;
                }
                // On a controller each Pokémon has its own direct button (CB-3).
                let key = if ui { super::gamepad::CHOICE_BUTTONS.get(slot).map(|b| n(*b).to_string()).unwrap_or_default() } else { (slot + 1).to_string() };
                (key, format!("{}  Lv {}  {health}", party_name(&session, slot), m.level))
            }
            Action::Forget(choice) if moving.is_some() => {
                let m = moving.as_ref().expect("checked");
                if m.cursor == choice {
                    c = super::ui_tokens::ON_ACCENT;
                }
                let words = if choice == 4 {
                    "CANCEL".to_string()
                } else {
                    session.state.party.get(m.slot).map_or_else(String::new, |p| {
                        let id = p.moves[choice];
                        if id == 0 { "-".into() } else { format!("{}  PP {}", firered_native_prototype::learn::move_label(&session.data, id), p.pp[choice]) }
                    })
                };
                let key = if words.is_empty() || words == "-" { String::new() } else if !ui { (choice + 1).to_string() } else if choice == 4 { n(Gb::East).to_string() } else { n(super::gamepad::CHOICE_BUTTONS[choice]).to_string() };
                (key, words)
            }
            Action::Forget(choice) => {
                if learning.as_ref().is_some_and(|a| a.cursor == choice) {
                    c = super::ui_tokens::ON_ACCENT;
                }
                let words = match (&learning, choice) {
                    (Some(_), 4) => CHOICES[5].to_string(),
                    (Some(ask), _) => session.state.party.get(ask.slot).map_or_else(String::new, |m| {
                        let id = m.moves[choice];
                        if id == 0 { "-".into() } else { firered_native_prototype::learn::move_label(&session.data, id) }
                    }),
                    (None, _) => String::new(),
                };
                // On a controller: X, Y, LB, RB highlight a move; B is "Do not learn" (CB-4).
                let key = if words.is_empty() || words == "-" {
                    String::new()
                } else if !ui {
                    (choice + 1).to_string()
                } else if choice == 4 {
                    n(Gb::East).to_string()
                } else {
                    n(super::gamepad::CHOICE_BUTTONS[choice]).to_string()
                };
                (key, words)
            }
            Action::Move(slot) => {
                let m = &screen.battle.mons[0];
                if slot < m.moves.len() {
                    let move_name = battle_move_label(&m.moves[slot]);
                    let key = if ui { n(super::gamepad::MOVE_BUTTONS[slot]).to_string() } else { (slot + 1).to_string() };
                    (key, format!("{}  PP {}", move_name, m.pp[slot]))
                } else {
                    none()
                }
            }
            Action::Catch => {
                if screen.battle.is_wild { ((if ui { n(super::gamepad::BATTLE_BALL_BUTTON) } else { "C" }).to_string(), CHOICES[1].into()) } else { none() }
            }
            Action::Run => {
                if screen.battle.is_wild { ((if ui { n(super::gamepad::BATTLE_RUN_BUTTON) } else { "5" }).to_string(), CHOICES[2].into()) } else { none() }
            }
            Action::Reset => {
                if screen.integrated { none() } else { ((if ui { n(Gb::RightThumb) } else { "R" }).to_string(), CHOICES[3].into()) }
            }
            Action::Close => ((if ui { n(Gb::Select) } else { "Esc" }).to_string(), CHOICES[4].into()),
        };
        let said = if key.is_empty() { words.clone() } else { format!("{key}  {words}") };
        if text.0 != words {
            text.0 = words;
        }
        if spoken.0 != said {
            spoken.0 = said;
        }
        keys.push((label.0, key));
        if color.0 != c {
            color.0 = c;
        }
    }
    let key_of = |action: Action| keys.iter().find(|(a, _)| *a == action).map(|(_, k)| k.as_str()).unwrap_or("");
    for (cap, mut text) in &mut key_texts {
        let key = key_of(cap.0);
        if text.0 != key {
            text.0 = key.to_string();
        }
    }
    for (cap, mut node) in &mut key_caps {
        let key = key_of(cap.0);
        let want = if key.is_empty() { Display::None } else { Display::Flex };
        if node.display != want {
            node.display = want;
        }
        // One letter sits in a circle; a longer name in a pill.
        let pad = UiRect::horizontal(px(if key.chars().count() <= 1 { 0. } else { super::ui_tokens::GLYPH_PAD }));
        if node.padding != pad {
            node.padding = pad;
        }
    }
}

#[derive(Resource)]
pub(super) struct Replay {
    pub enabled: bool,
    frame: u32,
    phase: u8,
    closed: bool,
    snapshot: Option<(String, firered_native_prototype::Cell)>,
    path: std::path::PathBuf,
}
impl Replay {
    pub fn new(enabled: bool, path: std::path::PathBuf) -> Self {
        Self {
            enabled,
            frame: 0,
            phase: 0,
            closed: false,
            snapshot: None,
            path,
        }
    }
}
pub(super) fn replay(
    mut replay: ResMut<Replay>,
    screen: Res<Screen>,
    session: Res<super::persistence::Session>,
    s: Res<Simulation>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !replay.enabled {
        return;
    }
    replay.frame += 1;
    keys.reset(KeyCode::KeyB);
    keys.reset(KeyCode::Digit1);
    keys.reset(KeyCode::Digit2);
    keys.reset(KeyCode::Escape);
    keys.reset(KeyCode::KeyR);
    if replay.frame == 20 {
        replay.snapshot = Some((s.game.map.clone(), s.game.position));
        keys.press(KeyCode::KeyB);
    }
    if replay.frame == 35 {
        keys.press(KeyCode::Digit2);
    }
    if replay.frame > 45
        && replay.frame % 12 == 0
        && replay.phase == 0
        && screen.battle.winner.is_none()
    {
        keys.press(KeyCode::Digit1);
    }
    if screen.battle.winner.is_some() && replay.phase == 0 {
        replay.phase = 1;
        keys.press(KeyCode::Escape);
        std::fs::write(
            replay.path.with_file_name("battle-trace.json"),
            serde_json::to_string_pretty(&screen.battle).unwrap(),
        )
        .unwrap();
    } else if replay.phase == 1 && !screen.active {
        replay.closed = true;
        replay.phase = 2;
        keys.press(KeyCode::KeyB);
    } else if replay.phase == 2 && screen.active {
        // BL-3113: B opened the save's own first Pokemon (at its full HP again after RESTART's reopening) against
        // the rival FireRed pairs with it.
        let own = session.state.party.iter().find(|m| m.hp != 0);
        let rival = firered_native_prototype::starter::rival_trainer(&session.data, &session.state)
            .and_then(|n| session.data.trainer(n))
            .map(|t| t.party[0].0);
        let kind = |id: u16| super::team_screen::species_name(&session.data, id).to_uppercase();
        let pairing = own.is_some_and(|m| kind(m.species) == screen.battle.mons[0].species.to_uppercase() && screen.battle.mons[0].hp == m.hp)
            && rival.is_some_and(|r| kind(r) == screen.battle.mons[1].species.to_uppercase());
        let passed = replay.closed
            && replay.snapshot.as_ref() == Some(&(s.game.map.clone(), s.game.position))
            && screen.battle.turn == 0
            && pairing;
        crate::smoke_report::write(&replay.path,serde_json::json!({"passed":passed,"native_input":true,"returned_to_same_world_position":passed,"restart_verified":passed}).to_string()).unwrap();
        exit.write(if passed {
            AppExit::Success
        } else {
            AppExit::error()
        });
        replay.enabled = false;
    }
    if replay.frame > 1500 {
        exit.write(AppExit::error());
        replay.enabled = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{button_exists, Action};

    /// MA-W point 4: the battle's move menu names an added move by its own name with its PP, under either rule set
    /// (with MODERN BATTLES off it stays in its slot, MW-1); FireRed's moves as before.
    #[test]
    fn the_move_menu_names_an_added_move() {
        use firered_native_prototype::battle::{Data, Mon};
        use firered_native_prototype::core::{OtId, Pokemon, Rng};
        assert_eq!(super::battle_move_label("MOVE_U_TURN"), "U-TURN");
        assert_eq!(super::battle_move_label("MOVE_AIR_SLASH"), "AIR SLASH");
        assert_eq!(super::battle_move_label("MOVE_THUNDER_WAVE"), "THUNDER WAVE");
        let core = firered_native_prototype::core::Data::source();
        let fire = Data::source();
        for rules in [fire.clone(), fire.with_modern_numbers().unwrap()] {
            let mut p = Pokemon::create(&core, &mut Rng { state: 1, calls: 0 }, core.ids["SPECIES_PIDGEY"], 30, 31, Some(0), OtId::Player, 1).unwrap();
            p.moves = [core.ids["MOVE_TACKLE"], core.ids["MOVE_U_TURN"], 0, 0];
            p.pp = [35, 12, 0, 0];
            let m = Mon::from_pokemon(&rules, &core, &p).unwrap();
            assert_eq!((super::battle_move_label(&m.moves[1]), m.pp[1]), ("U-TURN".to_string(), 12));
        }
    }

    /// The practice battle holds both parties in party order, the one in battle at its own place, so ROAR and
    /// WHIRLWIND can switch there inside the battle (the engine's switch: roar_drags_out_the_drawn_party_slot).
    #[test]
    fn the_practice_battle_holds_both_parties_in_order() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng};
        let mut s = session(Some(0));
        let pikachu = s.data.ids["SPECIES_PIKACHU"];
        let mut rng = Rng { state: 1, calls: 0 };
        s.state.party.push(Pokemon::create(&s.data, &mut rng, pikachu, 10, 31, Some(0), OtId::Player, 1).unwrap());
        let screen = super::Screen::practice(&s).unwrap();
        let b = &screen.battle;
        assert_eq!(b.party_order[0].len(), 2);
        assert_eq!(b.party_order[0][1].species.to_ascii_uppercase(), "PIKACHU");
        assert_eq!(b.party_active, [0, 0]);
        assert!(!b.party_order[1].is_empty(), "the rival's party");
        assert_eq!(b.forced_switch, [None, None]);
    }

    /// E-1b BATON PASS on the screen: in a world battle the team chooser opens in the middle of the move (BL-3150:
    /// FireRed's openpartyscreen, after "used BATON PASS!", no backing out) and the move passes to the one picked (its
    /// stat stages kept); a trapped user may still pick (SWITCH_IGNORE_ESCAPE_PREVENTION). The practice battle has no
    /// chooser: it passes to the first one able.
    #[test]
    fn baton_pass_asks_who_it_passes_to() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng};
        for integrated in [true, false] {
            let mut s = session(Some(0));
            let pikachu = s.data.ids["SPECIES_PIKACHU"];
            let mut rng = Rng { state: 1, calls: 0 };
            s.state.party.push(Pokemon::create(&s.data, &mut rng, pikachu, 10, 31, Some(0), OtId::Player, 1).unwrap());
            let mut screen = super::Screen::practice(&s).unwrap();
            screen.integrated = integrated;
            // The game plays BATON PASS on the engine (main.rs turns it on); here for this test's thread only.
            screen.battle.flags = 3;
            screen.battle.mons[0].moves[0] = "MOVE_BATON_PASS".into();
            screen.battle.mons[0].pp[0] = 40;
            screen.battle.mons[0].stages[0] = 8;
            screen.battle.mons[0].status2 |= 1 << 26;
            screen.act(Action::Move(0), &mut s);
            if integrated {
                assert_eq!(screen.team.as_ref().map(|t| (t.baton, t.cursor, t.forced)), Some((Some(0), 1, true)), "the chooser in the move: {}", screen.error);
                assert!(screen.battle.log.iter().any(|l| l.contains("BATON PASS")), "after the move is said: {:?}", screen.battle.log);
                assert_eq!(screen.battle.forced_switch[0], None, "no one chosen yet");
                screen.act(Action::Slot(1), &mut s);
                assert!(screen.team.is_none(), "{:?}", screen.team.as_ref().and_then(|t| t.note.clone()));
            }
            assert!(screen.error.is_empty(), "{}", screen.error);
            let b = &screen.battle;
            assert_eq!((b.mons[0].species.to_ascii_uppercase().as_str(), b.mons[0].stages[0], b.forced_switch[0]), ("PIKACHU", 8, Some(1)), "integrated {integrated}: {:?}", b.log);
        }
    }

    /// BL-3150: a BATON PASS that never reaches openpartyscreen (its user asleep) opens no chooser: the turn is played
    /// as it is, nobody passed to.
    #[test]
    fn a_baton_pass_that_does_not_get_there_asks_nothing() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng};
        let mut s = session(Some(0));
        let pikachu = s.data.ids["SPECIES_PIKACHU"];
        let mut rng = Rng { state: 1, calls: 0 };
        s.state.party.push(Pokemon::create(&s.data, &mut rng, pikachu, 10, 31, Some(0), OtId::Player, 1).unwrap());
        let mut screen = super::Screen::practice(&s).unwrap();
        screen.integrated = true;
        screen.battle.flags = 3;
        screen.battle.mons[0].moves[0] = "MOVE_BATON_PASS".into();
        screen.battle.mons[0].pp[0] = 40;
        screen.battle.mons[0].status = 3;
        screen.act(Action::Move(0), &mut s);
        assert!(screen.team.is_none() && screen.error.is_empty(), "{}", screen.error);
        assert!(screen.battle.turn > 0 && !screen.battle.log.iter().any(|l| l.contains("used BATON PASS")), "{:?}", screen.battle.log);
        assert_eq!(screen.battle.forced_switch[0], None);
    }

    /// MP-1: under MODERN BATTLES a move's PP is the table's; switching keeps the PP each Pokemon (team and boxes) has
    /// spent, never above the maximum in force, and switching back gives back at least what it had: exactly, unless
    /// more was spent than the other maximum holds. A save made before MP-1 under Modern counts FireRed's PP, and its
    /// Pokemon are brought to Modern's the same way when it is loaded.
    #[test]
    fn modern_battles_set_the_pp_keeping_what_was_spent() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng, Rules};
        let mut s = session(Some(0));
        s.state.rules = Some(Rules::firered());
        s.follow_rules();
        let ids = s.data.ids.clone();
        let id = |k: &str| ids[k];
        let (future, absorb, drain) = (id("MOVE_FUTURE_SIGHT"), id("MOVE_ABSORB"), id("MOVE_MEGA_DRAIN"));
        let mut rng = Rng { state: 1, calls: 0 };
        let mut mon = Pokemon::create(&s.data, &mut rng, id("SPECIES_ODDISH"), 30, 31, Some(0), OtId::Player, 1).unwrap();
        mon.moves = [future, absorb, drain, 0];
        mon.pp_bonuses = 0b00_00_01_00; // one PP UP on ABSORB: FireRed 24, Modern 30.
        mon.pp = [12, 8, 10, 0]; // spent: 3 of 15, 16 of 24, none of 10.
        let mut tired = mon.clone();
        tired.pp = [2, 24, 10, 0]; // 13 of FUTURE SIGHT's 15 spent: more than Modern's 10.
        s.state.party.push(mon);
        s.state.party.push(tired.clone());
        s.state.storage.boxes[0][0] = Some(firered_native_prototype::core::BoxPokemon::from(tired.clone()));
        s.state.rules = Some(Rules::modern());
        s.follow_rules();
        assert!(s.state.pp_modern && s.data.modern_numbers);
        assert_eq!(s.state.party[1].pp, [7, 14, 15, 0], "Modern's 10, 30, 15 less what was spent");
        assert_eq!(s.state.party[2].pp, [0, 30, 15, 0], "never below 0");
        assert_eq!(s.state.storage.boxes[0][0].as_ref().unwrap().pp, [0, 30, 15, 0], "the boxes too");
        s.state.rules = Some(Rules::firered());
        s.follow_rules();
        assert_eq!(s.state.party[1].pp, [12, 8, 10, 0], "back exactly");
        assert_eq!(s.state.party[2].pp, [5, 24, 10, 0], "back with nothing lost (5 >= 2)");
        // A save made before MP-1 under Modern: its PP are FireRed's (pp_modern absent), brought to Modern's on loading.
        let mut old: firered_native_prototype::core::State = serde_json::from_str(&serde_json::to_string(&s.state).unwrap().replace(",\"pp_modern\":false", "")).unwrap();
        old.rules = Some(Rules::modern());
        assert!(!old.pp_modern);
        s.state = old;
        s.follow_rules();
        assert_eq!(s.state.party[1].pp, [7, 14, 15, 0]);
        // Its next load (saved after MP-1): nothing changes.
        s.state = serde_json::from_str(&serde_json::to_string(&s.state).unwrap()).unwrap();
        s.follow_rules();
        assert_eq!(s.state.party[1].pp, [7, 14, 15, 0]);
    }

    /// E-2 (D-308 point 2): with MODERN BATTLES on, a battle is Modern's whole: its data's numbers and types, every
    /// rule switch, and the team's stats from Modern's base stats; off again, all FireRed's, the HP keeping the damage.
    #[test]
    fn modern_battles_set_the_data_the_rules_and_the_stats() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng, Rules};
        let mut s = session(Some(0));
        s.state.rules = Some(Rules::firered());
        s.follow_rules();
        let pikachu = s.data.ids["SPECIES_PIKACHU"];
        let mut rng = Rng { state: 1, calls: 0 };
        let mon = Pokemon::create(&s.data, &mut rng, pikachu, 50, 31, Some(0), OtId::Player, 1).unwrap();
        let firered_stats = mon.stats;
        s.state.party.push(mon);
        s.state.party[1].hp -= 10;
        s.state.rules = Some(Rules::modern());
        s.follow_rules();
        let p = &s.state.party[1];
        assert!(p.stats[2] > firered_stats[2] && p.stats[0] - p.hp == 10, "{firered_stats:?} -> {:?} hp {}", p.stats, p.hp);
        let mut screen = super::Screen::practice(&s).unwrap();
        assert!(screen.modern && screen.data.modern_numbers);
        assert_eq!(screen.error, "", "Modern's numbers are made from the shipped data: no fallback, nothing to say");
        assert_eq!(screen.data.moves["MOVE_THUNDER_WAVE"].accuracy, 90);
        let b = &screen.battle;
        assert!(b.split && b.modern_formula && b.modern_crit && b.modern_fractions && b.modern_status && b.modern_types && b.modern_details);
        s.state.rules = Some(Rules::firered());
        s.follow_rules();
        assert_eq!(s.state.party[1].stats, firered_stats);
        screen.follow_rules(false);
        assert!(!screen.modern && !screen.data.modern_numbers);
        assert_eq!(screen.data.moves["MOVE_THUNDER_WAVE"].accuracy, 100);
        screen.battle.set_modern_rules(screen.modern);
        assert!(!screen.battle.split && !screen.battle.modern_formula);
    }

    /// A new game's session (nothing on disk) with the quick start's starter `choice` (0 BULBASAUR, 1 CHARMANDER, 2
    /// SQUIRTLE), or none.
    fn session(choice: Option<usize>) -> super::super::persistence::Session {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let path = std::env::temp_dir().join(format!("fr3d-practice-{}-{choice:?}-none.json", std::process::id()));
        let mut s = super::super::persistence::Session::open_with_seed(path, false, &mut game, &world, 7);
        if let Some(c) = choice {
            super::super::slice_start::give(&mut s, c).unwrap();
        }
        s
    }

    /// BL-3113 (D-296 RB-1, RB-2): the "Rival battle" opens with the player's own starter against the lab rival FireRed
    /// pairs with it, and its first line names both; RESTART builds the same pairing; nothing in the save changes.
    #[test]
    fn the_rival_battle_is_the_players_own_starter_against_its_rival() {
        for (choice, mine, rival) in [(0, "BULBASAUR", "CHARMANDER"), (1, "CHARMANDER", "SQUIRTLE"), (2, "SQUIRTLE", "BULBASAUR")] {
            let mut s = session(Some(choice));
            let before = serde_json::to_string(&s.state).unwrap();
            let mut screen = super::Screen::practice(&s).unwrap();
            assert!(screen.active && !screen.integrated, "a practice battle");
            let names = |b: &firered_native_prototype::battle::Battle| [b.mons[0].name.to_uppercase(), b.mons[1].name.to_uppercase()];
            assert_eq!(names(&screen.battle), [mine.to_string(), rival.to_string()], "choice {choice}");
            assert_eq!(screen.battle.log[0], format!("RIVAL sent out {rival}! Go, {mine}!"));
            screen.battle.play(&screen.data, 0).unwrap();
            screen.act(Action::Reset, &mut s);
            assert!(screen.error.is_empty(), "{}", screen.error);
            assert_eq!((names(&screen.battle), screen.battle.turn), ([mine.to_string(), rival.to_string()], 0), "RESTART: the same pairing, afresh");
            assert_eq!(serde_json::to_string(&s.state).unwrap(), before, "nothing gained or lost");
        }
    }

    /// RB-1, RB-3: the first team Pokémon with HP above 0 battles; with none, no battle opens and the line says so.
    #[test]
    fn the_first_pokemon_that_can_battle_and_none() {
        let mut s = session(Some(1));
        let pidgey = {
            let super::super::persistence::Session { data, state, .. } = &mut s;
            let mon = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, data.ids["SPECIES_PIDGEY"], 4, 32, None, firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
            state.give_mon(data, mon).unwrap();
            state.party[0].hp = 0;
            state.party[1].species
        };
        let screen = super::Screen::practice(&s).unwrap();
        assert_eq!(screen.battle.mons[0].name.to_uppercase(), "PIDGEY", "{pidgey}");
        assert_eq!(screen.battle.mons[1].name.to_uppercase(), "SQUIRTLE", "still CHARMANDER's rival");
        s.state.party[1].hp = 0;
        assert_eq!(super::Screen::practice(&s).err().as_deref(), Some(super::super::field_screen::PRACTICE_NO_TEAM));
        assert_eq!(super::Screen::practice(&session(None)).err().as_deref(), Some(super::super::field_screen::PRACTICE_NO_TEAM));
    }

    /// D-296: Battle::new (the first prototype's fixed CHARMANDER against SQUIRTLE) is for tests: the battle screen
    /// never calls it.
    #[test]
    fn the_battle_screen_never_builds_the_fixed_pairing() {
        let source = include_str!("battle_screen.rs");
        let code = &source[..source.find("#[cfg(test)]").unwrap()];
        assert!(!code.contains("Battle::new("), "battle_screen.rs calls Battle::new outside its tests");
        assert!(!include_str!("main.rs").contains("Battle::new("));
    }

    /// CB-4: a direct button first moves the highlight; only the same button again forgets.
    #[test]
    fn a_direct_button_forgets_only_on_its_second_press() {
        use super::forget_jump;
        assert_eq!(forget_jump(0, 2), (2, false), "the first press only moves the highlight");
        assert_eq!(forget_jump(2, 2), (2, true), "the same button again forgets");
        assert_eq!(forget_jump(4, 0), (0, false), "from Do not learn, a move's button moves the highlight");
        assert_eq!(forget_jump(1, 3), (3, false), "another move's button moves the highlight, forgets nothing");
    }

    /// 0.6.1: a button is drawn only for something this battle has. No "-" pills.
    #[test]
    fn a_button_is_drawn_only_for_what_the_battle_has() {
        // A wild battle in the world, two moves: both moves, the ball, running and the team.
        let wild = |a| button_exists(a, 2, true, true, 3);
        assert!(wild(Action::Move(0)) && wild(Action::Move(1)));
        assert!(!wild(Action::Move(2)) && !wild(Action::Move(3)), "no button for a move the Pokemon does not have");
        assert!(wild(Action::Catch) && wild(Action::Run) && wild(Action::Team));
        assert!(!wild(Action::Reset) && !wild(Action::Close), "a world battle has no Restart or Return");
        // D-185: every choice is in capitals, as FireRed's are (its accented e is its own).
        for choice in super::CHOICES {
            assert!(choice.chars().all(|c| !c.is_lowercase() || c == 'é'), "{choice} is not in capitals");
        }
        // A trainer battle in the world: no ball, no running.
        let trainer = |a| button_exists(a, 4, false, true, 6);
        assert!((0..4).all(|s| trainer(Action::Move(s))));
        assert!(!trainer(Action::Catch) && !trainer(Action::Run) && trainer(Action::Team));
        // The rival's own battle screen: its two keys, and nothing it cannot do.
        let rival = |a| button_exists(a, 2, false, false, 1);
        assert!(rival(Action::Reset) && rival(Action::Close));
        assert!(!rival(Action::Catch) && !rival(Action::Run) && !rival(Action::Team));
        // The chooser has one button for each Pokémon in the team; the learning prompt always its five.
        assert!(wild(Action::Slot(2)) && !wild(Action::Slot(3)) && trainer(Action::Slot(5)));
        assert!(wild(Action::Forget(4)));
    }
}
