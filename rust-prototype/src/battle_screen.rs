//! Native UI adapter. World wild battles update only the native session state.
use super::{Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::list_move::{Shape, Wrap};
use firered_native_prototype::battle::{Aim, Battle, Data, DoubleAction};

#[derive(Resource)]
pub(super) struct Screen {
    pub active: bool,
    pub integrated: bool,
    /// 0.25.0 MT-4: a Master Trainer's duel, one Pokemon each: no BAG, nobody to switch to.
    pub duel: bool,
    pub battle: Battle,
    pub data: Data,
    pub error: String,
    /// The team chooser is open (BL-2861, D-42): by choice, or after a faint ("Who will you send in?").
    pub team: Option<TeamPick>,
    /// The slot whose stats the chooser shows (LT, or I, with that Pokemon's button: BL-3266); None shows none.
    pub summary_of: Option<usize>,
    /// The team slot the player picked, and whether a faint forced the choice; the field does the swap.
    pub switch_to: Option<(usize, bool)>,
    /// The team slot of the Pokémon in battle (kept by the field).
    pub party_slot: usize,
    /// "Use next POKéMON?" is up (a wild battle's faint with another Pokémon left).
    pub use_next: Option<UseNext>,
    /// "Forget which move?" questions left at the end of a battle, asked one at a time (BL-2967).
    pub learn: std::collections::VecDeque<LearnAsk>,
    /// Team slots that gained a level in this battle: each is looked at for evolution once the battle has
    /// ended (evolution_screen, BL-3010).
    pub evolve_after: Vec<usize>,
    /// The world battle's opening lines before "Go! {mon}!" in FireRed's words (battle_director::opening_lines), set where
    /// the field starts it. Empty for the practice battle, which is not directed.
    pub opening: Vec<String>,
    /// BATTLE STYLE SHIFT's first page ("BUG CATCHER RICK is about to use CATERPIE."), kept up above the question while the chooser is open: the
    /// player picks knowing which Pokemon comes next. Set where the question is asked, cleared when it is answered.
    pub about: Option<String>,
    /// The picture (FireRed's OBJ_EVENT_GFX_ name) of the person a trainer's battle is with, the one the field draws; None when
    /// no person on the map is (a wild battle too).
    pub trainer_graphics: Option<String>,
    /// The map's objects that are the foe of a trainer's battle (those whose script names his trainer): never among its onlookers.
    pub foe_people: Vec<u16>,
    /// A double battle's second foe person (R-2 D-9): the other person on the map whose script names the same trainer, drawn behind the
    /// foe's right battler. None when there is no such person (the trainer's picture is then drawn once).
    pub trainer_graphics2: Option<String>,
    /// The after-catch screen that is open (after_catch.rs), and the nickname the player gave the Pokemon just caught (the field puts it on
    /// the Pokemon when it gives it to the team or a box).
    pub after: Option<super::after_catch::Flow>,
    pub caught_nick: Option<String>,
    /// A scripted battle is playing (scripted_battle.rs): a battle the player takes no part in.
    pub demo: Option<super::scripted_battle::Scene>,
    /// The intro film's fight is on (intro_film_play.rs), and its frame: no box, no button, nothing of the save's.
    pub film: Option<u32>,
    /// A TEACHY TV battle lesson is playing (teachy_tv_battle.rs): a real battle whose choices the lesson's tables make.
    pub lesson: Option<super::teachy_tv_battle::Playing>,
    /// The trainer's own picture (`TRAINER_PIC_...`) whenever the battle has a trainer: the model drawn when no person's is
    /// (people-models.json draws both; `foe_specs` lists them in that order).
    pub trainer_pic: Option<String>,
    /// E-2 (D-308 point 2): `data` holds Modern's numbers (the battle under the Modern rules), and the other set,
    /// made the first time it is needed, waits here for the next battle under the other rules.
    pub modern: bool,
    other: Option<Data>,
    /// The BAG's list is open (0.10.0 S-7): the items a battle can use.
    pub bag: Option<BagPick>,
    /// The BAG's pocket and cursors as it was last left in a battle: it opens there again (OPEN_BAG_LAST, item_menu.c 350-353).
    pub bag_memory: BagPick,
    /// A PP item waits for the move it restores (FireRed's "Restore which move?").
    pub item_move: Option<ItemMove>,
    /// BL-3150: the battle as the turn began, while the player chooses who BATON PASS (or U-TURN) brings in: the turn was
    /// played on a copy up to Cmd_openpartyscreen, whose lines are on screen; the pick plays it again from here.
    baton_turn: Option<Battle>,
    /// The turn number whose locked move this screen already played for the player (`auto_move`), so one menu is skipped once.
    auto_turn: Option<u32>,
    /// B-2 (R-2 D-7): a double battle's choices of the turn, in the order FireRed asks them (battle_main.c 3097-3390).
    pub double_pick: Option<DoublePick>,
    /// The sounds the player's own presses made since the sound system last took them (FireRed's SE_SELECT on every cursor move and choice of the
    /// battle's menus, battle_controller_player.c 227-788; the BAG's own cursor and pocket sounds, item_menu.c): hooks of sound_hooks.rs.
    pub sounds: Vec<&'static str>,
}

/// A double battle's choices for one turn: battler 0 first, then battler 2 (who may go back to 0 with B), each a move and, for a
/// move with a target to pick, the target (HandleInputChooseMove and HandleInputChooseTarget, battle_controller_player.c 320-497).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DoublePick {
    /// The battler choosing now: 0 or 2.
    pub battler: usize,
    /// What battler 0 and battler 2 have chosen (index battler / 2).
    pub chosen: [Option<DoubleAction>; 2],
    /// A move picked whose target the player is picking: (the move's slot, the cursor, the places that can be picked).
    pub aiming: Option<(usize, usize, Vec<usize>)>,
}

/// The open BAG in a battle (CH-1): the pocket (0 ITEMS, 1 KEY ITEMS, 2 POKe BALLS, and 4 the BERRY POUCH's own list, which
/// the key item BERRY POUCH opens), the highlighted item in each pocket (FireRed keeps one cursor a pocket), and
/// FireRed's answer to the last refused use.
#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct BagPick {
    pub pocket: usize,
    pub cursors: [usize; 5],
    pub note: Option<String>,
}
impl BagPick {
    /// The BAG as it is left (OPEN_BAG_LAST, item_menu.c 350-353): the three pockets are remembered, a pouch's list is not
    /// (the BAG opens on the KEY ITEMS, where the pouch is).
    pub fn remembered(&self) -> BagPick {
        BagPick { pocket: if super::bag_screen::in_pouch(self.pocket) { 1 } else { self.pocket }, note: None, ..self.clone() }
    }
    /// The highlighted row of the open pocket.
    pub fn cursor(&self) -> usize {
        self.cursors[self.pocket]
    }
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

/// The items a battle's BAG lists in a pocket, as (item, how many), in the bag's order (CH-1): only the items that have a
/// battle use (the item's decomp `battleUsage` is set: balls, medicines, X items, the POKe FLUTE, the BERRY POUCH that opens
/// the berries with a battle use). An item with none (TMs, key items, held items, most berries) is not listed (owner's
/// ask 2026-12-07); what each listed one does is `item_use::battle_bag`'s rule. A SAFARI BALL is listed only in a Safari
/// battle, which this game does not have yet.
pub(super) fn battle_items(session: &super::persistence::Session, pocket: usize) -> Vec<(u16, u16)> {
    let safari = session.data.ids.get("ITEM_SAFARI_BALL").copied();
    super::bag_screen::items(session, pocket)
        .into_iter()
        .filter(|(id, _)| Some(*id) != safari && firered_native_prototype::item_use::battle_bag(&session.data, *id) != firered_native_prototype::item_use::BattleBag::NoUse)
        .collect()
}

/// The pocket a left or right press moves to from `from` (`step` is 1 or BAG_POCKETS - 1): the KEY ITEMS pocket is skipped
/// when no key item has a battle use (no POKe FLUTE, no BERRY POUCH carried), so it never shows an empty list.
pub(super) fn next_pocket(session: &super::persistence::Session, from: usize, step: usize) -> usize {
    let mut at = (from + step) % BAG_POCKETS;
    if at == 1 && battle_items(session, 1).is_empty() {
        at = (at + step) % BAG_POCKETS;
    }
    at
}

/// The POKe BALLS pocket's pocket number.
pub(super) const BALL_POCKET: usize = 2;
/// The pockets the battle's BAG has, in FireRed's order (CH-1): ITEMS, KEY ITEMS, POKe BALLS.
pub(super) const BAG_POCKETS: usize = 3;

/// The ball the ball button throws (CH-4, CH-6) and how many are carried: the selected ball, or, when none of that kind
/// is carried, the first kind of the pocket. None with no ball at all.
pub(super) fn selected_ball(session: &super::persistence::Session) -> Option<(u16, u16)> {
    let list = battle_items(session, BALL_POCKET);
    list.iter().find(|(id, _)| *id == session.state.selected_ball).or(list.first()).copied()
}

/// What the ball button shows (CH-4): the ball's number, its count (0 when none is carried: the button greyed) and
/// whether more than one kind is carried (the arrows).
pub(super) fn ball_button(session: &super::persistence::Session) -> (u16, u16, bool) {
    match selected_ball(session) {
        Some((ball, count)) => (ball, count, battle_items(session, BALL_POCKET).len() > 1),
        None => (session.state.selected_ball, 0, false),
    }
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
    /// A move picked and awaiting "Forget <MOVE>?": the move (0-3) and whether YES is the lit answer. FireRed has no such line; the
    /// question is in the same style as its "Stop learning?" (one press picks, YES forgets, NO goes back).
    pub confirm: Option<(usize, bool)>,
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

/// The question itself, in one line, with the Pokémon and the move being learned in it.
pub(super) fn forget_question(name: &str, move_name: &str) -> String {
    format!("{name} wants to learn {move_name}. Which move should it forget?")
}

/// The question once a move is picked.
pub(super) fn confirm_question(move_name: &str) -> String {
    format!("Forget {move_name}?")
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
            Step::Ask { move_id } => asks.push_back(LearnAsk { slot, name: name.to_string(), move_id, cursor: 0, confirm: None }),
        }
    }
    lines
}

/// "Use next POKéMON?" (STRINGID_USENEXTPKMN, BattleScript_HandleFaintedMon): asked when the player's Pokémon fainted in a wild
/// battle and another can go on. YES opens the party screen; NO tries to run (Cmd_jumpifplayerran). Both presets ask it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct UseNext {
    /// 0 YES, 1 NO: the cursor (YES first, as FireRed's yes/no box).
    pub cursor: usize,
    /// The answer, once given; the field acts on it.
    pub answer: Option<bool>,
    /// The first Pokémon able to go on (the chooser's cursor), and whether it is the only one (it goes in by itself).
    pub first: usize,
    pub single: bool,
    /// The trainer's question "Will X change POKéMON?" (BattleScript_FaintedMonTryChoose, BATTLE STYLE SHIFT): YES opens the party screen
    /// (it may be left again), NO lets the foe's next Pokémon come in. Not "Use next POKéMON?"'s run.
    pub shift: bool,
}
/// YES and NO side by side, stopping at their ends.
const NEXT_SHAPE: Shape = firered_native_prototype::list_move::YES_NO;
/// The question's line (battle_message.c sText_UseNextPkmn).
pub(super) const USE_NEXT_LINE: &str = "Use next POKéMON?";

/// The trainer's SHIFT question as FireRed words it (STRINGID_TRAINER1ABOUTTOUSE / sText_EnemyAboutToSwitchPkmn, battle_message.c): its first page
/// names the Pokemon the trainer is about to send out, its last asks the player; "Use next POKéMON?" is only the question after the player's own
/// Pokemon faints.
pub(super) fn shift_pages(trainer: &str, next: &str, player: &str) -> [String; 2] {
    [format!("{trainer} is about to use {}.", next.to_uppercase()), format!("Will {player} change POKéMON?")]
}
/// The line a question shows by itself under the pages above it: "Use next POKéMON?" for the player's own faint, none for the SHIFT question
/// (its words are the two pages).
/// The engine's Modern switch (engine::set_modern): the game's one switch; in this program's tests, the test thread's own, since the tests
/// run side by side and the library they call is built without its own tests' switch (a test that turned Modern on changed another's numbers).
pub(crate) fn engine_set_modern(modern: bool) {
    #[cfg(test)]
    firered_native_prototype::engine::set_modern_on_this_thread(modern);
    #[cfg(not(test))]
    firered_native_prototype::engine::set_modern(modern);
}

fn next_question(ask: &UseNext) -> Option<&'static str> {
    (!ask.shift).then_some(USE_NEXT_LINE)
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
    // BR-9: an egg's name is EGG, whatever it will be (FireRed's GetMonNickname of an egg).
    if m.is_egg {
        return "EGG".into();
    }
    m.nickname.clone().unwrap_or_else(|| data.species_label(m.species))
}

