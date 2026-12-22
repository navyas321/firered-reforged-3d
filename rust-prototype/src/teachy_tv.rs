//! TEACHY TV (item_use.c FieldUseFunc_TeachyTv, teachy_tv.c, battle_controller_pokedude.c): the lessons, their list, their texts and the
//! parties of the four demonstration battles, as FireRed has them. The texts are generated from src/data/text/teachy_tv.h (the escapes
//! \n \l \p are kept as FireRed writes them); the lists are teachy_tv.c 168-225 and 553-565.
#![allow(dead_code)]

pub const STR_TEACH_BATTLE: &str = r#"Teach me how to battle."#;
pub const STR_STATUS_PROBLEMS: &str = r#"What are status problems?"#;
pub const STR_TYPE_MATCHUPS: &str = r#"What are type matchups?"#;
pub const STR_CATCH_PKMN: &str = r#"I want to catch POKéMON."#;
pub const STR_ABOUT_T_MS: &str = r#"Teach me about TMs."#;
pub const STR_REGISTER_ITEM: &str = r#"How do I register an item?"#;
pub const STR_CANCEL: &str = r#"CANCEL"#;
pub const TEXT_POKEDUDE_SAYS_HELLO: &str = r#"Hey, all you TRAINERS out there!\nHELLO, TRAINERS!\p……… ……… ………\pCome on, let me hear you!\nHELLO, TRAINERS!\lIt's me, the POKé DUDE!\p"#;
pub const TEXT_BATTLE_SCRIPT1: &str = r#"Today, the POKé DUDE's here to\ntell you about how you can battle\lPOKéMON!\pSay you're out for a stroll when,\nsuddenly, a wild POKéMON appears!\pIt's up to you to smartly use your\nPOKéMON and their moves to reduce\lthe opponent's HP to nothing, and\lclaim victory!\pI'll show you how to do that in\nperson and for sure!\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_BATTLE_SCRIPT2: &str = r#"Well, did you get that?\pEven if your own POKéMON's HP\nfalls to zero, and it becomes\lunable to battle, not to worry!\pJust take it to any POKéMON\nCENTER and heal it!\pAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_STATUS_SCRIPT1: &str = r#"Today, the POKé DUDE's here to\ntell you about status problems!\pStatus problems include poisoning,\nparalysis, sleep, burn…\pThere are a couple others, but\nthey really are trouble.\pGet any one, and your POKéMON\nmay become useless in battle.\pYou know, it hurts the POKé DUDE\nto see a POKéMON suffer…\pSo, what should you do if your\nPOKéMON gets a status problem?\pWell, you've got me to show you!\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_STATUS_SCRIPT2: &str = r#"Poisoning or paralysis don't go\naway after a battle.\pIf a POKéMON is poisoned, it loses\nHP even while you're walking.\pYou should heal POKéMON of these\nkinds of problems right away.\pUse an item, or try to get to a\nPOKéMON CENTER for healing.\pThat wasn't hard, was it?\nAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_MATCHUPS_SCRIPT1: &str = r#"Does everyone know about type\nmatchups?\pPOKéMON and their moves all\nbelong to certain types.\pFor example, there are such types\nas GRASS and WATER.\pYou need to consider the type of\nthe move used to attack…\pAnd, the type of the POKéMON that\nis hit by that attack.\pDepending on how those two types\nmatch up, the damage can change.\pYou see, it depends on whether\nthe type matchup is good or bad.\pIf you don't know how matchups\nwork, battles will be tough.\pSo, let me demonstrate exactly\nwhat I mean.\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_MATCHUPS_SCRIPT2: &str = r#"Is it possible to launch an attack\nthat will inflict heavy damage?\pDoes the opposing POKéMON pose\na threat to your POKéMON?\pIs there any chance that it may\nhave disastrously tough moves?\pWatch the type matchups to gain\nthe upper hand!\pAll righty, be seeing you!\pOh, for the COOL-type POKé DUDE,\nAWESOME-type kids like you match\lup perfectly!\pRemember, a good deed a day\nbrings happiness to stay!"#;
pub const TEXT_CATCHING_SCRIPT1: &str = r#"Today, the POKé DUDE's going to\nshow you how to catch POKéMON!\pJust imagine… A groovy POKéMON\nsuddenly appearing in the wild!\pOh, you want it!\nYou just can't help it!\pOh, you have to catch it!\nYou gotta have it!\pLet me show you how you can make\nit happen!\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_CATCHING_SCRIPT2: &str = r#"If your first POKé BALL fails to\ncatch the POKéMON, don't give up!\pKeep throwing POKé BALLS…\nIt's bound to work sometime!\pAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_T_MS_SCRIPT1: &str = r#"Hey, everyone!\nDo you all have TMs?\pA TM, Technical Machine, is an\namazingly great item!\pIt teaches POKéMON a move that\nit may not learn when leveling up!\pIsn't that just great? What a\nconvenient world we live in!\pOpen the TM CASE and check out\nthe TMs you have.\pYou can check them out in detail,\ntoo."#;
pub const TEXT_T_M_TYPES: &str = r#"POKé DUDE: NORMAL, WATER, GRASS…\nTMs also come in types.\pCheck the type and teach it to\na POKéMON that matches up well.\pFor example, WATER PULSE is\nsuitable for WATER-type POKéMON.\pBULLET SEED is a move that most\nGRASS-type POKéMON can learn.\pThere's one other thing!"#;
pub const TEXT_READ_T_M_DESCRIPTION: &str = r#"Don't just look at the type, read\nthe description, too.\pIt will contain hints about what\nPOKéMON might learn the move.\pFor example, take a move like\nFOCUS PUNCH.\pIt doesn't sound like anything a\nbird or fish POKéMON can learn.\pSo, try using it on POKéMON with\narms that can throw punches!"#;
pub const TEXT_T_MS_SCRIPT2: &str = r#"Wow, I talked a lot today!\nAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_REGISTER_SCRIPT1: &str = r#"A TRAINER's BAG has a bunch of\nnifty, convenient features!\pTake stuff in the KEY ITEMS\nPOCKET, for instance.\pYou can use a key item without\nopening the BAG every time.\pFor example, let's pretend I have\na TEACHY TV in my BAG.\pI can register it for instant use,\nand I'll show you how!\pAll righty, here goes!\pKeep your eyes glued to the sorta\nsuper POKé DUDE SHOW!"#;
pub const TEXT_REGISTER_SCRIPT2: &str = r#"And now, your TEACHY TV is\nregistered.\pHow do you use it?\nWell, here's how it works.\pOnce an item in the KEY ITEMS\nPOKCET is registered, you can use\lit by pressing SELECT.\pSo, you've given yourself\none-touch access to TEACHY TV.\pAll it takes for you to see me is\npressing one button!\pThat kind of attention is a little\nembarrassing!\pAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;

// The POKe DUDE's voice-over texts of the four battle lessons (data/text/pokedude.inc), generated from the reference file.
pub const TEXT_PD_SPEEDIER_BATTLER_GOES_FIRST: &str = r#"POKé DUDE: The speedier of the\nbattlers gets to attack first."#;
pub const TEXT_PD_MY_RATTATA_FASTER_THAN_PIDGEY: &str = r#"It looks like my RATTATA was\nfaster than the PIDGEY."#;
pub const TEXT_PD_BATTLERS_TAKE_TURNS_ATTACKING: &str = r#"The battlers take turns attacking\nand reducing each other's HP."#;
pub const TEXT_PD_MY_RATTATA_WON_GETS_E_X_P: &str = r#"My RATTATA reduced the foe's HP\nto zero, so it wins!\pThe POKéMON that took part in the\nbattle get EXP. Points.\pWhen a POKéMON collects enough\nEXP. Points, it levels up.\pLeveling up makes your POKéMON\nstronger than before."#;
pub const TEXT_PD_UH_OH_RATTATA_POISONED: &str = r#"POKé DUDE: Uh-oh…\nMy RATTATA has been poisoned…\pIf a POKéMON is poisoned, it loses\nHP steadily."#;
pub const TEXT_PD_HEAL_STATUS_RIGHT_AWAY: &str = r#"If a POKéMON develops a status\nproblem, heal it right away."#;
pub const TEXT_PD_USING_ITEM_TAKES_TURN: &str = r#"Using an item on a POKéMON uses\nup one turn, though.\pNow, it's the opponent's turn!"#;
pub const TEXT_PD_YAY_WE_MANAGED_TO_WIN: &str = r#"Yay!\nWe managed to win!"#;
pub const TEXT_PD_WATER_NOT_VERY_EFFECTIVE_AGAINST_GRASS: &str = r#"POKé DUDE: The move BUBBLE is\na WATER-type attack.\pThe targeted ODDISH is a\nGRASS/POISON-type POKéMON.\pThe WATER-type attack is absorbed\nby the GRASS-type POKéMON…\pAs a result, the move becomes not\nvery effective, and inflicts only\lhalf the usual damage."#;
pub const TEXT_PD_GRASS_EFFECTIVE_AGAINST_WATER: &str = r#"Uh-oh, this is not good!\pThe ABSORB attack you just saw\nis a GRASS-type move.\pPOLIWAG is a WATER-type POKéMON.\pSo, ABSORB becomes super\neffective, doubling the damage."#;
pub const TEXT_PD_LETS_TRY_SHIFTING_MONS: &str = r#"It's not going to be easy to win\nwith this matchup…\pLet's try shifting POKéMON!"#;
pub const TEXT_PD_SHIFTING_USES_TURN: &str = r#"Shifting POKéMON in and out uses\nup one turn.\pNow, it's the opponent's turn."#;
pub const TEXT_PD_BUTTERFREE_DOUBLE_RESISTS_GRASS: &str = r#"BUTTERFREE is a BUG/FLYING-type\nPOKéMON.\pAgainst this POKéMON, a GRASS-\ntype attack…\p…inflicts only half the usual\ndamage on a BUG-type POKéMON…\p…And, it also causes only half the\ndamage on a FLYING-type POKéMON.\pTherefore, BUTTERFREE, being a\nBUG/FLYING POKéMON, only takes\lone quarter of the usual damage."#;
pub const TEXT_PD_BUTTERFREE_GOOD_AGAINST_ODDISH: &str = r#"ODDISH is a GRASS/POISON-type\nPOKéMON.\pA FLYING- or PSYCHIC-type attack\nis super effective against it.\pOne of those types of attacks will\ninflict double the usual damage.\pOkay, here we go!"#;
pub const TEXT_PD_YEAH_WE_WON: &str = r#"Yeah!\nWe won!"#;
pub const TEXT_PD_WEAKEN_MON_BEFORE_CATCHING: &str = r#"POKé DUDE: When you're trying to\ncatch a POKéMON, don't throw any\lPOKé BALLS right away.\pFirst, you need to weaken it by\nreducing its HP."#;
pub const TEXT_PD_BEST_IF_TARGET_STATUSED: &str = r#"Okay, that should be good enough.\pBut, if it's possible, it would be\nbest if the target has a status\lproblem.\pFor instance, it would be easier\nto catch if it were asleep or\lparalyzed."#;
pub const TEXT_PD_CANT_DOUBLE_UP_ON_STATUS: &str = r#"This will make the POKéMON a lot\neasier to catch!\pOh, yes. If you paralyze a\nPOKéMON, you can't make it fall\lasleep on top of paralysis.\pIn other words, you can't double\nup status problems, okay?"#;
pub const TEXT_PD_LET_ME_THROW_BALL: &str = r#"Okay!\nLet me throw my POKé BALL!"#;
pub const TEXT_PD_PICK_BEST_KIND_OF_BALL: &str = r#"Before you throw a POKé BALL,\nconsider the condition and the\ltype of POKéMON, and pick the kind\lof BALL that would work best."#;

/// The lessons, in the order of the list (TTVSCR_*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson { Battle, Status, Matchups, Catching, Tms, Register }