/// Whether the POKéMON button switches: in a battle that uses the player's team (wild or a trainer's alike), not yet
/// over, with someone able to come in. One rule for the button's look and for what it does.
pub(super) fn can_switch(integrated: bool, undecided: bool, someone: bool) -> bool {
    integrated && undecided && someone
}
/// The team slots the player can switch to now: healthy and not the one in battle.
pub(super) fn switch_targets(screen: &Screen, session: &super::persistence::Session) -> Vec<usize> {
    if screen.duel {
        return Vec::new();
    }
    session
        .state
        .party
        .iter()
        .enumerate()
        .filter(|(i, m)| !screen.is_out(*i) && m.hp > 0)
        .map(|(i, _)| i)
        .collect()
}
/// The team slots that have a direct controller button in the chooser, in list order (the nth gets `SEND_BUTTONS[n]`): the
/// Pokemon that can be sent in (not in battle, not fainted, not an egg), or for an item's target every slot. A slot that cannot
/// be sent in has no button, and the buttons go to the ones that can, so none is left over while a Pokemon waits for one.
pub(super) fn direct_slots(screen: &Screen, session: &super::persistence::Session, item: bool) -> Vec<usize> {
    (0..session.state.party.len()).filter(|&slot| item || screen.sendable(slot, session)).collect()
}
impl Screen {
    /// Whether the player's Pokemon in this team slot is in the battle now (both of a double battle's).
    pub(super) fn is_out(&self, slot: usize) -> bool {
        if self.battle.double {
            self.battle.battlers().any(|b| firered_native_prototype::battle::side_of(b) == 0 && self.battle.party_active[b] == slot)
        } else {
            slot == self.party_slot
        }
    }
    /// Whether the chooser can send this slot in: there, not in battle, not fainted, able to battle (an egg is not).
    pub(super) fn sendable(&self, slot: usize, session: &super::persistence::Session) -> bool {
        session.state.party.get(slot).is_some_and(|m| m.hp > 0 && !self.is_out(slot) && firered_native_prototype::battle::Mon::from_pokemon(&self.data, &session.data, m).is_ok())
    }
    /// The pictures the foe's trainer is drawn from, in order: the person the battle is with, then the trainer's own picture (the other way round for a class with a model of its own).
    pub fn foe_specs(&self) -> Vec<&str> {
        // A class with a model of its own (people-models.json `own`: a BIRD KEEPER, not the ROCKER it walks as) is drawn by it, the person's picture second.
        if self.trainer_pic.as_deref().is_some_and(|p| firered_native_prototype::people_models::table().is_own_class(p)) {
            return [self.trainer_pic.as_deref(), self.trainer_graphics.as_deref()].into_iter().flatten().collect();
        }
        [self.trainer_graphics.as_deref(), self.trainer_pic.as_deref()].into_iter().flatten().collect()
    }
    /// The picture of a double battle's second foe person (R-2 D-9), the one list of pictures `foe_trainer_key` reads.
    pub fn foe2_specs(&self) -> Vec<&str> {
        self.trainer_graphics2.as_deref().filter(|_| self.battle.double).into_iter().collect()
    }
    /// A double battle with a second person on the map: the foe's two people both stand on the stage.
    pub fn second_person(&self) -> bool {
        self.battle.double && self.trainer_graphics2.is_some()
    }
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
            duel: false,
            battle,
            data,
            error: String::new(),
            baton_turn: None,
            auto_turn: None,
            double_pick: None,
            sounds: Vec::new(),
            team: None,
            summary_of: None,
            switch_to: None,
            party_slot: 0,
            use_next: None,
            learn: Default::default(),
            evolve_after: Vec::new(),
            opening: Vec::new(),
            about: None,
            trainer_graphics: None,
            trainer_graphics2: None,
            foe_people: Vec::new(),
            after: None,
            caught_nick: None,
            demo: None,
            film: None,
            lesson: None,
            trainer_pic: None,
            modern: false,
            other: None,
            bag: None,
            bag_memory: BagPick::default(),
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
        engine_set_modern(self.modern);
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
        // A double battle has two of the player's battlers (0 and 2).
        let owners: Vec<usize> = if self.battle.double {
            [0usize, 2].into_iter().filter(|&b| b < self.battle.mons.len() && self.battle.party_active[b] == ask.slot).collect()
        } else if ask.slot == self.party_slot {
            vec![0]
        } else {
            Vec::new()
        };
        if !owners.is_empty() {
            if let Ok(fresh) = firered_native_prototype::battle::Mon::from_pokemon(&self.data, data, mon) {
                for b in owners {
                    self.battle.mons[b].moves = fresh.moves.clone();
                    self.battle.mons[b].pp = fresh.pp.clone();
                    // VARIOUS_UPDATE_CHOICE_MOVE_ON_LVL_UP: a CHOICE BAND's hold ends with the move it held to.
                    self.battle.update_choice_after_learning(b);
                }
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
        // A double battle is a trainer's: no ball, and the doll does not work (FireRed's "not the time" line); the flute does.
        let kind = match iu::battle_bag(&session.data, item) {
            iu::BattleBag::Ball | iu::BattleBag::Doll if self.battle.double => iu::BattleBag::NotBuilt,
            other => other,
        };
        let note = match kind {
            iu::BattleBag::ToPokemon => {
                let cursor = if self.battle.double { self.battle.party_active[self.chooser()] } else { self.party_slot };
                self.team = Some(TeamPick { forced: false, cursor, note: None, baton: None, item: Some(item) });
                return;
            }
            iu::BattleBag::StatBooster => {
                let slot = if self.battle.double { self.battle.party_active[self.chooser()] } else { self.party_slot };
                self.use_item_now(item, slot, 0, session);
                return;
            }
            // CH-2: a ball chosen in the BAG is the throw (the one code path of the ball button).
            iu::BattleBag::Ball => match self.throw_ball(item, session) {
                Ok(()) => return,
                Err(e) => e,
            },
            // BattleUseFunc_BerryPouch ("Open"): the pouch's own list, the BAG stays.
            iu::BattleBag::Pouch(p) => {
                if let Some(b) = self.bag.as_mut() {
                    b.pocket = p;
                    b.note = None;
                }
                return;
            }
            // BattleUseFunc_PokeFlute (item_use.c 749-753): the BAG closes and the use is the turn; the flute is a key item and
            // stays in the BAG. The foe's turn follows.
            iu::BattleBag::Flute => {
                let name = super::bag_screen::item_name(&session.data, item);
                let player = session.state.player_name().to_string();
                self.bag = None;
                self.error.clear();
                // In a double battle the flute is the choosing battler's action for the turn, played at its place in the order (everyone in
                // battle wakes: BattleScript_UsePokeFlute); the foe's two choose as the turn plays.
                if self.battle.double {
                    let chooser = self.chooser();
                    self.double_chosen(chooser, DoubleAction::Flute { player, item: name });
                    return;
                }
                match self.battle.use_poke_flute(&player, &name) {
                    Ok(()) => {
                        if let Err(e) = self.battle.enemy_turn(&self.data) {
                            self.error = e;
                        }
                    }
                    Err(e) => self.error = e,
                }
                return;
            }
            // BattleUseFunc_PokeDoll (item_use.c 821-831): a wild battle ends at once as RAN and the item is used up; a trainer's battle
            // is "not the time" (Oak's line), nothing used, no turn.
            iu::BattleBag::Doll => {
                let (player, name) = (session.state.player_name().to_string(), super::bag_screen::item_name(&session.data, item));
                if self.battle.use_escape_item(&player, &name).is_err() {
                    super::bag_screen::cant_use_line(session.state.player_name())
                } else {
                    session.state.bag.remove(&session.data, item, 1);
                    self.bag = None;
                    self.error.clear();
                    return;
                }
            }
            // A battle use FireRed has and the engine does not carry out yet: FireRed's "not the time" line (item_use.c
            // PrintNotTheTimeToUseThat); nothing is used.
            iu::BattleBag::NotBuilt => super::bag_screen::cant_use_line(session.state.player_name()),
            // In the BERRY POUCH FireRed offers USE on every berry, and one with no battle function runs FieldUseFunc_OakStopsYou
            // (berry_pouch.c 1003-1008, 1071-1076): Oak's line, nothing used, no turn.
            iu::BattleBag::NoUse if self.bag.as_ref().is_some_and(|b| super::bag_screen::in_pouch(b.pocket)) => super::bag_screen::cant_use_line(session.state.player_name()),
            // No battle use: FireRed's menu has only CANCEL, after "{item} is selected." (item_menu.c OpenContextMenu).
            iu::BattleBag::NoUse => iu::expand(iu::word(&session.data, "gText_Var1IsSelected"), &super::bag_screen::item_name(&session.data, item), ""),
        };
        if let Some(b) = self.bag.as_mut() {
            b.note = Some(note);
        }
    }
    /// BattleUseFunc_PokeBallEtc (item_use.c 737-747) and the throw it starts (CH-2, CH-3), the one path of the ball
    /// button and of the BAG: with the team and every box full, FireRed's "The BOX is full." comes back (the caller shows
    /// it; nothing is spent, no turn passes); else one ball of that kind leaves the BAG, the BAG closes, and the throw
    /// is the turn's action (Battle::throw_ball: "{PLAYER} used {BALL}!", then the catch, or against a trainer FireRed's
    /// two lines), the foe's turn after a throw that did not end the battle. The ball thrown is the selected one (CH-5, CH-6);
    /// when none of its kind is left the next kind in the pocket's order takes its place.
    fn throw_ball(&mut self, ball: u16, session: &mut super::persistence::Session) -> Result<(), String> {
        if session.state.player_and_storage_full() {
            let text = firered_native_prototype::item_use::word(&session.data, "gText_BoxFull");
            return Err(firered_native_prototype::item_use::expand(text, "", ""));
        }
        let before = battle_items(session, BALL_POCKET);
        let at = before.iter().position(|(id, _)| *id == ball).ok_or("That ball is not in the BAG.")?;
        let name = super::bag_screen::item_name(&session.data, ball);
        let player = session.state.player_name().to_string();
        let thrown = {
            let super::persistence::Session { data, state, .. } = &mut *session;
            if !state.bag.remove(data, ball, 1) {
                return Err("That ball is not in the BAG.".into());
            }
            self.battle.throw_ball(ball, &player, &name)
        };
        match thrown {
            // A throw the rules refuse (the battle says so before it says anything) spends nothing.
            Err(e) => {
                let super::persistence::Session { data, state, .. } = &mut *session;
                let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
                let _ = bag.add(data, events, ball, 1);
                Err(e)
            }
            Ok(caught) => {
                session.state.selected_ball = ball;
                let after = battle_items(session, BALL_POCKET);
                if !after.iter().any(|(id, _)| *id == ball) && !after.is_empty() {
                    session.state.selected_ball = after[at % after.len()].0;
                }
                self.bag = None;
                self.error.clear();
                if caught {
                    // MODERN: the catch is worth the experience of a defeat (BL-3271).
                    self.battle.give_catch_exp(&self.data);
                } else if let Err(e) = self.battle.enemy_turn(&self.data) {
                    self.error = e;
                }
                Ok(())
            }
        }
    }
    /// CH-5 (a): left and right on the battle's row step the selected ball through the kinds carried, in the pocket's
    /// order, wrapping. No turn passes and no ball is thrown; with fewer than two kinds nothing changes.
    fn step_ball(&mut self, forward: bool, session: &mut super::persistence::Session) {
        let list = battle_items(session, BALL_POCKET);
        if list.len() < 2 {
            return;
        }
        let at = list.iter().position(|(id, _)| *id == session.state.selected_ball).unwrap_or(0);
        let to = if forward { (at + 1) % list.len() } else { (at + list.len() - 1) % list.len() };
        session.state.selected_ball = list[to].0;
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
        // The place on the field that holds this party slot: battler 0 in a single battle, either of the player's two in a double.
        let place = if self.battle.double {
            self.battle.battlers().find(|&b| firered_native_prototype::battle::side_of(b) == 0 && self.battle.party_active[b] == slot)
        } else {
            (slot == self.party_slot).then_some(0)
        };
        let active = place.is_some();
        let at = place.unwrap_or(0);
        // The party's data and the battle's: the one in battle is written to its party slot first (FireRed keeps them
        // in step all the time), and what the item changes is changed in both.
        if active {
            self.battle.mons[at].sync_to_pokemon(&mut state.party[slot]);
        }
        let name = party_name_of(data, &state.party[slot]);
        let mut battler = active.then(|| iu::Battler::of(&self.battle.mons[at], self.battle.mist_turns[0], self.battle.split));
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
        // The battler's HP as the bar shows it now: the bar runs from here (BattleScript_ItemRestoreHP's healthbarupdate).
        let shown_before = active.then(|| self.battle.mons[at].hp);
        let hp_full = hp_before == state.party[slot].stats[0];
        let out = iu::apply(data, item, &mut state.party[slot], mv, battler.as_mut());
        if let Some(b) = battler {
            b.write_to(&mut self.battle.mons[at]);
            self.battle.mist_turns[0] = b.mist_turns;
        }
        if !iu::is_flute(data, item) {
            state.bag.remove(data, item, 1);
        }
        state.quest_events.push((firered_native_prototype::quest_log::ev::USED_ITEM, firered_native_prototype::quest_log_events::used_item(item, Some(state.party[slot].species), None).to_vec()));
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
        // FireRed's first battle: OAK's lesson on the first POTION, said before the item's own lines (CompleteWhenChoseItem,
        // battle_controller_oak_old_man.c 385-395: FIRST_BATTLE_MSG_FLAG_HP_RESTORE, 0x4, set once).
        if self.battle.first_battle && self.battle.flags & 4 == 0 && data.ids.get("ITEM_POTION") == Some(&item) {
            self.battle.flags |= 4;
            firered_native_prototype::engine::say_oak(&mut self.battle, "gText_KeepAnEyeOnHP", state.player_name());
        }
        // The HP the item gave runs up the bar at FireRed's pace on its own beat, before the item's line and the foe's turn
        // (BattleScript_ItemRestoreHP: healthbarupdate, datahpupdate, then the message); never left for the next hit's bar to find.
        if self.battle.double {
            // A double battle's item is the chooser's action for the turn: used up now (the bag worked it out), said when its place in the
            // turn's order comes (`Battle::double_item`). A Pokemon on the bench goes back to its place in the party order as it is now.
            let bar = shown_before.zip(place).and_then(|(from, b)| (self.battle.mons[b].hp != from).then_some((b, from, self.battle.mons[b].hp)));
            if place.is_none() {
                if let (Ok(fresh), Some(place)) = (firered_native_prototype::battle::Mon::from_pokemon(&self.data, data, &state.party[slot]), self.battle.party_order[0].get_mut(slot)) {
                    *place = fresh;
                }
            }
            let chooser = self.chooser();
            self.double_chosen(chooser, DoubleAction::Item { lines, bar });
            return;
        }
        if let Some(from) = shown_before {
            let (to, max) = (self.battle.mons[0].hp, self.battle.mons[0].stats[0]);
            if to != from {
                self.battle.show(firered_native_prototype::show::ShowEvent::HealthBarUpdate { side: 0, from, to, max, plays: true });
                self.battle.show(firered_native_prototype::show::ShowEvent::DataHpUpdate { side: 0, from, to, max, substitute: false });
            }
        }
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
    pub(super) fn pick(&mut self, slot: usize, session: &super::persistence::Session) {
        if self.battle.double {
            return self.pick_double(slot, session);
        }
        let Some(team) = self.team.as_mut() else { return };
        let Some(m) = session.state.party.get(slot) else { return };
        team.cursor = slot;
        let name = party_name(session, slot);
        team.note = if m.hp == 0 {
            Some(if m.is_egg { "An EGG can't battle!".to_string() } else { format!("{name} has no energy left to battle!") })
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
    /// A pick in a double battle's chooser, for a place whose Pokemon fainted (Cmd_openpartyscreen, battle_script_commands.c 4800-4870
    /// with PARTY_ACTION_SEND_OUT: no way back): FireRed's refusals, never a Pokemon of the team that is out already (either of the
    /// player's battlers) or one that is down; else the field is asked to send it in (`switch_to`).
    fn pick_double(&mut self, slot: usize, session: &super::persistence::Session) {
        let Some(team) = self.team.as_mut() else { return };
        let Some(m) = session.state.party.get(slot) else { return };
        team.cursor = slot;
        let name = party_name(session, slot);
        let out = self.battle.battlers().any(|b| firered_native_prototype::battle::side_of(b) == 0 && self.battle.party_active[b] == slot);
        // A switch the battler chooses for the turn (not a place filled after a faint): the one the partner picked is not offered twice,
        // and a battler that is trapped cannot leave (HandleTurnActionSelectionState).
        let choosing = !team.forced && self.double_pick.is_some();
        let battler = self.double_pick.as_ref().map_or(0, |p| p.battler);
        let partner_picked = self.double_pick.as_ref().is_some_and(|p| matches!(&p.chosen[(battler / 2) ^ 1], Some(DoubleAction::Switch(s)) if *s == slot));
        team.note = if out {
            Some(format!("{name} is already in battle!"))
        } else if m.hp == 0 {
            Some(if m.is_egg { "An EGG can't battle!".to_string() } else { format!("{name} has no energy left to battle!") })
        } else if firered_native_prototype::battle::Mon::from_pokemon(&self.data, &session.data, m).is_err() {
            Some(format!("{name} can't battle yet."))
        } else if choosing && partner_picked {
            Some(format!("{name} has already been\nselected."))
        } else if choosing {
            self.battle.switch_blocked_double(battler)
        } else {
            None
        };
        if team.note.is_none() {
            self.team = None;
            if choosing {
                // The one coming in is the team's Pokemon as it stands now (experience it got from the bench), as `fill_double_place` has it.
                if let (Ok(fresh), Some(place)) = (firered_native_prototype::battle::Mon::from_pokemon(&self.data, &session.data, m), self.battle.party_order[0].get_mut(slot)) {
                    *place = fresh;
                }
                self.double_chosen(battler, DoubleAction::Switch(slot));
                return;
            }
            self.switch_to = Some((slot, true));
        }
    }
    /// A single battle's turn whose move is chosen for the player (battle_main.c HandleTurnActionSelectionState, 3118-3160): a locked move
    /// (STATUS2_MULTIPLETURNS: a charge's second turn, a rampage, ROLLOUT, UPROAR, BIDE) or a recharge (STATUS2_RECHARGE) skips the whole choice,
    /// so the menu is never asked (ENCORE and STRUGGLE only force the FIGHT choice: the menu stays, and `play` takes the forced move): the turn plays at once with the move the battle holds
    /// (`Battle::play` takes the locked slot whatever is passed). `choosing` is whether the command menu is up (the director has finished the
    /// last turn's lines); each turn is played once. Returns whether it played.
    pub fn auto_move(&mut self, session: &mut super::persistence::Session, choosing: bool) -> bool {
        let free = self.team.is_none() && self.learn.is_empty() && self.bag.is_none() && self.use_next.is_none() && self.item_move.is_none();
        if !(self.active && choosing && free && !self.battle.double && self.battle.safari.is_none() && self.error.is_empty())
            || self.battle.winner.is_some()
            || self.battle.awaiting_pick
            || self.auto_turn == Some(self.battle.turn)
            || !self.battle.menu_skipped(0)
        {
            return false;
        }
        self.auto_turn = Some(self.battle.turn);
        self.act(Action::Move(0), session);
        true
    }
    /// The battler whose move the buttons are for: the one choosing in a double battle (B-2), else battler 0.
    pub(super) fn chooser(&self) -> usize {
        self.double_pick.as_ref().map_or(0, |p| p.battler).min(self.battle.mons.len().saturating_sub(1))
    }
    /// R-2 D-8: the battler whose command is being asked, when a double battle's choices are being made (its card is outlined and its
    /// name is in the prompt).
    pub(super) fn acting(&self) -> Option<usize> {
        self.double_pick.as_ref().filter(|_| self.battle.double && self.battle.winner.is_none()).map(|p| p.battler)
    }
    /// R-2 D-8: the battler the target marker stands on while a move is being aimed (`double_pick.aiming`'s cursor), None when no move
    /// is. The marker is on the card (outlined) now; the stage's own marker under the Pokemon (R-2 D-9) reads this.
    pub(super) fn marked(&self) -> Option<usize> {
        self.double_pick.as_ref().filter(|_| self.battle.double).and_then(|p| p.aiming.as_ref()).map(|(_, cursor, _)| *cursor)
    }
    /// R-2 D-8: the question of a double battle's command bar, FireRed's own line for the battler choosing ("What will PIKACHU do?",
    /// gText_WhatWillPkmnDo), or, with a move picked whose target is being chosen, who the move is aimed at. `ui`: a controller is in use, `back` and `pick` name its buttons.
    pub(super) fn double_question(&self, ui: bool, back: &str, pick: &str) -> Option<String> {
        let p = self.double_pick.as_ref().filter(|_| self.battle.double && self.battle.winner.is_none())?;
        let name = |b: usize| self.battle.mons[b].name.clone();
        Some(match &p.aiming {
            Some((slot, cursor, _)) => {
                let mv = self.battle.mons[p.battler].moves.get(*slot).map_or_else(String::new, |m| battle_move_label(m));
                let keys = if ui { format!("D-pad: Aim   {pick}: Pick   {back}: Back") } else { "Arrows: Aim   Space: Pick   Shift: Back".to_string() };
                format!("{} uses {mv} on {}?   {keys}", name(p.battler), name(*cursor))
            }
            None => {
                let can_go_back = p.battler == 2 && !self.battle.absent[0];
                let keys = match (ui, can_go_back) {
                    (true, true) => format!("{back}: Back"),
                    (false, true) => "Shift: Back".to_string(),
                    _ => String::new(),
                };
                format!("What will {} do?   {keys}", name(p.battler))
            }
        })
    }
    /// B-2: the turn's choices begin with battler 0 (battle_main.c 3097-3390). A place with nobody in it, and one whose move is
    /// chosen for it (a locked move, ENCORE, STRUGGLE), are settled without asking; when both are, the turn plays at once.
    pub(super) fn double_begin(&mut self) {
        self.double_pick = Some(DoublePick { battler: 0, chosen: [None, None], aiming: None });
        self.double_advance();
    }
    fn double_advance(&mut self) {
        let Some(mut pick) = self.double_pick.take() else { return };
        for b in [0usize, 2] {
            if pick.chosen[b / 2].is_some() {
                continue;
            }
            if self.battle.absent[b] || self.battle.mons[b].hp == 0 {
                pick.chosen[b / 2] = Some(DoubleAction::Nothing);
            } else if self.battle.double_auto(b) {
                pick.chosen[b / 2] = Some(DoubleAction::Move { slot: 0, target: None });
            } else {
                pick.battler = b;
                self.double_pick = Some(pick);
                return;
            }
        }
        self.double_play(pick);
    }
    /// Both of the player's choices are made: the foe's two decide (B-11), then the turn plays. A turn that stops at a faint waits in
    /// the battle for the field (`field_screen::double_in_battle`); one that cannot start (a refusal) says why and the choices begin
    /// again.
    fn double_play(&mut self, pick: DoublePick) {
        let [Some(first), Some(second)] = pick.chosen else { return };
        self.battle.player_picks = [None; 4];
        if let DoubleAction::Switch(slot) = first {
            self.battle.player_picks[0] = Some(slot);
        }
        if let DoubleAction::Switch(slot) = second {
            self.battle.player_picks[2] = Some(slot);
        }
        let foes = match self.battle.foe_double_choices(&self.data) {
            Ok(foes) => foes,
            Err(e) => {
                self.error = e;
                self.double_pick = Some(DoublePick { battler: 0, chosen: [None, None], aiming: None });
                return;
            }
        };
        let [left, right] = foes;
        if let Err(e) = self.battle.play_double(&self.data, [first, left, second, right]) {
            if !self.battle.double_turn_waiting() {
                self.error = e;
                self.double_pick = Some(DoublePick { battler: 0, chosen: [None, None], aiming: None });
            }
        }
    }
    /// A move picked for the battler choosing (HandleInputChooseMove): FireRed's refusals first, then the move's aim.
    fn double_move(&mut self, slot: usize) {
        let Some(pick) = self.double_pick.clone() else { return };
        if pick.aiming.is_some() {
            return;
        }
        let b = pick.battler;
        if slot >= self.battle.mons[b].moves.len() {
            return;
        }
        if self.battle.mons[b].pp[slot] == 0 {
            self.error = "That move has no PP".into();
            return;
        }
        if let Some(line) = self.battle.move_refusal(b, slot) {
            self.error = line;
            return;
        }
        match self.battle.aim_for(b, slot) {
            Aim::Fixed(target) => self.double_chosen(b, DoubleAction::Move { slot, target: Some(target) }),
            Aim::Choose { cursor, list } => {
                if let Some(p) = self.double_pick.as_mut() {
                    p.aiming = Some((slot, cursor, list));
                }
            }
        }
    }
    /// Whether a double battle's turn is asking a battler for its command (a move's target is not being aimed): the Team and Bag buttons act.
    fn double_choosing(&self) -> bool {
        self.integrated && self.battle.winner.is_none() && self.double_pick.as_ref().is_some_and(|p| p.aiming.is_none())
    }
    fn double_chosen(&mut self, battler: usize, action: DoubleAction) {
        if let Some(p) = self.double_pick.as_mut() {
            p.chosen[battler / 2] = Some(action);
            p.aiming = None;
        }
        self.double_advance();
    }
    /// The target cursor moves to the next place that can be picked (HandleInputChooseTarget 355-436: LEFT and UP go back through the
    /// list, RIGHT and DOWN forward).
    fn double_cycle(&mut self, forward: bool) {
        let Some((_, cursor, list)) = self.double_pick.as_mut().and_then(|p| p.aiming.as_mut()) else { return };
        let at = list.iter().position(|&i| i == *cursor).unwrap_or(0);
        let len = list.len().max(1);
        let to = if forward { (at + 1) % len } else { (at + len - 1) % len };
        if let Some(&next) = list.get(to) {
            *cursor = next;
        }
    }
    /// A on a target (HandleInputChooseTarget 338-345).
    fn double_confirm(&mut self) {
        let Some(pick) = self.double_pick.clone() else { return };
        let Some((slot, cursor, _)) = pick.aiming else { return };
        self.double_chosen(pick.battler, DoubleAction::Move { slot, target: Some(cursor) });
    }
    /// B: from the target back to the move (346-354); from the right battler's move back to the left one's choice, when that place
    /// is in use (B_ACTION_CANCEL_PARTNER, 288-304 and battle_main.c 3349-3360).
    pub(super) fn double_back(&mut self) {
        let Some(pick) = self.double_pick.as_mut() else { return };
        if pick.aiming.is_some() {
            pick.aiming = None;
        } else if pick.battler == 2 && !self.battle.absent[0] {
            // An item is used up when it is chosen (the bag has worked it out): that choice cannot be taken back.
            if matches!(pick.chosen[0], Some(DoubleAction::Item { .. })) {
                return;
            }
            pick.chosen = [None, None];
            pick.battler = 0;
            self.double_advance();
        }
    }
    /// The keys of a double battle's choices that the buttons do not have: the target cursor (arrows, A to confirm, B back) and B from
    /// the right battler's move. True when the key was taken.
    pub(super) fn double_keys(&mut self, keys: &ButtonInput<KeyCode>) -> bool {
        let Some((aiming, battler)) = self.double_pick.as_ref().map(|p| (p.aiming.is_some(), p.battler)) else { return false };
        let back = keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft);
        if aiming {
            if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowUp) {
                self.double_cycle(false);
            } else if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::ArrowDown) {
                self.double_cycle(true);
            } else if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                self.double_confirm();
            } else if back {
                self.double_back();
            }
            return true;
        }
        if back && battler == 2 {
            self.double_back();
            return true;
        }
        false
    }
    /// The Safari Zone game's menu (battle_controller_safari.c; BALL, BAIT, ROCK, RUN): the place pressed, 0 to 3. The player's action comes
    /// first, then the foe's turn (it flees or watches) unless the battle is over.
    fn safari_act(&mut self, place: usize, session: &mut super::persistence::Session) {
        if self.battle.winner.is_some() {
            self.error = "The battle has already ended!".into();
            return;
        }
        let player = session.state.player_name().to_string();
        let done = match place {
            0 => {
                if session.state.player_and_storage_full() {
                    self.error = firered_native_prototype::item_use::expand(firered_native_prototype::item_use::word(&session.data, "gText_BoxFull"), "", "");
                    return;
                }
                self.battle.safari_ball(&player).map(|_| ())
            }
            1 => self.battle.safari_bait(&player),
            2 => self.battle.safari_rock(&player),
            _ => self.battle.safari_run(),
        };
        match done {
            Err(e) => self.error = e,
            Ok(()) if self.battle.winner.is_none() => {
                if let Err(e) = self.battle.safari_foe_turn() {
                    self.error = e;
                }
            }
            Ok(()) => {}
        }
    }
    /// Which of the battle's menus are open, and what each has selected, as two texts: the shape (which menus), and the cursors. The BAG's
    /// pocket is told apart, for it has its own sound (item_menu.c: SE_BAG_POCKET against SE_BAG_CURSOR).
    pub(super) fn selection(&self) -> (String, String, usize) {
        let shape = format!(
            "{}{}{}{}{}{}",
            u8::from(self.use_next.is_some()),
            u8::from(self.learn.front().is_some_and(|a| a.confirm.is_some())),
            u8::from(!self.learn.is_empty()),
            u8::from(self.item_move.is_some()),
            u8::from(self.team.is_some()),
            u8::from(self.bag.is_some())
        );
        let cursors = format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.use_next.as_ref().map(|u| u.cursor),
            self.learn.front().map(|a| (a.cursor, a.confirm)),
            self.item_move.as_ref().map(|m| m.cursor),
            self.team.as_ref().map(|t| t.cursor),
            self.bag.as_ref().map(|b| b.cursors),
            self.double_pick.as_ref().and_then(|p| p.aiming.as_ref()).map(|(_, c, _)| *c)
        );
        (shape, cursors, self.bag.as_ref().map_or(0, |b| b.pocket))
    }
    /// The sounds the battle's menus owe this frame: the player's choices (`asked`) and, while the same menus are open, a moved cursor (SE_SELECT) or
    /// a changed pocket of the BAG (SE_BAG_POCKET) or row (SE_BAG_CURSOR). `seen` is what the last frame had.
    pub(super) fn heard(&mut self, seen: &mut (String, String, usize)) -> Vec<&'static str> {
        let mut out = std::mem::take(&mut self.sounds);
        let now = self.selection();
        if now.0 == seen.0 {
            if self.bag.is_some() && now.2 != seen.2 {
                out.push("bag.pocket");
            } else if now.1 != seen.1 {
                out.push(if self.bag.is_some() { "bag.cursor" } else { "menu.cursor" });
            }
        }
        *seen = now;
        out
    }
    /// The player's own press of a button or key: the choice is heard (SE_SELECT), then the action is taken. Automatic actions (a locked move) use `act`.
    pub(super) fn asked(&mut self, action: Action, session: &mut super::persistence::Session) {
        self.sounds.push("menu.confirm");
        self.act(action, session);
    }
    pub(super) fn act(&mut self, action: Action, session: &mut super::persistence::Session) {
        self.error.clear();
        // MG-4: a lit MEGA EVOLUTION is for the move chosen next: going to the team, the bag, a ball, running or back out puts it out.
        if matches!(action, Action::Team | Action::Bag | Action::Run | Action::Catch | Action::Reset | Action::Close) {
            self.battle.mega_choose(false);
        }
        if self.battle.safari.is_some() {
            match action {
                Action::Move(place) => self.safari_act(place.min(3), session),
                Action::Catch => self.safari_act(0, session),
                Action::Run => self.safari_act(3, session),
                _ => {}
            }
            return;
        }
        match action {
            // A double battle's switch and item are the battler's choice for the turn (`DoubleAction::Switch`, `DoubleAction::Item`).
            Action::Team if self.battle.double => {
                if self.double_choosing() && self.team.is_none() && self.bag.is_none() && !self.duel {
                    if let Some(&first) = switch_targets(self, session).first() {
                        self.team = Some(TeamPick { forced: false, cursor: first, note: None, baton: None, item: None });
                    }
                }
            }
            Action::Bag if self.battle.double => {
                if self.double_choosing() && self.team.is_none() && self.bag.is_none() && !self.duel {
                    self.bag = Some(BagPick { note: None, ..self.bag_memory.clone() });
                }
            }
            Action::Move(slot) if self.battle.double => self.double_move(slot),
            Action::Mega => {
                if self.battle.winner.is_none() && self.team.is_none() && self.bag.is_none() {
                    self.battle.mega_choose(!self.battle.mega.choice[0]);
                }
            }
            // The "Pokémon" button: the chooser, when there is someone to switch to (D-42), in every battle
            // that uses the player's team, a trainer's as much as a wild one. (It was wild battles only, from the
            // time trainer battles did not use the team; the button was drawn and did nothing: the owner, playing
            // 0.10.1 against BUG CATCHER RICK: "Pkmn switching doesn't work in battle".)
            Action::Team => {
                if can_switch(self.integrated, self.battle.winner.is_none(), !switch_targets(self, session).is_empty()) && self.team.is_none() {
                    if let Some(&first) = switch_targets(self, session).first() {
                        self.team = Some(TeamPick { forced: false, cursor: first, note: None, baton: None, item: None });
                    }
                }
            }
            Action::Bag => {
                if self.integrated && !self.duel && self.battle.winner.is_none() && self.team.is_none() {
                    self.bag = Some(BagPick { note: None, ..self.bag_memory.clone() });
                }
            }
            // B in the BERRY POUCH's list is back in the KEY ITEMS; in a pocket the BAG closes.
            Action::BagBack => match self.bag.as_mut() {
                Some(b) if super::bag_screen::in_pouch(b.pocket) => {
                    b.pocket = 1;
                    b.note = None;
                }
                _ => self.bag = None,
            },
            Action::BagItem(i) => {
                let Some(pick) = self.bag.clone() else { return };
                let list = battle_items(session, pick.pocket);
                let at = pick.cursor().min(list.len().saturating_sub(1)) / BAG_PAGE * BAG_PAGE + i;
                if let Some(&(item, _)) = list.get(at) {
                    self.choose_item(item, session);
                }
            }
            Action::Slot(slot) if self.team.as_ref().is_some_and(|t| t.item.is_some()) => self.pick_for_item(slot, session),
            Action::Slot(slot) => self.pick(slot, session),
            Action::Forget(choice) if self.item_move.is_some() => {
                // An HM's move stays: the line, and the choice is still open.
                if let Some((m, mon)) = self.item_move.as_ref().zip(session.state.party.get(self.item_move.as_ref().map_or(0, |m| m.slot))) {
                    if choice < 4 && firered_native_prototype::learn::forget_refusal(&session.data, mon, choice).is_some() {
                        self.error = firered_native_prototype::learn::HM_MOVE_CANT_BE_FORGOTTEN.to_string();
                        let _ = m;
                        return;
                    }
                }
                let Some(m) = self.item_move.take() else { return };
                // The fifth button is CANCEL: back to the BAG, nothing used.
                if choice < 4 {
                    self.use_item_now(m.item, m.slot, choice, session);
                }
            }
            // One press of a move's button picks it and asks to confirm (FireRed's forgetting cannot be undone); "Do not learn" answers at once.
            Action::Forget(choice) if choice < 4 && !self.learn.is_empty() => {
                // An HM's move stays: the line, and the choice is still open.
                let held = self.learn.front().and_then(|a| session.state.party.get(a.slot));
                if held.is_some_and(|mon| firered_native_prototype::learn::forget_refusal(&session.data, mon, choice).is_some()) {
                    self.error = firered_native_prototype::learn::HM_MOVE_CANT_BE_FORGOTTEN.to_string();
                    return;
                }
                if let Some(ask) = self.learn.front_mut() {
                    ask.cursor = choice;
                    ask.confirm = Some((choice, true));
                }
            }
            Action::Forget(choice) => self.answer_learn(choice, session),
            Action::UseNext(yes) if self.learn.front().is_some_and(|a| a.confirm.is_some()) => {
                let picked = self.learn.front_mut().and_then(|a| a.confirm.take());
                if let (true, Some((choice, _))) = (yes, picked) {
                    self.answer_learn(choice, session);
                }
            }
            Action::UseNext(yes) => {
                if let Some(u) = self.use_next.as_mut().filter(|u| u.answer.is_none()) {
                    u.answer = Some(yes);
                }
            }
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
            // The lesson's FIGHT is shown, never pressed: the lesson plays itself.
            Action::Fight => {}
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
            // CH-4, CH-5: the ball button always throws the selected ball, at one press. With no ball it does nothing; a
            // trainer's battle has no such button.
            Action::Catch => {
                if !self.battle.is_wild {
                } else if self.battle.winner.is_some() {
                    self.error = "The battle has already ended!".into();
                } else if let Some((ball, _)) = selected_ball(session) {
                    if let Err(e) = self.throw_ball(ball, session) {
                        self.error = e;
                    }
                }
            }
            Action::BallPrev | Action::BallNext => {
                if self.battle.is_wild && self.battle.winner.is_none() {
                    self.step_ball(action == Action::BallNext, session);
                }
            }
        }
        if let Some(b) = &self.bag {
            self.bag_memory = b.remembered();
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
/// FireRed's battle text box always holds two lines: the box is this tall (two lines of BATTLE_LINE at its line height) whether the
/// message has one line or two, so the panel does not jump when a message goes from one to the other. A rare third line grows it.
pub(super) fn log_box_height(lines: usize) -> f32 {
    lines.max(2) as f32 * super::ui_tokens::BATTLE_LINE.size * super::ui_tokens::DIALOGUE_LINE
}
/// The padding the battle text box has over the stage (the flat panel has none): it is outside the box's `log_box_height` (the box is
/// content-sized), so the box is two lines of text high inside its padding, never the padding's share less (a second line that did not fit was
/// drawn under the command bar and lost).
pub(super) fn log_box_padding(on: bool) -> UiRect {
    if on {
        let (across, down) = super::ui_tokens::BATTLE_TEXT_PAD;
        UiRect::axes(px(across), px(down))
    } else {
        UiRect::ZERO
    }
}
/// Seconds the box takes to grow for a third line and to ease back.
const LOG_BOX_EASE: f32 = 0.12;
/// Eases the box's height to the lines the message really has (never under two): the text is laid out at its own line height, so its
/// laid-out height is the number of lines.
pub(super) fn log_box_fit(time: Res<Time<Real>>, log: Query<&ComputedNode, With<Log>>, mut boxes: Query<&mut Node, With<LogBox>>) {
    let (Ok(text), Ok(mut node)) = (log.single(), boxes.single_mut()) else { return };
    let line = super::ui_tokens::BATTLE_LINE.size * super::ui_tokens::DIALOGUE_LINE;
    let lines = ((text.size().y * text.inverse_scale_factor() / line) - 0.01).ceil().max(0.) as usize;
    let want = log_box_height(lines);
    let now = if let Val::Px(h) = node.height { h } else { want };
    let next = if (want - now).abs() < 0.25 { want } else { now + (want - now) * (time.delta_secs() / LOG_BOX_EASE).min(1.) };
    if Val::Px(next) != node.height {
        node.height = px(next);
    }
}
/// The chooser's controls, in a quiet pill of their own under the message box (not inside the question).
#[derive(Component)]
pub(super) struct ChooserHint;
#[derive(Component)]
pub(super) struct ChooserHintText;
#[derive(Component)]
/// A battle box's text: (battler, false) the name and level line, (battler, true) your own Pokemon's HP line. The battler is
/// FireRed's number: 0 the player's left, 1 the foe's left, 2 the player's right, 3 the foe's right (R-2 S-1).
pub(super) struct MonLabel(usize, bool);
/// The parts the cards stand in (R-2 D-8): the row (255 px high in the flat panel), a half of it (the player's, the foe's: each holds
/// the left battler's card above the right battler's) and a card (by battler).
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CardPart {
    Row,
    Half(usize),
    Card(usize),
}
/// Where a battle box's status badge stands, beside its level line: always its full size, so the box and the HP line
/// stay where they are when a status comes or goes (BL-3224). 0 to 3 are the four cards (by battler), `CHOOSER_BADGES` and up the
/// team chooser's rows.
#[derive(Component)]
pub(super) struct BadgeSlot(usize);
/// Where the team chooser's badge slots begin: after the four cards'.
const CHOOSER_BADGES: usize = 4;
/// CM-2: the small Poke Ball left of the foe's name when the POKeDEX has its kind as caught; shown with or without a status.
#[derive(Component)]
pub(super) struct CaughtMark;
/// A bar's fill: 0 to 3 a card's HP bar (by battler), `EXP_BARS` + battler the experience bar of the player's battler 0 or 2.
#[derive(Component)]
pub(super) struct HpBar(usize);
const EXP_BARS: usize = 4;
#[derive(Component)]
pub(super) struct MonImage(pub(super) usize);
#[derive(Component)]
pub(super) struct ButtonLabel(Action);
/// The PP part of a move button ("  PP 33/35"): a span of the button's one line of text, smaller than the name and coloured by FireRed's state.
#[derive(Component)]
pub(super) struct PpSpan(Action);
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
    /// CH-5 (a): the small arrows each side of the ball button, which step the selected ball back and forward.
    BallPrev,
    BallNext,
    Run,
    Reset,
    Close,
    /// "Pokémon": open the team chooser (D-42).
    Team,
    /// A slot in the team chooser.
    Slot(usize),
    /// "Forget which move?": 0-3 a move, 4 "Do not learn" (BL-2967).
    Forget(usize),
    /// "Use next POKéMON?": true YES, false NO.
    UseNext(bool),
    /// The BAG (0.10.0 S-7): its button, a row of its list (one page of BAG_PAGE), and BACK.
    Bag,
    BagItem(usize),
    BagBack,
    /// MG-4: the MEGA EVOLUTION button, there while the Pokemon in battle can Mega Evolve (`Battle::mega_offer`). Pressing it lights it
    /// (again, puts it out); the move chosen next confirms it.
    Mega,
    /// The old man's lesson menu's FIGHT (FIGHT, BAG, POKeMON and RUN, battle_controller_oak_old_man.c 1818, gText_BattleMenu): shown there as FireRed shows it, never pressed
    /// (the lesson plays itself), and in no other battle.
    Fight,
}
/// The height of the row the cards stand in on the flat panel (a double battle keeps it: the stage's camera rules read the room the
/// cards leave).
pub(super) const ROW_H: f32 = 255.;
/// R-2 D-8: a double battle's cards. Each half holds two, one above the other, 121 px high with a 96 px picture (the row's 255 px
/// less the gap, halved), the same type, bars and badges; over the 3D stage the cards are the compact ones of a single battle, a
/// little tighter.
pub(super) const DOUBLE_GAP: f32 = 13.;
pub(super) const DOUBLE_IMAGE: f32 = 96.;
pub(super) const DOUBLE_PAD: f32 = 12.;
/// The outline of the card of the battler choosing, and of the card the target marker is on.
const ACTOR_OUTLINE: Color = super::ui_tokens::SKY;
const TARGET_OUTLINE: Color = super::ui_tokens::GOLD;
/// How the cards are laid out for a battle: over the flat panel or over the stage (`stage`), a single or a double. The one place
/// that says it: the stage's `hud_style` applies it, and the layout test measures it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CardGeometry {
    /// A half's width (the flat panel's 50 % each; over the stage the cards' own 360 px).
    pub half_width: Val,
    /// The gap between a half's two cards.
    pub gap: f32,
    /// The padding of a card, all round.
    pub pad: f32,
    /// A card's picture, square (hidden over the stage).
    pub image: f32,
}
pub(super) fn card_geometry(stage: bool, double: bool) -> CardGeometry {
    match (stage, double) {
        (false, false) => CardGeometry { half_width: percent(50), gap: 0., pad: 16., image: 192. },
        (true, false) => CardGeometry { half_width: px(360), gap: 0., pad: 12., image: 192. },
        (false, true) => CardGeometry { half_width: percent(50), gap: DOUBLE_GAP, pad: DOUBLE_PAD, image: DOUBLE_IMAGE },
        (true, true) => CardGeometry { half_width: px(360), gap: 6., pad: 10., image: DOUBLE_IMAGE },
    }
}
/// Where a card's lines stand in the card: on the flat panel the picture beside them is as tall as the card and the lines are centred on
/// it; over the stage (no picture) the lines start at the card's top. The two single-battle cards are one height (each fills its half), and
/// the foe's has fewer lines than the player's, so centred its name stood lower than the player's (the owner's find, 0.17.3: "this enemy pkmn
/// name and my pkmn name aren't level horizontally"); from the top both names are on one line.
pub(super) fn card_align(stage: bool) -> AlignItems {
    if stage { AlignItems::FlexStart } else { AlignItems::Center }
}
/// The height of the two stacked cards of a half over the stage (R-2 D-8's own numbers: a card's lines, its padding, the gap): the
/// player's (a name line, an HP line, the bars) and the foe's. The stage's camera keeps a Pokemon under a column of cards below it.
pub(super) fn stage_stack_heights() -> [f32; 2] {
    use super::ui_tokens as t;
    let g = card_geometry(true, true);
    let own = 2. * t::BATTLE_BADGE_LINE + 12. + 12. + 12. + t::EXP_BAR_H;
    let foe = t::BATTLE_BADGE_LINE + 12. + 12.;
    [2. * (own + 2. * g.pad) + g.gap, 2. * (foe + 2. * g.pad) + g.gap]
}
/// A card by battler is shown when the battle has that battler and its place is not left empty (B-8: nobody left for it; while the
/// director is playing a turn (`playing`) the cards show what it plays, so a place stays until its faint has been seen).
pub(super) fn card_shown(battle: &Battle, battler: usize, playing: bool) -> bool {
    // The Safari Zone game has no Pokemon of the player's in it: no card for battler 0 (and the foe's alone stands).
    battler < battle.mons.len() && !(battler == 0 && battle.safari.is_some()) && (playing || !battle.absent.get(battler).copied().unwrap_or(false))
}
/// Each card's display and outline (R-2 D-8): the places in use show their card, the battler choosing has its card outlined, and the
/// card the target marker is on has the marker's outline.
/// Seconds a fainted Pokemon's card takes to slide out, and to slide back in with the next send-out.
const CARD_SLIDE: f32 = 0.2;
/// Where a card's slide has got to (0 on screen, 1 gone), moved by the time the card is gone for, eased: FireRed's healthbox goes when the
/// fainted Pokemon's sprite has left the screen (FreeMonSpriteAfterFaintAnim: SetHealthboxSpriteInvisible) and comes back with the next
/// send-out (SetHealthboxSpriteVisible), never staying up with an empty bar.
pub(super) fn card_slide(now: f32, gone: bool, dt: f32) -> f32 {
    (now + if gone { dt } else { -dt } / CARD_SLIDE).clamp(0., 1.)
}
/// Where a card goes as it leaves, in percent of its width: by its own side's edge. Ours stand the other way round from FireRed's
/// boxes: the player's half is at the left, the foe's at the right.
pub(super) fn card_leaves(b: usize) -> f32 {
    if b % 2 == 1 { 110. } else { -110. }
}
pub(super) fn cards(
    screen: Res<Screen>,
    director: Res<super::battle_director::Director>,
    time: Res<Time<Real>>,
    mut slide: Local<[f32; 4]>,
    mut cards: Query<(&CardPart, &mut Node, &mut Outline, &mut UiTransform, &mut Visibility)>,
) {
    if !screen.active {
        *slide = [0.; 4];
        return;
    }
    let (actor, marked) = (screen.acting(), screen.marked());
    for (part, mut node, mut outline, mut moved, mut visibility) in &mut cards {
        let CardPart::Card(b) = *part else { continue };
        // The card of a Pokemon that has fainted and is gone from the stage slides out toward its side's edge (yours to the left, the foe's
        // to the right), stays out of sight (its place kept, nothing around it moves) until the next send-out, and slides back in.
        let gone = director.player.gone.get(b).copied().unwrap_or(false);
        let share = card_slide(slide[b], gone, time.delta_secs());
        slide[b] = share;
        let eased = share * share * (3. - 2. * share);
        let away = Val2::percent(card_leaves(b) * eased, 0.);
        if moved.translation != away {
            moved.translation = away;
        }
        // (A trainer's Pokemon that has not been sent out yet has no card: the ball row comes first.)
        let seen = if super::battle_director::card_away(&director, screen.integrated, screen.demo.is_some(), b, share) { Visibility::Hidden } else { Visibility::Inherited };
        if *visibility != seen {
            *visibility = seen;
        }
        // (The director plays a turn while it is directing and the buttons are not up.)
        let playing = director.directing() && !director.choosing();
        let display = if card_shown(&screen.battle, b, playing) { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        // A card whose partner place is empty keeps its own height and the top of its column: it does not stretch over the space the
        // empty place left (a blank box with the marker's outline).
        let partner_shown = card_shown(&screen.battle, b ^ 2, playing);
        let (grow, margin) = if partner_shown || !screen.battle.double { (1., if b >= 2 { UiRect::top(Val::Auto) } else { UiRect::ZERO }) } else { (0., UiRect::ZERO) };
        if node.flex_grow != grow {
            node.flex_grow = grow;
        }
        if node.margin != margin {
            node.margin = margin;
        }
        let want = if marked == Some(b) {
            TARGET_OUTLINE
        } else if actor == Some(b) {
            ACTOR_OUTLINE
        } else {
            Color::NONE
        };
        if outline.color != want {
            outline.color = want;
        }
    }
}
/// What the battle's buttons say besides a move's or a Pokémon's name: in capitals, as FireRed writes its
/// own choices (owner: "Do what pkmn actual uses", D-185; FireRed's own lower-case e with an accent kept).
const CHOICES: [&str; 6] = ["POKéMON", "BALL", "RUN", "RESTART", "RETURN", "DO NOT LEARN"];
/// The three choosers the battle shows in place of its actions are grids of three equal columns, laid out by
/// `parts::choice_node` from these same values that move them (BL-3244): the team's slots (two rows of three) and the four
/// moves with "Do not learn" (a PP item's move chooser is the same one). Arrows move along the cells, and they stop at their
/// ends.
const SLOT_SHAPE: Shape = Shape::Grid(2);
/// FireRed's party menu (party_menu.c, the six-slot layout): the lead stands large on the left, the other five in a column on
/// the right. The arrows move by that picture: right or down from the lead to the top of the column, left from the column to the
/// lead, up and down along the column (up from the top of it to the lead); the ends stop.
pub(super) fn slot_step(cursor: usize, len: usize, d: firered_native_prototype::list_move::Dir) -> usize {
    use firered_native_prototype::list_move::Dir;
    let to = match (cursor, d) {
        (0, Dir::Right | Dir::Down) => 1,
        (0, _) => 0,
        (_, Dir::Left) => 0,
        (c, Dir::Up) => c - 1,
        (c, Dir::Down) => c + 1,
        (c, Dir::Right) => c,
    };
    to.min(len.saturating_sub(1))
}
/// What the chooser says of a Pokemon when its stats are asked for: its name and level, its HP and five stats (FireRed's
/// SKILLS order: attack, defense, special attack, special defense, speed) and its moves.
pub(super) fn summary_text(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    let moves: Vec<String> = m.moves.iter().filter(|&&id| id != 0).map(|&id| super::pokemon_screen::move_name(data, id)).collect();
    format!(
        "{} Lv{}  HP {}/{}  ATTACK {}  DEFENSE {}  SP. ATK {}  SP. DEF {}  SPEED {}  MOVES {}",
        party_name_of(data, m), m.level, m.hp, m.stats[0], m.stats[1], m.stats[2], m.stats[4], m.stats[5], m.stats[3], moves.join(", ")
    )
}
/// The five cards of "Forget which move?" stand in one row, so the arrows that move the highlight are the row's.
const LEARN_SHAPE: Shape = Shape::Row;
/// The four moves and "Do not learn", shown instead of the actions while a move waits (BL-2967).
#[derive(Component)]
pub(super) struct LearnRow;
/// "Forget which move?"'s compare panel: two columns, FORGET (the focused old move) and LEARN (the new one).
#[derive(Component)]
pub(super) struct ForgetPanel;
/// The control hint's bar under the five cards, in the game's bottom-bar look.
#[derive(Component)]
pub(super) struct ForgetBar;
#[derive(Component)]
pub(super) struct ForgetHint;
/// The NEW tag on the new move's card.
#[derive(Component)]
pub(super) struct ForgetTag;
/// What a text of the compare panel says.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ForgetField {
    Head,
    Name,
    Type,
    Numbers,
    Line,
}
/// A text of one column (0 FORGET, 1 LEARN) of the compare panel.
#[derive(Component)]
pub(super) struct ForgetText(usize, ForgetField);
/// The PP at the end of a column's numbers row: its own span, coloured by the PP's fraction as a move button's is.
#[derive(Component)]
pub(super) struct ForgetPp(usize);
/// The type badge of a column.
#[derive(Component)]
pub(super) struct ForgetBadge(usize);