/// One row of the list: the lesson (None: CANCEL) and its line.
pub struct Row { pub lesson: Option<Lesson>, pub line: &'static str }

/// The list the menu shows (teachy_tv.c TeachyTvSetupWindow 553-565): without the TM CASE in the BAG the TMs and REGISTER lessons are not listed
/// (5 rows: the four battle lessons and CANCEL).
pub fn rows(has_tm_case: bool) -> Vec<Row> {
    let mut v = vec![
        Row { lesson: Some(Lesson::Battle), line: STR_TEACH_BATTLE },
        Row { lesson: Some(Lesson::Status), line: STR_STATUS_PROBLEMS },
        Row { lesson: Some(Lesson::Matchups), line: STR_TYPE_MATCHUPS },
        Row { lesson: Some(Lesson::Catching), line: STR_CATCH_PKMN },
    ];
    if has_tm_case {
        v.push(Row { lesson: Some(Lesson::Tms), line: STR_ABOUT_T_MS });
        v.push(Row { lesson: Some(Lesson::Register), line: STR_REGISTER_ITEM });
    }
    v.push(Row { lesson: None, line: STR_CANCEL });
    v
}

/// What the POKe DUDE says before the lesson (the greeting, then the lesson's first text) and after it.
pub fn texts(lesson: Lesson) -> (&'static str, &'static str) {
    match lesson {
        Lesson::Battle => (TEXT_BATTLE_SCRIPT1, TEXT_BATTLE_SCRIPT2),
        Lesson::Status => (TEXT_STATUS_SCRIPT1, TEXT_STATUS_SCRIPT2),
        Lesson::Matchups => (TEXT_MATCHUPS_SCRIPT1, TEXT_MATCHUPS_SCRIPT2),
        Lesson::Catching => (TEXT_CATCHING_SCRIPT1, TEXT_CATCHING_SCRIPT2),
        Lesson::Tms => (TEXT_T_MS_SCRIPT1, TEXT_T_MS_SCRIPT2),
        Lesson::Register => (TEXT_REGISTER_SCRIPT1, TEXT_REGISTER_SCRIPT2),
    }
}

/// One Pokemon of a demonstration battle (battle_controller_pokedude.c 2326-2416): the player's side first.
pub struct Mon { pub player: bool, pub species: &'static str, pub level: u8, pub moves: [&'static str; 4], pub nature: &'static str, pub male: bool }

/// The party and opponent of a battle lesson (InitPokedudePartyAndOpponent); None for TMs and REGISTER.
pub fn party(lesson: Lesson) -> Option<&'static [Mon]> {
    match lesson {
        Lesson::Battle => Some(&[
            Mon { player: true, species: "SPECIES_RATTATA", level: 15, moves: ["MOVE_TACKLE", "MOVE_TAIL_WHIP", "MOVE_HYPER_FANG", "MOVE_QUICK_ATTACK"], nature: "NATURE_LONELY", male: true },
            Mon { player: false, species: "SPECIES_PIDGEY", level: 18, moves: ["MOVE_TACKLE", "MOVE_SAND_ATTACK", "MOVE_GUST", "MOVE_QUICK_ATTACK"], nature: "NATURE_NAUGHTY", male: true },
        ]),
        Lesson::Status => Some(&[
            Mon { player: true, species: "SPECIES_RATTATA", level: 15, moves: ["MOVE_TACKLE", "MOVE_TAIL_WHIP", "MOVE_HYPER_FANG", "MOVE_QUICK_ATTACK"], nature: "NATURE_LONELY", male: true },
            Mon { player: false, species: "SPECIES_ODDISH", level: 14, moves: ["MOVE_ABSORB", "MOVE_SWEET_SCENT", "MOVE_POISON_POWDER", "MOVE_NONE"], nature: "NATURE_RASH", male: true },
        ]),
        Lesson::Matchups => Some(&[
            Mon { player: true, species: "SPECIES_POLIWAG", level: 15, moves: ["MOVE_WATER_GUN", "MOVE_HYPNOSIS", "MOVE_BUBBLE", "MOVE_NONE"], nature: "NATURE_RASH", male: true },
            Mon { player: true, species: "SPECIES_BUTTERFREE", level: 15, moves: ["MOVE_CONFUSION", "MOVE_POISON_POWDER", "MOVE_STUN_SPORE", "MOVE_SLEEP_POWDER"], nature: "NATURE_RASH", male: true },
            Mon { player: false, species: "SPECIES_ODDISH", level: 14, moves: ["MOVE_ABSORB", "MOVE_SWEET_SCENT", "MOVE_POISON_POWDER", "MOVE_NONE"], nature: "NATURE_RASH", male: true },
        ]),
        Lesson::Catching => Some(&[
            Mon { player: true, species: "SPECIES_BUTTERFREE", level: 15, moves: ["MOVE_CONFUSION", "MOVE_POISON_POWDER", "MOVE_SLEEP_POWDER", "MOVE_STUN_SPORE"], nature: "NATURE_RASH", male: true },
            Mon { player: false, species: "SPECIES_JIGGLYPUFF", level: 11, moves: ["MOVE_SING", "MOVE_DEFENSE_CURL", "MOVE_POUND", "MOVE_NONE"], nature: "NATURE_CAREFUL", male: true },
        ]),
        Lesson::Tms | Lesson::Register => None,
    }
}


/// What the controller is asked to do (the battle commands the voice-over table names, battle_controller_pokedude.c 2146-2320): the
/// player's action menu, move menu, party menu and bag opening; the strings the battle prints that the table waits for (the foe used a
/// move, the player's Pokemon gained EXP, the foe is fast asleep); the end of the battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd { Action, Move, Pokemon, Bag, FoeUsedMove, GainedExp, FoeAsleep, End }