/// The cards of "Forget which move?": taller than a battle button (two lines of words), the words a size down.
pub(super) const FORGET_CARD_H: f32 = 72.;
pub(super) const FORGET_CARD_FONT: f32 = 16.;
/// The compare panel's measures: the padding in the box, the gap between the columns, the type sizes, and how many lines the
/// description may take (the room is kept for them, so the two columns stay aligned).
pub(super) const FORGET_PAD: f32 = 14.;
pub(super) const FORGET_COLUMN_GAP: f32 = 18.;
pub(super) const FORGET_NAME_SIZE: f32 = 22.;
pub(super) const FORGET_NUMBERS_SIZE: f32 = 17.;
pub(super) const FORGET_LINE_SIZE: f32 = 16.;
pub(super) const FORGET_LINE_ROWS: usize = 3;
#[cfg(test)]
/// The width one column of the compare panel has for its text, in a window `window` wide whose panel has `pad` on each side.
pub(super) fn forget_column_width(window: f32, pad: f32) -> f32 {
    (window - 2. * pad - 2. * FORGET_PAD - FORGET_COLUMN_GAP) / 2.
}
#[cfg(test)]
/// The width a card's words have, in the same window: the card (five in a row), less its padding and the key's glyph.
pub(super) fn forget_card_text_width(window: f32, pad: f32) -> f32 {
    use super::ui_tokens as t;
    (window - 2. * pad - 4. * t::GAP_PANEL_BUTTONS) / 5. - 2. * 14. - t::GLYPH - 10.
}

/// YES and NO of "Use next POKéMON?", shown instead of the actions while it is asked.
#[derive(Component)]
pub(super) struct NextRow;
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
    battle_button_high(row, action, label, super::ui_tokens::BATTLE_BUTTON_HEIGHT);
}
/// The height of a card in the team chooser and the gap between them: all six alike.
const SLOT_H: f32 = 44.;
const SLOT_GAP: f32 = 8.;
fn battle_button_high(row: &mut ChildSpawnerCommands, action: Action, label: &str, height: f32) {
    use super::ui_tokens as t;
    let card = matches!(action, Action::Forget(_));
    let mut e = row.spawn((
        Button,
        action,
        Node { height: px(if card { FORGET_CARD_H } else { height }), min_width: px(0), padding: UiRect::axes(px(14), px(if card { 6 } else { 12 })), column_gap: px(10), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(t::BATTLE_BUTTON),
        BorderRadius::all(px(t::BATTLE_BUTTON_RADIUS)),
    ));
    // A card's edge: the choice's is white, the new move's amber (`forget_panel` colours it).
    if card {
        e.insert(Outline::new(px(3), px(0), Color::NONE));
    }
    e.with_children(|button| {
        button
            .spawn((
                KeyCap(action),
                Node { min_width: px(t::GLYPH), height: px(t::GLYPH), align_items: AlignItems::Center, justify_content: JustifyContent::Center, display: Display::None, ..default() },
                BackgroundColor(t::ON_ACCENT),
                BorderRadius::all(px(t::GLYPH / 2.)),
            ))
            .with_child((KeyText(action), Text::new(""), TextFont { font_size: 14., ..default() }, TextColor(t::INK)));
        button.spawn((ButtonLabel(action), ButtonSpoken::default(), Text::new(label), TextFont { font_size: if card { FORGET_CARD_FONT } else { 18. }, ..default() }, TextColor(super::ui_tokens::BATTLE_INK)))
            .with_child((PpSpan(action), TextSpan::new(""), TextFont { font_size: if card { FORGET_CARD_FONT } else { 18. } * super::ui_tokens::BATTLE_PP_SCALE, ..default() }, TextColor(super::ui_tokens::BATTLE_INK)));
        // The new move's card is set apart by its own colour only; it never says NEW (owner, 2026-12-05).
        // The team chooser's status badge (BL-3224), after the words; slots 2 and up of the badge slots.
        if let Action::Slot(s) = action {
            button.spawn((BadgeSlot(CHOOSER_BADGES + s), Node { width: px(super::ui_tokens::CHOOSER_BADGE_H * super::ui_tokens::BADGE_ASPECT), height: px(super::ui_tokens::CHOOSER_BADGE_H), flex_shrink: 0., align_items: AlignItems::Center, ..default() }));
        }
    });
}
pub(super) fn setup(mut c: Commands, server: Res<AssetServer>) {
    c.spawn((Panel,GlobalZIndex(200),Node {
        position_type:PositionType::Absolute,width:percent(100),height:percent(100),
        flex_direction:FlexDirection::Column,padding:UiRect::all(px(28)),row_gap:px(12),
        display:Display::None,..default()
    },BackgroundColor(super::ui_tokens::BATTLE_GROUND)))
    .with_children(|panel| {
        panel.spawn((Header,Text::new(panel_title(false)),TextFont{font_size:28.,..default()},TextColor(super::ui_tokens::BATTLE_INK)));
        panel.spawn((Subtitle,Text::new(""),TextFont{font_size:17.,..default()},TextColor(super::ui_tokens::BATTLE_INK_SOFT)));
        panel.spawn((CardPart::Row,Node{width:percent(100),height:px(ROW_H),column_gap:px(24),..default()})).with_children(|row| {
            // Two halves, the player's and the foe's; each holds the left battler's card above the right battler's (FireRed stacks its
            // boxes so, battle_interface.c 737-754). A single battle shows the first card of each half alone, which fills it.
            for side in 0..2usize {
                row.spawn((CardPart::Half(side),Node{width:percent(50),flex_direction:FlexDirection::Column,..default()})).with_children(|half| {
                    for index in [side, side + 2] {
                        let name = if side == 0 { "charmander" } else { "squirtle" };
                        let own = index % 2 == 0;
                        half.spawn((CardPart::Card(index),Node{width:percent(100),flex_grow:1.,padding:UiRect::all(px(16)),column_gap:px(16),align_items:AlignItems::Center,margin:if index >= 2 { UiRect::top(Val::Auto) } else { UiRect::ZERO },display:if index >= 2 { Display::None } else { Display::Flex },..default()},BackgroundColor(super::ui_tokens::BATTLE_CARD_FILL),BorderRadius::all(px(super::ui_tokens::BATTLE_CARD_RADIUS)),Outline::new(px(3),px(0),Color::NONE))).with_children(|card| {
                            card.spawn((MonImage(index),ImageNode::new(server.load(format!("battle/{name}.png"))),Node{width:px(192),height:px(192),..default()}));
                            card.spawn(Node{flex_direction:FlexDirection::Column,flex_grow:1.,row_gap:px(12),..default()}).with_children(|info| {
                                // The text lines stand as one block, as the one text did before (no gap); the badge sits right after
                                // "Lv. N" in a slot with no height of its own, so the box is exactly as tall as with the text alone.
                                info.spawn(Node{flex_direction:FlexDirection::Column,..default()}).with_children(|lines| {
                                    lines.spawn(Node{column_gap:px(10),align_items:AlignItems::FlexStart,..default()}).with_children(|line| {
                                        if index==1 {
                                            line.spawn((CaughtMark,ImageNode::default(),Node{width:px(22),height:px(22),margin:UiRect::top(px(2)),flex_shrink:0.,display:Display::None,..default()}));
                                        }
                                        line.spawn((MonLabel(index,false),Node{height:px(super::ui_tokens::BATTLE_BADGE_LINE),..default()},Text::new(""),TextFont{font_size:22.,..default()},TextColor(super::ui_tokens::BATTLE_CARD_INK)));
                                        line.spawn((BadgeSlot(index),Node{width:px(super::ui_tokens::BATTLE_BADGE_H*super::ui_tokens::BADGE_ASPECT),height:px(0),margin:UiRect::top(px(super::ui_tokens::BATTLE_BADGE_LINE/2.)),flex_shrink:0.,align_items:AlignItems::Center,..default()}));
                                    });
                                    if own {
                                        lines.spawn((MonLabel(index,true),Node{height:px(super::ui_tokens::BATTLE_BADGE_LINE),..default()},Text::new(""),TextFont{font_size:22.,..default()},TextColor(super::ui_tokens::BATTLE_CARD_INK)));
                                    }
                                });
                                info.spawn((Node{width:percent(100),height:px(12),..default()},BackgroundColor(super::ui_tokens::BATTLE_CARD_TRACK),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS)))).with_children(|track| {
                                    track.spawn((HpBar(index),Node{width:percent(100),height:percent(100),..default()},BackgroundColor(super::ui_tokens::HP_OK),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS))));
                                });
                                // WS-7: your own Pokemon's experience bar (the fill is HpBar(EXP_BARS + battler), drawn with the HP bars); a
                                // double battle's right battler has one too.
                                if own {
                                    info.spawn((Node{width:percent(100),height:px(super::ui_tokens::EXP_BAR_H),..default()},BackgroundColor(super::ui_tokens::BATTLE_CARD_TRACK),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS)))).with_children(|track| {
                                        track.spawn((HpBar(EXP_BARS + index),Node{width:percent(0),height:percent(100),..default()},BackgroundColor(super::ui_tokens::SKY),BorderRadius::all(px(super::ui_tokens::BATTLE_BAR_RADIUS))));
                                    });
                                }
                            });
                        });
                    }
                });
            }
        });
        panel.spawn((Status,Text::new(""),TextFont{font_size:17.,..default()},TextColor(super::ui_tokens::BATTLE_INK_SOFT)));
        panel.spawn((LogBox,Node{height:px(log_box_height(2)),flex_shrink:0.,box_sizing:bevy::ui::BoxSizing::ContentBox,..default()},BackgroundColor(Color::NONE),BorderRadius::all(px(super::ui_tokens::BATTLE_BOX_RADIUS)))).with_children(|b| {
            b.spawn((Log,Node{align_self:AlignSelf::FlexStart,..default()},Text::new(""),TextFont{font_size:super::ui_tokens::BATTLE_LINE.size,..default()}.with_line_height(bevy::text::LineHeight::RelativeToFont(super::ui_tokens::DIALOGUE_LINE)),TextColor(super::ui_tokens::BATTLE_INK_LOG)));
        });
        // "Forget which move?"'s compare panel (BL-3290): FORGET and LEARN, two columns of the same parts, the words filled by `forget_panel`.
        panel
            .spawn((
                ForgetPanel,
                // The compare panel gives way (clips) when the room is short, so the buttons under it stay on the screen above the bar.
                Node { display: Display::None, column_gap: px(FORGET_COLUMN_GAP), padding: UiRect::all(px(FORGET_PAD)), margin: UiRect::bottom(px(10)), flex_shrink: 1., min_height: px(0), overflow: Overflow::clip(), ..default() },
                BackgroundColor(super::ui_tokens::BATTLE_INFO_FILL.with_alpha(super::ui_tokens::BATTLE_GLASS)),
                BorderRadius::all(px(super::ui_tokens::BATTLE_BOX_RADIUS)),
            ))
            .with_children(|both| {
                for side in 0..2usize {
                    both.spawn(Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|col| {
                        col.spawn((ForgetText(side, ForgetField::Head), Text::new(""), TextFont { font_size: 14., ..default() }, TextColor(super::ui_tokens::BATTLE_INK_SOFT)));
                        col.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, height: px(30), ..default() }).with_children(|name| {
                            name.spawn((ForgetText(side, ForgetField::Name), Text::new(""), TextFont { font_size: FORGET_NAME_SIZE, ..default() }, TextColor(super::ui_tokens::BATTLE_INK_LOG)));
                            name.spawn((ForgetBadge(side), Node { height: px(super::ui_tokens::TYPE_CHIP_H), padding: UiRect::horizontal(px(super::ui_tokens::TYPE_CHIP_PAD)), align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::NONE), BorderRadius::all(px(super::ui_tokens::TYPE_CHIP_H / 2.))))
                                .with_child((ForgetText(side, ForgetField::Type), Text::new(""), TextFont { font_size: super::ui_tokens::TYPE_CHIP.size, ..default() }, TextColor(Color::WHITE)));
                        });
                        col.spawn((ForgetText(side, ForgetField::Numbers), Text::new(""), TextFont { font_size: FORGET_NUMBERS_SIZE, ..default() }, TextColor(super::ui_tokens::BATTLE_INK)))
                            .with_child((ForgetPp(side), TextSpan::new(""), TextFont { font_size: FORGET_NUMBERS_SIZE, ..default() }, TextColor(super::ui_tokens::BATTLE_INK)));
                        col.spawn(Node { min_height: px(FORGET_LINE_ROWS as f32 * FORGET_LINE_SIZE * super::ui_tokens::DIALOGUE_LINE), ..default() })
                            .with_child((ForgetText(side, ForgetField::Line), Text::new(""), TextFont { font_size: FORGET_LINE_SIZE, ..default() }, TextColor(super::ui_tokens::BATTLE_INK_SOFT)));
                    });
                }
            });
        // The controls' bar, in the game's bottom-bar look the other screens and "Forget which move?" (work/forget-move-ui) have.
        panel.spawn((ChooserHint, Node { position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: px(0), height: px(super::ui_tokens::PROMPT_H), padding: UiRect::horizontal(px(super::ui_tokens::MARGIN)), align_items: AlignItems::Center, justify_content: JustifyContent::End, display: Display::None, ..default() }, BackgroundColor(super::ui_tokens::BAR))).with_child((ChooserHintText, Text::new(""), TextFont { font_size: super::ui_tokens::PROMPT.size, ..default() }, TextColor(super::ui_tokens::ON_ACCENT)));
        // The row takes the height its wrapped lines need (never a fixed one: a second line was cut off below the screen); the
        // message box above it gives way, so every line of buttons is on the screen.
        // The command bar is two rows by meaning, never by width (D-467): the moves above, every other command below (the ball
        // and its arrows first, then BAG, POKéMON, RUN, as FireRed's menu reads). A row never wraps: its buttons share the width
        // equally and shrink together. `command_rows` says which button stands in which row.
        panel.spawn((ActionRow,Node{flex_direction:FlexDirection::Column,row_gap:px(super::ui_tokens::BATTLE_BAR_GAP),..default()})).with_children(|bar| {
            // Both rows are grids of equal columns, packed from the left (`fit_command_bar` sets how many); a cell holds one
            // button, the ball's cell the ball with its two arrows. Which cells there are is `BAR_CELLS`, the one table.
            for (n, cells) in BAR_CELLS.iter().enumerate() {
                bar.spawn((BarRow(n), Node { display: Display::Grid, grid_template_columns: RepeatedGridTrack::flex(MIN_COLUMNS as u16, 1.), column_gap: px(10), height: px(super::ui_tokens::BATTLE_BUTTON_HEIGHT), ..default() })).with_children(|row| {
                    for cell in cells.iter() {
                        match cell {
                            Cell::Button(action) => battle_button(row, *action, cell_label(*action)),
                            Cell::Ball => {
                                row.spawn((BallCell, Node { column_gap: px(10), min_width: px(0), ..default() })).with_children(|group| {
                                    battle_button(group, Action::BallPrev, "<");
                                    // A column, so the ball's own button takes the whole width the cell leaves it between the arrows.
                                    group.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1., flex_basis: px(0), min_width: px(0), ..default() }).with_children(|middle| battle_button(middle, Action::Catch, cell_label(Action::Catch)));
                                    battle_button(group, Action::BallNext, ">");
                                });
                            }
                        }
                    }
                });
            }
        });
        // The team chooser (D-42): one button per slot, in two rows of three.
        // Six equal cards, two columns of three, as the arrows step them (`SLOT_SHAPE`, across then down): slots 0, 2, 4 on the left
        // and 1, 3, 5 on the right. A slot with no Pokemon is an empty card of the same size, so the grid stays even.
        panel.spawn((SlotRow, Node { display: Display::None, column_gap: px(SLOT_GAP), flex_shrink: 0., ..default() })).with_children(|row| {
            for first in 0..2 {
                row.spawn(Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, row_gap: px(SLOT_GAP), ..default() }).with_children(|column| {
                    for slot in (first..6).step_by(2) {
                        battle_button_high(column, Action::Slot(slot), "", SLOT_H);
                    }
                });
            }
        });
        // The BAG (0.10.0 S-7): one page of its list, then BACK.
        panel.spawn((BagRow,Node{column_gap:px(10),flex_wrap:FlexWrap::Wrap,row_gap:px(8),display:Display::None,flex_shrink:0.,..default()})).with_children(|row| {
            for i in 0..BAG_PAGE {
                battle_button(row, Action::BagItem(i), "");
            }
            battle_button(row, Action::BagBack, "");
        });
        // "Use next POKéMON?": YES and NO.
        panel.spawn((NextRow, Node { display: Display::None, flex_shrink: 0., ..super::ui_parts::choice_node(NEXT_SHAPE) })).with_children(|row| {
            battle_button(row, Action::UseNext(true), "");
            battle_button(row, Action::UseNext(false), "");
        });
        // "Forget which move?" (BL-2967): the four moves, then "Do not learn".
        // One row of five equal cards, the new move's the far right.
        panel
            .spawn((LearnRow, Node { display: Display::None, flex_shrink: 0., grid_template_columns: RepeatedGridTrack::minmax(5, MinTrackSizingFunction::Px(0.), MaxTrackSizingFunction::Fraction(1.)), ..super::ui_parts::choice_node(Shape::Grid(5)) }))
            .with_children(|row| {
                for choice in 0..5 {
                    let action = Action::Forget(choice);
                    battle_button(row, action, "");
                }
            });
        // The control hint, in the game's bottom prompt bar look (ui_parts::prompt_bar): across the screen's foot, dark, right-aligned.
        panel
            .spawn((
                ForgetBar,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    bottom: px(0),
                    height: px(super::ui_tokens::PROMPT_H),
                    padding: UiRect::horizontal(px(super::ui_tokens::MARGIN)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::End,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(super::ui_tokens::BAR),
            ))
            .with_child((ForgetHint, Text::new(""), TextFont { font_size: super::ui_tokens::PROMPT.size, ..default() }, TextColor(super::ui_tokens::ON_ACCENT)));
    });
}

/// "Forget which move?"'s compare panel, its control hint, the NEW tag and the cards' edges (BL-3290). Shown while the question is up.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn forget_panel(
    screen: Res<Screen>,
    director: Res<super::battle_director::Director>,
    session: Res<super::persistence::Session>,
    pad: Res<super::gamepad::Pad>,
    mut panel: Query<&mut Node, (With<ForgetPanel>, Without<ForgetBar>, Without<ForgetTag>, Without<LearnRow>)>,
    mut bar: Query<&mut Node, (With<ForgetBar>, Without<ForgetPanel>, Without<ForgetTag>, Without<LearnRow>)>,
    mut tag: Query<&mut Node, (With<ForgetTag>, Without<ForgetPanel>, Without<ForgetBar>, Without<LearnRow>)>,
    mut row: Query<&mut Node, (With<LearnRow>, Without<ForgetPanel>, Without<ForgetBar>, Without<ForgetTag>)>,
    mut texts: Query<(&ForgetText, &mut Text, &mut TextColor), (Without<ForgetHint>, Without<ForgetPp>)>,
    mut pps: Query<(&ForgetPp, &mut TextSpan, &mut TextColor), Without<ForgetText>>,
    mut badges: Query<(&ForgetBadge, &mut BackgroundColor), Without<Button>>,
    mut hint: Query<&mut Text, (With<ForgetHint>, Without<ForgetText>)>,
    mut edges: Query<(&Action, &mut Outline), With<Button>>,
) {
    use super::ui_tokens as t;
    use bevy::input::gamepad::GamepadButton as Gb;
    let ask = if screen.active && screen.integrated && director.choosing() { screen.learn.front() } else { None };
    let compare = ask.and_then(|ask| session.state.party.get(ask.slot).map(|m| super::pokemon_screen::forget_compare(&session.data, m, ask.move_id, ask.cursor)));
    let display = if compare.is_some() { Display::Flex } else { Display::None };
    for mut node in panel.iter_mut().chain(bar.iter_mut()).chain(tag.iter_mut()) {
        if node.display != display {
            node.display = display;
        }
    }
    // The bar stands over the cards' row, which leaves it its room.
    let lift = if compare.is_some() { px(t::PROMPT_H) } else { px(0) };
    for mut node in &mut row {
        if node.margin.bottom != lift {
            node.margin.bottom = lift;
        }
    }
    // The edges: white round the choice, amber round the new move's card; none when the question is not up.
    let cursor = ask.map(|a| a.cursor);
    for (action, mut outline) in &mut edges {
        let Action::Forget(choice) = action else { continue };
        let want = match cursor {
            Some(c) if c == *choice => t::BATTLE_EDGE_PICKED,
            Some(_) if *choice == 4 => t::BATTLE_EDGE_NEW,
            _ => Color::NONE,
        };
        if outline.color != want {
            outline.color = want;
        }
    }
    let Some(compare) = compare else { return };
    let ui = pad.shows_pad();
    for (ForgetText(side, field), mut text, mut colour) in &mut texts {
        let facts = if *side == 0 { compare.forget.as_ref() } else { Some(&compare.learn) };
        let (words, ink) = match (field, facts) {
            (ForgetField::Head, _) => ((if *side == 0 { "FORGET" } else { "LEARN" }).to_string(), t::BATTLE_INK_SOFT),
            (ForgetField::Name, Some(f)) => (f.name.clone(), t::BATTLE_INK_LOG),
            (ForgetField::Name, None) => ("Nothing is forgotten".to_string(), t::BATTLE_INK_LOG),
            (ForgetField::Type, Some(f)) => (t::TYPE_NAMES[f.ty.min(18)].to_string(), t::on_colour(t::TYPE_COLOURS[f.ty.min(18)])),
            (ForgetField::Type, None) => (String::new(), Color::NONE),
            (ForgetField::Numbers, Some(f)) => (f.numbers_before_pp(), t::BATTLE_INK),
            (ForgetField::Numbers, None) => (String::new(), t::BATTLE_INK),
            (ForgetField::Line, Some(f)) => (f.line.clone(), t::BATTLE_INK_SOFT),
            (ForgetField::Line, None) => (compare.kept.clone(), t::BATTLE_INK_SOFT),
        };
        if text.0 != words {
            text.0 = words;
        }
        if colour.0 != ink {
            colour.0 = ink;
        }
    }
    for (ForgetPp(side), mut span, mut colour) in &mut pps {
        let facts = if *side == 0 { compare.forget.as_ref() } else { Some(&compare.learn) };
        let (words, ink) = facts.map_or((String::new(), t::BATTLE_INK), |f| (format!("   PP {}", f.pp), t::pp_colour(t::pp_state(f.pp_pair.0, f.pp_pair.1), true, t::BATTLE_INK)));
        if span.0 != words {
            span.0 = words;
        }
        if colour.0 != ink {
            colour.0 = ink;
        }
    }
    for (ForgetBadge(side), mut bg) in &mut badges {
        let want = if *side == 0 { compare.forget.as_ref() } else { Some(&compare.learn) }.map_or(Color::NONE, |f| t::TYPE_COLOURS[f.ty.min(18)]);
        if bg.0 != want {
            bg.0 = want;
        }
    }
    // The controls, as the game's bottom bar says them (the pad's own names while a pad was used last).
    let confirming = ask.is_some_and(|a| a.confirm.is_some());
    let keys = if confirming {
        if ui { format!("{}: YES or NO   {}: OK   {}: NO", NEXT_SHAPE.keys(true), pad.name(Gb::South), pad.name(Gb::East)) } else { "Left/Right + Space: OK   1 YES  2 NO   Shift: NO".to_string() }
    } else if ui {
        format!("{}: choose   {}: confirm   or press a move's button", LEARN_SHAPE.keys(true), pad.name(Gb::South))
    } else {
        format!("{}: choose   Space: confirm   or press 1-5 for that move   Shift: do not learn", LEARN_SHAPE.keys(false))
    };
    for mut text in &mut hint {
        if text.0 != keys {
            text.0 = keys.clone();
        }
    }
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
    // The chooser's stats are shown only while the chooser is open (BL-3266).
    if screen.team.is_none() && screen.summary_of.is_some() {
        screen.summary_of = None;
    }
    if !screen.active || p.menu || screen.demo.is_some() || screen.lesson.is_some() || screen.film.is_some() {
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
    if screen.use_next.as_ref().is_some_and(|u| u.answer.is_none()) {
        // "Use next POKéMON?": 1 YES, 2 NO; or left and right with Space (D-pad and A); Shift or Esc (B) is NO, as FireRed's
        // yes/no box has it.
        let mut chosen = if keys.just_pressed(KeyCode::Digit1) {
            Some(true)
        } else if keys.just_pressed(KeyCode::Digit2) || keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
            Some(false)
        } else {
            None
        };
        if let Some(u) = screen.use_next.as_mut() {
            if let Some(d) = super::menu_repeat::arrow(&keys) {
                u.cursor = NEXT_SHAPE.step(u.cursor, 2, d, Wrap::Stops);
            }
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                chosen = Some(u.cursor == 0);
            }
        }
        if let Some(yes) = chosen {
            screen.asked(Action::UseNext(yes), &mut session);
        }
    } else if screen.learn.front().is_some_and(|a| a.confirm.is_some()) {
        // "Forget <MOVE>?": 1 YES, 2 NO; left and right with Space (D-pad and A); Shift or Esc (B) is NO.
        let mut chosen = if keys.just_pressed(KeyCode::Digit1) {
            Some(true)
        } else if keys.just_pressed(KeyCode::Digit2) || keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
            Some(false)
        } else {
            None
        };
        if let Some(ask) = screen.learn.front_mut() {
            if let Some((choice, yes)) = ask.confirm {
                if let Some(d) = super::menu_repeat::arrow(&keys) {
                    ask.confirm = Some((choice, NEXT_SHAPE.step(usize::from(!yes), 2, d, Wrap::Stops) == 0));
                }
                if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                    chosen = Some(yes);
                }
            }
        }
        if let Some(yes) = chosen {
            screen.asked(Action::UseNext(yes), &mut session);
        }
    } else if !screen.learn.is_empty() {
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
            if let Some(d) = super::menu_repeat::arrow(&keys) {
                ask.cursor = LEARN_SHAPE.step(ask.cursor, 5, d, Wrap::Stops);
            }
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
                ask.cursor = 4;
            }
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                chosen = Some(ask.cursor);
            }
        }
        if let Some(choice) = chosen {
            screen.asked(Action::Forget(choice), &mut session);
        }
    } else if let Some(pick) = screen.item_move.clone() {
        // A PP item's move (0.10.0 S-7): 1-4 choose it, 5 or Shift cancels; or arrows and Space.
        const DIGITS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        if let Some(m) = screen.item_move.as_mut() {
            if let Some(d) = super::menu_repeat::arrow(&keys) {
                m.cursor = LEARN_SHAPE.step(m.cursor, 5, d, Wrap::Stops);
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
            screen.asked(Action::Forget(choice), &mut session);
        }
    } else if let Some(team) = screen.team.clone() {
        let len = session.state.party.len().max(1);
        const DIGITS: [KeyCode; 6] =
            [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        // A controller's direct button names the nth Pokemon the chooser has a button for.
        if let Some(n) = super::gamepad::SEND_JUMP.iter().position(|k| keys.just_pressed(*k)) {
            chosen = direct_slots(&screen, &session, team.item.is_some()).get(n).copied();
        }
        // The stats are shown until the next press (BL-3266): that press only closes them.
        if screen.summary_of.is_some() && !keys.pressed(KeyCode::KeyI) && keys.get_just_pressed().next().is_some() {
            screen.summary_of = None;
            return;
        }
        if let (Some(d), Some(t)) = (super::menu_repeat::arrow(&keys), screen.team.as_mut()) {
            let to = slot_step(t.cursor, len, d);
            if to != t.cursor {
                t.cursor = to;
                t.note = None;
            }
        }
        if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
            chosen = screen.team.as_ref().map(|t| t.cursor);
        }
        // LT (I) held with a Pokemon's button shows that Pokemon's stats and sends nothing in.
        if keys.pressed(KeyCode::KeyI) {
            if let Some(slot) = chosen.take().filter(|&s| s < len) {
                screen.summary_of = Some(slot);
                if let Some(t) = screen.team.as_mut() {
                    t.cursor = slot;
                }
            }
        }
        if !team.forced && (keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft)) {
            screen.team = None;
            return;
        }
        if let Some(slot) = chosen {
            screen.asked(Action::Slot(slot), &mut session);
        }
    } else if screen.bag.is_some() {
        // The BAG (CH-1): 1-6 use the item on that row of the page, up and down move through the pocket's list, left and
        // right change the pocket (as the field BAG does), Space uses the highlighted one, Shift or Esc goes back.
        const DIGITS: [KeyCode; BAG_PAGE] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
        let pocket = screen.bag.as_ref().map_or(0, |b| b.pocket);
        let len = battle_items(&session, pocket).len();
        let mut chosen = DIGITS.iter().position(|k| keys.just_pressed(*k));
        if let Some(b) = screen.bag.as_mut() {
            let at = b.pocket;
            b.cursors[at] = b.cursors[at].min(len.saturating_sub(1));
            let before = (b.pocket, b.cursors[at]);
            if len > 0 && keys.just_pressed(KeyCode::ArrowUp) {
                b.cursors[at] = (b.cursors[at] + len - 1) % len;
            } else if len > 0 && keys.just_pressed(KeyCode::ArrowDown) {
                b.cursors[at] = (b.cursors[at] + 1) % len;
            } else if super::bag_screen::in_pouch(b.pocket) {
                // A pouch is one list: no pockets to change (B goes back).
            } else if keys.just_pressed(KeyCode::ArrowLeft) {
                b.pocket = next_pocket(&session, b.pocket, BAG_POCKETS - 1);
            } else if keys.just_pressed(KeyCode::ArrowRight) {
                b.pocket = next_pocket(&session, b.pocket, 1);
            }
            if (b.pocket, b.cursors[b.pocket]) != before {
                b.note = None;
            }
            if (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter)) && len > 0 {
                chosen = Some(b.cursors[at] % BAG_PAGE);
            }
        }
        if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::ShiftLeft) {
            screen.asked(Action::BagBack, &mut session);
        } else if let Some(i) = chosen {
            screen.asked(Action::BagItem(i), &mut session);
        }
        if let Some(b) = screen.bag.as_ref() {
            screen.bag_memory = b.remembered();
        }
    } else if screen.integrated && screen.battle.double && screen.double_keys(&keys) {
        // B-2: the target being picked, or B back to the left battler's choice.
    } else {
        let action = if keys.just_pressed(KeyCode::Digit6) {
            Some(Action::Team)
        } else if keys.just_pressed(KeyCode::Digit7) {
            Some(Action::Bag)
        } else {
            battle_key(&keys, &screen)
        };
        if let Some(a) = action {
            screen.asked(a, &mut session);
        }
    }
    for (interaction, action, mut color) in &mut interactions {
        color.0 = match interaction {
            Interaction::Hovered => super::ui_tokens::BATTLE_BUTTON_PICKED,
            _ if *action == Action::Mega && screen.battle.mega.choice[0] => super::ui_tokens::BATTLE_BUTTON_PICKED,
            _ => super::ui_tokens::BATTLE_BUTTON,
        };
        if *interaction == Interaction::Pressed {
            screen.asked(*action, &mut session);
        }
    }
}