/// One header of a lesson's voice-over table: the command it waits for and its text (None: the C's callback is NULL, it passes with no text).
pub struct Header { pub cmd: Cmd, pub text: Option<&'static str> }

/// What the POKe DUDE's player does at a menu (the action cursor of sInputScripts_ChooseAction: 0 FIGHT, 1 BAG, 2 POKeMON).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice { Fight, Item, Switch }

/// A battle lesson's whole script: its voice-over table, the player's action at each menu, and the move slot each side picks at each move menu
/// (the player's, the foe's); every list starts again at its first row after its last (PokedudeSimulateInputChooseMove: cursor 255).
pub struct Script { pub headers: &'static [Header], pub actions: &'static [Choice], pub moves: &'static [(usize, usize)] }

/// How long a menu stays up before its scripted press: the C's delay of 64 frames (the cursor moves at half of it).
pub const MENU_FRAMES: u32 = 64;

const fn h(cmd: Cmd, text: &'static str) -> Header { Header { cmd, text: Some(text) } }
const fn quiet(cmd: Cmd) -> Header { Header { cmd, text: None } }

static SCRIPT_BATTLE: Script = Script {
    headers: &[h(Cmd::Action, TEXT_PD_SPEEDIER_BATTLER_GOES_FIRST), h(Cmd::FoeUsedMove, TEXT_PD_MY_RATTATA_FASTER_THAN_PIDGEY), h(Cmd::Action, TEXT_PD_BATTLERS_TAKE_TURNS_ATTACKING), h(Cmd::GainedExp, TEXT_PD_MY_RATTATA_WON_GETS_E_X_P)],
    actions: &[Choice::Fight],
    moves: &[(2, 2)],
};
static SCRIPT_STATUS: Script = Script {
    headers: &[quiet(Cmd::Action), h(Cmd::Action, TEXT_PD_UH_OH_RATTATA_POISONED), h(Cmd::Bag, TEXT_PD_HEAL_STATUS_RIGHT_AWAY), h(Cmd::FoeUsedMove, TEXT_PD_USING_ITEM_TAKES_TURN), h(Cmd::GainedExp, TEXT_PD_YAY_WE_MANAGED_TO_WIN)],
    actions: &[Choice::Fight, Choice::Item, Choice::Fight],
    moves: &[(2, 2), (2, 0), (2, 0)],
};
static SCRIPT_MATCHUPS: Script = Script {
    headers: &[h(Cmd::FoeUsedMove, TEXT_PD_WATER_NOT_VERY_EFFECTIVE_AGAINST_GRASS), h(Cmd::Action, TEXT_PD_GRASS_EFFECTIVE_AGAINST_WATER), h(Cmd::Pokemon, TEXT_PD_LETS_TRY_SHIFTING_MONS), h(Cmd::FoeUsedMove, TEXT_PD_SHIFTING_USES_TURN), h(Cmd::Action, TEXT_PD_BUTTERFREE_DOUBLE_RESISTS_GRASS), h(Cmd::Move, TEXT_PD_BUTTERFREE_GOOD_AGAINST_ODDISH), h(Cmd::GainedExp, TEXT_PD_YEAH_WE_WON)],
    actions: &[Choice::Fight, Choice::Switch, Choice::Fight],
    moves: &[(2, 0), (0, 0), (0, 0)],
};
static SCRIPT_CATCHING: Script = Script {
    headers: &[h(Cmd::Action, TEXT_PD_WEAKEN_MON_BEFORE_CATCHING), quiet(Cmd::Action), h(Cmd::Action, TEXT_PD_BEST_IF_TARGET_STATUSED), h(Cmd::FoeAsleep, TEXT_PD_CANT_DOUBLE_UP_ON_STATUS), h(Cmd::Bag, TEXT_PD_LET_ME_THROW_BALL), h(Cmd::End, TEXT_PD_PICK_BEST_KIND_OF_BALL)],
    actions: &[Choice::Fight, Choice::Fight, Choice::Item],
    moves: &[(0, 2), (2, 2)],
};

/// The script of a battle lesson (None for TMs and REGISTER, which have no battle).
pub fn script(lesson: Lesson) -> Option<&'static Script> {
    match lesson {
        Lesson::Battle => Some(&SCRIPT_BATTLE),
        Lesson::Status => Some(&SCRIPT_STATUS),
        Lesson::Matchups => Some(&SCRIPT_MATCHUPS),
        Lesson::Catching => Some(&SCRIPT_CATCHING),
        Lesson::Tms | Lesson::Register => None,
    }
}

/// A battle lesson as it plays: where it is in its tables (HandlePokedudeVoiceoverEtc's pdMessageNo, the action and move indexes of
/// gPokedudeBattlerStates). Every command of the battle goes through `cue`; every menu asks `choice`, `own_move` and `foe_move`.
#[derive(Clone, Debug, PartialEq)]
pub struct Run { pub lesson: Lesson, header: usize, menus: usize, own: usize, foe: usize }

impl Run {
    pub fn new(lesson: Lesson) -> Option<Run> {
        script(lesson).map(|_| Run { lesson, header: 0, menus: 0, own: 0, foe: 0 })
    }
    fn script(&self) -> &'static Script {
        script(self.lesson).expect("a battle lesson")
    }
    /// A battle command: the voice-over it prints when it is the next header's (a header with no text passes with none; any other command
    /// is not the table's and changes nothing).
    pub fn cue(&mut self, cmd: Cmd) -> Option<&'static str> {
        let header = self.script().headers.get(self.header)?;
        if header.cmd != cmd {
            return None;
        }
        self.header += 1;
        header.text
    }
    /// The action pressed at the next menu (past the script's last row: FIGHT, as the C's cursor 4 repeats the first row of the one-row script).
    pub fn choice(&mut self) -> Choice {
        let c = self.script().actions.get(self.menus).copied().unwrap_or(Choice::Fight);
        self.menus += 1;
        c
    }
    /// The move slot the player picks at its next move menu: the rows go round.
    pub fn own_move(&mut self) -> usize {
        let rows = self.script().moves;
        let slot = rows[self.own % rows.len()].0;
        self.own += 1;
        slot
    }
    /// The move slot the foe picks at its move menu, asked once every turn: its rows go round as the player's do.
    pub fn foe_move(&mut self) -> usize {
        let rows = self.script().moves;
        let slot = rows[self.foe % rows.len()].1;
        self.foe += 1;
        slot
    }
}

/// A voice-over text as the pages the battle text box prints: "\p" ends a page, "\n" and "\l" break a line.
pub fn pages(text: &str) -> Vec<String> {
    text.split("\\p").map(|p| p.replace("\\n", "\n").replace("\\l", "\n")).collect()
}


/// The nature numbers (include/constants/pokemon.h NATURE_*), a personality's nature being its value modulo 25.
const NATURES: [&str; 25] = ["HARDY", "LONELY", "BRAVE", "ADAMANT", "NAUGHTY", "BOLD", "DOCILE", "RELAXED", "IMPISH", "LAX", "TIMID", "HASTY", "SERIOUS", "JOLLY", "NAIVE", "MODEST", "MILD", "QUIET", "BASHFUL", "RASH", "CALM", "GENTLE", "SASSY", "CAREFUL", "QUIRKY"];

/// One Pokemon of a lesson made as InitPokedudePartyAndOpponent makes it (battle_controller_pokedude.c 2325-2420: CreateMonWithNature at its
/// level, then its four moves with full PP, male): personalities are drawn until the nature and the gender come out as the table says.
pub fn make_pokemon(data: &firered_native_prototype::core::Data, rng: &mut firered_native_prototype::core::Rng, mon: &Mon) -> Result<firered_native_prototype::core::Pokemon, String> {
    use firered_native_prototype::{breeding, core::{OtId, Pokemon}};
    let species = data.id(mon.species)?;
    let nature = NATURES.iter().position(|n| mon.nature.strip_prefix("NATURE_") == Some(*n)).ok_or("unknown nature")? as u32;
    let mut made = None;
    for _ in 0..4096 {
        let personality = rng.next32();
        let male = breeding::gender_of(data, species, 0, personality) == breeding::Gender::Male;
        if personality % 25 == nature && male == mon.male {
            made = Some(Pokemon::create(data, rng, species, mon.level, 32, Some(personality), OtId::Player, 0)?);
            break;
        }
    }
    let mut made = made.ok_or("no personality of that nature and gender")?;
    made.moves = [0; 4];
    made.pp = [0; 4];
    made.pp_bonuses = 0;
    for (slot, name) in mon.moves.iter().enumerate() {
        if *name == "MOVE_NONE" {
            continue;
        }
        let id = data.id(name)?;
        made.moves[slot] = id;
        made.pp[slot] = data.max_pp(id, 0, slot);
    }
    Ok(made)
}

/// The lesson's party for each side: the player's Pokemon in their order, and the opponent.
pub fn make_sides(data: &firered_native_prototype::core::Data, rng: &mut firered_native_prototype::core::Rng, lesson: Lesson) -> Result<(Vec<firered_native_prototype::core::Pokemon>, firered_native_prototype::core::Pokemon), String> {
    let mons = party(lesson).ok_or("a lesson with no battle")?;
    let mut own = Vec::new();
    let mut foe = None;
    for m in mons {
        let made = make_pokemon(data, rng, m)?;
        if m.player { own.push(made) } else { foe = Some(made) }
    }
    Ok((own, foe.ok_or("no opponent")?))
}