/// A direct button on "Forget which move?": one press lights that move and picks it (the confirm asks next). Returns the
/// highlight and whether it is picked.
pub(super) fn forget_jump(_cursor: usize, to: usize) -> (usize, bool) {
    (to, true)
}

/// The action a key asks for outside the team chooser.
fn battle_key(keys: &ButtonInput<KeyCode>, screen: &Screen) -> Option<Action> {
    if keys.just_pressed(KeyCode::Digit1) {
        Some(Action::Move(0))
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(Action::Move(1))
    } else if keys.just_pressed(KeyCode::Digit3) {
        if screen.battle.safari.is_some()
            || screen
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
    } else if keys.just_pressed(KeyCode::KeyM) {
        Some(Action::Mega)
    } else if keys.just_pressed(KeyCode::KeyC) {
        Some(Action::Catch)
    } else if keys.just_pressed(KeyCode::ArrowLeft) {
        Some(Action::BallPrev)
    } else if keys.just_pressed(KeyCode::ArrowRight) {
        Some(Action::BallNext)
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
pub(super) fn button_exists(action: Action, own_moves: usize, is_wild: bool, integrated: bool, party: usize, mega: bool, safari: bool) -> bool {
    let _ = party;
    // The Safari Zone game's menu is FireRed's four: BALL, BAIT, ROCK, RUN (battle_message.c gText_SafariZoneMenu): the moves' four
    // places, and nothing else (the party, the BAG, the ball's arrows and the practice battle's buttons are not there).
    if safari {
        return matches!(action, Action::Move(slot) if slot < own_moves);
    }
    match action {
        Action::Move(slot) => slot < own_moves,
        // The ball's quick button is for a wild battle: a trainer's battle has no such cell (the owner: its button read just "-"); a ball
        // may still be thrown at a trainer's Pokemon through the BAG (CT-5: "The TRAINER blocked the BALL!"). Running is for a wild one.
        Action::Catch | Action::BallPrev | Action::BallNext => is_wild,
        Action::Run => is_wild,
        // MG-4: only while a Mega Evolution is on offer.
        Action::Mega => mega,
        // The old man's lesson menu alone has FIGHT (`lesson_button_exists`).
        Action::Fight => false,
        Action::Team => integrated,
        Action::Reset | Action::Close => !integrated,
        // The chooser always has its six cards; the ones with no Pokémon are drawn empty, so the grid stays even.
        Action::Slot(slot) => slot < 6,
        Action::Forget(_) => true,
        Action::UseNext(_) => integrated,
        Action::Bag | Action::BagItem(_) | Action::BagBack => integrated,
    }
}
/// How many of the first row's places the battle has: the chooser's moves, or in the Safari Zone game the menu's four (BALL, BAIT,
/// ROCK, RUN), which stand in the moves' places and take their keys.
pub(super) fn command_moves(screen: &Screen) -> usize {
    if screen.battle.safari.is_some() { SAFARI_MENU.len() } else { screen.battle.mons[screen.chooser()].moves.len() }
}
/// The Safari Zone game's menu, in FireRed's order (gText_SafariZoneMenu: "BALL BAIT / ROCK RUN"), one word per place of the first row.
pub(super) const SAFARI_MENU: [&str; 4] = ["SAFARI BALL", "BAIT", "ROCK", "RUN"];
/// One cell of the command bar's grid (D-467): a button, or the ball's button with its two arrows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Cell {
    Button(Action),
    Ball,
}
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::Move(i) => write!(f, "Move({i})"),
            Action::Catch => f.write_str("Catch"),
            Action::BallPrev => f.write_str("BallPrev"),
            Action::BallNext => f.write_str("BallNext"),
            Action::Run => f.write_str("Run"),
            Action::Team => f.write_str("Team"),
            Action::Bag => f.write_str("Bag"),
            Action::Mega => f.write_str("Mega"),
            Action::Fight => f.write_str("Fight"),
            Action::Reset => f.write_str("Reset"),
            Action::Close => f.write_str("Close"),
            _ => f.write_str("Action"),
        }
    }
}
/// Every cell the bar can have, in its two rows by meaning (D-467): the moves above; below, RUN first at the left (the owner,
/// BL-3257: RUN and the ball's place swapped), BAG, POKéMON, the ball's quick button (with its arrows), and the practice battle's RESTART and RETURN. `setup` spawns
/// these and `command_cells` picks the ones a battle has: one table, one rule (`button_exists`).
pub(super) const BAR_CELLS: [&[Cell]; 2] = [
    &[Cell::Button(Action::Move(0)), Cell::Button(Action::Move(1)), Cell::Button(Action::Move(2)), Cell::Button(Action::Move(3))],
    &[Cell::Button(Action::Fight), Cell::Button(Action::Mega), Cell::Button(Action::Run), Cell::Button(Action::Bag), Cell::Button(Action::Team), Cell::Ball, Cell::Button(Action::Reset), Cell::Button(Action::Close)],
];
/// The grid never has fewer columns than this: a trainer's two buttons sit under the first two moves, never stretched.
pub(super) const MIN_COLUMNS: usize = 4;
/// What a cell's button says before the battle fills it in (the key, then the words).
fn cell_label(action: Action) -> &'static str {
    match action {
        Action::Move(0) => "1 Move 1",
        Action::Move(1) => "2 Move 2",
        Action::Move(2) => "3 Move 3",
        Action::Move(3) => "4 Move 4",
        Action::Catch => "C BALL",
        Action::Run => "5 RUN",
        Action::Team => "6 POKéMON",
        Action::Bag => "7 BAG",
        Action::Mega => "M MEGA EVOLUTION",
        Action::Fight => "FIGHT",
        Action::Reset => "R RESTART",
        _ => "Esc RETURN",
    }
}
/// The old man's menu (the scripted lesson): FIGHT, BAG, POKeMON and RUN as FireRed draws them (battle_controller_oak_old_man.c 1818, gText_BattleMenu): the FIGHT, BAG, POKeMON and RUN buttons (his moves are not the
/// player's and his ball is thrown by the script), and while his BAG is open its items and its back button. `draw` and `fit_command_bar` both read this.
pub(super) fn lesson_button_exists(action: Action, bagging: bool) -> bool {
    matches!(action, Action::Fight | Action::Bag | Action::Team | Action::Run) || (bagging && matches!(action, Action::BagItem(_) | Action::BagBack))
}
/// A cell exists only when something in it does (the same `button_exists` that shows and hides every button).
pub(super) fn command_cells(own_moves: usize, is_wild: bool, integrated: bool, party: usize, mega: bool, safari: bool) -> [Vec<Cell>; 2] {
    let has = |c: &&Cell| match c {
        Cell::Button(a) => button_exists(*a, own_moves, is_wild, integrated, party, mega, safari),
        Cell::Ball => button_exists(Action::Catch, own_moves, is_wild, integrated, party, mega, safari),
    };
    [BAR_CELLS[0].iter().filter(has).copied().collect(), BAR_CELLS[1].iter().filter(has).copied().collect()]
}
/// How many columns the button of the second row `cell` takes: in a trainer's battle (no ball's cell, no RUN) the commands share the
/// row, BAG and POKéMON half each; a wild battle's and the practice battle's cells take one column each. A row whose cells do not
/// divide the columns evenly keeps one column each, packed from the left.
pub(super) fn cell_span(row: usize, cells: &[Vec<Cell>; 2], columns: usize, is_wild: bool) -> u16 {
    let n = cells[row].len();
    if row == 1 && !is_wild && n > 0 && columns % n == 0 { (columns / n) as u16 } else { 1 }
}
/// The columns both rows share: the larger row's count, and never under `MIN_COLUMNS`.
pub(super) fn grid_columns(rows: &[Vec<Cell>; 2]) -> usize {
    rows.iter().map(Vec::len).max().unwrap_or(0).max(MIN_COLUMNS)
}
/// The font size every label of the bar uses (one size for all cells): FireRed-sized 18 while the longest label fits its cell,
/// stepping down a point at a time until it does (never under 10). A label's width is its characters' at 0.6 of the size, plus
/// the key's glyph and the padding of its button.
pub(super) fn label_size(cell_width: f32, longest_chars: f32) -> f32 {
    use super::ui_tokens as t;
    let room = cell_width - 2. * t::BATTLE_BUTTON_PAD - t::GLYPH - t::BATTLE_BUTTON_GAP;
    (10..=18).rev().map(|s| s as f32).find(|s| longest_chars * s * 0.6 <= room).unwrap_or(10.)
}
#[derive(Component)]
pub(super) struct BarRow(usize);
#[derive(Component)]
pub(super) struct BallCell;
/// Lays the command bar out from `command_cells`: the grid's columns for both rows, the ball's cell only where the ball is,
/// every button of a cell shown or hidden by the same rule, and one label size for the whole bar from the width its cells have.
pub(super) fn fit_command_bar(
    screen: Res<Screen>,
    mut rows: Query<(&BarRow, &mut Node, &ComputedNode), (Without<BallCell>, Without<Button>)>,
    mut balls: Query<&mut Node, (With<BallCell>, Without<BarRow>, Without<Button>)>,
    mut buttons: Query<(&Action, &mut Node), (With<Button>, Without<BarRow>, Without<BallCell>)>,
    mut labels: Query<(&ButtonLabel, &Text, &mut TextFont), Without<PpSpan>>,
    mut spans: Query<(&PpSpan, &TextSpan, &mut TextFont), Without<ButtonLabel>>,
) {
    if !screen.active {
        return;
    }
    // The scripted lesson's menu is FireRed's FIGHT, BAG, POKeMON and RUN (`lesson_button_exists`, the rule `draw` hides by), taken from
    // the whole bar: FIGHT is a button no other battle has, so `command_cells` (which keeps what `button_exists` allows) never holds it.
    let cells: [Vec<Cell>; 2] = if screen.demo.is_some() {
        let lesson = |row: &[Cell]| row.iter().filter(|c| matches!(c, Cell::Button(a) if lesson_button_exists(*a, false))).copied().collect::<Vec<_>>();
        [lesson(BAR_CELLS[0]), lesson(BAR_CELLS[1])]
    } else {
        command_cells(command_moves(&screen), screen.battle.is_wild, screen.integrated, 0, screen.battle.mega_offer().is_some(), screen.battle.safari.is_some())
    };
    let columns = grid_columns(&cells);
    let mut width = 0.;
    for (row, mut node, computed) in &mut rows {
        let want = RepeatedGridTrack::flex(columns as u16, 1.);
        if node.grid_template_columns != want {
            node.grid_template_columns = want;
        }
        let _ = row;
        width = f32::max(width, computed.size().x * computed.inverse_scale_factor());
    }
    for mut node in &mut balls {
        let want = if cells[1].contains(&Cell::Ball) { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }
    // Every button of the bar's table is shown where its cell is and hidden where it is not (the ball's arrows are `draw`'s:
    // they show only when more than one kind of ball is carried).
    let holds = |cells: &[Vec<Cell>], a: &Action| cells.iter().flatten().any(|c| matches!(c, Cell::Button(b) if b == a) || (matches!(c, Cell::Ball) && matches!(a, Action::Catch | Action::BallPrev | Action::BallNext)));
    let span = cell_span(1, &cells, columns, screen.battle.is_wild);
    for (action, mut node) in &mut buttons {
        if !holds(&BAR_CELLS.map(|r| r.to_vec()), action) {
            continue;
        }
        // The second row's buttons take their span of the grid (a trainer's BAG and POKéMON, half the row each).
        if BAR_CELLS[1].iter().any(|c| matches!(c, Cell::Button(b) if b == action)) {
            let want = if span > 1 { GridPlacement::span(span) } else { GridPlacement::auto() };
            if node.grid_column != want {
                node.grid_column = want;
            }
        }
        let want = if !holds(&cells, action) {
            Display::None
        } else if matches!(action, Action::BallPrev | Action::BallNext) {
            continue;
        } else {
            Display::Flex
        };
        if node.display != want {
            node.display = want;
        }
    }
    // The longest button's text in characters of the name's size: the PP part counts at its smaller size.
    let mut longest = 0_f32;
    for (label, text, _) in &labels {
        if holds(&cells, &label.0) && label.0 != Action::BallPrev && label.0 != Action::BallNext {
            let pp = spans.iter().find(|(s, _, _)| s.0 == label.0).map_or(0, |(_, t, _)| t.0.chars().count());
            longest = longest.max(text.0.chars().count() as f32 + pp as f32 * super::ui_tokens::BATTLE_PP_SCALE);
        }
    }
    if width > 0. {
        let cell = (width - 10. * (columns as f32 - 1.)) / columns as f32;
        let size = label_size(cell, longest);
        for (label, _, mut font) in &mut labels {
            if holds(&BAR_CELLS.map(|r| r.to_vec()), &label.0) && font.font_size != size {
                font.font_size = size;
            }
        }
        for (span, _, mut font) in &mut spans {
            let want = size * super::ui_tokens::BATTLE_PP_SCALE;
            if holds(&BAR_CELLS.map(|r| r.to_vec()), &span.0) && font.font_size != want {
                font.font_size = want;
            }
        }
    }
}
/// CM-1: FireRed's TryAddPokeballIconToHealthbox conditions: a wild battle, not the scripted lessons, the foe's own box, and a kind the
/// POKeDEX has as caught. (FireRed's unidentified GHOST has no battle here yet.)
pub(super) fn caught_mark_shown(is_wild: bool, lesson: bool, kind_caught: bool) -> bool {
    is_wild && !lesson && kind_caught
}
/// CM-3: the mark follows the foe's box (the kind it shows now, so a TRANSFORM is followed), every frame it changes.
pub(super) fn caught_mark(
    screen: Res<Screen>,
    director: Res<super::battle_director::Director>,
    session: Res<super::persistence::Session>,
    icons: Option<Res<super::ui_icons::Icons>>,
    mut marks: Query<(&mut Node, &mut ImageNode), With<CaughtMark>>,
) {
    let name = director.player.box_of(1).filter(|_| director.directing()).map_or_else(|| director.player.shown_species(&screen.battle, 1), |b| b.species.clone());
    // A GHOST the SILPH SCOPE has not unveiled has no kind the POKeDEX knows (its stand-in's is not its own).
    let veiled = screen.battle.ghost == firered_native_prototype::battle::Ghost::Unknown || (screen.battle.ghost == firered_native_prototype::battle::Ghost::Unveiled && !director.player.unveiled);
    let caught = !veiled && super::battle_director::cry_species(&session.data, &name).is_ok_and(|id| session.state.pokedex.caught(id));
    let want = if caught_mark_shown(screen.battle.is_wild, screen.demo.is_some(), caught) { Display::Flex } else { Display::None };
    for (mut node, mut image) in &mut marks {
        if node.display != want {
            node.display = want;
        }
        if let Some(icons) = &icons {
            let ball = icons.get(super::ui_icons::Icon::Ball);
            if image.image != ball {
                image.image = ball;
            }
        }
    }
}
/// The team chooser's controls, in the hint pill under the message box (a quiet line in the style the other screens' hint bars have), not in
/// the question: sending in, a Pokemon's stats, and the way back. POKéMON in capitals with its accent, as FireRed writes it.
fn chooser_help(team: &TeamPick, ui: bool, pad: &super::gamepad::Pad) -> String {
    use bevy::input::gamepad::GamepadButton as Gb;
    let n = |b: Gb| pad.name(b);
    if team.item.is_some() {
        return if ui { format!("{} + {}: Use   {}: Back", SLOT_SHAPE.keys(true), n(Gb::South), n(Gb::East)) } else { format!("1-6, or {} + Space: Use   Shift: Back", SLOT_SHAPE.keys(false)) };
    }
    match (ui, team.forced) {
        (true, true) => format!("{} + {}: Send in   {} + a POKéMON: Stats", SLOT_SHAPE.keys(true), n(Gb::South), n(super::gamepad::STATS_BUTTON)),
        (true, false) => format!("{} + {}: Send in   {} + a POKéMON: Stats   {}: Back", SLOT_SHAPE.keys(true), n(Gb::South), n(super::gamepad::STATS_BUTTON), n(Gb::East)),
        (false, true) => format!("1-6, or {} + Space: Send in   I + 1-6: Stats", SLOT_SHAPE.keys(false)),
        (false, false) => format!("1-6, or {} + Space: Send in   I + 1-6: Stats   Shift: Back", SLOT_SHAPE.keys(false)),
    }
}

/// The battle text with a prompt under it, or the prompt alone (`alone`: FireRed's window is cleared for it).
fn prompt_in_box(shown: &str, prompt: &str, alone: bool) -> String {
    // (a question the box already holds, printed as its line, stands once)
    if alone || shown == prompt { prompt.to_string() } else { format!("{shown}\n{prompt}") }
}

/// The bag's controls, in the hint pill under its question (they were the message's third line).
fn bag_help(ui: bool, pad: &super::gamepad::Pad) -> String {
    use bevy::input::gamepad::GamepadButton as Gb;
    if ui { format!("D-pad up/down + {}: Use   D-pad left/right: Pocket   {}: Back", pad.name(Gb::South), pad.name(Gb::East)) } else { "1-6, or up/down + Space: Use   Left/Right: Pocket   Shift: Back".into() }
}

/// The YES/NO question's controls (FireRed's yes/no box: the cursor starts on YES, A answers the lit one, B is NO).
fn next_help(ui: bool, pad: &super::gamepad::Pad) -> String {
    use bevy::input::gamepad::GamepadButton as Gb;
    if ui { format!("{} OK   {} NO", pad.name(Gb::South), pad.name(Gb::East)) } else { "Left/Right + Space: OK   1 YES  2 NO   Shift: NO".to_string() }
}

/// Shows the hint pill while the team chooser is up, with its controls; hides it otherwise.
pub(super) fn chooser_hint(
    screen: Res<Screen>,
    director: Res<super::battle_director::Director>,
    pad: Res<super::gamepad::Pad>,
    mut boxes: Query<&mut Node, (With<ChooserHint>, Without<SlotRow>, Without<NextRow>, Without<BagRow>)>,
    mut slots: Query<&mut Node, (Or<(With<SlotRow>, With<NextRow>, With<BagRow>)>, Without<ChooserHint>)>,
    mut texts: Query<&mut Text, With<ChooserHintText>>,
) {
    let open = screen.active && screen.integrated && director.choosing();
    let want = if open {
        screen.team.as_ref().map(|team| chooser_help(team, pad.shows_pad(), &pad)).or_else(|| screen.use_next.as_ref().filter(|u| u.answer.is_none()).map(|_| next_help(pad.shows_pad(), &pad))).or_else(|| screen.bag.as_ref().filter(|_| screen.item_move.is_none()).map(|_| bag_help(pad.shows_pad(), &pad)))
    } else {
        None
    };
    let display = if want.is_some() { Display::Flex } else { Display::None };
    for mut node in &mut boxes {
        if node.display != display {
            node.display = display;
        }
    }
    // The bar stands over the slots' row, which leaves it its room.
    let lift = if want.is_some() { px(super::ui_tokens::PROMPT_H) } else { px(0) };
    for mut node in &mut slots {
        if node.margin.bottom != lift {
            node.margin.bottom = lift;
        }
    }
    if let Some(line) = want {
        for mut text in &mut texts {
            if text.0 != line {
                text.0 = line.clone();
            }
        }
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
        Query<(&mut Node, Has<SlotRow>, Has<LearnRow>, Has<BagRow>, Has<NextRow>), (Or<(With<SlotRow>, With<ActionRow>, With<LearnRow>, With<BagRow>, With<NextRow>)>, Without<Panel>, Without<HpBar>, Without<Button>)>,
        Query<(&KeyText, &mut Text), (Without<ButtonLabel>, Without<MonLabel>, Without<Log>, Without<Status>, Without<Header>, Without<Subtitle>)>,
        Query<(&KeyCap, &mut Node), (Without<Button>, Without<Panel>, Without<HpBar>, Without<SlotRow>, Without<ActionRow>, Without<LearnRow>, Without<BagRow>, Without<NextRow>)>,
        // The status badges (BL-3224): the slots, and what each shows now.
        (Commands, Res<super::ui_tokens::Fonts>, Local<[Option<Option<&'static str>>; CHOOSER_BADGES + 6]>, Query<(Entity, &BadgeSlot)>),
        Query<(&PpSpan, &mut TextSpan, &mut TextColor), Without<ButtonLabel>>,
    ),
    mut buttons: Query<
        (&ButtonLabel, &mut Text, &mut TextColor, &mut ButtonSpoken),
        (
            Without<PpSpan>,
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
    let (director, mut played, mut button_vis, session, mut rows, mut key_texts, mut key_caps, (mut commands, fonts, mut badge_shown, badge_slots), mut spans) = directed;
    // The team chooser (D-42), shown while the buttons are up.
    let picking = if screen.integrated && director.choosing() { screen.team.clone() } else { None };
    // "Forget which move?" (BL-2967), shown while the buttons are up.
    let learning = if screen.integrated && director.choosing() { screen.learn.front().cloned() } else { None };
    // "Use next POKéMON?", shown while the buttons are up and until it is answered.
    let asking = if screen.integrated && director.choosing() { screen.use_next.clone().filter(|u| u.answer.is_none()) } else { None };
    // "Forget <MOVE>?": YES and NO stand in the cards' place until answered.
    let confirming = learning.as_ref().and_then(|a| a.confirm);
    let can_switch = can_switch(screen.integrated, screen.battle.winner.is_none(), !switch_targets(&screen, &session).is_empty());
    // The BAG's list, and a PP item's move (0.10.0 S-7), shown while the buttons are up.
    let bagging = if screen.integrated && director.choosing() { screen.bag.clone() } else { None };
    let moving = if screen.integrated && director.choosing() { screen.item_move.clone() } else { None };
    // A scripted battle's BAG holds its own items: the player's bag is never read.
    let bag_list = bagging.as_ref().map_or_else(Vec::new, |b| match &screen.demo {
        Some(scene) => scene.items(&session.data, b.pocket),
        None => battle_items(&session, b.pocket),
    });
    let bag_start = bagging.as_ref().map_or(0, |b| b.cursor().min(bag_list.len().saturating_sub(1)) / BAG_PAGE * BAG_PAGE);
    // The ball button (CH-4, CH-5): the selected ball, its count, and whether more than one kind is carried.
    let (ball, ball_count, several) = ball_button(&session);
    let ball_name = super::bag_screen::item_name(&session.data, ball);
    for (mut node, slots, learn_row, bag_row, next_row) in &mut rows {
        let row = if asking.is_some() || confirming.is_some() {
            (false, false, false, true)
        } else if learning.is_some() || moving.is_some() {
            (false, true, false, false)
        } else if picking.is_some() {
            (true, false, false, false)
        } else if bagging.is_some() {
            (false, false, true, false)
        } else {
            (false, false, false, false)
        };
        let want = if (slots, learn_row, bag_row, next_row) == row { Display::Flex } else { Display::None };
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
            // A double battle's second pair has no model to draw a portrait from until its stage (R-2 D-9): the flat picture stands.
            if screen.battle.mons.get(img.0).is_none() { continue; }
            // What stands on the spot: the GHOST's picture until it is unveiled, never the kind behind it.
            let kind = director.player.shown_species(&screen.battle, img.0);
            let name = &kind;
            let image = if img.0 < 2 && p.pokemon_models && super::models::preview_ready(&models, img.0, name) {
                previews.images[img.0].clone()
            } else { server.load(sprite_path(name, img.0 % 2 == 1)) };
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
    let own_moves = command_moves(&screen);
    if screen.active {
        for (action, _, _, mut node) in &mut button_vis {
            let arrows = !matches!(action, Action::BallPrev | Action::BallNext) || several;
            // The old man's menu: FIGHT, BAG, POKeMON and RUN as FireRed draws them; his moves are not the player's.
            let exists = match &screen.demo {
                Some(_) => lesson_button_exists(*action, bagging.is_some()),
                None => button_exists(*action, own_moves, screen.battle.is_wild, screen.integrated, session.state.party.len(), screen.battle.mega_offer().is_some(), screen.battle.safari.is_some()),
            };
            let want = if arrows && exists { Display::Flex } else { Display::None };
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
                Action::Slot(_) => up,
                Action::Forget(_) => up && (learning.is_some() || moving.is_some()),
                Action::UseNext(_) => up && (asking.is_some() || confirming.is_some()),
                Action::BagItem(i) => up && bagging.is_some() && bag_start + *i < bag_list.len(),
                Action::BagBack => up && bagging.is_some(),
                _ => up,
            };
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
            // A scripted menu's highlight, which moves by itself.
            if let (Action::Bag, Some(scene)) = (action, &screen.demo) {
                let c = if scene.highlight && bagging.is_none() { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            // The chooser's cursor.
            if let (Action::Slot(slot), Some(team)) = (action, &picking) {
                let c = if *slot == team.cursor { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            if let (Action::BagItem(i), Some(b)) = (action, &bagging) {
                let c = if bag_start + *i == b.cursor().min(bag_list.len().saturating_sub(1)) { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            if let (Action::UseNext(yes), Some((_, lit))) = (action, confirming) {
                let c = if *yes == lit { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
            if let (Action::UseNext(yes), Some(u)) = (action, &asking) {
                let c = if usize::from(!*yes) == u.cursor { super::ui_tokens::BATTLE_BUTTON_PICKED } else { super::ui_tokens::BATTLE_BUTTON };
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
                let (plain, picked) = if *choice == 4 { (super::ui_tokens::BATTLE_BUTTON_NEW, super::ui_tokens::BATTLE_BUTTON_NEW_PICKED) } else { (super::ui_tokens::BATTLE_BUTTON, super::ui_tokens::BATTLE_BUTTON_PICKED) };
                let c = if *choice == ask.cursor { picked } else { plain };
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
        panel.display = if screen.active && !p.menu && screen.film.is_none() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if !screen.active {
        return;
    }
    for mut text in &mut headers {
        text.0 = panel_title(screen.battle.is_wild).into();
    }
    for mut text in &mut subtitles {
        text.0 = if screen.battle.is_wild {
            if ui {
                format!(
                    "Wild battle. Throw a ball with [{}], fight with [{moves}], switch with [{}], or flee with [{}].",
                    n(super::gamepad::BATTLE_BALL_BUTTON),
                    n(Gb::RightTrigger2),
                    n(super::gamepad::BATTLE_RUN_BUTTON)
                )
            } else {
                "Wild battle. Throw a ball with [C], fight with [1-4], switch with [6], or flee with [5].".into()
            }
        } else {
            if ui { trainer_line(&moves, &n(Gb::RightTrigger2)) } else { trainer_line("1-4", "6") }
        };
    }
    // FireRed's battle boxes (D-51): name, level and status; your own Pokémon also shows its HP numbers,
    // the foe only its bar. Stats and stat stages are not shown: the battle text says when they change.
    // The box shows what the director has played so far (the bar and the number run down at FireRed's pace, the status
    // icon changes at its script's update, a switch shows its newcomer as it comes out); a battle it does not direct
    // shows the battle's own.
    let lesson = screen.demo.is_some();
    let shown = |side: usize| {
        // A card the battle has no battler for is hidden; its numbers are never read.
        let m = &screen.battle.mons[side.min(screen.battle.mons.len() - 1)];
        match director.player.box_of(side).filter(|_| director.directing()) {
            Some(b) => (b.name.clone(), b.level, b.hp, b.max, firered_native_prototype::battle::status_label_of(b.status)),
            None => (m.name.clone(), m.level, m.hp, m.stats[0], m.status_label()),
        }
    };
    for (label, mut text) in &mut labels {
        let (name, level, hp, max, _) = shown(label.0);
        text.0 = if lesson && label.0 == 0 {
            String::new()
        } else if label.1 {
            format!("HP  {hp} / {max}")
        } else if screen.battle.mons.get(label.0).is_some_and(|m| m.mega.is_some()) {
            // MG-10: a small MEGA mark beside the name of a Mega Evolved Pokemon, for the rest of the battle.
            format!("{name}  MEGA  Lv. {level}")
        } else {
            format!("{name}  Lv. {level}")
        };
    }
    // The status shows as a badge in its slot (the one part the menus' cards use), drawn again only when it changes.
    for (slot_entity, slot) in &badge_slots {
        // Slots 0 and 1 are the battle boxes; 2 and up the team chooser's rows (a fainted one is FNT, not a word).
        let want = if slot.0 < CHOOSER_BADGES {
            shown(slot.0).4
        } else {
            session.state.party.get(slot.0 - CHOOSER_BADGES).and_then(|m| if m.hp == 0 { Some("FNT") } else { firered_native_prototype::battle::status_label_of(m.status) })
        };
        let height = if slot.0 < CHOOSER_BADGES { super::ui_tokens::BATTLE_BADGE_H } else { super::ui_tokens::CHOOSER_BADGE_H };
        if badge_shown[slot.0] != Some(want) {
            badge_shown[slot.0] = Some(want);
            commands.entity(slot_entity).despawn_related::<Children>();
            if let Some(word) = want {
                commands.entity(slot_entity).with_children(|c| super::ui_parts::status_badge(c, &fonts, word, height));
            }
        }
    }
    // The experience bar: the director's fill while it plays one, else your Pokemon's own.
    // (A double battle's right battler has its own: the director's fill is for the battler it names.)
    let exp = |b: usize| {
        director.player.exp_bar.filter(|_| director.directing() && director.player.exp_side == b).unwrap_or_else(|| {
            let m = &screen.battle.mons[b.min(screen.battle.mons.len() - 1)];
            screen.data.species.iter().position(|s| s.name.eq_ignore_ascii_case(&m.species)).map_or((0, 1), |i| m.exp_bar(&screen.data, i))
        })
    };
    for (bar, mut node, mut colour) in &mut bars {
        if bar.0 >= EXP_BARS {
            let exp = exp(bar.0 - EXP_BARS);
            node.width = percent(100. * exp.0 as f32 / exp.1.max(1) as f32);
            continue;
        }
        let (_, _, hp, max, _) = shown(bar.0);
        // The lesson has no Pokemon of the player's: its bar is empty.
        node.width = percent(if lesson && bar.0 == 0 { 0. } else { 100. * hp as f32 / max.max(1) as f32 });
        // Green, yellow, red as on the menu cards (ui_parts::hp_colours).
        let want = super::ui_parts::hp_colours(hp, max).1;
        if colour.0 != want {
            colour.0 = want;
        }
    }
    // The chooser's question, or FireRed's answer to a refused pick, and its keys: the last line of the
    // battle text, which both the panel and the 3D battle view show.
    // The question names the move being learned (BL-3230: "X is trying to learn MOVE." has gone by when the choice,
    // which cannot be undone, is made; FireRed's own question names it too, "Delete a move to make room for MOVE?").
    // The question stands alone in the text box: the controls are the hint bar's and the two moves' numbers the compare panel's
    // (`forget_panel`).
    let forget = learning.as_ref().map(|ask| match ask.confirm.and_then(|(c, _)| session.state.party.get(ask.slot).map(|m| m.moves[c.min(3)])) {
        Some(old) => confirm_question(&firered_native_prototype::learn::move_label(&session.data, old)),
        None => forget_question(&party_name(&session, ask.slot), &firered_native_prototype::learn::move_label(&session.data, ask.move_id)),
    });
    let words = |w: &str| firered_native_prototype::item_use::expand(firered_native_prototype::item_use::word(&session.data, w), "", "");
    let restoring = moving.as_ref().map(|m| {
        let boost = firered_native_prototype::item_use::row(&session.data, m.item).is_some_and(|r| firered_native_prototype::item_use::kind(r) != firered_native_prototype::item_use::Kind::HealPp);
        let help = if ui { format!("{} + {}: Choose   {}: Back", LEARN_SHAPE.keys(true), n(Gb::South), n(Gb::East)) } else { format!("1-4, or {} + Space: Choose   5 or Shift: Back", LEARN_SHAPE.keys(false)) };
        format!("{}   {help}", words(if boost { "gText_BoostPp" } else { "gText_RestoreWhichMove" }))
    });
    let bag_prompt = bagging.as_ref().filter(|_| picking.is_none()).map(|b| {
        // The question alone (look-c04-lesson-trade-evolution): its controls are `chooser_hint`'s pill (`bag_help`), never in the message, where
        // the old man's "What will the / old man do?" and a third line of keys pushed the first line out of the two-line box.
        let ask = if bag_list.is_empty() { "There is nothing to use.".to_string() } else { "Use which item?".to_string() };
        format!("{}   {}", super::bag_screen::pocket_title(b.pocket), b.note.clone().unwrap_or(ask))
    });
    let bag_alone = bag_prompt.clone();
    let stats = screen.summary_of.filter(|_| picking.is_some()).and_then(|slot| session.state.party.get(slot)).map(|m| {
        let back = if ui { format!("{}: Back", n(Gb::East)) } else { "Any key: Back".to_string() };
        format!("{}   {back}", summary_text(&session.data, m))
    });
    // The question alone: its controls are in the bottom bar (`chooser_hint`), never in the message.
    let next_prompt = asking.as_ref().and_then(next_question).map(str::to_string);
    // The chooser's question stands alone in the message box (its controls are `chooser_hint`'s pill under it); while BATTLE STYLE SHIFT's
    // question is up, the box holds its two pages, "X is about to use Y." above "Will RED change POKéMON?" (`about`).
    // (The same two pages are up while its YES/NO is asked, before the chooser opens.)
    let shift_asked = asking.as_ref().is_some_and(|u| u.shift);
    let about = if picking.is_some() || shift_asked { screen.about.clone() } else { None };
    let (stats_none, forget_alone) = (stats.is_none(), forget.clone());
    let prompt = stats.or(forget).or(restoring).or(next_prompt).or_else(|| picking.as_ref().filter(|_| about.is_none()).map(|team| {
        if team.item.is_some() {
            return team.note.as_deref().map_or_else(|| words("gText_UseOnWhichPokemon"), str::to_string);
        }
        let ask = if team.forced { "Who will you send in?" } else { "Choose a POKéMON." };
        team.note.as_deref().unwrap_or(ask).to_string()
    })).or(bag_prompt).or_else(|| {
        // A double battle's command bar: whose command it is, or whom the move is aimed at (R-2 D-8).
        let (back, pick) = (n(Gb::East), n(Gb::South));
        if screen.integrated && director.choosing() { screen.double_question(ui, back, pick) } else { None }
    });
    for mut text in &mut log {
        text.0 = if screen.integrated {
            // The one message being said now (FireRed's printstring clears the window for each message: battle_message.c
            // BattlePutTextOnWindow; the message before goes the moment the next one starts, and none waits longer for it).
            // A page FireRed's text waits on shows the button in the box's corner (main.rs panel_cue, BL-3226).
            // (A flow screen's question clears the box: BL-3288.) The line is printed a letter at a time at the TEXT SPEED (the director's printer).
            director.player.box_shown()
        } else {
            screen.battle.log.join("\n")
        };
        if let Some(a) = &about {
            text.0 = format!("{a}\n{}", text.0);
        } else if let Some(p) = &prompt {
            // A double's command question stands alone: the message before it went with the turn it belonged to (FireRed's window is
            // cleared for each message).
            let command = screen.battle.double && screen.integrated && director.choosing() && screen.double_question(ui, n(Gb::East), n(Gb::South)).as_deref() == Some(p.as_str());
            // "Forget which move?" stands alone too: the lines before it ("... can't learn more than four moves.") are said.
            let command = command || (learning.is_some() && moving.is_none() && stats_none && forget_alone.as_deref() == Some(p.as_str()));
            // The bag's question stands alone too: the line before it ("What will the old man do?") goes when the bag opens (one message at a
            // time in the window: battle_message.c BattlePutTextOnWindow clears it, as for the line above).
            let command = command || (bagging.is_some() && bag_alone.as_deref() == Some(p.as_str()));
            text.0 = prompt_in_box(&text.0, p, command);
        }
        if !screen.error.is_empty() {
            text.0.push_str(&format!("\n{}", screen.error));
        }
    }
    for mut text in &mut status {
        text.0 = if picking.is_some() || learning.is_some() || bagging.is_some() || moving.is_some() || asking.is_some() {
            String::new()
        } else if screen.integrated && !director.choosing() {
            // The director plays the lines and returns by itself.
            String::new()
        } else if screen.battle.double && screen.battle.winner.is_none() {
            // A double battle asks in the battle text (the prompt above), not here.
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
                "Turn {}   |   Enemy move used   |   Choose your move [1-4], {}or Run [5]",
                screen.battle.turn,
                if ball_count > 0 { format!("throw {ball_name} [C], ") } else { String::new() },
            ))
        } else if screen.battle.is_wild {
            swap(format!(
                "Wild {} appeared! Lv. {}. {}",
                screen.battle.mons[1].name,
                screen.battle.mons[1].level,
                if ball_count > 0 { format!("Throw {ball_name} with [C] or attack with [1-4].") } else { "Attack with [1-4].".to_string() },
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
                if !can_switch || screen.duel {
                    c = grey;
                }
                if screen.integrated { ((if ui { n(Gb::RightTrigger2) } else { "6" }).to_string(), CHOICES[0].into()) } else { none() }
            }
            Action::Bag => {
                // MT-4: greyed in a Master Trainer's duel, as the TEAM button is with nobody to switch to.
                if screen.duel {
                    c = grey;
                }
                if screen.integrated { ((if ui { n(Gb::LeftTrigger2) } else { "7" }).to_string(), "BAG".into()) } else { none() }
            }
            // The old man's lesson menu's FIGHT: its words, and no key (it is not pressed).
            Action::Fight => (String::new(), "FIGHT".into()),
            // MG-4: lit (the accent) once pressed, until a move confirms it.
            Action::Mega => {
                if screen.battle.mega.choice[0] {
                    c = super::ui_tokens::ON_ACCENT;
                }
                ((if ui { n(super::gamepad::BATTLE_MEGA_BUTTON) } else { "M" }).to_string(), "MEGA EVOLUTION".into())
            }
            Action::BagBack => (if ui { n(Gb::East).to_string() } else { "Shift".to_string() }, "BACK".into()),
            Action::BagItem(i) => {
                let Some(&(item, count)) = bagging.as_ref().and_then(|_| bag_list.get(bag_start + i)) else {
                    text.0.clear();
                    spoken.0.clear();
                    keys.push((label.0, String::new()));
                    continue;
                };
                if bagging.as_ref().is_some_and(|b| b.cursor().min(bag_list.len().saturating_sub(1)) == bag_start + i) {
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
                // A status or a faint is the badge beside the row's words (below), not a word.
                let health = format!("HP {}/{}", m.hp, m.stats[0]);
                // The one in battle and fainted ones cannot be picked (an item can go to any of them).
                let item = picking.as_ref().is_some_and(|t| t.item.is_some());
                if item {
                    if picking.as_ref().is_some_and(|t| t.cursor == slot) {
                        c = super::ui_tokens::ON_ACCENT;
                    }
                } else if m.hp == 0 || screen.is_out(slot) {
                    c = grey;
                } else if picking.as_ref().is_some_and(|t| t.cursor == slot) {
                    c = super::ui_tokens::ON_ACCENT;
                }
                // On a controller each Pokémon has its own direct button (CB-3).
                // LT is the stats button (held with a Pokemon's button), so the fifth has no direct button of its own.
                // The Pokemon in battle has no button (it is marked, not offered); the others take X, Y, LB, RB, RT in list order.
                let key = if ui {
                    direct_slots(&screen, &session, item).iter().position(|s| *s == slot).and_then(|i| super::gamepad::SEND_BUTTONS.get(i)).map(|b| n(*b).to_string()).unwrap_or_default()
                } else {
                    (slot + 1).to_string()
                };
                let mark = if !item && screen.is_out(slot) { "IN BATTLE  " } else { "" };
                (key, format!("{mark}{}  Lv {}  {health}", party_name(&session, slot), m.level))
            }
            Action::UseNext(yes) => {
                if asking.as_ref().is_some_and(|u| u.cursor == usize::from(!yes)) || confirming.is_some_and(|(_, lit)| lit == yes) {
                    c = super::ui_tokens::ON_ACCENT;
                }
                if asking.is_none() && confirming.is_none() {
                    (String::new(), String::new())
                } else {
                    // The cursor and the highlight say which answer A gives, so a controller shows no A/B glyph here.
                    let key = if !ui { (if yes { "1" } else { "2" }).to_string() } else { String::new() };
                    (key, (if yes { "YES" } else { "NO" }).to_string())
                }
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
                // The four known moves and the NEW one, each with its type and PP on a line under its name (`forget_cards`, shared with
                // the team screen; the NEW card's mark is its tag's).
                let words = match &learning {
                    Some(ask) => session.state.party.get(ask.slot).and_then(|m| super::pokemon_screen::forget_cards(&session.data, m, ask.move_id).get(choice).map(|c| format!("{}\n{}", c.title(), c.kind))).unwrap_or_default(),
                    None => String::new(),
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
            Action::Move(slot) if screen.battle.safari.is_some() => {
                let key = if ui { n(super::gamepad::MOVE_BUTTONS[slot]).to_string() } else { (slot + 1).to_string() };
                let words = match (slot, &screen.battle.safari) {
                    (0, Some(safari)) => format!("{}  x{}", SAFARI_MENU[0], safari.balls),
                    _ => SAFARI_MENU.get(slot).map_or_else(String::new, |w| w.to_string()),
                };
                if slot == 0 && screen.battle.safari.as_ref().is_some_and(|s| s.balls == 0) {
                    c = grey;
                }
                (key, words)
            }
            Action::Move(slot) => {
                let m = &screen.battle.mons[screen.chooser()];
                if slot < m.moves.len() {
                    let move_name = battle_move_label(&m.moves[slot]);
                    let key = if ui { n(super::gamepad::MOVE_BUTTONS[slot]).to_string() } else { (slot + 1).to_string() };
                    // The PP (a span of the same line) is set below, by FireRed's state.
                    (key, move_name)
                } else {
                    none()
                }
            }
            Action::Catch => {
                // CH-4: the name and the count of the ball a press throws; greyed with 0 when none is carried.
                if ball_count == 0 {
                    c = grey;
                }
                if screen.battle.is_wild {
                    ((if ui { n(super::gamepad::BATTLE_BALL_BUTTON) } else { "C" }).to_string(), format!("{}  x{ball_count}", super::bag_screen::item_name(&session.data, ball)))
                } else {
                    none()
                }
            }
            Action::BallPrev => (String::new(), "<".into()),
            Action::BallNext => (String::new(), ">".into()),
            Action::Run => {
                if screen.battle.is_wild { ((if ui { n(super::gamepad::BATTLE_RUN_BUTTON) } else { "5" }).to_string(), CHOICES[2].into()) } else { none() }
            }
            Action::Reset => {
                if screen.integrated { none() } else { ((if ui { n(Gb::RightThumb) } else { "R" }).to_string(), CHOICES[3].into()) }
            }
            Action::Close => ((if ui { n(Gb::Select) } else { "Esc" }).to_string(), CHOICES[4].into()),
        };
        // A move's button: the PP is its own coloured span, "  PP 33/35" (current and full, with the PP Ups).
        let pp = match label.0 {
            Action::Move(slot) if screen.battle.safari.is_none() && slot < screen.battle.mons[screen.chooser()].moves.len() => {
                let m = &screen.battle.mons[screen.chooser()];
                // `move_data` knows the added moves (U-TURN) and STRUGGLE too, which `moves` alone does not.
                let max = screen.data.move_data(&m.moves[slot]).map_or(0, |mv| {
                    let base = u16::from(mv.pp);
                    (base + base * 20 * u16::from((m.pp_bonuses >> (2 * slot)) & 3) / 100) as u8
                });
                Some((format!("  PP {}/{}", m.pp[slot], max), super::ui_tokens::pp_colour(super::ui_tokens::pp_state(m.pp[slot], max), true, c)))
            }
            // A forget card's PP, coloured by its fraction as a move button's is.
            Action::Forget(choice) if moving.is_none() => learning.as_ref().and_then(|ask| {
                let m = session.state.party.get(ask.slot)?;
                let card = super::pokemon_screen::forget_cards(&session.data, m, ask.move_id).into_iter().nth(choice)?;
                Some((format!("  PP {}/{}", card.pp.0, card.pp.1), super::ui_tokens::pp_colour(super::ui_tokens::pp_state(card.pp.0, card.pp.1), true, c)))
            }),
            _ => None,
        };
        let said = if key.is_empty() { words.clone() } else { format!("{key}  {words}") };
        let said = match &pp {
            Some((span, _)) => format!("{said}{span}"),
            None => said,
        };
        if let Some((span_text, span_colour)) = pp.as_ref().or(None) {
            for (span, mut s, mut sc) in &mut spans {
                if span.0 == label.0 {
                    if s.0 != *span_text {
                        s.0 = span_text.clone();
                    }
                    if sc.0 != *span_colour {
                        sc.0 = *span_colour;
                    }
                }
            }
        } else {
            for (span, mut s, _) in &mut spans {
                if span.0 == label.0 && !s.0.is_empty() {
                    s.0.clear();
                }
            }
        }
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
    /// The owner's find: the battle's text box jumped when a message went from one line to two. FireRed's box holds two lines: at 16:9
    /// (1280x720) and 16:10 (1280x800) the box is the same height for a one-line and a two-line message, and a third line grows it by an
    /// ease (not a jump) that goes back when the message does.
    /// A card goes when the fainted Pokemon is gone (FireRed's FreeMonSpriteAfterFaintAnim hides its healthbox) and not before, slides out
    /// in 0.2 s, stays out until the next send-out clears `gone`, and slides back in; no step is a jump.
    /// The foe's card is at the right of the picture and the player's at the left: each leaves by the edge it stands at.
    #[test]
    fn each_card_leaves_by_the_edge_it_stands_at() {
        assert_eq!([0, 1, 2, 3].map(super::card_leaves), [-110., 110., -110., 110.]);
        // The row of balls hangs from the half, so it keeps its place when the card goes.
        assert!(matches!(super::super::party_balls::tray_home(1), super::CardPart::Half(1)));
    }

    #[test]
    fn a_fainted_pokemons_card_slides_out_and_stays_out_until_the_next_send_out() {
        let mut share = 0.;
        let mut seen = Vec::new();
        for _ in 0..30 {
            share = super::card_slide(share, true, 1. / 60.);
            seen.push(share);
        }
        assert!(seen.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] <= 0.1), "no pop: {seen:?}");
        assert_eq!(share, 1., "out after 0.2 s, and it stays out while the Pokemon is gone");
        assert_eq!(super::card_slide(share, true, 5.), 1.);
        assert_eq!(super::card_slide(0., false, 1. / 60.), 0., "a card on screen stays");
        let back = super::card_slide(share, false, 1. / 60.);
        assert!(back < 1. && back > 0.8, "the next send-out brings it back by an ease: {back}");
        assert_eq!(super::card_slide(back, false, 5.), 0.);
    }

    /// The owner's find (0.17.3 on, "Forget EMBER?" on the handheld): the compare panel pushed YES and NO down under the footer bar. The panels
    /// that can be tall (the compare panel) clip and give way; every row of buttons keeps its own height (it does not shrink, so it never
    /// moves out of the safe area, which ends above the hint bar by the stage's bottom padding), and the bar and the fixed rows fit under the
    /// handheld's height with room left for the panel.
    #[test]
    fn the_compare_panel_gives_way_and_the_button_rows_never_do() {
        use super::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        app.insert_resource(Screen::new(true));
        app.update();
        let world = app.world_mut();
        let compare = world.query_filtered::<&Node, With<ForgetPanel>>().single(world).unwrap().clone();
        assert_eq!((compare.overflow, compare.flex_shrink, compare.min_height), (Overflow::clip(), 1., px(0)), "the compare panel clips and gives way");
        let rows: Vec<(&str, f32)> = vec![
            ("YES/NO", world.query_filtered::<&Node, With<NextRow>>().single(world).unwrap().flex_shrink),
            ("moves", world.query_filtered::<&Node, With<LearnRow>>().single(world).unwrap().flex_shrink),
            ("team", world.query_filtered::<&Node, With<SlotRow>>().single(world).unwrap().flex_shrink),
            ("bag", world.query_filtered::<&Node, With<BagRow>>().single(world).unwrap().flex_shrink),
            ("text box", world.query_filtered::<&Node, With<LogBox>>().single(world).unwrap().flex_shrink),
        ];
        for (what, shrink) in rows {
            assert_eq!(shrink, 0., "{what}: a row of buttons (or the text box) never shrinks, so it never leaves the safe area");
        }
        // At the shortest layout the game takes (the handheld's 16:10 and 16:9 both give at least 720 layout pixels) the fixed rows
        // (text box, YES / NO, the bar's room) leave the compare panel at least its smallest, one line of each column.
        let t = super::super::ui_tokens::BATTLE_TEXT_PAD;
        let fixed = 2. * t.1 + log_box_height(2) + super::super::ui_tokens::BATTLE_STAGE_GAP + super::super::ui_tokens::BATTLE_BUTTON_HEIGHT + super::super::ui_tokens::BATTLE_STAGE_BOTTOM;
        let smallest_panel = 2. * FORGET_PAD + 14. + 30. + FORGET_NUMBERS_SIZE * 1.2;
        let top_cards = 20. + stage_stack_heights()[1];
        assert!(720. - fixed - top_cards >= smallest_panel, "{fixed} + {top_cards} + {smallest_panel} must fit 720");
    }

    /// The owner's find (0.17.2 on): a message of two lines ("PIDGEOTTO grew to" / "LV. 32!", "Foe GOLDEEN" / "used SPLASH!") showed only its first.
    /// The box was sized to two lines INCLUDING the padding the stage gives it, so it had room for one. Through the real `setup`'s box and the
    /// padding `hud_style` gives it: the room inside the padding holds two lines (and a third line's grown box three), for the text node as
    /// it is spawned, which takes its own height (never stretched to the room).
    #[test]
    fn the_battle_text_box_holds_two_lines_inside_its_padding() {
        use super::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        app.insert_resource(Screen::new(true));
        app.update();
        let line = super::super::ui_tokens::BATTLE_LINE.size * super::super::ui_tokens::DIALOGUE_LINE;
        let world = app.world_mut();
        let mut boxes = world.query_filtered::<&Node, With<LogBox>>();
        let node = boxes.single(world).unwrap().clone();
        let mut texts = world.query_filtered::<&Node, With<Log>>();
        let text = texts.single(world).unwrap().clone();
        for on in [true, false] {
            let pad = super::log_box_padding(on);
            let (Val::Px(top), Val::Px(bottom), Val::Px(height)) = (pad.top, pad.bottom, node.height) else { panic!("px sizes") };
            let room = match node.box_sizing {
                bevy::ui::BoxSizing::ContentBox => height,
                bevy::ui::BoxSizing::BorderBox => height - top - bottom,
            };
            assert!(room >= 2. * line - 0.01, "on the stage {on}: {room} px inside the padding for two lines of {line}");
        }
        assert_eq!(text.align_self, AlignSelf::FlexStart, "the text takes its own height, so a third line is measured");
    }

    /// The owner's find (0.17.3 on, SAILOR's MACHOP): the foe's name stood lower than the player's. Both single-battle cards fill their half
    /// (one height, one top), so the lines inside them must start from the same place whatever the card holds: over the stage, from the
    /// top; and a card's first line is the name for both sides. The ball rows hang below their card (absolute, `top: 100%`) and take no
    /// room in it, with or without them (party_balls::tray_node).
    #[test]
    fn both_names_stand_on_one_line_with_or_without_the_ball_rows() {
        use super::*;
        assert_eq!(super::card_align(true), AlignItems::FlexStart, "over the stage the lines start at the card's top");
        assert_eq!(super::card_align(false), AlignItems::Center, "the flat panel keeps its picture-height centring");
        for side in 0..2 {
            let tray = super::super::party_balls::tray_node(side);
            assert_eq!(tray.position_type, PositionType::Absolute, "side {side}: a ball row takes no room in the card");
            assert_eq!(tray.top, percent(100.), "side {side}: it hangs below the card");
        }
        // Both cards, as `setup` builds them (a single battle's two), stretch to one height and carry no top margin.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        app.insert_resource(Screen::new(true));
        app.update();
        let world = app.world_mut();
        let mut cards = world.query::<(&super::CardPart, &Node)>();
        let both: Vec<(usize, Node)> = cards.iter(world).filter_map(|(p, n)| if let super::CardPart::Card(b) = p { Some((*b, n.clone())) } else { None }).collect();
        let of = |b: usize| both.iter().find(|(c, _)| *c == b).map(|(_, n)| n.clone()).unwrap();
        let (own, foe) = (of(0), of(1));
        assert_eq!((own.flex_grow, foe.flex_grow, own.margin, foe.margin), (1., 1., UiRect::ZERO, UiRect::ZERO), "one height, one top");
        assert_eq!(own.align_items, foe.align_items, "both cards align their lines the same way");
    }

    #[test]
    fn the_battle_text_box_is_as_tall_for_one_line_as_for_two() {
        use super::*;
        use bevy::ecs::system::RunSystemOnce;
        let line = super::super::ui_tokens::BATTLE_LINE.size * super::super::ui_tokens::DIALOGUE_LINE;
        for (w, h) in [(1280., 720.), (1280., 800.)] {
            let scale = super::super::display::ui_scale(w, h);
            let mut world = World::new();
            let mut time = Time::<Real>::default();
            time.advance_by(std::time::Duration::from_millis(500));
            world.insert_resource(time);
            let boxed = world.spawn((LogBox, Node { height: px(log_box_height(2)), ..default() })).id();
            let log = world.spawn((Log, ComputedNode { size: Vec2::new(300., line) * scale, inverse_scale_factor: 1. / scale, ..default() })).id();
            let height = |world: &mut World| {
                world.run_system_once(log_box_fit).unwrap();
                world.get::<Node>(boxed).unwrap().height
            };
            let one = height(&mut world);
            world.get_mut::<ComputedNode>(log).unwrap().size.y = 2. * line * scale;
            let two = height(&mut world);
            assert_eq!(one, two, "{w}x{h}: one line and two lines make the same box");
            assert_eq!(one, px(2. * line));
            // A third line eases the box taller, one step of 0.12 s reaching it, and back again.
            world.get_mut::<ComputedNode>(log).unwrap().size.y = 3. * line * scale;
            world.resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(60));
            let Val::Px(three) = height(&mut world) else { panic!() };
            assert!(three > 2. * line && three <= 3. * line + 0.01, "{w}x{h}: the third line grows the box: {three}");
            world.get_mut::<ComputedNode>(log).unwrap().size.y = line * scale;
            world.resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(60));
            let Val::Px(back) = height(&mut world) else { panic!() };
            assert!(back < three && back >= 2. * line - 0.01, "{w}x{h}: it eases back toward two lines: {back}");
        }
    }
    /// CM-1: FireRed's conditions: wild, not a lesson, and the kind caught; a trainer's Pokemon of a caught kind has none.
    #[test]
    fn the_caught_mark_follows_firereds_conditions() {
        assert!(super::caught_mark_shown(true, false, true));
        assert!(!super::caught_mark_shown(true, false, false));
        assert!(!super::caught_mark_shown(false, false, true), "a trainer's Pokemon");
        assert!(!super::caught_mark_shown(true, true, true), "the scripted lessons");
    }
    use super::{button_exists, command_cells, grid_columns, label_size, Action, Cell, MIN_COLUMNS};

    /// D-467: the command bar is ONE GRID of equal columns, two rows by meaning, never by width. Through the real `setup` (the
    /// bar's spawned cells) and `fit_command_bar` (no window), for one to four moves in a wild battle, a trainer's and the practice
    /// battle: the first row holds the moves, the second the other commands in FireRed's order (the ball with its arrows one
    /// cell, first), packed from the left; no hidden cell is left that takes width; and both rows have the larger row's column
    /// count, never under four.
    #[test]
    fn the_command_bar_is_one_grid_built_from_its_cells() {
        use super::{BallCell, BarRow, Screen};
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        app.add_systems(Update, super::fit_command_bar);
        app.insert_resource(Screen::new(true));
        app.update();
        let m = |a: Action| Cell::Button(a);
        for moves in 1..=4usize {
            let first: Vec<Cell> = (0..moves).map(|i| m(Action::Move(i))).collect();
            let cases = [
                ("wild", true, true, vec![m(Action::Run), m(Action::Bag), m(Action::Team), Cell::Ball]),
                // A trainer's battle has no ball's cell (it read just "-"): BAG and POKéMON, half the row each.
                ("trainer", false, true, vec![m(Action::Bag), m(Action::Team)]),
                ("practice", true, false, vec![m(Action::Run), Cell::Ball, m(Action::Reset), m(Action::Close)]),
            ];
            for (what, wild, integrated, second) in cases {
                {
                    let mut screen = app.world_mut().resource_mut::<Screen>();
                    screen.integrated = integrated;
                    screen.battle.is_wild = wild;
                    screen.battle.mons[0].moves = vec!["MOVE_TACKLE".to_string(); moves];
                }
                app.update();
                let world = app.world_mut();
                let mut shown: [Vec<Cell>; 2] = [vec![], vec![]];
                let mut columns = [Vec::new(), Vec::new()];
                let mut rows = world.query::<(&BarRow, &Children, &Node)>();
                let rows: Vec<(usize, Vec<Entity>, Vec<bevy::ui::RepeatedGridTrack>)> = rows.iter(world).map(|(r, c, n)| (r.0, c.iter().collect(), n.grid_template_columns.clone())).collect();
                for (n, children, cols) in rows {
                    columns[n] = cols;
                    for child in children {
                        let node = world.get::<Node>(child).unwrap();
                        if node.display == Display::None {
                            continue;
                        }
                        shown[n].push(match world.get::<Action>(child) {
                            Some(a) => Cell::Button(*a),
                            None => {
                                assert!(world.get::<BallCell>(child).is_some(), "a cell is a button or the ball's cell");
                                Cell::Ball
                            }
                        });
                    }
                }
                assert!(shown[0] == first && shown[1] == second, "{moves} moves, {what}: {shown:?}");
                assert!(shown[0] == command_cells(moves, wild, integrated, 0, false, false)[0] && shown[1] == command_cells(moves, wild, integrated, 0, false, false)[1], "{what}: the layout is built from command_cells");
                // The owner's find: no button of any battle reads empty or "-", and in a trainer's battle the second row is exactly BAG and
                // POKéMON, each spanning half the row (two of four columns); everywhere else a cell takes one column.
                {
                    let mut labels = world.query::<(&super::ButtonLabel, &Text)>();
                    for (label, text) in labels.iter(world) {
                        if shown.iter().flatten().any(|c| *c == Cell::Button(label.0)) {
                            assert!(!text.0.trim().is_empty() && text.0.trim() != "-", "{moves} moves, {what}: a button reads {:?}", text.0);
                        }
                    }
                    let mut buttons = world.query::<(&Action, &Node)>();
                    for (action, node) in buttons.iter(world) {
                        if node.display == Display::None || !matches!(action, Action::Bag | Action::Team | Action::Run) {
                            continue;
                        }
                        let want = if what == "trainer" { GridPlacement::span(2) } else { GridPlacement::auto() };
                        assert!(node.grid_column == want, "{moves} moves, {what}: {action:?} spans {:?}", node.grid_column);
                    }
                    if what == "trainer" {
                        assert!(shown[1] == vec![m(Action::Bag), m(Action::Team)] && grid_columns(&[first.clone(), second.clone()]) == 4, "a trainer's second row holds BAG and POKéMON on four columns");
                    }
                }
                let want = grid_columns(&[first.clone(), second.clone()]);
                let grid: Vec<bevy::ui::RepeatedGridTrack> = bevy::ui::RepeatedGridTrack::flex(want as u16, 1.);
                assert!(columns[0] == grid && columns[1] == grid && want >= MIN_COLUMNS, "{moves} moves, {what}: both rows on {want} columns");
            }
        }
    }

    /// BL-3266: FireRed's party menu: the lead stands large on the left, the five others in a column on the right. The
    /// arrows move by that picture: right or down from the lead to the top of the column, left from the column to the lead,
    /// up and down along the column, up from its top to the lead; the ends stop, and a team of three has only slots 0 to 2.
    #[test]
    fn the_party_chooser_moves_by_the_lead_and_the_column() {
        use firered_native_prototype::list_move::Dir::{Down, Left, Right, Up};
        use super::slot_step;
        assert_eq!([Right, Down, Left, Up].map(|d| slot_step(0, 6, d)), [1, 1, 0, 0]);
        assert_eq!([Up, Down, Left, Right].map(|d| slot_step(1, 6, d)), [0, 2, 0, 1]);
        assert_eq!([Up, Down, Left, Right].map(|d| slot_step(3, 6, d)), [2, 4, 0, 3]);
        assert_eq!([Up, Down, Left, Right].map(|d| slot_step(5, 6, d)), [4, 5, 0, 5], "the end of the column stops");
        assert_eq!([Right, Down].map(|d| slot_step(0, 1, d)), [0, 0], "a team of one has no column");
        assert_eq!(slot_step(2, 3, Down), 2, "a team of three ends at its third");
    }

    /// BL-3266: the stats a Pokemon's button shows with LT (the keyboard's I): its name, level, HP, five stats and moves.
    #[test]
    fn the_stats_the_chooser_shows_are_the_pokemons_own() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng};
        let s = session(Some(0));
        let pikachu = s.data.ids["SPECIES_PIKACHU"];
        let mut rng = Rng { state: 1, calls: 0 };
        let mut mon = Pokemon::create(&s.data, &mut rng, pikachu, 10, 31, Some(0), OtId::Player, 1).unwrap();
        mon.stats = [31, 11, 12, 13, 14, 15];
        mon.hp = 20;
        let text = super::summary_text(&s.data, &mon);
        assert!(text.contains("HP 20/31") && text.contains("ATTACK 11") && text.contains("DEFENSE 12"), "{text}");
        assert!(text.contains("SP. ATK 14") && text.contains("SP. DEF 15") && text.contains("SPEED 13"), "{text}");
        assert!(text.contains("Lv10") && text.contains("MOVES"), "{text}");
    }

    /// R-2 D-8: a double battle's four cards (two a side, one above the other) stand inside the 255 px row, at 1280x720 and 1920x1080, on
    /// the flat panel and over the stage, and no text of a card is clipped: the widest name line (the longest kind's name, or
    /// the widest ten letters of a nickname on the flat panel, at "Lv. 100", with its status badge) and the HP line, measured in
    /// the game's own font at the card's size, fit the room the card's text has; the picture and the card's lines fit its height; and two
    /// cards with their gap are no taller than the row. (The numbers are `card_geometry`'s, the ones the stage's `hud_style` applies;
    /// the row is `ROW_H`, which `setup` spawns.)
    #[test]
    fn a_double_battles_four_cards_fit_the_row_and_clip_no_text() {
        use super::{card_geometry, ROW_H};
        use crate::ui_tokens as t;
        let faces: Vec<ttf_parser::Face> = [t::POPPINS_MEDIUM, t::POPPINS_BOLD].iter().map(|f| ttf_parser::Face::parse(f, 0).unwrap()).collect();
        // The wider of the two weights, whichever the UI draws with.
        let width = |text: &str, size: f32| -> f32 {
            faces
                .iter()
                .map(|face| text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / f32::from(face.units_per_em()) * size)
                .fold(0., f32::max)
        };
        let rules = firered_native_prototype::battle::Data::source();
        let longest_kind = rules.species.iter().map(|s| s.label.clone().unwrap_or_else(|| s.name.clone()).to_uppercase()).max_by(|a, b| width(a, 22.).total_cmp(&width(b, 22.))).unwrap();
        let ten_widest = "W".repeat(10);
        let badge = t::BATTLE_BADGE_H * t::BADGE_ASPECT;
        // A card's lines: the name line (the name, the level, the badge after it, a gap of 10), the HP line of the player's, the HP bar,
        // the experience bar, and the 12 px between those blocks (setup's `info`).
        let name_line = |name: &str| width(&format!("{name}  Lv. 100"), 22.) + 10. + badge;
        let hp_line = width("HP  999 / 999", 22.);
        let own_content_h = 2. * t::BATTLE_BADGE_LINE + 12. + 12. + 12. + t::EXP_BAR_H;
        let foe_content_h = t::BATTLE_BADGE_LINE + 12. + 12.;
        for (w, h) in [(1280., 720.), (1920., 1080.)] {
            let _ = h;
            // The flat panel: 28 px of padding each side of the panel, 24 px between the halves.
            let flat = card_geometry(false, true);
            let half = (w - 2. * 28. - 24.) / 2.;
            let info = half - 2. * flat.pad - flat.image - 16.;
            assert!(name_line(&longest_kind) <= info, "{w}: {longest_kind} Lv. 100 and its badge need {} of the {info} the flat card's text has", name_line(&longest_kind));
            assert!(name_line(&ten_widest) <= info, "{w}: a nickname of ten wide letters needs {} of {info}", name_line(&ten_widest));
            assert!(hp_line <= info, "{w}: the HP line needs {hp_line} of {info}");
            let card_h = (ROW_H - flat.gap) / 2.;
            assert!(2. * card_h + flat.gap <= ROW_H + 0.001, "two cards and their gap stand in the row");
            assert!(flat.image <= card_h - 2. * flat.pad + 0.001, "the {} px picture fits the {card_h} px card's inside", flat.image);
            assert!(own_content_h <= card_h - 2. * flat.pad + 0.001, "the player's card's lines ({own_content_h}) fit the card's inside ({})", card_h - 2. * flat.pad);
            assert!(foe_content_h <= own_content_h);
            // Over the stage: the compact cards, 360 wide, no picture; two a side, the stack no taller than the row.
            let stage = card_geometry(true, true);
            let inside = 360. - 2. * stage.pad;
            assert!(name_line(&longest_kind) <= inside, "{w}: {longest_kind} Lv. 100 and its badge need {} of the {inside} the stage card's text has", name_line(&longest_kind));
            assert!(hp_line <= inside, "the stage card's HP line");
            let stack = 2. * (own_content_h + 2. * stage.pad) + stage.gap;
            assert!(stack <= ROW_H, "{w}: the player's two stage cards ({stack}) stand inside the {ROW_H} px row");
            // The two halves, side by side, and nothing else in the row: the stage's cards leave the middle to the stage.
            assert!(2. * 360. + 2. * 20. < w, "{w}: both halves of cards fit across the window");
        }
        // A single battle's cards are what they were: 192 px pictures, 16 px padding on the panel; 12 px over the stage.
        assert_eq!((card_geometry(false, false).image, card_geometry(false, false).pad, card_geometry(true, false).pad), (192., 16., 12.));
    }

    /// R-2 D-8: the cards are built as the layout says: two halves, the left battler's card above the right's, in the row of `ROW_H`; the
    /// battle of two shows the first card of each half, a double all four, a place left empty none, and the battler choosing has its
    /// card outlined (the target marker's card in the marker's colour).
    #[test]
    fn the_cards_follow_the_battle_and_outline_the_battler_choosing() {
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        app.insert_resource(super::Screen::new(true));
        app.insert_resource(super::super::battle_director::Director::default());
        app.add_systems(Update, super::cards);
        app.update();
        let shown = |app: &mut App| -> [Display; 4] {
            let world = app.world_mut();
            let mut q = world.query::<(&super::CardPart, &Node)>();
            let mut out = [Display::Flex; 4];
            for (part, node) in q.iter(world) {
                if let super::CardPart::Card(b) = part {
                    out[*b] = node.display;
                }
            }
            out
        };
        let outlines = |app: &mut App| -> [Color; 4] {
            let world = app.world_mut();
            let mut q = world.query::<(&super::CardPart, &Outline)>();
            let mut out = [Color::NONE; 4];
            for (part, o) in q.iter(world) {
                if let super::CardPart::Card(b) = part {
                    out[*b] = o.color;
                }
            }
            out
        };
        // The halves hold the cards by battler: the player's (0, 2), then the foe's (1, 3), in the row.
        {
            let world = app.world_mut();
            let mut parts = world.query::<(Entity, &super::CardPart, Option<&ChildOf>)>();
            let rows: Vec<Entity> = parts.iter(world).filter(|(_, p, _)| **p == super::CardPart::Row).map(|(e, ..)| e).collect();
            assert_eq!(rows.len(), 1);
            for (side, cards) in [(0usize, [0usize, 2]), (1, [1, 3])] {
                let half = parts.iter(world).find(|(_, p, _)| **p == super::CardPart::Half(side)).map(|(e, _, parent)| (e, parent.map(ChildOf::parent))).unwrap();
                assert_eq!(half.1, Some(rows[0]), "half {side} is in the row");
                for b in cards {
                    let parent = parts.iter(world).find(|(_, p, _)| **p == super::CardPart::Card(b)).and_then(|(_, _, parent)| parent.map(ChildOf::parent));
                    assert_eq!(parent, Some(half.0), "card {b} stands in half {side}");
                }
            }
            let row = world.get::<Node>(rows[0]).unwrap();
            assert_eq!(row.height, px(super::ROW_H));
        }
        assert_eq!(shown(&mut app), [Display::Flex, Display::Flex, Display::None, Display::None], "a single battle: its two cards");
        // A double battle: the Twins as the field builds them.
        let rules = app.world().resource::<super::Screen>().data.clone();
        let core = firered_native_prototype::core::Data::source();
        let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
        let make = |name: &str, rng: &mut firered_native_prototype::core::Rng| {
            let id = core.ids[&format!("SPECIES_{}", name.to_uppercase())];
            firered_native_prototype::core::Pokemon::create(&core, rng, id, 20, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap()
        };
        let mon = |name: &str, rng: &mut firered_native_prototype::core::Rng| firered_native_prototype::battle::Mon::from_pokemon(&rules, &core, &make(name, rng)).unwrap();
        let mine = vec![mon("Pidgey", &mut rng), mon("Pikachu", &mut rng)];
        let foes = vec![mon("Clefairy", &mut rng), mon("Jigglypuff", &mut rng)];
        let battle = firered_native_prototype::battle::Battle::from_double(&rules, mine, foes, 5).unwrap();
        {
            let mut screen = app.world_mut().resource_mut::<super::Screen>();
            screen.battle = battle;
            screen.integrated = true;
        }
        app.update();
        assert_eq!(shown(&mut app), [Display::Flex; 4], "a double battle: four cards");
        assert_eq!(outlines(&mut app), [Color::NONE; 4], "nobody is choosing yet");
        // Battler 0 chooses: its card is outlined; a move with a target to pick puts the marker on the foe's card, then the partner's.
        {
            let mut screen = app.world_mut().resource_mut::<super::Screen>();
            screen.double_begin();
            assert_eq!(screen.acting(), Some(0));
            let name = screen.battle.mons[0].name.clone();
            assert!(screen.double_question(false, "B", "A").unwrap().starts_with(&format!("What will {name} do?")), "{:?}", screen.double_question(false, "B", "A"));
            assert_eq!(screen.marked(), None);
        }
        app.update();
        assert_eq!(outlines(&mut app), [super::ACTOR_OUTLINE, Color::NONE, Color::NONE, Color::NONE], "battler 0's card is outlined");
        // The place of battler 3 is left empty (B-8): its card is hidden, once the director is not showing a turn.
        {
            let mut screen = app.world_mut().resource_mut::<super::Screen>();
            screen.battle.absent[3] = true;
        }
        app.update();
        assert_eq!(shown(&mut app), [Display::Flex, Display::Flex, Display::Flex, Display::None], "an empty place shows no card");
        // The card left alone in its column keeps its own height and the top of the column: it does not stretch over the empty place.
        {
            let world = app.world_mut();
            let mut parts = world.query::<(&super::CardPart, &Node)>();
            let grow: Vec<(usize, f32)> = parts.iter(world).filter_map(|(p, n)| if let super::CardPart::Card(b) = p { Some((*b, n.flex_grow)) } else { None }).collect();
            let of = |b: usize| grow.iter().find(|(c, _)| *c == b).map(|(_, g)| *g);
            assert_eq!(of(1), Some(0.), "the foe column's card, alone, does not stretch");
            assert_eq!((of(0), of(2)), (Some(1.), Some(1.)), "the player's two share their column");
        }
        // The marker's card has its own colour while a move is aimed.
        {
            let mut screen = app.world_mut().resource_mut::<super::Screen>();
            screen.battle.absent[3] = false;
            if let Some(p) = screen.double_pick.as_mut() {
                p.aiming = Some((0, 1, vec![2, 3, 1]));
            }
            assert_eq!(screen.marked(), Some(1));
            let question = screen.double_question(false, "B", "A").unwrap();
            assert!(question.contains(&screen.battle.mons[1].name), "{question}");
        }
        app.update();
        assert_eq!(outlines(&mut app), [super::ACTOR_OUTLINE, super::TARGET_OUTLINE, Color::NONE, Color::NONE], "the marker is on the foe's card");
        {
            let mut screen = app.world_mut().resource_mut::<super::Screen>();
            if let Some(p) = screen.double_pick.as_mut() {
                p.aiming = Some((0, 2, vec![2, 3, 1]));
            }
        }
        app.update();
        assert_eq!(outlines(&mut app), [super::ACTOR_OUTLINE, Color::NONE, super::TARGET_OUTLINE, Color::NONE], "the marker is on the partner's card");
    }

    /// D-467: the bar's labels are one size for every cell: 18 while the longest fits its cell, a point smaller at a time until it
    /// does, never cut. At 1280x720 and at 960x540 (the game sets no smallest window), four moves with the longest move name
    /// the game has and its PP: the text never spills past its cell, and a narrower bar never has a larger size.
    #[test]
    fn the_bar_s_labels_step_down_together_so_the_longest_never_spills() {
        use crate::ui_tokens as t;
        let data = firered_native_prototype::core::Data::source();
        let longest = (data.text.move_names.values().map(|n| n.chars().count()).max().unwrap().max("STOMPING TANTRUM".len()) as f32) + "  PP 35/35".len() as f32 * super::super::ui_tokens::BATTLE_PP_SCALE;
        let cell = |window: f32| (window - 2. * 20. - 10. * 3.) / 4.;
        let (wide, narrow) = (label_size(cell(1280.), longest), label_size(cell(960.), longest));
        assert!(narrow <= wide && wide <= 18. && narrow >= 10., "{narrow} and {wide}");
        for (window, size) in [(1280., wide), (960., narrow)] {
            let room = cell(window) - 2. * t::BATTLE_BUTTON_PAD - t::GLYPH - t::BATTLE_BUTTON_GAP;
            assert!(longest as f32 * size * 0.6 <= room || size == 10., "{window}: {longest} characters at {size} in {room}");
        }
        assert_eq!(label_size(10_000., longest), 18., "room to spare keeps FireRed's size");
    }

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
        assert_eq!(b.party_active, [0, 0, 0, 0]);
        assert!(!b.party_order[1].is_empty(), "the rival's party");
        assert_eq!(b.forced_switch, [None, None, None, None]);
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

    /// Owner/play-test 12-10: a move button showed "PP 40/20" (GROWTH: FireRed 40, Modern 20). The three tables a move's PP is read from (the
    /// game's `core::Data`, the battle screen's `battle::Data`, the engine's own `BattleData`) must give every move the same number under each
    /// rule set, so a PP written from one and shown from another cannot differ.
    #[test]
    fn every_move_has_the_same_pp_in_the_games_three_tables_under_each_rules_set() {
        let mut s = session(None);
        let (mut differ, mut compared) = (Vec::new(), 0usize);
        for modern in [false, true] {
            s.data.use_modern_numbers(modern);
            let screen_data = if modern { firered_native_prototype::battle::Data::source().with_modern_numbers().expect("the battle screen's Modern numbers load") } else { firered_native_prototype::battle::Data::source() };
            crate::battle_screen::engine_set_modern(modern);
            let engine = firered_native_prototype::engine::active().expect("the engine's data");
            // Left out: MOVE_UNAVAILABLE (a marker, no move); an added move under FireRed's rules (added_moves: Modern's tables alone hold it,
            // and nothing offers it under FireRed's); and under Modern's, an added move the engine does not build yet (added_moves::NOT_ON_ENGINE (the one list):
            // it plays as "But it failed!" and is in neither battle table).
            for (name, id) in s.data.ids.iter().filter(|(k, _)| k.starts_with("MOVE_") && k.as_str() != "MOVE_NONE" && k.as_str() != firered_native_prototype::engine::MOVE_UNAVAILABLE
                && !(firered_native_prototype::added_moves::is_added(k) && (!modern || firered_native_prototype::added_moves::NOT_ON_ENGINE.contains(&k.as_str())))) {
                let core = s.data.moves.get(id).map(|m| m.pp);
                let screen = screen_data.move_data(name).map(|m| m.pp);
                let eng = firered_native_prototype::engine::move_of(engine, name).ok().map(|m| m.pp);
                // Every move is in all three tables with one number: a move missing from one is a difference too.
                if core.is_none() || core != screen || core != eng {
                    differ.push(format!("{name} modern {modern}: game {core:?}, screen {screen:?}, engine {eng:?}"));
                }
                compared += 1;
            }
        }
        s.data.use_modern_numbers(false);
        // The engine's rules switch is this test thread's own (tests): put back as it starts, FireRed's.
        crate::battle_screen::engine_set_modern(false);
        assert!(compared > 0, "no move was compared");
        assert!(differ.is_empty(), "{} moves differ: {differ:#?}", differ.len());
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
        assert!(b.split && b.modern_formula && b.modern_crit && b.modern_fractions && b.modern_status && b.modern_types && b.modern_details && b.modern_abilities);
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
    /// AUDIO-CENSUS must-fix 4 and 11: FireRed plays SE_SELECT on every choice and cursor move of the battle's menus, and the BAG its own
    /// SE_BAG_CURSOR and SE_BAG_POCKET (item_menu.c 681, 1134). A menu opening or closing is not a move.
    #[test]
    fn the_battles_menus_sound_a_choice_and_a_moved_cursor_and_the_bag_its_own() {
        use super::*;
        let mut s = session(Some(0));
        let mut screen = Screen::practice(&s).unwrap();
        let mut seen = screen.selection();
        assert!(screen.heard(&mut seen).is_empty(), "nothing pressed, nothing heard");
        screen.asked(Action::Move(0), &mut s);
        assert_eq!(screen.heard(&mut seen), ["menu.confirm"], "a choice");
        assert!(screen.heard(&mut seen).is_empty(), "heard once");
        screen.bag = Some(BagPick::default());
        assert!(screen.heard(&mut seen).is_empty(), "the bag opening is not a cursor move");
        screen.bag.as_mut().unwrap().cursors[0] = 1;
        assert_eq!(screen.heard(&mut seen), ["bag.cursor"]);
        screen.bag.as_mut().unwrap().pocket = 2;
        assert_eq!(screen.heard(&mut seen), ["bag.pocket"]);
        screen.bag = None;
        assert!(screen.heard(&mut seen).is_empty(), "the bag closing");
        screen.team = Some(TeamPick { forced: false, cursor: 0, note: None, baton: None, item: None });
        assert!(screen.heard(&mut seen).is_empty());
        screen.team.as_mut().unwrap().cursor = 1;
        assert_eq!(screen.heard(&mut seen), ["menu.cursor"], "the party chooser's cursor");
    }

    fn session(choice: Option<usize>) -> super::super::persistence::Session {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let path = firered_native_prototype::TestPath::new(format!("fr3d-practice-{}-{choice:?}-none.json", firered_native_prototype::test_run_id()));
        let mut s = super::super::persistence::Session::open_with_seed(path.to_path_buf(), false, &mut game, &world, 7);
        if let Some(c) = choice {
            super::super::slice_start::give(&mut s, c).unwrap();
        }
        s
    }

    /// MG-4: the MEGA EVOLUTION button is a cell of the bar's second row, first, only while a Mega Evolution is on offer; it is
    /// pressed by M, lit by its own press, and put out by the same press again.
    #[test]
    fn the_mega_button_is_a_cell_only_while_on_offer() {
        let (plain, offered) = (command_cells(4, true, true, 3, false, false), command_cells(4, true, true, 3, true, false));
        assert!(!plain.iter().flatten().any(|c| *c == Cell::Button(Action::Mega)));
        assert_eq!(offered[1].first(), Some(&Cell::Button(Action::Mega)));
        assert_eq!(offered[0], plain[0], "the moves' row is the same");
        assert_eq!(offered[1][1..], plain[1][..], "every other command keeps its place");
        assert!(!button_exists(Action::Mega, 4, true, true, 3, false, false) && button_exists(Action::Mega, 4, false, true, 3, true, false));
        let mut keys = bevy::input::ButtonInput::<bevy::prelude::KeyCode>::default();
        keys.press(bevy::prelude::KeyCode::KeyM);
        assert_eq!(super::battle_key(&keys, &super::Screen::new(true)), Some(Action::Mega));
    }

    fn give_key_stone(s: &mut Sess) {
        let Sess { data, state, .. } = s;
        let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
        assert!(bag.add(data, events, firered_native_prototype::mega::KEY_STONE_ITEM, 1));
    }
    /// MG-1, MG-4, MG-5, MG-11 through the real path: the practice battle is built as a world battle is (`practice_rival` gives the
    /// battle its rule and its Key Stone from the save's rules and bag); a PINSIR holding PINSIRITE. With the rule off, or with no Key
    /// Stone, there is no offer. With both, the button lights, going to the team puts it out, and lit again a move confirms it: with
    /// the animations off the two lines come in order before the move, the PINSIR is its Mega form, the offer is spent, and the
    /// battle is played with the move button until it ends with a winner.
    #[test]
    fn a_mega_battle_from_the_button_to_the_end() {
        use firered_native_prototype::core::{OtId, Pokemon, Rng, Rules};
        let mut s = session(Some(0));
        let mut rng = Rng { state: 1, calls: 0 };
        let mut pinsir = Pokemon::create(&s.data, &mut rng, 127, 40, 31, Some(0), OtId::Player, s.state.trainer_id).unwrap();
        pinsir.moves = [s.data.ids["MOVE_TACKLE"], 0, 0, 0];
        pinsir.pp = [35, 0, 0, 0];
        pinsir.held_item = s.data.ids["ITEM_PINSIRITE"];
        s.state.party[0] = pinsir;
        let mut screen = super::Screen::new(true);
        screen.follow_rules(true);
        let build = |screen: &super::Screen, s: &Sess| super::super::field_screen::practice_rival(&screen.data, &s.data, &s.state).unwrap();
        // The rule off: nothing is offered. No Key Stone: nothing is offered.
        s.state.rules = Some(Rules { mega: Some(false), ..Rules::modern() });
        give_key_stone(&mut s);
        assert!(build(&screen, &s).mega_offer().is_none(), "MEGA EVOLUTION off");
        s.state.rules = Some(Rules::modern());
        s.state.bag.remove(&s.data, firered_native_prototype::mega::KEY_STONE_ITEM, 1);
        assert!(build(&screen, &s).mega_offer().is_none(), "no KEY STONE");
        give_key_stone(&mut s);
        screen.battle = build(&screen, &s);
        assert_eq!(screen.battle.mega_offer().map(|f| f.key.as_str()), Some("pinsir_mega"));
        assert!(command_cells(4, false, false, 1, true, false)[1].contains(&Cell::Button(Action::Mega)));
        // Lit by the press, out by the press again, out by going to the team.
        screen.act(Action::Mega, &mut s);
        assert!(screen.battle.mega.choice[0]);
        screen.act(Action::Mega, &mut s);
        assert!(!screen.battle.mega.choice[0]);
        screen.act(Action::Mega, &mut s);
        screen.act(Action::Team, &mut s);
        assert!(!screen.battle.mega.choice[0], "the team puts it out");
        // A move without the button never Mega Evolves; with it, it does, first.
        screen.act(Action::Mega, &mut s);
        screen.act(Action::Move(0), &mut s);
        let said = screen.battle.log.join(" | ");
        let at = |part: &str| said.find(part).unwrap_or_else(|| panic!("{part}: {said}"));
        assert!(at("is reacting to") < at("KEY STONE!") && at("KEY STONE!") < at("has Mega Evolved into") && at("has Mega Evolved into") < at(" used TACKLE"), "{said}");
        assert!(said.contains("PINSIRITE is reacting to"), "{said}");
        assert_eq!(screen.battle.mons[0].mega.as_deref(), Some("pinsir_mega"));
        assert!(screen.battle.mega_offer().is_none() && !screen.battle.mega.choice[0], "spent for the battle");
        assert!(!command_cells(4, false, false, 1, screen.battle.mega_offer().is_some(), false)[1].contains(&Cell::Button(Action::Mega)));
        for _ in 0..120 {
            if screen.battle.winner.is_some() {
                break;
            }
            screen.act(Action::Move(0), &mut s);
        }
        assert!(screen.battle.winner.is_some(), "{:?}", screen.battle.log.last());
        assert_eq!(screen.battle.mons[0].mega.as_deref(), Some("pinsir_mega"));
        assert_eq!(screen.battle.log.iter().filter(|l| l.contains("has Mega Evolved into")).count(), 1, "once per battle");
    }

    /// BL-3221: the POKéMON button opens the chooser in a trainer's battle as in a wild one (it was wild battles only,
    /// and in a trainer's battle the button was drawn and did nothing); not when nobody else can battle, not once the
    /// battle is over, and not in the practice battle, which does not use the team.
    #[test]
    fn the_pokemon_button_switches_in_a_trainers_battle_too() {
        use super::can_switch;
        assert!(can_switch(true, true, true));
        assert!(!can_switch(false, true, true) && !can_switch(true, false, true) && !can_switch(true, true, false));
        for wild in [true, false] {
            let mut s = session(Some(0));
            let twin = s.state.party[0].clone();
            s.state.party.push(twin);
            let mut screen = super::Screen::new(true);
            screen.integrated = true;
            screen.battle = firered_native_prototype::battle::Battle::new(&screen.data, 5);
            screen.battle.begin().unwrap();
            screen.battle.is_wild = wild;
            screen.act(Action::Team, &mut s);
            assert_eq!(screen.team.as_ref().map(|t| (t.forced, t.cursor)), Some((false, 1)), "wild {wild}: the chooser is open on the other Pokemon");
            // Nobody else able to battle: the button does nothing.
            screen.team = None;
            s.state.party[1].hp = 0;
            screen.act(Action::Team, &mut s);
            assert!(screen.team.is_none(), "wild {wild}: nobody to send in");
            // The battle over: nothing.
            s.state.party[1].hp = 1;
            screen.battle.winner = Some(0);
            screen.act(Action::Team, &mut s);
            assert!(screen.team.is_none(), "wild {wild}: the battle is over");
        }
    }

    /// BUG-ab30c292: in a double battle the Team button opens the chooser for the battler asking (it said "Switching and items are not on the
    /// double battles yet"), the pick is that battler's action, the partner may not pick the same Pokemon, and the BAG opens too.
    #[test]
    fn the_team_and_bag_buttons_work_in_a_double_battle() {
        use firered_native_prototype::battle::{DoubleAction, Mon};
        let mut s = session(Some(0));
        let twin = s.state.party[0].clone();
        s.state.party.extend(std::iter::repeat(twin).take(2));
        let mut screen = super::Screen::new(true);
        screen.integrated = true;
        let mine: Vec<Mon> = s.state.party.iter().map(|p| Mon::from_pokemon(&screen.data, &s.data, p).unwrap()).collect();
        let foes = mine.clone();
        screen.battle = firered_native_prototype::battle::Battle::from_double(&screen.data, mine, foes, 5).unwrap();
        screen.double_begin();
        screen.act(Action::Team, &mut s);
        assert!(screen.error.is_empty(), "{:?}", screen.error);
        assert_eq!(screen.team.as_ref().map(|t| (t.forced, t.cursor)), Some((false, 2)), "the chooser is open on the Pokemon not out");
        screen.act(Action::Slot(1), &mut s);
        assert!(screen.team.as_ref().is_some_and(|t| t.note.is_some()), "a Pokemon already out is refused");
        screen.act(Action::Slot(2), &mut s);
        assert!(screen.team.is_none());
        assert_eq!(screen.double_pick.as_ref().map(|p| (p.battler, p.chosen[0].clone())), Some((2, Some(DoubleAction::Switch(2)))));
        // The partner cannot pick the same one; the BAG opens for it.
        screen.act(Action::Team, &mut s);
        screen.act(Action::Slot(2), &mut s);
        assert!(screen.team.as_ref().and_then(|t| t.note.clone()).is_some_and(|n| n.contains("already been")), "{:?}", screen.team);
        screen.team = None;
        screen.act(Action::Bag, &mut s);
        assert!(screen.bag.is_some() && screen.error.is_empty());
    }

    /// BUG-4153765a: the POKe FLUTE in a double battle is the asking battler's action (it said "not the time"): the bag closes, the choice
    /// is `DoubleAction::Flute` and the partner is asked next; nothing is played until the turn runs.
    #[test]
    fn the_poke_flute_is_a_double_battlers_action() {
        use firered_native_prototype::battle::{DoubleAction, Mon};
        let mut s = session(Some(0));
        let twin = s.state.party[0].clone();
        s.state.party.extend(std::iter::repeat(twin).take(2));
        let mut screen = super::Screen::new(true);
        screen.integrated = true;
        let mine: Vec<Mon> = s.state.party.iter().map(|p| Mon::from_pokemon(&screen.data, &s.data, p).unwrap()).collect();
        let foes = mine.clone();
        screen.battle = firered_native_prototype::battle::Battle::from_double(&screen.data, mine, foes, 5).unwrap();
        screen.double_begin();
        let flute = s.data.ids["ITEM_POKE_FLUTE"];
        screen.choose_item(flute, &mut s);
        assert!(screen.error.is_empty() && screen.bag.is_none(), "{:?}", screen.error);
        let pick = screen.double_pick.as_ref().expect("the partner is asked next");
        assert_eq!(pick.battler, 2);
        assert!(matches!(&pick.chosen[0], Some(DoubleAction::Flute { item, .. }) if item.contains("FLUTE")), "{:?}", pick.chosen);
        assert!(screen.battle.log.is_empty(), "nothing is played before the turn: {:?}", screen.battle.log);
    }

    /// The switch screen's direct buttons (the owner's 0.15.0 photo: CHARMELEON in battle carried X, and MANKEY had none): the Pokemon in
    /// battle has no button, and X, Y, LB, RB, RT go to the ones that can be sent in, in list order, with a fainted slot skipped.
    /// Starts at the controller's button, through the context's own mapping, and ends at the Pokemon the press sends in.
    #[test]
    fn every_pokemon_that_can_be_sent_in_has_a_button_and_the_one_in_battle_has_none() {
        use super::super::gamepad::{button_keys, Ctx, SEND_BUTTONS};
        let mut s = session(Some(0));
        let twin = s.state.party[0].clone();
        s.state.party.extend(std::iter::repeat(twin).take(5));
        for (fainted, want) in [(None, [1, 2, 3, 4, 5]), (Some(2), [1, 3, 4, 5, usize::MAX])] {
            s.state.party.iter_mut().for_each(|m| m.hp = 20);
            if let Some(f) = fainted {
                s.state.party[f].hp = 0;
            }
            let mut screen = super::Screen::new(true);
            screen.integrated = true;
            screen.battle = firered_native_prototype::battle::Battle::new(&screen.data, 5);
            screen.battle.begin().unwrap();
            screen.act(Action::Team, &mut s);
            let direct = super::direct_slots(&screen, &s, false);
            assert!(!direct.contains(&0), "the Pokemon in battle has no button");
            for (i, button) in SEND_BUTTONS.iter().enumerate() {
                let pressed = button_keys(Ctx::BattleSend, *button);
                let n = super::super::gamepad::SEND_JUMP.iter().position(|k| *k == pressed[0]).unwrap();
                assert_eq!(direct.get(n).copied().unwrap_or(usize::MAX), want[i], "button {i}, fainted {fainted:?}");
            }
        }
    }

    /// The owner's 0.15.0 photo of the level-up move screen ("still doesn't show the move being learned"): a level-up into a fifth move
    /// asks, and the question's five cards are the four known moves and the NEW one, each with its type and PP, the NEW one marked,
    /// with the power, accuracy and line of the focused card and of the new move. Starts at the level-up's own steps.
    #[test]
    fn a_level_up_into_a_fifth_move_shows_the_new_move_as_a_marked_card_with_its_info() {
        use firered_native_prototype::learn::Step;
        let mut s = session(Some(0));
        let id = |k: &str| s.data.ids[k];
        let (known, new) = ([id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_LEECH_SEED"), id("MOVE_VINE_WHIP")], id("MOVE_WING_ATTACK"));
        s.state.party[0].moves = known;
        let mut asks = std::collections::VecDeque::new();
        let name = super::party_name(&s, 0);
        super::learn_lines(&s.data, 0, &name, &[Step::Ask { move_id: new }], &mut asks);
        let ask = asks.front().expect("the level-up asks");
        let cards = super::super::pokemon_screen::forget_cards(&s.data, &s.state.party[0], ask.move_id);
        assert_eq!(cards.len(), 5, "four known moves and the new one");
        assert!(cards[4].new && cards[..4].iter().all(|c| !c.new));
        assert!(cards[4].new && cards[4].name == "WING ATTACK" && !cards[4].title().contains("NEW"), "{:?}", cards[4]);
        assert!(cards[4].count.contains("FLYING") && cards[4].count.contains("PP 35/35"), "the new move's PP is x/y like the other four: {:?}", cards[4]);
        assert_eq!(cards[4].title(), "WING ATTACK", "the new move's button never says NEW");
        let compare = super::super::pokemon_screen::forget_compare(&s.data, &s.state.party[0], ask.move_id, 1);
        assert!(compare.learn.power == "60" && compare.learn.accuracy == "100", "{:?}", compare.learn);
        assert_eq!((compare.learn.name.as_str(), compare.learn.pp.as_str()), ("WING ATTACK", "35/35"), "the line never says NEW and the PP is x/y");
        assert!(compare.learn.numbers().contains("PP 35/35"));
        assert_eq!(compare.forget.as_ref().map(|f| f.name.as_str()), Some("GROWL"), "the focused old move");
        assert!(cards[..4].iter().all(|c| c.count.contains("PP ")), "every card has its PP");
    }

    /// The owner's 0.17.0 photo of "Forget which move?" (one band of run-on text, GROWL's power as "---"): the compare panel's words fit
    /// their columns, the five cards' lines fit the cards, and a status move's power is the dash, for every move the game has, at the
    /// handheld's 1920x1200 and at 1280x800, measured in the game's own fonts. Starts at the level-up's own steps (a fifth move asks).
    #[test]
    fn the_forget_screens_compare_panel_fits_and_a_status_moves_power_is_a_dash() {
        use crate::ui_tokens as t;
        use firered_native_prototype::learn::Step;
        let faces: Vec<ttf_parser::Face> = [t::POPPINS_MEDIUM, t::POPPINS_BOLD].iter().map(|f| ttf_parser::Face::parse(f, 0).unwrap()).collect();
        let width = |text: &str, size: f32| -> f32 {
            faces
                .iter()
                .map(|face| text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / f32::from(face.units_per_em()) * size)
                .fold(0., f32::max)
        };
        // The lines a text takes in a column `room` wide, wrapped at its spaces as the UI does.
        let lines_of = |text: &str, size: f32, room: f32| -> usize {
            let (mut lines, mut line) = (1, String::new());
            for word in text.split_whitespace() {
                let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if line.is_empty() || width(&next, size) <= room {
                    line = next;
                } else {
                    lines += 1;
                    line = word.to_string();
                }
            }
            lines
        };
        // The dash is a glyph of the font, so it is drawn and never a hole.
        assert!(faces.iter().any(|f| f.glyph_index(super::super::pokemon_screen::NO_NUMBER.chars().next().unwrap()).is_some()), "the dash has a glyph");

        let mut s = session(Some(0));
        let id = |k: &str| s.data.ids[k];
        let (known, new) = ([id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_LEECH_SEED"), id("MOVE_VINE_WHIP")], id("MOVE_DOUBLE_KICK"));
        s.state.party[0].moves = known;
        let mut asks = std::collections::VecDeque::new();
        let name = super::party_name(&s, 0);
        super::learn_lines(&s.data, 0, &name, &[Step::Ask { move_id: new }], &mut asks);
        let ask = asks.front().expect("the level-up asks");
        // The question is one short line, and GROWL (a status move) shows a dash for its power.
        let question = super::forget_question(&name, &super::super::pokemon_screen::move_name(&s.data, ask.move_id));
        assert!(question.contains(" wants to learn DOUBLE KICK. Which move should it forget?"), "{question}");
        let growl = super::super::pokemon_screen::forget_compare(&s.data, &s.state.party[0], new, 1);
        assert_eq!(growl.forget.as_ref().map(|f| (f.name.as_str(), f.power.as_str())), Some(("GROWL", "\u{2014}")), "a status move's power is a dash, never ---");
        let kept = super::super::pokemon_screen::forget_compare(&s.data, &s.state.party[0], new, 4);
        assert!(kept.forget.is_none() && kept.kept.contains("DOUBLE KICK is not learned"), "{:?}", kept.kept);

        // The UI's logical frame: the window scaled by min(w/1280, h/720), so 1920x1080 lays out as 1280x720 and 1920x1200 as 1280x800.
        // The longest question the game can ask: a long name and a long move.
        let long_question = super::forget_question("CHARMELEON", "STOMPING TANTRUM");
        for ((w, h), pad) in [((1280., 720.), 28.), ((1280., 800.), 28.)] {
            let column = super::forget_column_width(w, pad);
            let card = super::forget_card_text_width(w, pad);
            for (&mv, _) in s.data.moves.iter() {
                let facts = super::super::pokemon_screen::forget_compare(&s.data, &s.state.party[0], mv, 1).learn;
                assert!(width("POWER 250   ACCURACY 100   PP 40/40", super::FORGET_NUMBERS_SIZE) <= column, "{w}: {} numbers {:?}", facts.name, facts.numbers());
                assert!(width(&facts.name, super::FORGET_NAME_SIZE) + 20. + width(t::TYPE_NAMES[facts.ty.min(18)], t::TYPE_CHIP.size) + 2. * t::TYPE_CHIP_PAD <= column, "{w}: {} name and badge", facts.name);
                let rows = lines_of(&facts.line, super::FORGET_LINE_SIZE, column);
                assert!(rows <= super::FORGET_LINE_ROWS, "{w}: {} takes {rows} lines in {column}: {:?}", facts.name, facts.line);
                // A card: the name on one line, the type and the PP on the next.
                assert!(width(&facts.name, super::FORGET_CARD_FONT) <= card, "{w}: card name {} in {card}", facts.name);
                assert!(width(&format!("{}  PP 99/99", t::TYPE_NAMES[facts.ty.min(18)]), super::FORGET_CARD_FONT) <= card, "{w}: card count of {} in {card}", facts.name);
            }
            let room = w - 2. * pad - 2. * t::BATTLE_TEXT_PAD.0;
            assert!(width(&question, t::BATTLE_LINE.size) <= room, "{w}: the question is one line");
            let question_lines = lines_of(&long_question, t::BATTLE_LINE.size, room);
            assert!(question_lines <= 2, "{w}x{h}: {long_question:?} takes {question_lines} lines in {room}");
            let hint = format!("D-pad: choose   Cross: confirm   or press a move's button twice");
            assert!(width(&hint, t::PROMPT.size) <= w - 2. * t::MARGIN, "{w}: the hint fits its bar");
            // The panel and the cards, the question, the hint and the stage's top cards stand in the height.
            let stack = 2. * t::BATTLE_TEXT_PAD.1 + super::log_box_height(question_lines) + t::BATTLE_STAGE_GAP
                + 2. * super::FORGET_PAD + 14. + 4. + 30. + 4. + super::FORGET_NUMBERS_SIZE * 1.2 + 4. + super::FORGET_LINE_ROWS as f32 * super::FORGET_LINE_SIZE * t::DIALOGUE_LINE
                + 10. + super::FORGET_CARD_H + t::PROMPT_H;
            // The panel and the cards never reach the HP boxes at the top (they stand 20 px below it), a double battle's stacks included.
            let [_, foe] = super::stage_stack_heights();
            let g = super::card_geometry(true, false);
            let cards_bottom = 20. + foe.max(t::BATTLE_BADGE_LINE + 12. + 12. + 2. * g.pad);
            assert!(h - stack >= cards_bottom, "{w}x{h}: the lower parts ({stack}) reach the HP boxes (bottom at {cards_bottom})");
        }
    }

    /// A move that locks its user (DIG's charge, HYPER BEAM's recharge): the turn chosen for the player waits until the director has
    /// taken in the turn the player chose. Played in the same frame it wiped that turn's lines: HYPER BEAM was never seen, only
    /// "must recharge!" and a bar that fell on its own.
    #[test]
    fn a_locked_turn_waits_for_the_chosen_one_to_be_shown() {
        let mut s = session(Some(1));
        let mut screen = super::Screen::practice(&s).unwrap();
        let dig = firered_native_prototype::engine::active().and_then(|d| firered_native_prototype::engine::move_of(d, "MOVE_DIG").ok()).expect("DIG is in the battle data");
        screen.data.moves.insert("MOVE_DIG".to_string(), dig);
        {
            let b = &mut screen.battle;
            b.mons[0].moves[0] = "MOVE_DIG".into();
            b.mons[0].pp[0] = 10;
            b.mons[0].stats[3] = 999;
            b.mons[0].level = 50;
        }
        let mut director = super::super::battle_director::Director::default();
        director.buttons_up();
        director.took_in(&screen.battle);
        assert!(director.ready_for_a_turn(&screen.battle), "the buttons are up and nothing is left to show");
        // The player chooses; the director has not run yet, its buttons are still up.
        screen.act(Action::Move(0), &mut s);
        let (turn, said) = (screen.battle.turn, screen.battle.log.clone());
        let ready = director.ready_for_a_turn(&screen.battle);
        assert!(!screen.auto_move(&mut s, ready), "the chosen turn is not shown yet: {said:?} became {:?}", screen.battle.log);
        assert_eq!((screen.battle.turn, &screen.battle.log), (turn, &said));
        // Taken in (and played through to the buttons): now the locked turn plays.
        director.took_in(&screen.battle);
        let ready = director.ready_for_a_turn(&screen.battle);
        assert!(screen.auto_move(&mut s, ready), "{:?}", screen.battle.log);
        assert_eq!(screen.battle.turn, turn + 1);
    }

    /// The five moves that need a recharge, chosen by the player: the turn's line and its animation's start are still there to be
    /// played when the next turn is asked for (FireRed: the move is seen, then "must recharge!" on the turn after).
    #[test]
    fn a_locked_turn_does_not_wipe_a_recharge_move_s_line_and_animation() {
        for id in ["MOVE_HYPER_BEAM", "MOVE_GIGA_IMPACT", "MOVE_BLAST_BURN", "MOVE_FRENZY_PLANT", "MOVE_HYDRO_CANNON"] {
            let mut s = session(Some(1));
            let mut screen = super::Screen::practice(&s).unwrap();
            let mut mv = firered_native_prototype::engine::active().and_then(|d| firered_native_prototype::engine::move_of(d, id).ok()).expect("in the battle data");
            mv.accuracy = 100;
            screen.data.moves.insert(id.to_string(), mv);
            {
                let b = &mut screen.battle;
                b.mons[0].moves[0] = id.into();
                b.mons[0].pp[0] = 5;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
            }
            let mut director = super::super::battle_director::Director::default();
            director.buttons_up();
            director.took_in(&screen.battle);
            screen.act(Action::Move(0), &mut s);
            let ready = director.ready_for_a_turn(&screen.battle);
            screen.auto_move(&mut s, ready);
            let shown = screen.battle.show_events();
            let started = shown.iter().any(|e| matches!(e, firered_native_prototype::show::ShowEvent::AttackAnimation { side: 0, move_id, plays: true, .. } if move_id == id));
            assert!(started, "{id}: its animation is to be played: {:?}", screen.battle.log);
            assert!(screen.battle.log.iter().any(|l| l.contains(" used ") && !l.contains("must recharge")), "{id}: {:?}", screen.battle.log);
        }
    }

    /// The owner's find of 2026-12-07 ("two turn moves like dig still brings you the turn button prompt even tho prompt should be auto skipped and
    /// automatically use dig"): FireRed's HandleTurnActionSelectionState (battle_main.c 3118-3160) never asks for a turn whose move is chosen
    /// (a locked move, a recharge). Through the real path: DIG's first turn charges, the next turn is played by `auto_move` with no pick, DIG
    /// hits and is used up, and the turn after that asks again.
    #[test]
    fn the_second_turn_of_dig_skips_the_menu_and_digs() {
        let mut s = session(Some(1));
        let mut screen = super::Screen::practice(&s).unwrap();
        let dig = firered_native_prototype::engine::active().and_then(|d| firered_native_prototype::engine::move_of(d, "MOVE_DIG").ok()).expect("DIG is in the battle data");
        screen.data.moves.insert("MOVE_DIG".to_string(), dig);
        {
            let b = &mut screen.battle;
            b.mons[0].moves[0] = "MOVE_DIG".into();
            b.mons[0].pp[0] = 10;
            b.mons[0].stats[3] = 999;
            b.mons[0].level = 50;
        }
        // The first turn: DIG digs (the charge), nothing hits yet.
        screen.act(Action::Move(0), &mut s);
        assert!(screen.error.is_empty(), "{}", screen.error);
        assert!(screen.battle.double_auto(0), "the digger is locked into DIG: {:?}", screen.battle.log);
        let (turn, foe_hp) = (screen.battle.turn, screen.battle.mons[1].hp);
        // The menu is not up yet (the lines still play): nothing is played.
        assert!(!screen.auto_move(&mut s, false));
        // The menu would open: the turn is chosen for the player, DIG hits.
        assert!(screen.auto_move(&mut s, true), "{:?}", screen.battle.log);
        assert_eq!(screen.battle.turn, turn + 1);
        assert!(screen.battle.mons[1].hp < foe_hp, "DIG hit: {foe_hp} -> {}", screen.battle.mons[1].hp);
        assert!(screen.error.is_empty(), "{}", screen.error);
        // It is played once, and now the player chooses again.
        assert!(!screen.battle.double_auto(0));
        assert!(!screen.auto_move(&mut s, true));
        // ENCORE only forces the FIGHT choice: the menu is still asked (POKEMON, BAG and RUN stay), so nothing is played for the player.
        screen.battle.encored_move[0] = Some("MOVE_DIG".to_string());
        screen.battle.encore_pos[0] = 0;
        assert!(screen.battle.double_auto(0) && !screen.battle.menu_skipped(0), "encored, not locked");
        let turn = screen.battle.turn;
        assert!(!screen.auto_move(&mut s, true));
        assert_eq!(screen.battle.turn, turn, "no turn was played");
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

    /// A direct button picks its move on one press (the confirm asks before anything is forgotten).
    #[test]
    fn a_direct_button_picks_its_move_on_one_press() {
        use super::forget_jump;
        assert_eq!(forget_jump(0, 2), (2, true), "one press lights the move and picks it");
        assert_eq!(forget_jump(2, 2), (2, true));
        assert_eq!(forget_jump(4, 0), (0, true), "from Do not learn too");
    }

    /// 0.6.1: a button is drawn only for something this battle has. No "-" pills.
    #[test]
    fn a_button_is_drawn_only_for_what_the_battle_has() {
        // A wild battle in the world, two moves: both moves, the ball, running and the team.
        let wild = |a| button_exists(a, 2, true, true, 3, false, false);
        assert!(wild(Action::Move(0)) && wild(Action::Move(1)));
        assert!(!wild(Action::Move(2)) && !wild(Action::Move(3)), "no button for a move the Pokemon does not have");
        assert!(wild(Action::Catch) && wild(Action::Run) && wild(Action::Team));
        assert!(!wild(Action::Reset) && !wild(Action::Close), "a world battle has no Restart or Return");
        // D-185: every choice is in capitals, as FireRed's are (its accented e is its own).
        for choice in super::CHOICES {
            assert!(choice.chars().all(|c| !c.is_lowercase() || c == 'é'), "{choice} is not in capitals");
        }
        // A trainer battle in the world: no ball cell and no running; BAG and POKeMON take the row.
        let trainer = |a| button_exists(a, 4, false, true, 6, false, false);
        assert!((0..4).all(|s| trainer(Action::Move(s))));
        assert!(!trainer(Action::Catch) && !trainer(Action::Run) && trainer(Action::Team));
        // The rival's own battle screen: its two keys, and nothing it cannot do.
        let rival = |a| button_exists(a, 2, false, false, 1, false, false);
        assert!(rival(Action::Reset) && rival(Action::Close));
        assert!(!rival(Action::Catch) && !rival(Action::Run) && !rival(Action::Team));
        // The chooser always has six cards (the empty ones are drawn empty); the learning prompt always its five.
        assert!(wild(Action::Slot(2)) && wild(Action::Slot(5)) && !wild(Action::Slot(6)) && trainer(Action::Slot(5)));
        assert!(wild(Action::Forget(4)));
    }

    /// Through the real keys: one press of a move's button picks it and asks "Forget <MOVE>?"; NO goes back with every move kept; one press
    /// again and YES forgets it and learns the new move in its place.
    #[test]
    fn one_press_asks_to_confirm_yes_forgets_and_no_goes_back() {
        use bevy::prelude::*;
        use firered_native_prototype::learn::Step;
        let mut s = session(Some(0));
        let id = |k: &str| s.data.ids[k];
        let (known, new) = ([id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_LEECH_SEED"), id("MOVE_VINE_WHIP")], id("MOVE_DOUBLE_KICK"));
        s.state.party[0].moves = known;
        let mut asks = std::collections::VecDeque::new();
        let name = super::party_name(&s, 0);
        super::learn_lines(&s.data, 0, &name, &[Step::Ask { move_id: new }], &mut asks);
        let mut screen = super::Screen::new(true);
        screen.party_slot = 99;
        screen.learn = asks;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(screen)
            .insert_resource(super::super::Preferences::load(Default::default()))
            .insert_resource(super::super::battle_director::Director::default())
            .insert_resource(s)
            .insert_resource(ButtonInput::<KeyCode>::default());
        app.add_systems(Update, super::controls);
        let tap = |app: &mut App, key: KeyCode| {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(key);
            keys.clear();
        };
        let confirm = |app: &App| app.world().resource::<super::Screen>().learn.front().and_then(|a| a.confirm);
        let moves = |app: &App| app.world().resource::<super::super::persistence::Session>().state.party[0].moves;
        // One press of the third move's button.
        tap(&mut app, super::super::gamepad::FORGET_JUMP[2]);
        assert_eq!(confirm(&app), Some((2, true)), "a single press picks the move and opens the YES/NO");
        assert_eq!(moves(&app), known, "nothing is forgotten before YES");
        // NO goes back, every move kept, the question still up.
        tap(&mut app, KeyCode::Digit2);
        assert_eq!(confirm(&app), None);
        assert_eq!(moves(&app), known);
        assert_eq!(app.world().resource::<super::Screen>().learn.len(), 1, "the move is still to be learned");
        // Space on the lit move opens the question; Space on YES forgets it.
        tap(&mut app, KeyCode::Space);
        assert_eq!(confirm(&app), Some((2, true)), "A on the lit move opens the question");
        tap(&mut app, KeyCode::Space);
        let after = moves(&app);
        assert!(app.world().resource::<super::Screen>().learn.is_empty(), "the question is answered");
        assert_eq!(after, [known[0], known[1], new, known[3]], "LEECH SEED is replaced by the new move");
        let _ = name;
    }

    // ---- CH-11: choosing which ball to throw ----

    type Sess = super::super::persistence::Session;

    /// Carries exactly these balls (by constant, with how many), nothing else of the POKe BALLS pocket.
    fn carry(s: &mut Sess, balls: &[(&str, u16)]) {
        let Sess { data, state, .. } = s;
        let all: Vec<u16> = data.ids.iter().filter(|(k, _)| k.ends_with("_BALL") && k.starts_with("ITEM_")).map(|(_, v)| *v).collect();
        for id in all {
            let have = firered_native_prototype::shops::in_bag(data, state, id);
            if have > 0 && data.pocket(id) == Some(2) {
                state.bag.remove(data, id, have);
            }
        }
        for (name, n) in balls {
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, data.ids[*name], *n), "{name}");
        }
    }
    fn held(s: &Sess, name: &str) -> u16 {
        firered_native_prototype::shops::in_bag(&s.data, &s.state, s.data.ids[name])
    }

    /// R-6 (battle_util.c 1451-1462, battle_main.c 4252-4255, battle_script_commands.c 9473-9477): against an unidentified Pokemon
    /// Tower GHOST the player's move is refused ("is too scared to move!") and the GHOST's own is "Get out", nothing is spent
    /// or hurt, a ball is dodged (and spent), and RUN always gets away; with the SILPH SCOPE it is an ordinary fight in which
    /// the ball is still dodged.
    #[test]
    fn a_tower_ghost_cannot_be_fought_or_caught_and_running_always_works() {
        use firered_native_prototype::battle::{Battle, Ghost, Mon};
        let make = |s: &Sess, ghost: Ghost| {
            let mut screen = super::Screen::new(true);
            screen.integrated = true;
            let player = Mon::from_pokemon(&screen.data, &s.data, &s.state.party[0]).unwrap();
            let kind = screen.data.species.iter().position(|k| k.name == "Gastly").unwrap();
            let foe = Mon::create_at_level(&screen.data, kind, 15, [31; 6], [0; 6], 0).unwrap();
            screen.battle = Battle::wild(&screen.data, player, foe, 190, 5);
            screen.battle.set_ghost(ghost);
            screen.battle.begin().unwrap();
            screen
        };
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POKE_BALL", 5)]);
        let mut screen = make(&s, Ghost::Unknown);
        assert_eq!(screen.battle.mons[1].name, "GHOST");
        let (hp, foe_hp, pp) = (screen.battle.mons[0].hp, screen.battle.mons[1].hp, screen.battle.mons[0].pp.clone());
        // A move: refused for the player, "Get out" for the GHOST; no damage, no PP, the battle goes on.
        screen.act(Action::Move(0), &mut s);
        let said = screen.battle.log.join(" | ");
        assert!(said.contains("is too scared to move!"), "{said}");
        assert!(said.contains("GHOST: Get out"), "{said}");
        assert!(!said.contains(" used "), "no move is used: {said}");
        assert_eq!((screen.battle.mons[0].hp, screen.battle.mons[1].hp, screen.battle.mons[0].pp.clone(), screen.battle.winner), (hp, foe_hp, pp, None));
        // A ball: dodged and spent, the turn used; the GHOST says "Get out" again.
        screen.act(Action::Bag, &mut s);
        screen.bag.as_mut().unwrap().pocket = 2;
        screen.act(Action::BagItem(0), &mut s);
        let said = screen.battle.log.join(" | ");
        assert!(said.contains("dodged the thrown BALL!") && said.contains("can't be caught!"), "{said}");
        assert_eq!(held(&s, "ITEM_POKE_BALL"), 4, "the ball is spent");
        assert!(!screen.battle.caught && screen.battle.winner.is_none());
        // RUN: always away, with FireRed's line.
        screen.act(Action::Run, &mut s);
        assert!(screen.battle.fled && screen.battle.winner == Some(2));
        assert_eq!(screen.battle.log.last().map(String::as_str), Some("Got away safely!"));

        // With the SCOPE: its moves are used, and the ball is dodged all the same.
        let mut screen = make(&s, Ghost::Unveiled);
        screen.act(Action::Move(0), &mut s);
        let said = screen.battle.log.join(" | ");
        assert!(said.contains(" used ") && !said.contains("too scared") && !said.contains("Get out"), "{said}");
        screen.act(Action::Bag, &mut s);
        screen.bag.as_mut().unwrap().pocket = 2;
        screen.act(Action::BagItem(0), &mut s);
        assert!(screen.battle.log.join(" | ").contains("dodged the thrown BALL!"), "{:?}", screen.battle.log);
        assert!(!screen.battle.caught);
    }

    /// A wild battle in the world against a level 20 foe of kind 3: `certain` makes the catch certain (1 HP, asleep, the
    /// highest catch rate), else a foe that nearly always breaks free.
    fn wild_screen(s: &Sess, certain: bool) -> super::Screen {
        use firered_native_prototype::battle::{Battle, Mon};
        let mut screen = super::Screen::new(true);
        screen.integrated = true;
        let player = Mon::from_pokemon(&screen.data, &s.data, &s.state.party[0]).unwrap();
        let mut foe = Mon::create_at_level(&screen.data, 3, 20, [31; 6], [0; 6], 0).unwrap();
        let rate = if certain { 255 } else { 3 };
        if certain {
            (foe.hp, foe.status) = (1, 2);
        }
        screen.battle = Battle::wild(&screen.data, player, foe, rate, 5);
        screen.battle.begin().unwrap();
        screen
    }

    /// The Safari Zone game's battle, from the player's presses on its menu (BALL, BAIT, ROCK, RUN stand in the moves' four places and
    /// take their keys): the menu is FireRed's four and nothing else; BAIT halves and ROCK doubles the catch factor as battle_main.c 4383-4412
    /// do (20 down to 10, 5, then 3 where it would be 2 or less; up to 6, 12, then 20 where it would pass it), each with FireRed's line
    /// (STRINGID_THREWBAIT, STRINGID_THREWROCK) and the foe's turn after it (it flees, or "is eating!" and "is angry!" while the count
    /// lasts); a BALL costs one SAFARI BALL ("{PLAYER} used SAFARI BALL!"), and a throw that does not catch with none left ends the battle
    /// with the ANNOUNCER's line (B_OUTCOME_NO_SAFARI_BALLS); RUN ends it at once, with no line from the foe. The foe's flee roll is a draw,
    /// so the walk is made under many seeds and each is checked against what FireRed does whichever way the draw fell.
    #[test]
    fn the_safari_menu_throws_balls_bait_and_rocks_as_firered_does() {
        let mut s = session(Some(0));
        // The menu: the four places, none of the ordinary buttons.
        let cells = super::command_cells(super::SAFARI_MENU.len(), true, true, 6, false, true);
        assert_eq!((cells[0].len(), cells[1].len()), (4, 0), "BALL BAIT / ROCK RUN, in the moves' places");
        for gone in [Action::Bag, Action::Team, Action::Run, Action::Catch, Action::BallPrev, Action::Reset, Action::Close] {
            assert!(!super::button_exists(gone, 4, true, true, 6, false, true), "{gone:?} is not on the Safari menu");
        }
        let start = |s: &Sess, seed: u32, balls: u8, catch_rate: u8| {
            let mut screen = wild_screen(s, false);
            screen.battle.rng.state = seed;
            screen.battle.begin_safari(0, catch_rate, balls);
            screen
        };
        let foe = |screen: &super::Screen| screen.battle.mons[1].name.to_uppercase();
        let said = |screen: &super::Screen, text: &str| screen.battle.log.iter().any(|l| l.contains(text));
        for seed in 1..=40u32 {
            // BAIT and ROCK change the catch factor (20 with a catch rate of 255) and are said as FireRed says them.
            let mut screen = start(&s, seed, 30, 255);
            let (mut factors, mut over) = (Vec::new(), false);
            for place in [1, 1, 1, 2, 2, 2] {
                screen.act(Action::Move(place), &mut s);
                if screen.battle.winner.is_some() {
                    over = true;
                    break;
                }
                factors.push(screen.battle.safari.as_ref().unwrap().catch);
            }
            assert!(said(&screen, &format!("RED threw some BAIT at the {}!", foe(&screen))), "{:?}", screen.battle.log);
            if over {
                // It fled in the middle of the walk: the battle is over with FireRed's line.
                assert!(said(&screen, &format!("Wild {} fled!", foe(&screen))), "{:?}", screen.battle.log);
                assert_eq!((screen.battle.winner, screen.battle.fled), (Some(2), true));
            } else {
                assert_eq!(factors, [10, 5, 3, 6, 12, 20], "FireRed's halving (never under 3) and doubling (at most 20)");
                assert!(said(&screen, &format!("RED threw a ROCK at the {}!", foe(&screen))));
                assert!(said(&screen, "is angry!") || said(&screen, "is watching") || said(&screen, "is eating!"), "the foe's turn is said: {:?}", screen.battle.log);
            }
            // BALL: one SAFARI BALL a throw; a catch rate of 0 can never catch, so the second throw ends the game.
            let mut screen = start(&s, seed, 2, 0);
            screen.act(Action::Move(0), &mut s);
            assert!(said(&screen, "RED used SAFARI BALL!") && screen.battle.safari.as_ref().unwrap().balls == 1, "{:?}", screen.battle.log);
            assert!(!screen.battle.caught);
            if screen.battle.winner.is_none() {
                screen.act(Action::Move(0), &mut s);
                if screen.battle.winner.is_none() {
                    panic!("two throws and the game is not over: {:?}", screen.battle.log);
                }
                if screen.battle.safari.as_ref().unwrap().out_of_balls {
                    assert!(said(&screen, "You're out of SAFARI BALLS! Game over!"), "{:?}", screen.battle.log);
                    assert_eq!((screen.battle.winner, screen.battle.safari.as_ref().unwrap().balls), (Some(2), 0));
                }
            }
            // RUN: the battle ends at once as RAN, and the foe says nothing.
            let mut screen = start(&s, seed, 30, 45);
            let lines = screen.battle.log.len();
            screen.act(Action::Move(3), &mut s);
            assert_eq!((screen.battle.winner, screen.battle.fled, screen.battle.log.len()), (Some(2), true, lines), "RUN says nothing and the foe does not take its turn");
        }
    }

    /// The old man's lesson menu, through the real `setup` and `fit_command_bar` (as the command bar's grid test above): with the lesson running the bar shows FIGHT, BAG,
    /// POKeMON and RUN, the buttons of FireRed's old man menu (gText_BattleMenu), in our bar's one-row order (FIGHT, RUN, BAG, POKeMON): no move buttons (the player's TACKLE
    /// and the rest) and no ball button, though the player's Pokemon knows four moves and carries balls in a wild battle; the same screen outside the lesson shows its
    /// four moves and the ball's cell, and no FIGHT.
    #[test]
    fn the_lessons_command_bar_has_no_moves_and_no_ball() {
        use super::{BallCell, BarRow, Screen};
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        app.add_systems(Update, super::fit_command_bar);
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POKE_BALL", 5)]);
        app.insert_resource(Screen::new(true));
        {
            let mut screen = app.world_mut().resource_mut::<Screen>();
            screen.integrated = true;
            screen.battle.is_wild = true;
            screen.battle.mons[0].moves = vec!["MOVE_TACKLE".to_string(); 4];
        }
        app.update();
        let shown = |app: &mut App| {
            let world = app.world_mut();
            let mut shown: [Vec<Cell>; 2] = [vec![], vec![]];
            let mut rows = world.query::<(&BarRow, &Children)>();
            let rows: Vec<(usize, Vec<Entity>)> = rows.iter(world).map(|(r, c)| (r.0, c.iter().collect())).collect();
            for (n, children) in rows {
                for child in children {
                    if world.get::<Node>(child).unwrap().display == Display::None {
                        continue;
                    }
                    shown[n].push(match world.get::<Action>(child) {
                        Some(a) => Cell::Button(*a),
                        None => {
                            assert!(world.get::<BallCell>(child).is_some(), "a cell is a button or the ball's cell");
                            Cell::Ball
                        }
                    });
                }
            }
            shown
        };
        let m = |a: Action| Cell::Button(a);
        let outside = shown(&mut app);
        assert_eq!(outside[0], (0..4).map(|i| m(Action::Move(i))).collect::<Vec<_>>(), "outside the lesson: four moves");
        assert!(outside[1].contains(&Cell::Ball), "outside the lesson: the ball's cell");
        super::super::scripted_battle::start(&mut app.world_mut().resource_mut::<Screen>(), &s, &super::super::scripted_battle::OLD_MAN).unwrap();
        {
            let mut screen = app.world_mut().resource_mut::<Screen>();
            screen.battle.mons[0].moves = vec!["MOVE_TACKLE".to_string(); 4];
        }
        app.update();
        let lesson = shown(&mut app);
        assert!(lesson[0].is_empty(), "the lesson: no move buttons: {lesson:?}");
        assert!(outside[1].iter().all(|c| *c != m(Action::Fight)), "outside the lesson: no FIGHT button");
        assert_eq!(lesson[1], vec![m(Action::Fight), m(Action::Run), m(Action::Bag), m(Action::Team)], "the lesson: FIGHT, RUN, BAG and POKeMON, no ball: {lesson:?}");
    }

    /// CH-4, CH-5, CH-6: the ball button throws the selected ball at one press, with one kind or several; left and right
    /// step through exactly the kinds carried, in the pocket's order, and wrap, with no turn and no ball spent; a kind that
    /// runs out hands over to the next; the save remembers.
    #[test]
    fn the_ball_button_throws_the_selected_ball_and_left_and_right_step_it() {
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POKE_BALL", 5), ("ITEM_GREAT_BALL", 3), ("ITEM_ULTRA_BALL", 1)]);
        let mut screen = wild_screen(&s, false);
        let lines = screen.battle.log.len();
        assert_eq!(super::selected_ball(&s), Some((s.data.ids["ITEM_POKE_BALL"], 5)), "a save with no choice: the POKe BALL");
        assert_eq!(super::ball_button(&s), (s.data.ids["ITEM_POKE_BALL"], 5, true), "several kinds: the arrows");
        // Right, right, right wraps: GREAT, ULTRA, POKe; left goes back round.
        let ids = ["ITEM_GREAT_BALL", "ITEM_ULTRA_BALL", "ITEM_POKE_BALL"].map(|n| s.data.ids[n]);
        for want in ids {
            screen.act(Action::BallNext, &mut s);
            assert_eq!(s.state.selected_ball, want);
        }
        screen.act(Action::BallPrev, &mut s);
        assert_eq!(s.state.selected_ball, ids[1], "left wraps to the last kind");
        assert_eq!((held(&s, "ITEM_POKE_BALL"), held(&s, "ITEM_GREAT_BALL"), held(&s, "ITEM_ULTRA_BALL")), (5, 3, 1), "no ball spent");
        assert_eq!((screen.battle.turn, screen.battle.log.len()), (0, lines), "no turn, no line");
        // One press throws the selected ULTRA BALL, the only one: its kind runs out, the next in the pocket's order is
        // selected (the POKe BALL takes the ULTRA BALL's place at the end of the pocket).
        screen.act(Action::Catch, &mut s);
        assert_eq!(held(&s, "ITEM_ULTRA_BALL"), 0);
        assert_eq!(screen.battle.log[lines], "RED used ULTRA BALL!", "{:?}", screen.battle.log);
        assert_eq!(s.state.selected_ball, s.data.ids["ITEM_POKE_BALL"], "handed over");
        assert_eq!(super::ball_button(&s), (s.data.ids["ITEM_POKE_BALL"], 5, true));
        // Two kinds left: still stepping. One kind only: the arrows go and a stale choice is replaced.
        screen.act(Action::BallPrev, &mut s);
        assert_eq!(s.state.selected_ball, s.data.ids["ITEM_GREAT_BALL"]);
        carry(&mut s, &[("ITEM_GREAT_BALL", 2)]);
        assert_eq!(super::ball_button(&s), (s.data.ids["ITEM_GREAT_BALL"], 2, false), "one kind: no arrows");
        screen.act(Action::BallNext, &mut s);
        assert_eq!(s.state.selected_ball, s.data.ids["ITEM_GREAT_BALL"], "with one kind nothing steps");
        s.state.selected_ball = s.data.ids["ITEM_ULTRA_BALL"];
        assert_eq!(super::selected_ball(&s), Some((s.data.ids["ITEM_GREAT_BALL"], 2)), "a kind not carried: the first kind of the pocket");
        // The save remembers the selected ball; a save made before it has the POKe BALL.
        s.state.selected_ball = s.data.ids["ITEM_GREAT_BALL"];
        let saved = serde_json::to_string(&s.state).unwrap();
        let back: firered_native_prototype::core::State = serde_json::from_str(&saved).unwrap();
        assert_eq!(back.selected_ball, s.data.ids["ITEM_GREAT_BALL"]);
        let mut old: serde_json::Value = serde_json::from_str(&saved).unwrap();
        old.as_object_mut().unwrap().remove("selected_ball");
        let old: firered_native_prototype::core::State = serde_json::from_value(old).unwrap();
        assert_eq!(old.selected_ball, s.data.ids["ITEM_POKE_BALL"]);
        // No ball at all: the button is greyed with a count of 0 and a press does nothing.
        carry(&mut s, &[]);
        assert_eq!(super::ball_button(&s).1, 0);
        let (turn, lines) = (screen.battle.turn, screen.battle.log.len());
        screen.act(Action::Catch, &mut s);
        assert_eq!((screen.battle.turn, screen.battle.log.len(), screen.error.as_str()), (turn, lines, ""), "FireRed has no line for it");
    }

    /// CH-5 (b), CH-2: a ball thrown from the BAG's POKe BALLS pocket becomes the selected ball; the BAG's POKe BALLS pocket
    /// lists no SAFARI BALL.
    #[test]
    fn a_ball_thrown_from_the_bag_becomes_the_selected_one() {
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POKE_BALL", 5), ("ITEM_SAFARI_BALL", 4), ("ITEM_GREAT_BALL", 3)]);
        let list = super::battle_items(&s, 2);
        assert_eq!(list.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [s.data.ids["ITEM_POKE_BALL"], s.data.ids["ITEM_GREAT_BALL"]], "no SAFARI BALL outside a Safari battle");
        let mut screen = wild_screen(&s, true);
        screen.act(Action::Bag, &mut s);
        assert_eq!(screen.bag.as_ref().expect("the BAG opens").pocket, 0, "first time: the ITEMS pocket");
        // OPEN_BAG_LAST: it opens on the pocket it was last left on.
        screen.act(Action::BagBack, &mut s);
        screen.bag_memory.pocket = 2;
        screen.act(Action::Bag, &mut s);
        assert_eq!(screen.bag.as_ref().unwrap().pocket, 2);
        screen.act(Action::BagItem(1), &mut s);
        assert!(screen.bag.is_none(), "the BAG closes at the throw");
        assert_eq!(held(&s, "ITEM_GREAT_BALL"), 2);
        assert_eq!(s.state.selected_ball, s.data.ids["ITEM_GREAT_BALL"]);
        assert_eq!(screen.battle.log.last().unwrap(), &format!("Gotcha! {} was caught!", screen.battle.mons[1].name));
        assert!(screen.battle.log.iter().any(|l| l == "RED used GREAT BALL!"));
        assert!(screen.battle.caught && screen.battle.mons[1].poke_ball == s.data.ids["ITEM_GREAT_BALL"]);
    }

    /// BattleUseFunc_PokeDoll through the BAG (item_use.c 821-831, BattleScript_UseFluffyTail): in a wild battle the POKe DOLL and the FLUFFY
    /// TAIL end it at once as RAN with one of the item used up, no foe turn and one line (the BAG's "{PLAYER} used the {ITEM}."), even where a RUN would be refused (a foe that traps);
    /// in a trainer's battle nothing is used and the battle goes on.
    #[test]
    fn the_poke_doll_and_the_fluffy_tail_are_a_sure_escape_from_a_wild_battle_only() {
        let mut s = session(Some(0));
        for name in ["ITEM_POKE_DOLL", "ITEM_FLUFFY_TAIL"] {
            let Sess { data, state, .. } = &mut s;
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, data.ids[name], 2), "{name}");
        }
        let pick = |screen: &mut super::Screen, s: &mut Sess, name: &str| {
            let at = super::battle_items(s, 0).iter().position(|(i, _)| *i == s.data.ids[name]).unwrap_or_else(|| panic!("{name} is listed in the first pocket"));
            let b = screen.bag.as_mut().expect("the BAG is open");
            b.pocket = 0;
            b.cursors[0] = at;
            screen.act(Action::BagItem(at % super::BAG_PAGE), s);
        };
        for name in ["ITEM_POKE_DOLL", "ITEM_FLUFFY_TAIL"] {
            // A trainer's battle: not the time.
            let mut screen = wild_screen(&s, false);
            screen.battle.is_wild = false;
            screen.act(Action::Bag, &mut s);
            let lines = screen.battle.log.len();
            pick(&mut screen, &mut s, name);
            assert!(screen.battle.winner.is_none() && !screen.battle.fled && held(&s, name) == 2 && screen.battle.log.len() == lines, "{name}: a trainer's battle goes on");
            // A wild battle, with a foe that traps its holder: the escape is sure.
            let mut screen = wild_screen(&s, false);
            screen.battle.mons[1].ability = 23; // SHADOW TAG
            screen.act(Action::Bag, &mut s);
            let lines = screen.battle.log.len();
            pick(&mut screen, &mut s, name);
            assert_eq!((screen.battle.winner, screen.battle.fled), (Some(2), true), "{name}: the battle ended as RAN");
            assert_eq!(held(&s, name), 1, "{name}: one is used up");
            let shown = crate::bag_screen::item_name(&s.data, s.data.ids[name]);
            let said = &screen.battle.log[lines..];
            assert!(screen.bag.is_none() && said.len() == 1 && said[0] == format!("RED used the\n{shown}."), "{name}: the BAG closed, one line: {said:?}");
            assert!(screen.battle.events.iter().any(|e| matches!(e, firered_native_prototype::show::ShowEvent::Effect { name } if name == "SE_FLEE")), "{name}: the flee sound plays");
            let _ = screen.battle.mons[1].ability;
            // Put the used one back for the next round.
            let Sess { data, state, .. } = &mut s;
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, data.ids[name], 1));
        }
    }

    /// The BAG in a battle (0.10.4), through the real path: every item is listed in the pockets FireRed's battle BAG opens
    /// (item_menu.c GoToBagMenu, OpenContextMenu 1344-1365); the BERRY POUCH opens as its own list; an item with no battle use
    /// is "{item} is selected." (FireRed's menu has CANCEL only); a battle use the engine lacks gets the "not the time" line
    /// and is not used; a medicine goes to the team's chooser and heals.
    #[test]
    fn the_bag_in_a_battle_does_what_firered_s_does_with_each_item() {
        let mut s = session(Some(0));
        for (name, n) in [("ITEM_POTION", 2), ("ITEM_REPEL", 1), ("ITEM_POKE_DOLL", 1), ("ITEM_TM01", 1), ("ITEM_ORAN_BERRY", 2), ("ITEM_POMEG_BERRY", 1)] {
            let Sess { data, state, .. } = &mut s;
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, data.ids[name], n), "{name}");
        }
        let mut screen = wild_screen(&s, false);
        screen.act(Action::Bag, &mut s);
        let id = |s: &Sess, n: &str| s.data.ids[n];
        let pick = |screen: &mut super::Screen, s: &mut Sess, pocket: usize, name: &str| {
            let at = super::battle_items(s, pocket).iter().position(|(i, _)| *i == s.data.ids[name]).unwrap_or_else(|| panic!("{name} is listed in pocket {pocket}"));
            let b = screen.bag.as_mut().expect("the BAG is open");
            b.pocket = pocket;
            b.cursors[pocket] = at;
            screen.act(Action::BagItem(at % super::BAG_PAGE), s);
        };
        let note = |screen: &super::Screen| screen.bag.as_ref().and_then(|b| b.note.clone());
        let (turn, lines) = (screen.battle.turn, screen.battle.log.len());
        // No battle use: not listed at all (owner's ask 2026-12-07), so there is no row to choose.
        let listed = |s: &Sess, pocket: usize, name: &str| super::battle_items(s, pocket).iter().any(|(i, _)| *i == s.data.ids[name]);
        assert!(!listed(&s, 0, "ITEM_REPEL") && !listed(&s, 0, "ITEM_TM01") && listed(&s, 0, "ITEM_POTION"));
        // The POKe DOLL in a trainer's battle: "not the time" (BattleUseFunc_PokeDoll), FireRed's line, nothing used, no turn.
        screen.battle.is_wild = false;
        pick(&mut screen, &mut s, 0, "ITEM_POKE_DOLL");
        screen.battle.is_wild = true;
        assert_eq!(note(&screen).as_deref(), Some("OAK: RED! This isn't the time to use that!"));
        assert_eq!((held(&s, "ITEM_POKE_DOLL"), held(&s, "ITEM_REPEL"), screen.battle.turn, screen.battle.log.len(), screen.team.is_none()), (1, 1, turn, lines, true));
        // The KEY ITEMS pocket lists only the BERRY POUCH ("Open"): the TM CASE has no battle use.
        assert!(!listed(&s, 1, "ITEM_TM_CASE") && listed(&s, 1, "ITEM_BERRY_POUCH"));
        pick(&mut screen, &mut s, 1, "ITEM_BERRY_POUCH");
        assert_eq!(screen.bag.as_ref().map(|b| b.pocket), Some(4), "the pouch's own list");
        assert_eq!(super::battle_items(&s, 4).len(), 1, "a berry with no battle use is not listed");
        assert!(!listed(&s, 4, "ITEM_POMEG_BERRY"));
        // B goes back to the KEY ITEMS, not out of the BAG; the pouch is never the pocket the BAG opens on.
        screen.act(Action::BagBack, &mut s);
        assert_eq!(screen.bag.as_ref().map(|b| b.pocket), Some(1));
        assert_eq!(screen.bag_memory.pocket, 1);
        pick(&mut screen, &mut s, 1, "ITEM_BERRY_POUCH");
        pick(&mut screen, &mut s, 4, "ITEM_ORAN_BERRY");
        assert!(screen.team.as_ref().is_some_and(|t| t.item == Some(id(&s, "ITEM_ORAN_BERRY"))), "a berry with a battle use goes to the team's chooser");
        screen.team = None;
        // A medicine: the chooser, then it heals the one in battle, and is used up.
        screen.battle.mons[0].hp = 1;
        pick(&mut screen, &mut s, 0, "ITEM_POTION");
        assert!(screen.team.as_ref().is_some_and(|t| t.item == Some(id(&s, "ITEM_POTION"))));
        let potions = held(&s, "ITEM_POTION");
        screen.act(Action::Slot(0), &mut s);
        assert_eq!(held(&s, "ITEM_POTION"), potions - 1);
        assert!(screen.battle.mons[0].hp > 1 && screen.bag.is_none(), "healed, and the BAG closed");
        assert!(screen.battle.log.iter().any(|l| l.contains("HP was restored")), "{:?}", screen.battle.log);
    }

    /// look-c04-lesson-trade-evolution: the bag's question stands alone in the two-line message box. Under the old man's "What will the / old man
    /// do?" it was a third and a fourth line (the pocket, the question and the keys), and the box showed "old man do?" on top. The keys are the pill's.
    #[test]
    fn the_bag_question_stands_alone_and_its_keys_are_the_pills() {
        let asked = "What will the\nold man do?";
        let bag = "BALLS   Use which item?";
        assert_eq!(super::prompt_in_box(asked, bag, true), bag, "the bag's question is the whole message");
        assert_eq!(super::prompt_in_box(asked, "Who will you send in?", false), format!("{asked}\nWho will you send in?"), "other prompts still go under the line");
        let pad = super::super::gamepad::Pad::default();
        let keys = super::bag_help(false, &pad);
        assert_eq!(keys, "1-6, or up/down + Space: Use   Left/Right: Pocket   Shift: Back", "the keyboard's keys, as the third line had them");
        assert_eq!(
            super::bag_help(true, &pad),
            "D-pad up/down + A: Use   D-pad left/right: Pocket   B: Back",
            "the pad's keys (Xbox names)"
        );
    }

    /// look-c04-lesson-trade-evolution: the bottom hint bar stands over the rows of buttons, so each row that can be up with it is lifted above it:
    /// the team's slots, the YES / NO and the BAG's items (the catch lesson's bag had its POKe BALL and BACK buttons under the bar).
    #[test]
    fn the_bag_row_stands_above_the_hint_bar_like_the_other_rows() {
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        app.add_systems(Startup, super::setup);
        let mut screen = super::Screen::new(true);
        screen.active = true;
        screen.integrated = true;
        screen.bag = Some(super::BagPick::default());
        app.insert_resource(screen);
        let mut director = super::super::battle_director::Director::default();
        director.buttons_up();
        app.insert_resource(director);
        app.insert_resource(super::super::gamepad::Pad::default());
        app.add_systems(Update, super::chooser_hint);
        app.update();
        app.update();
        let world = app.world_mut();
        let bar = world.query_filtered::<&Node, With<super::ChooserHint>>().single(world).unwrap().clone();
        assert_ne!(bar.display, Display::None, "the bar is up with the BAG");
        let lift = px(super::super::ui_tokens::PROMPT_H);
        let bag = world.query_filtered::<&Node, With<super::BagRow>>().single(world).unwrap().margin.bottom;
        assert_eq!(bag, lift, "the bag's row is lifted by the bar's height, so its bottom edge is above the bar");
        assert_eq!(bar.height, lift, "and the bar is that high");
        let slots = world.query_filtered::<&Node, With<super::SlotRow>>().single(world).unwrap().margin.bottom;
        let next = world.query_filtered::<&Node, With<super::NextRow>>().single(world).unwrap().margin.bottom;
        assert_eq!((slots, next), (lift, lift), "the other rows are lifted the same way");
    }

    /// The battle BAG lists only items with a battle use (owner 2026-12-07): over every item of the table, an item is listed in
    /// its pocket exactly when its decomp `battleUsage` is set (the SAFARI BALL aside), none of the key items without one
    /// shows, and a POKe BALL thrown from the filtered list among unusable items still catches.
    #[test]
    fn the_battle_bag_lists_only_items_with_a_battle_use() {
        let mut s = session(Some(0));
        let safari = s.data.ids["ITEM_SAFARI_BALL"];
        let ids: Vec<u16> = s.data.items.keys().copied().collect();
        let mut checked = 0;
        for id in ids {
            let Some(pocket) = s.data.pocket(id) else { continue };
            if pocket > 2 {
                continue;
            }
            let usage = s.data.items[&id].fields.get("battleUsage").and_then(|v| v.as_u64()).unwrap_or(0);
            {
                let Sess { data, state, .. } = &mut s;
                let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
                bag.add(data, events, id, 1);
            }
            let listed = super::battle_items(&s, pocket).iter().any(|(i, _)| *i == id);
            assert_eq!(listed, usage != 0 && id != safari, "item {id} (pocket {pocket}, battleUsage {usage})");
            // Taken out again: a pocket holds so many kinds, and a full one would refuse the kinds that come after (the table's order is random).
            {
                let Sess { data, state, .. } = &mut s;
                state.bag.remove(data, id, 1);
            }
            checked += 1;
        }
        assert!(checked > 100, "the table was walked ({checked})");
        // The real path: balls among a REPEL, a TM and a POTION; the first ball row throws and catches.
        carry(&mut s, &[("ITEM_POKE_BALL", 5), ("ITEM_GREAT_BALL", 2)]);
        let mut screen = wild_screen(&s, true);
        screen.bag_memory.pocket = 2;
        screen.act(Action::Bag, &mut s);
        let row = super::battle_items(&s, 2).iter().position(|(i, _)| *i == s.data.ids["ITEM_POKE_BALL"]).expect("POKe BALL listed");
        screen.act(Action::BagItem(row), &mut s);
        assert!(screen.bag.is_none() && screen.battle.caught, "{:?}", screen.battle.log);
        assert_eq!(held(&s, "ITEM_POKE_BALL"), 4);
    }

    /// OAK's "Keep your eyes on your POKeMON's HP." (gText_KeepAnEyeOnHP): FireRed's first battle says it at the first POTION, before the
    /// potion's own lines, once (FIRST_BATTLE_MSG_FLAG_HP_RESTORE); an ordinary battle never.
    #[test]
    fn oak_says_keep_an_eye_on_hp_at_the_first_potion_of_the_first_battle_only() {
        let oak = |s: &Sess| firered_native_prototype::engine::string_pages("gText_KeepAnEyeOnHP", s.state.player_name())[0].clone();
        for first in [true, false] {
            let mut s = session(Some(0));
            carry(&mut s, &[("ITEM_POTION", 3)]);
            let mut screen = wild_screen(&s, true);
            screen.battle.first_battle = first;
            screen.battle.flags = if first { 0 } else { 3 };
            screen.battle.mons[0].hp = 1;
            let potion = s.data.ids["ITEM_POTION"];
            let said = oak(&s);
            screen.use_item_now(potion, 0, 0, &mut s);
            let at = screen.battle.log.iter().position(|l| *l == said);
            let healed = screen.battle.log.iter().position(|l| l.contains("HP was restored"));
            assert_eq!(at.is_some(), first, "{:?}", screen.battle.log);
            if let (Some(at), Some(healed)) = (at, healed) {
                assert!(at < healed, "OAK first, then the potion's line");
            }
            screen.battle.mons[0].hp = 1;
            screen.use_item_now(potion, 0, 0, &mut s);
            assert!(screen.battle.log.iter().filter(|l| **l == said).count() <= usize::from(first), "once: {:?}", screen.battle.log);
        }
    }

    /// The owner's find of 2026-12-07 ("healing with an item like potion ... just jumps to full ... in battle the hp doesn't fill on its own but
    /// rather an enemy damaging move fills and then depletes it"): a POTION from the BAG is a bar of its own that runs up from the old value,
    /// FireRed's BattleScript_ItemRestoreHP (healthbarupdate, datahpupdate, the line), and it comes before anything the foe does.
    #[test]
    fn a_potion_from_the_bag_runs_the_bar_up_before_the_foe_moves() {
        use super::super::battle_director::{turn_beats, Beat};
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POTION", 3)]);
        let mut screen = wild_screen(&s, true);
        screen.battle.first_battle = false;
        screen.battle.flags = 3;
        let max = screen.battle.mons[0].stats[0];
        screen.battle.mons[0].hp = 1;
        let potion = s.data.ids["ITEM_POTION"];
        screen.use_item_now(potion, 0, 0, &mut s);
        let to = screen.battle.mons[0].hp;
        assert!(to > 1, "the potion healed");
        let beats = turn_beats(&screen.battle.show_events(), false, "", true);
        let up = beats.iter().position(|b| matches!(b, Beat::Bar { side: 0, from: 1, to: t, .. } if *t == to));
        assert!(up.is_some(), "a bar runs up 1 -> {to} on its own beat: {beats:?}");
        let foe = beats.iter().position(|b| matches!(b, Beat::Bar { side: 1, .. } | Beat::Act(_)));
        assert!(foe.is_none_or(|f| up.unwrap() < f), "the bar rises before the foe moves: {beats:?}");
        // At FireRed's pace: more than one frame, from the old value.
        let shown: Vec<u16> = (0..200).map(|f| firered_native_prototype::show::bar_value(max, 1, to, f)).collect();
        assert!(shown[0] <= 2 && shown.iter().filter(|v| **v < to).count() >= 2, "{shown:?}");
    }

    /// CH-2, CH-3, CH-11 (c): with the team and every box full, FireRed's line is shown in the BAG, the BAG stays open,
    /// no ball is spent and no turn passes; against a trainer the ball is spent, both of FireRed's lines are said in order
    /// after the throw's and the foe moves.
    #[test]
    fn the_bag_s_way_a_full_box_says_firered_s_line_and_a_trainer_blocks() {
        use firered_native_prototype::core::BoxPokemon;
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POKE_BALL", 5)]);
        let mut screen = wild_screen(&s, true);
        let lines = screen.battle.log.len();
        let mon = s.state.party[0].clone();
        while s.state.party.len() < 6 {
            s.state.party.push(mon.clone());
        }
        for slots in s.state.storage.boxes.iter_mut() {
            slots.fill(Some(BoxPokemon::from(mon.clone())));
        }
        screen.act(Action::Bag, &mut s);
        screen.bag.as_mut().unwrap().pocket = 2;
        screen.act(Action::BagItem(0), &mut s);
        assert_eq!(screen.bag.as_ref().and_then(|b| b.note.as_deref()), Some("The BOX is full."));
        assert_eq!((held(&s, "ITEM_POKE_BALL"), screen.battle.turn, screen.battle.log.len()), (5, 0, lines), "nothing spent, no turn");
        screen.act(Action::BagBack, &mut s);
        screen.act(Action::Catch, &mut s);
        assert_eq!((screen.error.as_str(), held(&s, "ITEM_POKE_BALL")), ("The BOX is full.", 5), "the button is the same path");
        // A trainer's Pokemon.
        let mut s = session(Some(0));
        carry(&mut s, &[("ITEM_POKE_BALL", 5)]);
        let mut screen = super::Screen::new(true);
        screen.integrated = true;
        screen.battle = firered_native_prototype::battle::Battle::new(&screen.data, 5);
        screen.battle.begin().unwrap();
        let lines = screen.battle.log.len();
        assert!(!screen.battle.is_wild);
        screen.act(Action::Bag, &mut s);
        screen.bag.as_mut().unwrap().pocket = 2;
        screen.act(Action::BagItem(0), &mut s);
        let said: Vec<&str> = screen.battle.log[lines..].iter().map(String::as_str).collect();
        assert_eq!(&said[..3], ["RED used POKé BALL!", "The TRAINER blocked the BALL!", "Don't be a thief!"], "{said:?}");
        assert!(said[3..].iter().any(|l| l.contains(" used ")), "the foe moves: {said:?}");
        assert_eq!(held(&s, "ITEM_POKE_BALL"), 4, "the ball is spent");
        assert!(screen.bag.is_none() && screen.battle.winner.is_none());
        // The ball button against a trainer does nothing.
        let before = screen.battle.log.len();
        screen.act(Action::Catch, &mut s);
        assert_eq!((screen.battle.log.len(), held(&s, "ITEM_POKE_BALL")), (before, 4));
    }

    /// CH-7 (LG-50), CH-11 (a): every ball item FireRed's table gives BattleUseFunc_PokeBallEtc goes through the one
    /// path: listed when carried (the SAFARI BALL only in a Safari battle), thrown, counted down by one, its own number
    /// stored on the caught Pokemon, its model chosen; and no kind of ball is told from another by a number in the screen.
    #[test]
    fn all_twelve_balls_go_through_one_path() {
        let mut s = session(Some(0));
        let balls: Vec<u16> = {
            let mut v: Vec<u16> = s.data.items.iter().filter(|(_, i)| i.fields.get("battleUseFunc").and_then(|f| f.as_str()) == Some("BattleUseFunc_PokeBallEtc")).map(|(id, _)| *id).collect();
            v.sort();
            v
        };
        assert_eq!(balls.len(), 12, "FireRed's twelve balls");
        let safari = s.data.ids["ITEM_SAFARI_BALL"];
        let models: std::collections::HashSet<&str> = ["ball_master", "ball_ultra", "ball_great", "ball_premier", "ball_poke"].into_iter().collect();
        for &ball in &balls {
            let name = s.data.items[&ball].fields["itemId"].as_str().unwrap().to_string();
            carry(&mut s, &[(name.as_str(), 3)]);
            assert_eq!(super::battle_items(&s, 2).iter().any(|(id, _)| *id == ball), ball != safari, "{name} listed when carried");
            // Without Brilliant Diamond's balls each takes a Let's Go model; with them the seven take their own.
            assert!(models.contains(super::super::battle_stage::ball_key(ball, |_| false)), "{name}'s model");
            let own = ["ball_safari", "ball_net", "ball_dive", "ball_nest", "ball_repeat", "ball_timer", "ball_luxury"];
            let with_bd = super::super::battle_stage::ball_key(ball, |_| true);
            assert_eq!(with_bd, if (5..=11).contains(&ball) { own[usize::from(ball - 5)] } else { super::super::battle_stage::ball_key(ball, |_| false) }, "{name} with Brilliant Diamond's balls");
            if ball == safari {
                continue;
            }
            let mut screen = wild_screen(&s, true);
            s.state.selected_ball = ball;
            screen.act(Action::Catch, &mut s);
            assert_eq!(screen.error, "", "{name}");
            assert_eq!(held(&s, &name), 2, "{name} counted down by one");
            assert!(screen.battle.caught, "{name}: a sleeping foe on 1 HP is caught by any ball");
            assert_eq!(screen.battle.mons[1].poke_ball, ball, "{name}'s number is stored");
            assert!(screen.battle.log.iter().any(|l| *l == format!("RED used {}!", super::super::bag_screen::item_name(&s.data, ball))), "{name}: {:?}", screen.battle.log);
        }
        // The SAFARI BALL is refused by the rules, spending nothing, and never listed.
        carry(&mut s, &[("ITEM_SAFARI_BALL", 3)]);
        let mut screen = wild_screen(&s, true);
        assert!(screen.throw_ball(safari, &mut s).is_err());
        assert_eq!(held(&s, "ITEM_SAFARI_BALL"), 3);
        // The screen's own code names no ball by its number or its constant.
        let source = include_str!("battle_screen.rs");
        let code = &source[..source.find("#[cfg(test)]").unwrap()];
        for bad in ["ITEM_POKE_BALL", "ITEM_GREAT_BALL", "ITEM_ULTRA_BALL", "ITEM_MASTER_BALL", "ITEM_PREMIER_BALL"] {
            assert!(!code.contains(bad), "battle_screen.rs names {bad}");
        }
    }
    /// The owner's find (0.17.1): the trainer's SHIFT question read "Will ASH change POKéMON? Use next POKéMON?". It is FireRed's two pages, naming the
    /// Pokemon the trainer is about to send out, and "Use next POKéMON?" belongs only to the question after the player's own Pokemon faints.
    #[test]
    fn the_shift_question_names_the_next_pokemon_and_never_says_use_next() {
        let pages = crate::battle_screen::shift_pages("BUG CATCHER RICK", "Kakuna", "ASH");
        assert_eq!(pages, ["BUG CATCHER RICK is about to use KAKUNA.".to_string(), "Will ASH change POKéMON?".to_string()]);
        let ask = |shift| crate::battle_screen::UseNext { cursor: 0, answer: None, first: 1, single: false, shift };
        assert_eq!(crate::battle_screen::next_question(&ask(true)), None, "the SHIFT question has no \"Use next\" line");
        assert_eq!(crate::battle_screen::next_question(&ask(false)), Some("Use next POKéMON?"));
    }
}

#[cfg(test)]
mod said_once_tests {
    use super::*;

    /// BUG-5e1a7c16: the question was printed as a page, then put under itself when YES and NO came up.
    #[test]
    fn a_question_already_in_the_box_is_not_put_under_itself() {
        let text = prompt_in_box(USE_NEXT_LINE, USE_NEXT_LINE, false);
        assert_eq!(text.matches(USE_NEXT_LINE).count(), 1, "{text:?}");
        assert_eq!(prompt_in_box("PIKACHU fainted!", USE_NEXT_LINE, false), "PIKACHU fainted!\nUse next POKéMON?");
    }
}

/// The flat panel's heading, and the line under it in a trainer's battle (`moves`, `switch`: what to press).
pub(super) fn panel_title(is_wild: bool) -> &'static str {
    if is_wild { "WILD POKÉMON BATTLE" } else { "TRAINER BATTLE" }
}

pub(super) fn trainer_line(moves: &str, switch: &str) -> String {
    format!("Trainer battle. Fight with [{moves}] or switch with [{switch}].")
}

#[cfg(test)]
mod panel_word_tests {
    /// BUG-c7866735: the panel drawn when there is no 3D stage said every trainer battle was the first rival's, with a test starter.
    #[test]
    fn a_trainer_battle_on_the_flat_panel_is_not_called_a_test() {
        assert_eq!(super::panel_title(false), "TRAINER BATTLE");
        assert_eq!(super::panel_title(true), "WILD POKÉMON BATTLE");
        assert_eq!(super::trainer_line("1-4", "6"), "Trainer battle. Fight with [1-4] or switch with [6].");
    }
}