/// One step of a lesson's demonstration in the BAG (item_menu.c Task_Bag_TeachyTv*): what the POKe DUDE's hand does when the task's clock reads `at` frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoAct {
    /// SwitchPockets(taskId, 1, ..) with SE_BAG_POCKET: the next pocket (the KEY ITEMS for REGISTER, the one with the TM CASE for TMs).
    NextPocket,
    /// The list cursor moves one row down (ListMenu_ProcessInput with DPAD_DOWN, no sound of its own beyond the list's).
    ListDown,
    /// SE_SELECT, and the item's menu opens on it (OpenContextMenu on this item).
    OpenMenuOn(&'static str),
    /// The menu's cursor moves one row down (SE_SELECT).
    MenuDown,
    /// SE_SELECT: the item is registered for SELECT (registeredItem = ITEM_TEACHY_TV) and the menu closes.
    Register,
    /// SE_SELECT, the player's bag is put back and the bag closes (REGISTER's end).
    CloseBag,
    /// SE_SELECT, the player's bag is put back and the TM CASE opens (TMs' end of the bag part; its two texts follow).
    OpenTmCase,
}

/// MUS_FOLLOW_ME (songs.h 272, the POKe DUDE's tune): the song the map gets back after a lesson's battle that ran to its end (teachy_tv.c
/// TeachyTvRestorePlayerPartyCallback: PlayNewMapMusic unless the outcome was a draw, the quit).
pub const MUS_FOLLOW_ME: u16 = 272;
/// MUS_TEACHY_TV_MENU (songs.h 346, MUS_TVNOIZE): the song of the list (teachy_tv.c TeachyTvMainCallback: PlayNewMapMusic as the list comes up). Setup's music
/// rows render the songs the scripts name; without `song-346` the lookup finds no file and the map's song goes on (script_song_file).
pub const MUS_TEACHY_TV_MENU: u16 = 346;
/// A quit (B in the battle, outcome DREW) sets the resume mode, which comes back to the LIST, not the post-battle screen: the list's start plays MUS_TEACHY_TV_MENU
/// (TeachyTvMainCallback case 1, mode 0: PlayNewMapMusic(MUS_TEACHY_TV_MENU)) and no static comes first.
pub fn after_lesson_song(drew: bool) -> Option<u16> {
    Some(if drew { MUS_TEACHY_TV_MENU } else { MUS_FOLLOW_ME })
}

/// A window of the TV's screen (teachy_tv.c sWindowTemplates 145-165): where the POKe DUDE's text and the list of lessons are drawn, in tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window { pub bg: u8, pub left: u8, pub top: u8, pub width: u8, pub height: u8, pub palette: u8, pub base_block: u16 }
/// The POKe DUDE's words (window 0 of the template list: BG1, under the TV picture).
pub const TEXT_WINDOW: Window = Window { bg: 1, left: 2, top: 15, width: 26, height: 4, palette: 3, base_block: 0x0EA };
/// The list of lessons (window 1: BG0, inside the TV's screen).
pub const LIST_WINDOW: Window = Window { bg: 0, left: 4, top: 1, width: 22, height: 12, palette: 3, base_block: 0x152 };

/// How a lesson's battle begins (teachy_tv.c TeachyTvPrepBattle 1190-1196): BATTLE with the white bars fading, the others with the slice. The program's own
/// battle transitions have neither drawn yet (battle_blur.rs is the blur's); this says which one each lesson asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition { WhiteBarsFade, Slice }
pub fn transition(lesson: Lesson) -> Option<Transition> {
    match lesson {
        Lesson::Battle => Some(Transition::WhiteBarsFade),
        Lesson::Status | Lesson::Matchups | Lesson::Catching => Some(Transition::Slice),
        Lesson::Tms | Lesson::Register => None,
    }
}

/// SELECT leaves the list unless the TV was opened from the BAG (teachy_tv.c TeachyTvOptionListController: `JOY_NEW(SELECT_BUTTON) && callback != CB2_BagMenuFromStartMenu`),
/// with the same sound as B.
pub fn select_quits(from_bag: bool) -> bool {
    !from_bag
}

/// The sound of the list: SE_SELECT on every move of the cursor (TeachyTvAudioByInput, play == FALSE) and on a choice (teachy_tv.c 725, 735, 739).
pub const LIST_SOUND: &str = "SE_SELECT";

/// The frames between the steps of a bag demonstration: the task's clock counts 102 per step (data[8] steps by one at each of 102, 204, ...).
pub const DEMO_STEP_FRAMES: u32 = 102;

/// The demonstration's bag (item_menu.c InitPokedudeBag): the player's own bag is saved and these are added; it is put back at every exit.
pub const DEMO_BAG: [(&str, u16); 7] = [("ITEM_POTION", 1), ("ITEM_ANTIDOTE", 1), ("ITEM_TEACHY_TV", 1), ("ITEM_TM_CASE", 1), ("ITEM_POKE_BALL", 5), ("ITEM_GREAT_BALL", 1), ("ITEM_NEST_BALL", 1)];

/// The BAG demonstration of a text lesson (None: a battle lesson has none). REGISTER: item_menu.c Task_Bag_TeachyTvRegister 102..714 (the KEY ITEMS pocket,
/// the TEACHY TV's menu, REGISTER, then two rows down and out); TMs: the task after it, 102..408 (the pocket, a row down, the TM CASE's menu, then the TM CASE).
pub fn demo(lesson: Lesson) -> Option<&'static [(u32, DemoAct)]> {
    match lesson {
        Lesson::Register => Some(&[(102, DemoAct::NextPocket), (204, DemoAct::OpenMenuOn("ITEM_TEACHY_TV")), (306, DemoAct::MenuDown), (408, DemoAct::Register),
                                   (510, DemoAct::ListDown), (612, DemoAct::ListDown), (714, DemoAct::CloseBag)]),
        Lesson::Tms => Some(&[(102, DemoAct::NextPocket), (204, DemoAct::ListDown), (306, DemoAct::OpenMenuOn("ITEM_TM_CASE")), (408, DemoAct::OpenTmCase)]),
        _ => None,
    }
}

/// What the POKe DUDE says over a lesson's demonstration, in the order the screen prints it (tm_case.c Task_Pokedude_Run states 8 and 18: the TMs' two texts,
/// each closed by A or B; REGISTER says nothing over its bag: its words are its last text).
pub fn demo_pages(lesson: Lesson) -> Vec<String> {
    match lesson {
        Lesson::Tms => pages(&format!("{}\\p{}", TEXT_T_M_TYPES, TEXT_READ_T_M_DESCRIPTION)),
        _ => Vec::new(),
    }
}

/// What the lesson flow asks the field to show now.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// A text lesson's BAG demonstration (`demo`, `demo_pages`); `demo_over` or `interrupted` goes on.
    Demo(Lesson),
    /// A text box with these pages (the POKe DUDE speaking); A goes on.
    Say(Vec<String>),
    /// The list of lessons: its lines and where the cursor is; the answer is the row (CANCEL, or B, leaves).
    List { lines: Vec<&'static str>, cursor: usize },
    /// This lesson's battle is to be played; `battle_over` goes on.
    Battle(Lesson),
    /// The TEACHY TV is turned off.
    Done,
}

/// Where the flow is: the greeting and lesson's first text, the lesson (a battle, or its demonstration text), its last text, the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step { List, Intro(Lesson), Lesson(Lesson), Outro(Lesson), Off }

/// The TEACHY TV as FireRed's screen plays it (teachy_tv.c): the list, a lesson (the greeting and its first text, the battle or the text
/// lessons' own lines, its last text), and back to the list on that lesson. The BAG demonstrations of the TMs and REGISTER lessons are not played:
/// their texts are said as they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow { has_tm_case: bool, step: Step, cursor: usize }

impl Flow {
    pub fn new(has_tm_case: bool) -> Flow {
        Flow { has_tm_case, step: Step::List, cursor: 0 }
    }
    pub fn out(&self) -> Out {
        match self.step {
            Step::List => Out::List { lines: rows(self.has_tm_case).iter().map(|r| r.line).collect(), cursor: self.cursor },
            Step::Intro(l) => Out::Say(pages(&format!("{}{}", TEXT_POKEDUDE_SAYS_HELLO, texts(l).0))),
            Step::Lesson(l) => if demo(l).is_some() { Out::Demo(l) } else { Out::Battle(l) },
            Step::Outro(l) => Out::Say(pages(texts(l).1)),
            Step::Off => Out::Done,
        }
    }
    /// A text box was read to its end (a lesson with no text of its own passes at once).
    pub fn said(&mut self) {
        self.step = match self.step {
            Step::Intro(l) => Step::Lesson(l),
            Step::Lesson(l) => Step::Outro(l),
            Step::Outro(l) => {
                self.cursor = rows(self.has_tm_case).iter().position(|r| r.lesson == Some(l)).unwrap_or(0);
                Step::List
            }
            other => other,
        };
        if matches!(self.out(), Out::Say(p) if p.is_empty()) {
            self.said();
        }
    }
    /// The demonstration reached its end (REGISTER's bag closed, the TM CASE's last text read): the lesson's last text follows.
    pub fn demo_over(&mut self) {
        if matches!(self.step, Step::Lesson(l) if demo(l).is_some()) {
            self.said();
        }
    }
    /// B (or A on a draw) in the middle of a lesson: the TV is back at once on its list at that lesson, with no last text (teachy_tv.c
    /// SetTeachyTvControllerModeToResume, item_menu.c Task_BButtonInterruptTeachyTv, TeachyTvRestorePlayerPartyCallback with B_OUTCOME_DREW).
    pub fn interrupted(&mut self) {
        if let Step::Intro(l) | Step::Lesson(l) | Step::Outro(l) = self.step {
            self.cursor = rows(self.has_tm_case).iter().position(|r| r.lesson == Some(l)).unwrap_or(0);
            self.step = Step::List;
        }
    }
    /// The lesson's last words are the text now up (the host walks home when they are read).
    pub fn at_last_words(&self) -> bool {
        matches!(self.step, Step::Outro(_))
    }
    /// A lesson was chosen (its greeting is next or it is running), not the list or the TV turned off.
    pub fn in_lesson(&self) -> bool {
        matches!(self.step, Step::Intro(_) | Step::Lesson(_) | Step::Outro(_))
    }
    /// The list was answered with this row (None: B).
    pub fn answer(&mut self, row: Option<usize>) {
        if self.step != Step::List {
            return;
        }
        self.step = match row.and_then(|r| rows(self.has_tm_case).get(r).map(|r| r.lesson)) {
            Some(Some(l)) => Step::Intro(l),
            _ => Step::Off,
        };
    }
    /// The lesson's battle has ended: `drew` is B held in it (battle_main.c 1454, BATTLE_TYPE_POKEDUDE: the outcome is a draw and the battle is quit), which
    /// puts the TV back on its list with no last text; a battle that ran to its end says its last text.
    pub fn battle_ended(&mut self, drew: bool) {
        if drew {
            self.interrupted();
        } else {
            self.battle_over();
        }
    }
    /// The lesson's battle is over (or could not be played): its last text follows.
    pub fn battle_over(&mut self) {
        if let Step::Lesson(l) = self.step {
            self.step = Step::Outro(l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b_in_a_lessons_words_leaves_to_the_list_at_that_lesson() {
        for said in [0, 2] {
            let mut f = Flow::new(true);
            f.answer(Some(2));
            for _ in 0..said {
                f.said();
            }
            assert!(matches!(f.out(), Out::Say(_)), "{said}: {:?}", f.out());
            f.interrupted();
            assert!(matches!(f.out(), Out::List { cursor: 2, .. }), "{said}: {:?}", f.out());
        }
    }

    #[test]
    fn the_list_has_seven_rows_with_the_tm_case_and_five_without() {
        let with: Vec<_> = rows(true).iter().map(|r| r.lesson).collect();
        assert_eq!(with, vec![Some(Lesson::Battle), Some(Lesson::Status), Some(Lesson::Matchups), Some(Lesson::Catching), Some(Lesson::Tms), Some(Lesson::Register), None]);
        let without: Vec<_> = rows(false).iter().map(|r| r.lesson).collect();
        assert_eq!(without, vec![Some(Lesson::Battle), Some(Lesson::Status), Some(Lesson::Matchups), Some(Lesson::Catching), None]);
        assert_eq!(rows(true)[0].line, "Teach me how to battle.");
        assert_eq!(rows(true)[6].line, "CANCEL");
    }

    #[test]
    fn the_battle_lessons_parties_are_fire_reds() {
        let b = party(Lesson::Battle).unwrap();
        assert_eq!((b[0].species, b[0].level, b[0].player), ("SPECIES_RATTATA", 15, true));
        assert_eq!((b[1].species, b[1].level, b[1].player), ("SPECIES_PIDGEY", 18, false));
        assert_eq!(party(Lesson::Matchups).unwrap().len(), 3);
        let c = party(Lesson::Catching).unwrap();
        assert_eq!((c[0].species, c[1].species, c[1].level), ("SPECIES_BUTTERFREE", "SPECIES_JIGGLYPUFF", 11));
        assert!(party(Lesson::Tms).is_none() && party(Lesson::Register).is_none());
    }

    #[test]
    fn every_lesson_has_both_texts_from_the_reference() {
        for l in [Lesson::Battle, Lesson::Status, Lesson::Matchups, Lesson::Catching, Lesson::Tms, Lesson::Register] {
            let (a, b) = texts(l);
            assert!(a.contains("\\p") && b.contains("Remember") || l == Lesson::Tms, "{l:?}");
        }
        assert!(TEXT_POKEDUDE_SAYS_HELLO.starts_with("Hey, all you TRAINERS out there!"));
        assert!(TEXT_REGISTER_SCRIPT2.contains("pressing SELECT"));
    }

    #[test]
    fn the_voice_over_fires_in_the_tables_order_and_only_on_its_command() {
        let mut r = Run::new(Lesson::Battle).unwrap();
        assert_eq!(r.cue(Cmd::FoeUsedMove), None, "the first header waits for the menu, not for the foe's move");
        assert_eq!(r.cue(Cmd::Action), Some(TEXT_PD_SPEEDIER_BATTLER_GOES_FIRST));
        assert_eq!(r.cue(Cmd::Action), None, "the second header is the foe's move");
        assert_eq!(r.cue(Cmd::FoeUsedMove), Some(TEXT_PD_MY_RATTATA_FASTER_THAN_PIDGEY));
        assert_eq!(r.cue(Cmd::Action), Some(TEXT_PD_BATTLERS_TAKE_TURNS_ATTACKING));
        assert_eq!(r.cue(Cmd::GainedExp), Some(TEXT_PD_MY_RATTATA_WON_GETS_E_X_P));
        assert_eq!(r.cue(Cmd::GainedExp), None, "the table is used up");
        // A header whose callback is NULL passes with no text and the next one is waited for.
        let mut s = Run::new(Lesson::Status).unwrap();
        assert_eq!(s.cue(Cmd::Action), None);
        assert_eq!(s.cue(Cmd::Action), Some(TEXT_PD_UH_OH_RATTATA_POISONED));
        let mut c = Run::new(Lesson::Catching).unwrap();
        assert_eq!(c.cue(Cmd::Action), Some(TEXT_PD_WEAKEN_MON_BEFORE_CATCHING));
        assert_eq!(c.cue(Cmd::Action), None);
        assert_eq!(c.cue(Cmd::Action), Some(TEXT_PD_BEST_IF_TARGET_STATUSED));
        assert_eq!(Run::new(Lesson::Tms), None);
    }

    #[test]
    fn the_scripted_menus_choose_what_the_c_scripts_choose() {
        let mut m = Run::new(Lesson::Matchups).unwrap();
        assert_eq!([m.choice(), m.choice(), m.choice(), m.choice()], [Choice::Fight, Choice::Switch, Choice::Fight, Choice::Fight]);
        let mut st = Run::new(Lesson::Status).unwrap();
        assert_eq!([st.choice(), st.choice(), st.choice()], [Choice::Fight, Choice::Item, Choice::Fight]);
        let mut ca = Run::new(Lesson::Catching).unwrap();
        assert_eq!([ca.choice(), ca.choice(), ca.choice()], [Choice::Fight, Choice::Fight, Choice::Item]);
        let mut b = Run::new(Lesson::Battle).unwrap();
        assert!((0..5).all(|_| b.choice() == Choice::Fight));
        // The move rows go round, the player's and the foe's each by their own count (the foe picks every turn, the player only when it fights).
        let mut s = Run::new(Lesson::Status).unwrap();
        assert_eq!((0..4).map(|_| s.own_move()).collect::<Vec<_>>(), vec![2, 2, 2, 2]);
        assert_eq!((0..4).map(|_| s.foe_move()).collect::<Vec<_>>(), vec![2, 0, 0, 2]);
        let mut c = Run::new(Lesson::Catching).unwrap();
        assert_eq!(((c.own_move(), c.foe_move()), (c.own_move(), c.foe_move()), (c.own_move(), c.foe_move())), ((0, 2), (2, 2), (0, 2)));
    }

    #[test]
    fn a_voice_over_prints_as_pages() {
        let p = pages(TEXT_PD_MY_RATTATA_WON_GETS_E_X_P);
        assert_eq!(p.len(), 4);
        assert_eq!(p[0], "My RATTATA reduced the foe's HP\nto zero, so it wins!");
        assert_eq!(pages(TEXT_PD_YEAH_WE_WON), vec!["Yeah!\nWe won!".to_string()]);
        assert_eq!(pages(TEXT_PD_WATER_NOT_VERY_EFFECTIVE_AGAINST_GRASS).last().unwrap(), "As a result, the move becomes not\nvery effective, and inflicts only\nhalf the usual damage.");
    }

    #[test]
    fn every_voice_over_text_is_the_reference_files() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/pokefirered/data/text/pokedude.inc");
        let Ok(src) = std::fs::read_to_string(path) else { return };
        // The text of a label: its .string lines joined, "$" dropped; compared with the table's texts by their pages.
        let strings: Vec<String> = src.split("::\n").skip(1).map(|b| b.lines().take_while(|l| l.trim_start().starts_with(".string")).map(|l| l.trim().trim_start_matches(".string \"").trim_end_matches('"').to_string()).collect::<String>().trim_end_matches('$').to_string()).collect();
        for lesson in [Lesson::Battle, Lesson::Status, Lesson::Matchups, Lesson::Catching] {
            for header in script(lesson).unwrap().headers.iter().filter_map(|h| h.text) {
                assert!(strings.iter().any(|s| s == header), "{header}");
            }
        }
    }

    #[test]
    fn the_flow_runs_the_list_a_lesson_and_back_to_the_list_on_it() {
        let mut f = Flow::new(true);
        assert!(matches!(f.out(), Out::List { cursor: 0, ref lines } if lines.len() == 7));
        f.answer(Some(2));
        let Out::Say(p) = f.out() else { panic!("{:?}", f.out()) };
        assert!(p[0].starts_with("Hey, all you TRAINERS out there!") && p.last().unwrap().ends_with("super\nPOKé DUDE SHOW!"), "{p:?}");
        f.said();
        assert_eq!(f.out(), Out::Battle(Lesson::Matchups));
        f.battle_over();
        assert!(matches!(f.out(), Out::Say(ref p) if p[0].starts_with("Is it possible to launch an attack")));
        f.said();
        assert!(matches!(f.out(), Out::List { cursor: 2, .. }), "back on the lesson it showed");
        f.answer(Some(6));
        assert_eq!(f.out(), Out::Done);
        let mut g = Flow::new(false);
        g.answer(None);
        assert_eq!(g.out(), Out::Done, "B leaves");
        let mut h = Flow::new(false);
        h.answer(Some(4));
        assert_eq!(h.out(), Out::Done, "row 4 is CANCEL without the TM CASE");
    }

    // CHANGED ON PURPOSE (teachy-tv demonstrations): the two text lessons are no longer a plain text. After their first text each is a BAG
    // demonstration (item_menu.c, tm_case.c): the flow says `Out::Demo(lesson)` until the screen reports it done, and only then the last text. The
    // old test asked for the TMs' two lines and REGISTER's last text straight after the first text, which is what FireRed does NOT do.
    #[test]
    fn the_text_lessons_have_no_battle_but_a_bag_demonstration_before_their_last_text() {
        let mut f = Flow::new(true);
        f.answer(Some(4));
        f.said();
        assert_eq!(f.out(), Out::Demo(Lesson::Tms));
        f.demo_over();
        assert!(matches!(f.out(), Out::Say(ref p) if p[0].starts_with("Wow, I talked a lot today!")));
        let mut r = Flow::new(true);
        r.answer(Some(5));
        r.said();
        assert_eq!(r.out(), Out::Demo(Lesson::Register));
        r.demo_over();
        assert!(matches!(r.out(), Out::Say(ref p) if p[0].starts_with("And now, your TEACHY TV is")), "{:?}", r.out());
    }

    #[test]
    fn the_demonstration_bag_and_the_two_scripts_are_item_menu_cs() {
        assert_eq!(DEMO_BAG.iter().map(|(n, q)| format!("{n}x{q}")).collect::<Vec<_>>().join(" "),
                   "ITEM_POTIONx1 ITEM_ANTIDOTEx1 ITEM_TEACHY_TVx1 ITEM_TM_CASEx1 ITEM_POKE_BALLx5 ITEM_GREAT_BALLx1 ITEM_NEST_BALLx1");
        let reg = demo(Lesson::Register).unwrap();
        assert_eq!(reg.iter().map(|s| s.0).collect::<Vec<_>>(), vec![102, 204, 306, 408, 510, 612, 714]);
        assert_eq!(reg[1].1, DemoAct::OpenMenuOn("ITEM_TEACHY_TV"));
        assert_eq!((reg[3].1, reg[6].1), (DemoAct::Register, DemoAct::CloseBag));
        let tms = demo(Lesson::Tms).unwrap();
        assert_eq!(tms.iter().map(|s| s.0).collect::<Vec<_>>(), vec![102, 204, 306, 408]);
        assert_eq!((tms[2].1, tms[3].1), (DemoAct::OpenMenuOn("ITEM_TM_CASE"), DemoAct::OpenTmCase));
        for l in [Lesson::Battle, Lesson::Status, Lesson::Matchups, Lesson::Catching] {
            assert!(demo(l).is_none(), "{l:?} is a battle, not a bag demonstration");
        }
        assert!(tms.iter().all(|s| s.0 % DEMO_STEP_FRAMES == 0));
        assert_eq!(demo_pages(Lesson::Tms).len(), pages(TEXT_T_M_TYPES).len() + pages(TEXT_READ_T_M_DESCRIPTION).len());
        assert!(demo_pages(Lesson::Register).is_empty());
    }

    #[test]
    fn a_quit_battle_lesson_says_no_last_text_and_plays_no_song_and_a_finished_one_does() {
        for (row, l) in [(0, Lesson::Battle), (1, Lesson::Status), (2, Lesson::Matchups), (3, Lesson::Catching)] {
            let mut quit = Flow::new(true);
            quit.answer(Some(row));
            quit.said();
            assert_eq!(quit.out(), Out::Battle(l));
            quit.battle_ended(true);
            assert!(matches!(quit.out(), Out::List { cursor, .. } if cursor == row), "{l:?}: {:?}", quit.out());
            let mut done = Flow::new(true);
            done.answer(Some(row));
            done.said();
            done.battle_ended(false);
            assert!(matches!(done.out(), Out::Say(_)), "{l:?}: a battle that ran to its end says its last text");
        }
        assert_eq!(after_lesson_song(false), Some(272));
        // (this said None: the quit comes back to the list, whose start plays the list's song)
        assert_eq!(after_lesson_song(true), Some(MUS_TEACHY_TV_MENU));
    }

    #[test]
    fn the_lists_song_is_the_tv_noise() {
        assert_eq!(MUS_TEACHY_TV_MENU, 346);
        assert_ne!(MUS_TEACHY_TV_MENU, MUS_FOLLOW_ME);
    }

    #[test]
    fn select_leaves_the_list_only_when_the_tv_was_not_opened_from_the_bag() {
        assert!(select_quits(false) && !select_quits(true));
    }

    #[test]
    fn the_tvs_windows_the_transitions_and_the_blip_are_teachy_tv_cs() {
        assert_eq!((TEXT_WINDOW.bg, TEXT_WINDOW.left, TEXT_WINDOW.top, TEXT_WINDOW.width, TEXT_WINDOW.height, TEXT_WINDOW.palette, TEXT_WINDOW.base_block), (1, 2, 15, 26, 4, 3, 0x0EA));
        assert_eq!((LIST_WINDOW.bg, LIST_WINDOW.left, LIST_WINDOW.top, LIST_WINDOW.width, LIST_WINDOW.height, LIST_WINDOW.palette, LIST_WINDOW.base_block), (0, 4, 1, 22, 12, 3, 0x152));
        assert_eq!(transition(Lesson::Battle), Some(Transition::WhiteBarsFade));
        for l in [Lesson::Status, Lesson::Matchups, Lesson::Catching] {
            assert_eq!(transition(l), Some(Transition::Slice), "{l:?}");
        }
        assert_eq!((transition(Lesson::Tms), transition(Lesson::Register)), (None, None), "the bag lessons have no battle to begin");
        assert_eq!(LIST_SOUND, "SE_SELECT");
    }

    #[test]
    fn b_in_a_lesson_goes_back_to_the_list_on_it_with_no_last_text() {
        for (row, l) in [(0, Lesson::Battle), (4, Lesson::Tms), (5, Lesson::Register)] {
            let mut f = Flow::new(true);
            f.answer(Some(row));
            f.said();
            f.interrupted();
            assert!(matches!(f.out(), Out::List { cursor, .. } if cursor == row), "{l:?}: {:?}", f.out());
        }
        let mut g = Flow::new(true);
        g.interrupted();      // (in the list there is nothing to interrupt)
        assert!(matches!(g.out(), Out::List { cursor: 0, .. }));
    }

    #[test]
    fn the_lessons_pokemon_are_made_as_the_table_says() {
        let data = firered_native_prototype::core::Data::source();
        let mut rng = firered_native_prototype::core::Rng { state: 0x1234, calls: 0 };
        for lesson in [Lesson::Battle, Lesson::Status, Lesson::Matchups, Lesson::Catching] {
            let (own, foe) = make_sides(&data, &mut rng, lesson).unwrap();
            let table = party(lesson).unwrap();
            assert_eq!(own.len(), table.iter().filter(|m| m.player).count());
            let all: Vec<_> = own.iter().chain(std::iter::once(&foe)).zip(table.iter().filter(|m| m.player).chain(table.iter().filter(|m| !m.player))).collect();
            for (made, want) in all {
                assert_eq!(made.species, data.id(want.species).unwrap());
                assert_eq!(made.level, want.level, "{}", want.species);
                assert_eq!(made.personality % 25, NATURES.iter().position(|n| want.nature.ends_with(n)).unwrap() as u32);
                let moves: Vec<_> = want.moves.iter().filter(|m| **m != "MOVE_NONE").map(|m| data.id(m).unwrap()).collect();
                assert_eq!(made.moves.iter().copied().filter(|m| *m != 0).collect::<Vec<_>>(), moves);
                assert!(made.pp.iter().zip(made.moves).all(|(pp, m)| (m == 0) == (*pp == 0)));
                assert!(made.hp > 0);
            }
        }
    }
}
