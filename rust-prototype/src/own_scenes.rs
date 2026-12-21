//! The game's own scenes (0.12.0, design OS-1 to OS-5): people and scripts FireRed does not have, kept as ONE file of data,
//! `own-scenes.json`, beside `own-words.json`. A person is a row (map, cell, facing, kind, the conditions it is there under,
//! its script); a script is FireRed's own commands, one to a line, as FireRed's scripts.inc writes them. This module turns
//! the lines into the bytes of the commands and puts them after FireRed's in the field's one script archive
//! (`field::Data::source`), and puts the people among the map's own (`actors::Data::source`): from there the field's runner
//! runs an own script exactly as it runs FireRed's, and the presence rule shows the person as it shows FireRed's (one
//! test, `actors::Object::here`). No second interpreter: a command the runner lacks is an error here and in the tests.
use crate::actors::{Data as ActorData, Object};
use crate::core::State;
use crate::field::Data as Scripts;
use crate::Cell;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct File {
    pub names: Vec<Name>,
    pub people: Vec<Person>,
    pub scripts: Vec<Script>,
    pub texts: Vec<Text>,
    /// FireRed scripts that begin by going to an own script (`merge_scripts`): how a person FireRed made says more.
    #[serde(default)]
    pub hooks: Vec<Hook>,
}
/// A FireRed script label whose first command becomes `goto <to>`: the own script does what FireRed's did after its own words (the
/// way into it is the only change to FireRed's bytes, and `firered_len` still names where they end).
#[derive(Deserialize)]
pub struct Hook {
    pub label: String,
    pub to: String,
    /// 0.17.0: the hook is not at the script's first command but at the first `msgbox` of this FireRed text (its `loadword 0, text` and
    /// `callstd`, eight bytes) further into the script: the own script `to` goes on from there and ends by going to `resume`, the
    /// address after the msgbox, which the archive names for it (a label of the own scripts' own kind).
    #[serde(default)]
    pub at_text: Option<String>,
    #[serde(default)]
    pub resume: Option<String>,
    /// 0.23.0: the hook is at the script's start and the script begins with `lock` (not a `msgbox`): its first `skip` bytes (the commands up to
    /// `resume`, whole ones) are left for the own script `to` to do again; it goes on at `resume`, `skip` bytes in. `goto` is five bytes, so
    /// `skip` is five or more and ends on a command's end.
    #[serde(default)]
    pub skip: Option<usize>,
}
/// THE RESERVED RANGE, the one place it is written (own scenes and every later piece that needs a flag or a variable of the
/// game's own take from here; a test fails a number outside it or taken twice).
/// Flags: FireRed's unused 0x4A7 to 0x4AF (flags.h FLAG_UNUSED_0x4A7 to _0x4AF). Taken: the rows of game-flags.json, one list
/// (0x4A7 to 0x4AF today, the whole range: a new flag needs a wider range); the rest are free (`free_flags`).
pub const FLAGS: std::ops::RangeInclusive<u16> = 0x4A7..=0x4AF;
/// 0.16.0: the range was full, so the range grows by single flags FireRed names "FLAG_0x..." in flags.h's own "Unused?" run (0x0AF to
/// 0x0F3, no script, object or table of FireRed's reads one: game_flags.rs's test scans for it). Taken: 0x0AF (the LINKING CORD from
/// BILL); every flag of this list is added here with its row in game-flags.json.
/// Taken since: 0x0B0 to 0x0B5 and 0x0B7 to 0x0BA (the ten Alolan traders; 0x0B6 is skipped, the scan finds a false hit on it).
/// 0.17.0: 0x0BB to 0x0BE, 0x0C0 and 0x0C1 (the JUDGE from OAK's aide on Route 11, 0.18.0 JE-2, is 0x0C2; 0x0BF is a number FireRed's scripts happen to hold; the six Mega Stones given by people of the Fuchsia stretch, mega_stones in own-scenes.json).
/// 0.19.0: 0x0C4 (the second fossil, given by the man in Mt. Moon after the League; the scan finds nothing on it).
/// 0.25.0: 0x0C5 (MELTAN, the POKe BALL in the POWER PLANT after the Hall of Fame; the scan test must find nothing on it).
/// 0.24.0: 0x0D0 and 0x0D1 (MEWTWO's two stones, given by BLUE in Cerulean Cave); 0x0C6, 0x0C7 and 0x0C9 to 0x0CF (the nine legends of the later games, gone for good once caught or beaten; the scan of FireRed's scripts finds a false hit on
/// 0x0C8, which is left).
/// D-570(1): 0x0E7 and 0x0E8 (the Mew truck moved, the secret switch pressed).
/// 0.23.0 (SV-12 to SV-14): 0x0E0 to 0x0E5, the three starters CELIO gave, the two fossils taken in Ruin Valley and the event tickets (0x0C2 to 0x0DF are left
/// for the work of the other branches; the scan finds a false hit on 0x0C8, 0x0D3, 0x0DC and 0x0DE).
pub const EXTRA_FLAGS: [u16; 43] = [0x0AF, 0x0B0, 0x0B1, 0x0B2, 0x0B3, 0x0B4, 0x0B5, 0x0B7, 0x0B8, 0x0B9, 0x0BA, 0x0BB, 0x0BC, 0x0BD, 0x0BE, 0x0C0, 0x0C1, 0x0C2, 0x0C4, 0x0C5, 0x0C6, 0x0C7, 0x0C9, 0x0CA, 0x0CB, 0x0CC, 0x0CD, 0x0CE, 0x0CF, 0x0D0, 0x0D1, 0x0E0, 0x0E1, 0x0E2, 0x0E3, 0x0E4, 0x0E5, 0x0E6, 0x0E7, 0x0E8, 0x0E9, 0x0EA, 0x0EB];
/// Whether a number is one of the game's own flags' places (the range or the list beside it).
pub fn is_reserved_flag(n: u16) -> bool {
    FLAGS.contains(&n) || EXTRA_FLAGS.contains(&n)
}
/// Variables: FireRed's unused VAR_0x40BD to VAR_0x40C6 (vars.h), which no script of FireRed's reads or writes (a test scans the
/// archive). Taken: `TAKEN_VARIABLES` (the Hideout's gifts since 0.17.0), every other number of the range is free (`free_variables`).
pub const VARIABLES: std::ops::RangeInclusive<u16> = 0x40BD..=0x40C6;
/// The game's own variables taken, by name (a script may write these): a row is added here when a scene needs one.
/// VAR_GAME_MEGA_GIFT_STEP: how many of the Celadon Hideout's five gifts (the KEY STONE, then VENUSAURITE, CHARIZARDITE X, CHARIZARDITE Y and
/// BLASTOISINITE) are in the bag, 0 to 5: a bag with no room for the next stops the giving there and the talk goes on from that gift.
/// 0.21.0: VAR_GAME_LANCE_LAST_MEGA: the form LANCE had in the player's last battle with him, 1 to 3 (0: none yet; league::lance_draw);
/// 0.23.0: VAR_GAME_MODERN_WORLD, 1 where the preset has what FireRed does not (`Rules::beyond_kanto`), written by the runner at every run so that an own
/// script can tell the two worlds apart; VAR_GAME_CELIO_MARK, how many kinds the player owned when CELIO gave the last starter (the next comes 20 more later);
/// VAR_GAME_CELIO_GIFTS, how many of his three starters he has given, 0 to 3.
/// 0.17.x (PX-9): VAR_GAME_ALTERING_CAVE, which of the ALTERING CAVE's nine tables it holds, 0 to 8: each boat arrival at Six Island after the National
/// Pokedex under Modern steps it (the arrival script in own-scenes.json); read by `encounter::altering_variant`.
/// 0.20.0 (PX-10): VAR_GAME_JOHTO_STARTER_CHIKORITA, _CYNDAQUIL and _TOTODILE, 1 once OAK has given that starter (0x40C0 to 0x40C2; 0x40BF is the ALTERING CAVE's, below).
pub const TAKEN_VARIABLES: [(&str, u16); 9] = [("VAR_GAME_MEGA_GIFT_STEP", 0x40BD), ("VAR_GAME_LANCE_LAST_MEGA", 0x40BE), ("VAR_GAME_JOHTO_STARTER_CHIKORITA", 0x40C0), ("VAR_GAME_JOHTO_STARTER_CYNDAQUIL", 0x40C1), ("VAR_GAME_JOHTO_STARTER_TOTODILE", 0x40C2), ("VAR_GAME_MODERN_WORLD", VAR_GAME_MODERN_WORLD), ("VAR_GAME_CELIO_MARK", 0x40C4), ("VAR_GAME_CELIO_GIFTS", 0x40C5), ("VAR_GAME_ALTERING_CAVE", VAR_GAME_ALTERING_CAVE)];
/// VAR_GAME_ALTERING_CAVE's number.
pub const VAR_GAME_ALTERING_CAVE: u16 = 0x40BF;
/// VAR_GAME_MODERN_WORLD's number (the runner writes it: field.rs `Vm::run`).
pub const VAR_GAME_MODERN_WORLD: u16 = 0x40C3;
/// PX-10: how many of Oak's Johto starters he can give now. None before the National POKéDEX; one with it, and one more for every 20
/// kinds owned beyond the 60 it asks for (the POKéDEX's own count of every kind caught, Johto's too), three at most, less the ones given.
pub fn johto_starters_open(state: &State) -> u16 {
    if !state.national_pokedex_enabled() {
        return 0;
    }
    let allowed = (1 + state.pokedex.count(true, true).saturating_sub(60) / 20).min(3);
    let given = TAKEN_VARIABLES.iter().filter(|(name, n)| name.starts_with("VAR_GAME_JOHTO_STARTER_") && state.events.var_get(*n) == Ok(1)).count() as u16;
    allowed.saturating_sub(given)
}
/// MG-12: the label of the Indigo Plateau stone seller's list in the script archive (the `pokemart` command's operand), and what it sells.
pub const STONE_SELLER_MART: &str = "OwnScene_Mart_IndigoStones";
/// The forms whose stones are not for sale: the first partners' (MG-12a: given after the Celadon Rocket Hideout) and MEWTWO's (not before
/// Cerulean Cave).
const NOT_SOLD: [&str; 6] = ["venusaur_mega", "charizard_mega_x", "charizard_mega_y", "blastoise_mega", "mewtwo_mega_x", "mewtwo_mega_y"];
/// The stones on sale, as (the item's constant, its number): every form's stone (numbered as `mega::add_items` numbers them) but `NOT_SOLD`.
pub fn stones_on_sale() -> Vec<(String, u16)> {
    crate::mega::forms().iter().enumerate().filter(|(_, f)| !NOT_SOLD.contains(&f.key.as_str())).map(|(i, f)| (f.stone.clone(), crate::mega::KEY_STONE_ITEM + 1 + i as u16)).collect()
}
/// Gives the shops the seller's mart (`Shops::load`): the same row FireRed's marts have, found by the label the script names.
pub fn merge_marts(shops: &mut crate::shops::Shops) {
    shops.marts.insert(STONE_SELLER_MART.to_string(), crate::shops::Mart { map: "OwnScene".to_string(), items: stones_on_sale().into_iter().map(|(name, _)| name).collect() });
}
/// The numbers of FLAGS no row of game-flags.json has.
pub fn free_flags() -> Vec<u16> {
    FLAGS.chain(EXTRA_FLAGS).filter(|n| !crate::game_flags::all().iter().any(|f| f.id() == *n)).collect()
}
/// The numbers of VARIABLES not in TAKEN_VARIABLES.
pub fn free_variables() -> Vec<u16> {
    VARIABLES.filter(|n| !TAKEN_VARIABLES.iter().any(|(_, t)| t == n)).collect()
}
/// What a script may do with a name: a constant is only read as a number; `read` is FireRed's own flag or variable the
/// scripts and conditions may look at but never change; `own` is the game's (game-flags.json), which they may set;
/// `scratch` is a variable FireRed's own scripts use as a scratch (VAR_RESULT, VAR_TEMP_1), which they may write.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Constant,
    Read,
    Own,
    Scratch,
    /// 0.23.0: a variable of FireRed's own scripts that an own script may also write, listed on purpose in `names` (the Cinnabar lab's
    /// REVIVE_STATE and WHICH_FOSSIL: the ROOT and CLAW FOSSILs ride on FireRed's own wait between the lab and the entrance).
    Shared,
}
#[derive(Deserialize)]
pub struct Name {
    pub name: String,
    pub number: String,
    pub access: Access,
}
#[derive(Deserialize)]
pub struct Person {
    pub id: String,
    pub map: String,
    pub at: Cell,
    pub facing: String,
    pub kind: String,
    pub local_id: u16,
    pub when: Vec<When>,
    pub script: String,
    pub built: bool,
    #[serde(default)]
    pub not_built: Option<String>,
    pub why: String,
}
/// One condition of a person's presence: a flag (`flag`, `set` true or false) or a variable (`var`, `op`, `value`).
#[derive(Deserialize, Clone, Debug)]
pub struct When {
    #[serde(default)]
    pub flag: Option<String>,
    #[serde(default)]
    pub set: Option<bool>,
    #[serde(default)]
    pub var: Option<String>,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(default)]
    pub value: Option<u16>,
    /// A rule of the game (OPTION's RULES group) the person's presence depends on, with `set`: "regional_forms" (FV-2), "mega_evolution" (0.24.0), "extra_legends" (the later games' legends) and "national_dex".
    #[serde(default)]
    pub rule: Option<String>,
    /// A National POKeDEX number the person's presence depends on being caught (`set` true) or not (`set` false): 0.24.0, MEWTWO's stones.
    #[serde(default)]
    pub caught: Option<u16>,
}
#[derive(Deserialize)]
pub struct Script {
    pub label: String,
    pub commands: Vec<String>,
}
#[derive(Deserialize)]
pub struct Text {
    pub label: String,
    pub line: String,
}

pub fn file() -> &'static File {
    static FILE: OnceLock<File> = OnceLock::new();
    FILE.get_or_init(|| serde_json::from_str(include_str!("../own-scenes.json")).expect("the own-scenes table"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}
impl Cmp {
    fn of(op: &str) -> Result<Self, String> {
        Ok(match op {
            "eq" => Self::Eq,
            "ne" => Self::Ne,
            "lt" => Self::Lt,
            "gt" => Self::Gt,
            "le" => Self::Le,
            "ge" => Self::Ge,
            _ => return Err(format!("No comparison named {op}")),
        })
    }
    fn holds(self, a: u16, b: u16) -> bool {
        match self {
            Self::Eq => a == b,
            Self::Ne => a != b,
            Self::Lt => a < b,
            Self::Gt => a > b,
            Self::Le => a <= b,
            Self::Ge => a >= b,
        }
    }
}
/// A person's condition with its numbers: the terms FireRed's scripts test (a flag set or clear, a variable against a value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cond {
    Flag { id: u16, set: bool },
    Var { id: u16, op: Cmp, value: u16 },
    /// The REGIONAL FORMS rule (FV-2) is on or off: the Alolan traders are there only while it is on.
    RegionalForms { on: bool },
    /// The MEGA EVOLUTION rule is on or off (Modern's value is on): MEWTWO's stones are given, and the Indigo Plateau's stone seller is there, only while it is on (MG-13f: FireRed original has neither).
    MegaEvolution { on: bool },
    /// A kind is caught in the POKeDEX (by National number) or not.
    Caught { national: u16, on: bool },
    /// The legends of the later games (Rules::extra_legends): there only under Modern and Custom.
    ExtraLegends { on: bool },
    /// The National POKeDEX is on (CELEBI's gate).
    NationalDex { on: bool },
    /// What the preset adds beyond Kanto (`Rules::beyond_kanto`) is on or off: the fossils of Ruin Valley lie there only while it is on.
    BeyondKanto { on: bool },
    /// The MASTER TRAINERS rule (MT-1) is on or off: the Master Trainers are there only while it is on.
    MasterTrainers { on: bool },
}
impl Cond {
    pub fn holds(&self, state: &State) -> bool {
        match *self {
            Self::Flag { id, set } => state.events.flag_get(id) == set,
            Self::Var { id, op, value } => state.events.var_get(id).is_ok_and(|v| op.holds(v, value)),
            Self::RegionalForms { on } => state.rules().regional_forms() == on,
            Self::MegaEvolution { on } => state.rules().mega_evolution() == on,
            Self::Caught { national, on } => state.pokedex.caught_national(national) == on,
            Self::ExtraLegends { on } => state.rules().extra_legends() == on,
            Self::NationalDex { on } => state.national_pokedex_enabled() == on,
            Self::BeyondKanto { on } => state.rules().beyond_kanto() == on,
            Self::MasterTrainers { on } => state.rules().master_trainers() == on,
        }
    }
}

fn parse_number(s: &str) -> Option<u32> {
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}
/// The number and the access of a name a script or a condition uses: a plain number, a row of `names`, or one of the game's
/// own flags (game-flags.json).
pub fn term(name: &str) -> Result<(u32, Access), String> {
    if let Some(n) = parse_number(name) {
        return Ok((n, Access::Constant));
    }
    if let Some(n) = file().names.iter().find(|n| n.name == name) {
        let number = parse_number(&n.number).ok_or_else(|| format!("{name}: {} is not a number", n.number))?;
        return Ok((number, n.access));
    }
    if let Some(f) = crate::game_flags::all().iter().find(|f| f.name == name) {
        return Ok((u32::from(f.id()), Access::Own));
    }
    if let Some((_, n)) = TAKEN_VARIABLES.iter().find(|(v, _)| *v == name) {
        return Ok((u32::from(*n), Access::Own));
    }
    Err(format!("No name {name} (own-scenes.json names, game-flags.json)"))
}
fn term16(name: &str, allowed: &[Access], what: &str) -> Result<u16, String> {
    let (n, access) = term(name)?;
    if !allowed.contains(&access) {
        return Err(format!("{name} is {access:?}: not allowed as {what}"));
    }
    u16::try_from(n).map_err(|_| format!("{name} does not fit 16 bits"))
}

/// The own specials (0.25.0 MT-4 .. MT-7): `special NAME` in an own script is the index `OWN_SPECIAL_BASE` plus the place in this list, which
/// FireRed's gSpecials table (under 0x400) never reaches; the runner (field.rs) answers each itself.
pub const OWN_SPECIAL_BASE: u16 = 0xF000;
pub const OWN_SPECIALS: [&str; 13] = ["BedRestTarget", "RestAtBed", "JohtoStarterOpen", "MasterDuelCheck", "MasterShowMeCheck", "MasterGiveTitle", "MasterTitleCount", "MasterNextTitle", "MewDockOpen", "MegaRuleOn", "PartyHasFullFriendship", "PartyHasAerodactyl", "SetEventTicketFlags"];

/// A person's conditions with their numbers.
pub fn conditions(p: &Person) -> Result<Vec<Cond>, String> {
    p.when
        .iter()
        .map(|w| match (&w.flag, &w.var, w.rule.as_deref()) {
            _ if w.caught.is_some() => Ok(Cond::Caught { national: w.caught.unwrap_or(0), on: w.set.ok_or("A caught condition says `set`")? }),
            (Some(flag), None, None) => Ok(Cond::Flag { id: term16(flag, &[Access::Read, Access::Own], "a condition's flag")?, set: w.set.ok_or("A flag condition says `set`")? }),
            (None, None, Some("regional_forms")) => Ok(Cond::RegionalForms { on: w.set.ok_or("A rule condition says `set`")? }),
            (None, None, Some("mega_evolution")) => Ok(Cond::MegaEvolution { on: w.set.ok_or("A rule condition says `set`")? }),
            (None, None, Some("national_dex")) => Ok(Cond::NationalDex { on: w.set.ok_or("A rule condition says `set`")? }),
            (None, None, Some("extra_legends")) => Ok(Cond::ExtraLegends { on: w.set.ok_or("A rule condition says `set`")? }),
            (None, None, Some("beyond_kanto")) => Ok(Cond::BeyondKanto { on: w.set.ok_or("A rule condition says `set`")? }),
            (None, None, Some("master_trainers")) => Ok(Cond::MasterTrainers { on: w.set.ok_or("A rule condition says `set`")? }),
            (None, Some(var), None) => Ok(Cond::Var {
                id: term16(var, &[Access::Read, Access::Own, Access::Scratch], "a condition's variable")?,
                op: Cmp::of(w.op.as_deref().ok_or("A variable condition says `op`")?)?,
                value: w.value.ok_or("A variable condition says `value`")?,
            }),
            _ => Err(format!("{}: a condition is a flag or a variable", p.id)),
        })
        .collect()
}
/// FireRed's movement type that stands facing a way (MOVEMENT_TYPE_FACE_UP/DOWN/LEFT/RIGHT).
pub fn movement_of(facing: &str) -> Result<u8, String> {
    Ok(match facing {
        "north" => 0x07,
        "south" => 0x08,
        "west" => 0x09,
        "east" => 0x0a,
        _ => return Err(format!("No facing named {facing}")),
    })
}

/// The commands of FireRed's script archive (data/script_cmd_table.inc order) an own script assembles to.
struct Asm<'a> {
    data: &'a Scripts,
    /// The own labels' addresses (texts and scripts); empty while the sizes are worked out.
    own: &'a HashMap<String, u32>,
    /// The sizes pass: a label not known yet is 0.
    sizing: bool,
    bytes: Vec<u8>,
    ops: Vec<String>,
}
impl Asm<'_> {
    fn op(&mut self, name: &str) -> Result<(), String> {
        let at = self.data.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(name)).ok_or_else(|| format!("FireRed has no command {name}"))?;
        self.bytes.push(at as u8);
        if !self.ops.iter().any(|o| o == name) {
            self.ops.push(name.to_string());
        }
        Ok(())
    }
    fn half(&mut self, n: u16) {
        self.bytes.extend(n.to_le_bytes());
    }
    fn word(&mut self, n: u32) {
        self.bytes.extend(n.to_le_bytes());
    }
    /// An address: an own label, else FireRed's.
    fn label(&self, name: &str) -> Result<u32, String> {
        if let Some(&a) = self.own.get(name) {
            return Ok(a);
        }
        match self.data.labels.get(name) {
            Some(&a) => Ok(a),
            None if self.sizing => Ok(0),
            None => Err(format!("No label {name}")),
        }
    }
    /// A special's number: its place in FireRed's gSpecials (found by the names the archive's import table gives the table's addresses)
    /// first, else an own special's `OWN_SPECIAL_BASE` plus its place in `OWN_SPECIALS`; neither is an error.
    fn special_index(&self, name: &str) -> Result<u16, String> {
        if let Some(&table) = self.data.labels.get("gSpecials") {
            let table = table as usize;
            for i in 0..2048usize {
                let Some(raw) = self.data.bytes.get(table + i * 4..table + i * 4 + 4) else { break };
                let address = u32::from_le_bytes(raw.try_into().unwrap());
                if self.data.imports.get(&address).is_some_and(|n| n == name) {
                    return Ok(i as u16);
                }
            }
        }
        OWN_SPECIALS.iter().position(|s| *s == name).map(|at| OWN_SPECIAL_BASE + at as u16).ok_or_else(|| format!("{name}: neither FireRed's special nor an own one"))
    }
    fn assemble(&mut self, line: &str) -> Result<(), String> {
        let line = line.trim();
        let (cmd, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let args: Vec<&str> = if rest.trim().is_empty() { Vec::new() } else { rest.split(',').map(str::trim).collect() };
        let want = |n: usize| if args.len() == n { Ok(()) } else { Err(format!("{cmd} takes {n} operands, not {}", args.len())) };
        use Access::*;
        match cmd {
            "nop" | "end" | "return" | "lock" | "release" | "lockall" | "releaseall" | "faceplayer" | "waitmessage" | "closemessage" | "waitbuttonpress" | "waitfanfare" => {
                want(0)?;
                self.op(cmd)?;
            }
            "message" => {
                want(1)?;
                self.op("message")?;
                let a = self.label(args[0])?;
                self.word(a);
            }
            // asm/macros/event.inc: msgbox text, type=MSGBOX_DEFAULT = loadword 0, text; callstd type.
            "msgbox" => {
                if args.is_empty() || args.len() > 2 {
                    return Err("msgbox takes a text and a type".into());
                }
                self.op("loadword")?;
                self.bytes.push(0);
                let a = self.label(args[0])?;
                self.word(a);
                self.op("callstd")?;
                let kind = term16(args.get(1).copied().unwrap_or("MSGBOX_DEFAULT"), &[Constant], "a message box type")?;
                self.bytes.push(kind as u8);
            }
            // asm/macros/event.inc: textcolor color (a byte), applymovement id, movements (a halfword, an address), waitmovement id (a halfword).
            "textcolor" => {
                want(1)?;
                self.op(cmd)?;
                let color = term16(args[0], &[Constant], "a text colour")?;
                self.bytes.push(color as u8);
            }
            "applymovement" => {
                want(2)?;
                self.op(cmd)?;
                let id = term16(args[0], &[Constant], "an object's local id")?;
                self.half(id);
                let a = self.label(args[1])?;
                self.word(a);
            }
            "waitmovement" => {
                want(1)?;
                self.op(cmd)?;
                let id = term16(args[0], &[Constant], "an object's local id")?;
                self.half(id);
            }
            // asm/macros/event.inc: warp map group (a byte), map number (a byte), warp id (a byte), x and y (halfwords).
            "warp" => {
                want(4)?;
                self.op(cmd)?;
                let (group, num) = (term16(args[0], &[Constant], "a map group")?, term16(args[1], &[Constant], "a map number")?);
                self.bytes.push(group as u8);
                self.bytes.push(num as u8);
                self.bytes.push(0xFF);
                let (x, y) = (term16(args[2], &[Constant], "a cell")?, term16(args[3], &[Constant], "a cell")?);
                self.half(x);
                self.half(y);
            }
            "multichoice" => {
                want(4)?;
                self.op(cmd)?;
                for a in &args {
                    let n = term16(a, &[Constant], "a number")?;
                    self.bytes.push(n as u8);
                }
            }
            "waitstate" | "waitmoncry" => {
                want(0)?;
                self.op(cmd)?;
            }
            // playmoncry species, mode: the kind's cry (CRY_MODE_ENCOUNTER is a static battle's).
            "playmoncry" => {
                want(2)?;
                self.op(cmd)?;
                let (species, mode) = (term16(args[0], &[Constant], "a species")?, term16(args[1], &[Constant], "a cry mode")?);
                self.half(species);
                self.half(mode);
            }
            // removeobject localId: the person goes (its own flag set, if it has one).
            "removeobject" => {
                want(1)?;
                self.op(cmd)?;
                let id = term16(args[0], &[Constant], "a local id")?;
                self.half(id);
            }
            // seteventmon species, level, item=0 (asm/macros/event.inc 1853): the three variables, then CreateEnemyEventMon.
            "seteventmon" => {
                if args.len() < 2 || args.len() > 3 {
                    return Err("seteventmon takes a species, a level and (as FireRed's) an item".into());
                }
                self.assemble(&format!("setvar VAR_0x8004, {}", args[0]))?;
                self.assemble(&format!("setvar VAR_0x8005, {}", args[1]))?;
                self.assemble(&format!("setvar VAR_0x8006, {}", args.get(2).copied().unwrap_or("0")))?;
                self.assemble("special CreateEnemyEventMon")?;
            }
            // The bed's (TD-5): `fadescreen FADE_TO_BLACK` (a byte), `special NAME` and `specialvar VAR, NAME` with one of the game's own specials
            // (own_scenes.rs OWN_SPECIALS: a number above FireRed's table; `special_index`).
            "fadescreen" => {
                want(1)?;
                self.op(cmd)?;
                let mode = term16(args[0], &[Constant], "a fade")?;
                self.bytes.push(mode as u8);
            }
            // The seller's shop (MG-12): `pokemart list`, the list's address.
            "pokemart" => {
                want(1)?;
                self.op(cmd)?;
                let a = self.label(args[0])?;
                self.word(a);
            }
            "playfanfare" | "playse" | "delay" => {
                want(1)?;
                self.op(cmd)?;
                let n = term16(args[0], &[Constant], "a number")?;
                self.half(n);
            }
            "setflag" | "clearflag" => {
                want(1)?;
                self.op(cmd)?;
                let n = term16(args[0], &[Own], "a flag a script sets or clears")?;
                self.half(n);
            }
            "checkflag" => {
                want(1)?;
                self.op("checkflag")?;
                let n = term16(args[0], &[Read, Own], "a flag")?;
                self.half(n);
            }
            "setvar" | "addvar" | "subvar" => {
                want(2)?;
                self.op(cmd)?;
                let (var, value) = (term16(args[0], &[Own, Scratch, Shared], "a variable a script writes")?, term16(args[1], &[Constant, Read, Own, Scratch], "a value")?);
                self.half(var);
                self.half(value);
            }
            "copyvar" => {
                want(2)?;
                self.op(cmd)?;
                let (var, from) = (term16(args[0], &[Own, Scratch], "a variable a script writes")?, term16(args[1], &[Read, Own, Scratch], "a variable")?);
                self.half(var);
                self.half(from);
            }
            "compare" => {
                want(2)?;
                self.op("compare_var_to_value")?;
                let (var, value) = (term16(args[0], &[Read, Own, Scratch], "a variable")?, term16(args[1], &[Constant], "a value")?);
                self.half(var);
                self.half(value);
            }
            // 0.21.0: warp group, number, x, y (asm/macros/event.inc warp: the map's group and number, the warp number 0xFF for none, then the cell).
            // How a special sends the player on (SetWarpsToRollCredits, the credits' end): by the numbers of FireRed's map_groups.json.
            "warp" => {
                want(4)?;
                self.op(cmd)?;
                let (group, num) = (term16(args[0], &[Constant], "a map group")?, term16(args[1], &[Constant], "a map number")?);
                self.bytes.push(group as u8);
                self.bytes.push(num as u8);
                self.bytes.push(0xFF);
                let (x, y) = (term16(args[2], &[Constant], "a cell")?, term16(args[3], &[Constant], "a cell")?);
                self.half(x);
                self.half(y);
            }
            // trainerbattle mode 20 (field.rs): the duel with the Master Trainer of the kind in VAR_0x8004 (MT-4); the number is read there.
            "masterbattle" => {
                want(0)?;
                self.op("trainerbattle")?;
                self.bytes.push(crate::master_trainers::DUEL_MODE);
                self.half(0);
                self.half(0);
            }
            "goto" | "call" => {
                want(1)?;
                self.op(cmd)?;
                let a = self.label(args[0])?;
                self.word(a);
            }
            // asm/macros/event.inc checkitemspace and checkitem: itemId (a halfword), quantity (a halfword); the answer is VAR_RESULT.
            "checkitemspace" | "checkitem" => {
                want(2)?;
                self.op(cmd)?;
                let (item, amount) = (term16(args[0], &[Constant], "an item")?, term16(args[1], &[Constant], "a count")?);
                self.half(item);
                self.half(amount);
            }
            // asm/macros/event.inc removeitem itemId, quantity=1: two halfwords; the answer is VAR_RESULT (REPEL AGAIN uses one).
            "removeitem" => {
                if args.is_empty() || args.len() > 2 {
                    return Err("removeitem takes an item and a count".into());
                }
                self.op(cmd)?;
                let (item, amount) = (term16(args[0], &[Constant], "an item")?, term16(args.get(1).copied().unwrap_or("1"), &[Constant], "a count")?);
                self.half(item);
                self.half(amount);
            }
            // asm/macros/event.inc giveitem_msg msg, item, amount=1, fanfare=MUS_LEVEL_UP: additem, then msgreceiveditem (loadword 0, msg;
            // setorcopyvar VAR_0x8000 item, VAR_0x8001 amount, VAR_0x8002 fanfare; callstd STD_RECEIVED_ITEM, which is 9).
            "giveitem_msg" => {
                if args.len() < 2 || args.len() > 4 {
                    return Err("giveitem_msg takes a text, an item, a count and a fanfare".into());
                }
                let item = term16(args[1], &[Constant], "an item")?;
                let amount = term16(args.get(2).copied().unwrap_or("1"), &[Constant], "a count")?;
                let fanfare = term16(args.get(3).copied().unwrap_or("MUS_LEVEL_UP"), &[Constant], "a fanfare")?;
                self.op("additem")?;
                self.half(item);
                self.half(amount);
                self.op("loadword")?;
                self.bytes.push(0);
                let a = self.label(args[0])?;
                self.word(a);
                for (var, value) in [(0x8000u16, item), (0x8001, amount), (0x8002, fanfare)] {
                    self.op("setorcopyvar")?;
                    self.half(var);
                    self.half(value);
                }
                self.op("callstd")?;
                self.bytes.push(STD_RECEIVED_ITEM);
            }
            "givemon" => {
                if args.len() < 2 || args.len() > 3 {
                    return Err("givemon takes a species, a level and (as FireRed's) an item".into());
                }
                self.op("givemon")?;
                let species = term16(args[0], &[Constant], "a species")?;
                let level = term16(args[1], &[Constant], "a level")?;
                let item = term16(args.get(2).copied().unwrap_or("0"), &[Constant], "an item")?;
                self.half(species);
                self.bytes.push(level as u8);
                self.half(item);
                // asm/macros/event.inc givemon: item, then two unused words and a byte.
                self.word(0);
                self.word(0);
                self.bytes.push(0);
            }
            "bufferspeciesname" => {
                want(2)?;
                self.op(cmd)?;
                let (buffer, species) = (term16(args[0], &[Constant], "a string buffer")?, term16(args[1], &[Constant, Scratch], "a species")?);
                self.bytes.push(buffer as u8);
                self.half(species);
            }
            // goto_if_set / goto_if_unset flag, label and goto_if_eq .. ge var, value, label; the call_ forms alike
            // (asm/macros/event.inc: checkflag or compare_var_to_value, then goto_if / call_if with the condition).
            c if c.starts_with("goto_if_") || c.starts_with("call_if_") => {
                let (jump, test) = if c.starts_with("goto") { ("goto_if", &c["goto_if_".len()..]) } else { ("call_if", &c["call_if_".len()..]) };
                let condition = match test {
                    "unset" | "lt" => 0u8,
                    "set" | "eq" => 1,
                    "gt" => 2,
                    "le" => 3,
                    "ge" => 4,
                    "ne" => 5,
                    _ => return Err(format!("FireRed has no command {c}")),
                };
                if matches!(test, "set" | "unset") {
                    want(2)?;
                    self.op("checkflag")?;
                    let n = term16(args[0], &[Read, Own], "a flag")?;
                    self.half(n);
                } else if term(args.get(1).copied().unwrap_or(""))?.1 == Constant {
                    want(3)?;
                    self.op("compare_var_to_value")?;
                    let (var, value) = (term16(args[0], &[Read, Own, Scratch, Shared], "a variable")?, term16(args[1], &[Constant], "a value")?);
                    self.half(var);
                    self.half(value);
                } else {
                    // A variable against a variable (the in-game trade's: the kind offered against the kind asked for).
                    want(3)?;
                    self.op("compare_var_to_var")?;
                    let (var, other) = (term16(args[0], &[Read, Own, Scratch], "a variable")?, term16(args[1], &[Read, Own, Scratch], "a variable")?);
                    self.half(var);
                    self.half(other);
                }
                self.op(jump)?;
                self.bytes.push(condition);
                let a = self.label(args[args.len() - 1])?;
                self.word(a);
            }
            // asm/macros/event.inc special / specialvar: the number of the special in FireRed's table (gSpecials, data/specials.inc), and for specialvar
            // the variable that is told the answer.
            "special" | "specialvar" => {
                let has_var = cmd == "specialvar";
                want(if has_var { 2 } else { 1 })?;
                let name = args[args.len() - 1];
                let index = self.special_index(name)?;
                self.op(cmd)?;
                if has_var {
                    let var = term16(args[0], &[Own, Scratch], "a variable a script writes")?;
                    self.half(var);
                }
                self.half(index);
            }
            // checkitem item, count (answer in VAR_RESULT) and removeitem item, count: an item and a count, as checkitemspace.
            "checkitem" | "removeitem" => {
                if args.is_empty() || args.len() > 2 {
                    return Err(format!("{cmd} takes an item and a count"));
                }
                self.op(cmd)?;
                let (item, amount) = (term16(args[0], &[Constant], "an item")?, term16(args.get(1).copied().unwrap_or("1"), &[Constant], "a count")?);
                self.half(item);
                self.half(amount);
            }
            "bufferitemname" => {
                want(2)?;
                self.op(cmd)?;
                let (buffer, item) = (term16(args[0], &[Constant], "a string buffer")?, term16(args[1], &[Constant, Scratch], "an item")?);
                self.bytes.push(buffer as u8);
                self.half(item);
            }
            _ => return Err(format!("{cmd}: not a command own scripts can use (see own_scenes.rs)")),
        }
        Ok(())
    }
}

/// STD_RECEIVED_ITEM (asm/macros/event.inc 65): the standard script that says a received item's line and plays its fanfare.
const STD_RECEIVED_ITEM: u8 = 9;

/// What the own scenes add to the script archive: where it starts, the bytes, the own labels' addresses, the texts by
/// address, and the names of the FireRed commands the scripts are made of.
pub struct Built {
    pub start: u32,
    pub bytes: Vec<u8>,
    pub labels: HashMap<String, u32>,
    pub texts: HashMap<u32, String>,
    pub ops: Vec<String>,
}
/// The own scenes' texts and scripts assembled after `data`'s bytes (FireRed's archive, nothing own yet).
pub fn assemble(data: &Scripts) -> Result<Built, String> {
    let f = file();
    let start = data.bytes.len() as u32;
    let mut built = Built { start, bytes: Vec::new(), labels: HashMap::new(), texts: HashMap::new(), ops: Vec::new() };
    let claim = |built: &mut Built, label: &str, at: u32| -> Result<(), String> {
        if !label.starts_with("OwnScene_") {
            return Err(format!("{label}: an own label starts with OwnScene_"));
        }
        if data.labels.contains_key(label) || built.labels.insert(label.to_string(), at).is_some() {
            return Err(format!("{label}: a label already taken"));
        }
        Ok(())
    };
    // Each text takes room in the archive (its bytes and an end) so that its address is one nothing else has.
    for t in &f.texts {
        let at = start + built.bytes.len() as u32;
        claim(&mut built, &t.label, at)?;
        built.bytes.extend(t.line.as_bytes());
        built.bytes.push(0);
        built.texts.insert(at, format!("{}$", t.line));
    }
    // The stone seller's list (MG-12): .2byte item numbers ending with ITEM_NONE, as FireRed's marts are, at a label of its own.
    let at = start + built.bytes.len() as u32;
    claim(&mut built, STONE_SELLER_MART, at)?;
    for (_, number) in stones_on_sale() {
        built.bytes.extend(number.to_le_bytes());
    }
    built.bytes.extend(0u16.to_le_bytes());
    // The scripts: sizes first, so that a script may name one that follows.
    let size_of = |script: &Script, own: &HashMap<String, u32>, sizing: bool| -> Result<(Vec<u8>, Vec<String>), String> {
        let mut asm = Asm { data, own, sizing, bytes: Vec::new(), ops: Vec::new() };
        for line in &script.commands {
            asm.assemble(line).map_err(|e| format!("{}: {line}: {e}", script.label))?;
        }
        Ok((asm.bytes, asm.ops))
    };
    let mut at = start + built.bytes.len() as u32;
    let mut sized = Vec::new();
    for s in &f.scripts {
        let (bytes, _) = size_of(s, &built.labels, true)?;
        sized.push((s, at));
        at += bytes.len() as u32;
    }
    for (s, at) in &sized {
        claim(&mut built, &s.label, *at)?;
    }
    for (s, at) in sized {
        let (bytes, ops) = size_of(s, &built.labels, false)?;
        assert_eq!(start + built.bytes.len() as u32, at, "{}: laid out where the sizes said", s.label);
        built.bytes.extend(bytes);
        for op in ops {
            if !built.ops.contains(&op) {
                built.ops.push(op);
            }
        }
    }
    Ok(built)
}

/// Puts the own scenes' scripts and texts into the field's archive (called by `field::Data::source`).
pub fn merge_scripts(data: &mut Scripts) {
    data.firered_len = data.bytes.len();
    name_resumes(data).unwrap_or_else(|e| panic!("own-scenes.json: {e}"));
    let built = assemble(data).unwrap_or_else(|e| panic!("own-scenes.json: {e}"));
    data.bytes.extend(built.bytes);
    data.labels.extend(built.labels);
    data.texts.extend(built.texts);
    apply_hooks(data).unwrap_or_else(|e| panic!("own-scenes.json: {e}"));
}

/// Each hook: the first command of the FireRed script at `label` (a `loadword`, six bytes, in the scripts hooked today) becomes
/// `goto to`; nothing else of FireRed's bytes changes.
fn apply_hooks(data: &mut Scripts) -> Result<(), String> {
    let handler = |name: &str| data.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(name)).map(|i| i as u8).ok_or_else(|| format!("FireRed has no command {name}"));
    let (goto, loadword, lock) = (handler("goto")?, handler("loadword")?, handler("lock")?);
    for h in &file().hooks {
        let at = hook_site(data, h)?;
        let to = *data.labels.get(&h.to).ok_or_else(|| format!("hook: no label {}", h.to))?;
        // A hook with `skip` is at a script that begins with `lock`; every other is at a `msgbox` (which begins with loadword).
        let first = if h.skip.is_some() { lock } else { loadword };
        if at >= data.firered_len || data.bytes[at] != first {
            return Err(format!("hook {}: not a FireRed script that begins with {}", h.label, if h.skip.is_some() { "lock" } else { "loadword" }));
        }
        if h.skip.is_some_and(|n| n < 5) {
            return Err(format!("hook {}: a goto is five bytes", h.label));
        }
        data.bytes[at] = goto;
        data.bytes[at + 1..at + 5].copy_from_slice(&to.to_le_bytes());
    }
    Ok(())
}

/// Where a hook's first command is: the script's own start, or (`at_text`) the first `msgbox` of that text after it.
fn hook_site(data: &Scripts, h: &Hook) -> Result<usize, String> {
    let start = *data.labels.get(&h.label).ok_or_else(|| format!("hook: no label {}", h.label))? as usize;
    let Some(text) = &h.at_text else { return Ok(start) };
    let handler = |name: &str| data.handlers.iter().position(|x| x.strip_prefix("ScrCmd_") == Some(name)).map(|i| i as u8).ok_or_else(|| format!("FireRed has no command {name}"));
    let (loadword, callstd) = (handler("loadword")?, handler("callstd")?);
    let address = *data.labels.get(text).ok_or_else(|| format!("hook: no text {text}"))?;
    let end = (start + 512).min(data.firered_len.saturating_sub(8));
    (start..end)
        .find(|&p| data.bytes[p] == loadword && data.bytes[p + 1] == 0 && data.bytes[p + 2..p + 6] == address.to_le_bytes() && data.bytes[p + 6] == callstd)
        .ok_or_else(|| format!("hook {}: no msgbox of {text} in the script", h.label))
}

/// The labels a hook's `resume` names: the address after the msgbox it replaces (own scripts go there when they are done), put in
/// the archive before the own scripts are assembled so that they may name it.
fn name_resumes(data: &mut Scripts) -> Result<(), String> {
    for h in &file().hooks {
        let Some(resume) = &h.resume else { continue };
        if !resume.starts_with("OwnScene_") || data.labels.contains_key(resume) {
            return Err(format!("{resume}: an own label starts with OwnScene_ and is taken once"));
        }
        let at = hook_site(data, h)? + h.skip.unwrap_or(8);
        data.labels.insert(resume.clone(), at as u32);
    }
    Ok(())
}

/// Puts the built people among their maps' own (called by `actors::Data::source`): the same rows as FireRed's people, so the
/// field draws, collides and talks to them as it does to any.
pub fn merge_people(data: &mut ActorData) {
    for p in file().people.iter().filter(|p| p.built) {
        let object = object_of(p).unwrap_or_else(|e| panic!("own-scenes.json: {}: {e}", p.id));
        let map = data.maps.get_mut(&p.map).unwrap_or_else(|| panic!("own-scenes.json: {}: no map {}", p.id, p.map));
        assert!(!map.objects.iter().any(|o| o.local_id == object.local_id), "own-scenes.json: {}: local id {} taken", p.id, object.local_id);
        map.objects.push(object);
    }
}
/// The map object an own person is.
pub fn object_of(p: &Person) -> Result<Object, String> {
    Ok(Object {
        local_id: p.local_id,
        at: p.at,
        elevation: 3,
        flag: 0,
        movement: movement_of(&p.facing)?,
        graphics: p.kind.clone(),
        script: p.script.clone(),
        trainer_type: 0,
        trainer_sight: 0,
        range: [0, 0],
        when: conditions(p)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::Actors;
    use crate::core::{Data as CoreData, Rules};
    use crate::field::{Host, Step, Vm};
    use crate::{Game, World};
    use std::collections::HashSet;
    use std::path::Path;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }
    /// `special NAME`: FireRed's table first (a number under 0x400), an own special's name only after it (from OWN_SPECIAL_BASE), and a
    /// name in neither is an error; VM_SPECIALS (the one pinned list) names every own special too.
    #[test]
    fn a_special_is_found_in_firereds_table_first_then_among_the_own() {
        let data = Scripts::source();
        let own = HashMap::new();
        let asm = Asm { data: &data, own: &own, sizing: true, bytes: vec![], ops: vec![] };
        let fr = asm.special_index("HasEnoughMonsForDoubleBattle").unwrap();
        assert!(fr < 0x400, "FireRed's special {fr}");
        for (i, name) in OWN_SPECIALS.iter().enumerate() {
            assert_eq!(asm.special_index(name).unwrap(), OWN_SPECIAL_BASE + i as u16, "{name}");
            assert!(crate::field::VM_SPECIALS.contains(name), "{name} is not in VM_SPECIALS");
        }
        assert!(asm.special_index("NoSuchSpecial").is_err());
    }
    fn person(id: &str) -> &'static Person {
        file().people.iter().find(|p| p.id == id).unwrap()
    }
    /// The commands the runner has: each one the own scripts are made of, run once on empty operands in a throwaway game; it
    /// must not answer "Unported original command" (FireRed's list of commands is longer than the runner's).
    #[test]
    fn every_command_of_an_own_script_is_one_the_runner_has() {
        let (data, core) = (Scripts::source(), CoreData::source());
        let mut base = clone_without_own(&data);
        // The archive was hooked already (the hook's own bytes are in the copy): the resume addresses are the full archive's.
        for h in file().hooks.iter().filter_map(|h| h.resume.as_ref()) {
            base.labels.insert(h.clone(), data.labels[h]);
        }
        let built = assemble(&base).unwrap();
        assert!(!built.ops.is_empty());
        for op in &built.ops {
            let mut probe = clone_without_own(&data);
            let at = probe.bytes.len() as u32;
            let opcode = probe.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(op.as_str())).unwrap() as u8;
            probe.bytes.extend([opcode, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            let mut vm = Vm::at(&probe, at).unwrap();
            let mut state = State::new(&core, 1, 1);
            if let Err(e) = vm.run(&probe, &core, &mut state, 1) {
                assert!(!e.contains("Unported"), "the runner lacks {op}: {e}");
            }
        }
    }
    /// FireRed's archive alone (the data before `merge_scripts`).
    fn clone_without_own(data: &Scripts) -> Scripts {
        let n = data.firered_len;
        Scripts {
            revision: data.revision.clone(),
            bytes: data.bytes[..n].to_vec(),
            labels: data.labels.iter().filter(|(k, _)| !k.starts_with("OwnScene_")).map(|(k, v)| (k.clone(), *v)).collect(),
            imports: data.imports.clone(),
            handlers: data.handlers.clone(),
            std: data.std.clone(),
            texts: data.texts.iter().filter(|(a, _)| (**a as usize) < n).map(|(a, t)| (*a, t.clone())).collect(),
            rating: Default::default(),
            map_sections: data.map_sections.clone(),
            own: HashMap::new(),
            firered_len: n,
            system: Default::default(),
        }
    }

    /// A `#define NAME value` of a decomp header, the value a number or a sum of numbers and names (`SYS_FLAGS + 0x20`).
    fn define(text: &str, name: &str) -> Option<u32> {
        // SYS_FLAGS is worked out from the count of trainers in the header; its own comment says 0x800 (checked by the test).
        if name == "SYS_FLAGS" {
            return Some(0x800);
        }
        let line = text.lines().find(|l| l.starts_with("#define") && l.split_whitespace().nth(1) == Some(name))?;
        line.split_whitespace()
            .skip(2)
            .take_while(|t| !t.starts_with("//"))
            .flat_map(|t| t.trim_matches(|c| c == '(' || c == ')').split('+'))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .try_fold(0u32, |sum, t| Some(sum + parse_number(t).or_else(|| define(text, t))?))
    }

    /// The names the file gives numbers to are FireRed's: the game's own tables where it has them, and the decomp's headers
    /// where they are at hand (the importer's reference folder).
    #[test]
    fn the_names_are_firered_s_numbers() {
        let core = CoreData::source();
        for n in &file().names {
            let (number, _) = term(&n.name).unwrap();
            if let Some(species) = n.name.strip_prefix("SPECIES_") {
                assert_eq!(core.ids[&format!("SPECIES_{species}")] as u32, number, "{}", n.name);
            }
            if n.name.starts_with("MUS_") {
                assert_eq!(crate::sound::song_number(&n.name).map(u32::from), Some(number), "{}", n.name);
            }
        }
        // flags.h: FLAG_BADGE01_GET is SYS_FLAGS + 0x20 (0x820), a badge each flag after it (the decomp's own header is read below).
        assert_eq!((term("FLAG_BADGE02_GET").unwrap().0, term("FLAG_BADGE03_GET").unwrap().0), (0x821, 0x822));
        assert_eq!(term("VAR_STARTER_MON").unwrap().0, u32::from(crate::starter::VAR_STARTER_MON));
        let scripts = Scripts::source();
        let constants: serde_json::Value = serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/field.json"))).unwrap();
        for k in ["TRUE", "FALSE", "YES", "NO", "MSGBOX_NPC", "MSGBOX_DEFAULT", "MSGBOX_YESNO"] {
            assert_eq!(constants["constants"][k].as_u64().map(|v| v as u32), term(k).ok().map(|t| t.0), "{k}");
        }
        assert!(!scripts.labels.is_empty());
        // The decomp's own headers, when the importer's reference folder is here: each FLAG_ and VAR_ name's number.
        let headers = ["reference/pokefirered/include/constants/flags.h", "reference/pokefirered/include/constants/vars.h"].map(|p| std::fs::read_to_string(p).ok());
        if let [Some(flags), Some(vars)] = headers {
            assert!(flags.lines().any(|l| l.starts_with("#define SYS_FLAGS") && l.contains("// 0x800")), "the header says where the system flags start");
            for n in file().names.iter().filter(|n| n.name.starts_with("FLAG_") || n.name.starts_with("VAR_")) {
                let text = if n.name.starts_with("FLAG_") { &flags } else { &vars };
                let found = define(text, &n.name).or_else(|| define(&flags, &n.name));
                if n.name != "VAR_RESULT" {
                    assert_eq!(found, term(&n.name).ok().map(|t| t.0), "{} in the decomp's headers", n.name);
                }
            }
        }
    }

    /// Own flags and variables come from the range kept for the game and FireRed's scripts never use it; an own script
    /// changes only an own flag, an own variable or a scratch variable (the assembler's access rule, walked here as data too).
    #[test]
    fn own_flags_and_variables_are_in_the_range_nobody_else_uses() {
        let f = file();
        let (vars_lo, vars_hi) = (u32::from(*VARIABLES.start()), u32::from(*VARIABLES.end()));
        assert!((0x20..0x800).contains(FLAGS.start()) && (0x4000 + 0x10..0x8000).contains(VARIABLES.start()), "outside the temporary flags and variables, below the system's");
        for flag in crate::game_flags::all() {
            assert!(is_reserved_flag(flag.id()), "{} outside the range", flag.name);
        }
        // The extra flags are FireRed's own "FLAG_0x..." unused ones, outside the temporary flags and below the system's.
        assert!(EXTRA_FLAGS.iter().all(|n| (0x20..0x800).contains(n) && !FLAGS.contains(n)));
        // Taken and free make the whole range, no number twice (the next scene takes from the free ones).
        assert_eq!(free_flags().len() + crate::game_flags::all().len(), FLAGS.clone().count() + EXTRA_FLAGS.len());
        assert_eq!(free_variables().len() + TAKEN_VARIABLES.len(), VARIABLES.count());
        assert!(TAKEN_VARIABLES.iter().all(|(n, v)| n.starts_with("VAR_GAME_") && VARIABLES.contains(v)));
        // The one table: no name twice and no number twice, and none of the numbers is another own name's (`names` rows, flags aside).
        let mut numbers: Vec<u16> = TAKEN_VARIABLES.iter().map(|(_, v)| *v).collect();
        let mut taken: Vec<&str> = TAKEN_VARIABLES.iter().map(|(n, _)| *n).collect();
        numbers.sort_unstable();
        numbers.dedup();
        taken.sort_unstable();
        taken.dedup();
        assert_eq!((numbers.len(), taken.len()), (TAKEN_VARIABLES.len(), TAKEN_VARIABLES.len()), "two own variables share a number or a name");
        assert!(f.names.iter().filter(|n| n.name.starts_with("VAR_")).all(|n| !numbers.iter().any(|v| parse_number(&n.number) == Some(u32::from(*v)))), "an own variable's number is a name of the names table");
        // The game's own specials: no name twice.
        let mut specials = OWN_SPECIALS.to_vec();
        specials.sort_unstable();
        specials.dedup();
        assert_eq!(specials.len(), OWN_SPECIALS.len());
        // R-11 took the last two free flags (0x4AE, 0x4AF); 0.16.0 took 0x0AF of the extra list; the next piece that needs one adds to it.
        assert!(!free_variables().is_empty());
        let scripts = Scripts::source();
        let firered = &scripts.bytes[..scripts.firered_len];
        // FireRed's variable commands: setvar addvar subvar copyvar (22-25) and compare_var_to_value / _var (33, 34), and its
        // flag commands (41-43): none names a number of the range as its first operand.
        let handler = |name: &str| scripts.handlers.iter().position(|h| h == &format!("ScrCmd_{name}")).unwrap() as u8;
        let var_ops: Vec<u8> = ["setvar", "addvar", "subvar", "copyvar", "compare_var_to_value", "compare_var_to_var"].map(handler).to_vec();
        for w in firered.windows(3) {
            let n = u32::from(u16::from_le_bytes([w[1], w[2]]));
            assert!(!(var_ops.contains(&w[0]) && (vars_lo..=vars_hi).contains(&n)), "FireRed's scripts use own variable {n:#x}");
        }
        // The people's conditions name FireRed's flags to read or the game's own, nothing else.
        for p in &f.people {
            conditions(p).unwrap();
        }
    }

    /// Every own person stands on a cell FireRed's map lets a person stand on, that no other person, door, sign, trigger or
    /// hidden item holds, in front of which there is a cell to talk from, and takes no way from the player: the walkable cells
    /// of the map are as connected with it as without it. Its kind has a model, its script and map exist.
    #[test]
    fn every_own_person_stands_where_it_blocks_nothing() {
        let (world, actors, scripts) = (world(), crate::actors::Data::source(), Scripts::source());
        let mut local_ids = HashSet::new();
        for p in file().people.iter().filter(|p| p.built) {
            let map = world.map(&p.map);
            assert!(local_ids.insert((p.map.clone(), p.local_id)), "{}: a local id twice", p.id);
            assert!(scripts.labels.contains_key(&p.script), "{}: script {} is not in the archive", p.id, p.script);
            assert!(crate::people_models::table().kinds.contains_key(p.kind.trim_start_matches("OBJ_EVENT_GFX_")), "{}: {} has no model row", p.id, p.kind);
            assert!(map.terrain_walkable(p.at) || crate::mew_truck::on_truck_ground(&p.map, p.at), "{}: {:?} is blocked by the map", p.id, p.at);
            let source = &actors.maps[&p.map];
            assert!(!map.npcs.iter().any(|n| n.at == p.at), "{}: another person holds {:?}", p.id, p.at);
            assert!(!source.objects.iter().any(|o| o.at == p.at && o.local_id != p.local_id && ![(761, 763), (763, 761)].contains(&(p.local_id, o.local_id))), "{}: another object holds {:?}", p.id, p.at);
            // FireRed's people that walk: the cells their movement range covers around their own (0 is no limit on that axis)
            // never include an own person's cell.
            for o in source.objects.iter().filter(|o| o.when.is_empty()) {
                if matches!(crate::actors::kind(o.movement), crate::actors::Kind::Stand | crate::actors::Kind::Look { .. }) {
                    continue;
                }
                let [rx, ry] = o.range;
                let covers = (rx == 0 || (p.at.0 - o.at.0).abs() <= i32::from(rx)) && (ry == 0 || (p.at.1 - o.at.1).abs() <= i32::from(ry));
                assert!(!covers, "{}: FireRed's person {} ({}) walks over {:?} (movement {:#x}, range {:?} from {:?})", p.id, o.local_id, o.script, p.at, o.movement, o.range, o.at);
            }
            assert!(!map.warps.iter().any(|w| w.at == p.at) && !map.signs.iter().any(|s| s.at == p.at), "{}: a door or sign is there", p.id);
            assert!(!source.coords.iter().any(|c| c.at == p.at) && !source.hidden.iter().any(|h| h.at == p.at), "{}: a trigger or hidden item is there", p.id);
            let d = match p.facing.as_str() {
                "north" => Cell(0, -1),
                "south" => Cell(0, 1),
                "west" => Cell(-1, 0),
                _ => Cell(1, 0),
            };
            let front = p.at.offset(d);
            // (the Mew truck stands on its own blocked cells and is met from the west by its push, whatever way it is drawn facing)
            assert!(crate::mew_truck::on_truck_ground(&p.map, p.at) || p.id.starts_with("MEW_TRUCK") || (map.terrain_walkable(front) && !map.npcs.iter().any(|n| n.at == front)), "{}: nowhere to talk from", p.id);
            // The flood from the cell in front: with the person's cell open and with it shut, the cells reached differ by that
            // cell alone.
            let flood = |shut: Option<Cell>| {
                let (mut seen, mut todo) = (HashSet::from([front]), vec![front]);
                while let Some(c) = todo.pop() {
                    for step in [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)] {
                        let n = c.offset(step);
                        if map.terrain_walkable(n) && Some(n) != shut && seen.insert(n) {
                            todo.push(n);
                        }
                    }
                }
                seen
            };
            let (open, shut) = (flood(None), flood(Some(p.at)));
            // The truck and the statue of the empty dock (D-570(1)) seal the narrow way to the departed ship's door on purpose: the ship is gone.
            let seals = p.id.starts_with("MEW_TRUCK") || p.id == "MEW_SWITCH" || p.id == "MEW_GATE";
            assert!(seals || open.len() == shut.len() + 1, "{}: the person cuts off part of the map", p.id);
            // Every way out the player could reach without her (a warp, or the edge a connection leads over) is reached with her:
            // a cell is reached when it or a neighbour is (a door is stood in front of).
            let (w, h) = (map.width() as i32, map.height() as i32);
            let reached = |set: &HashSet<Cell>, c: Cell| set.contains(&c) || [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].iter().any(|d| set.contains(&c.offset(*d)));
            let mut ways: Vec<(String, Cell)> = map.warps.iter().map(|x| (format!("warp to {}", x.map), x.at)).collect();
            for c in &map.connections {
                let edge: Vec<Cell> = match c.direction.as_str() {
                    "up" => (0..w).map(|x| Cell(x, 0)).collect(),
                    "down" => (0..w).map(|x| Cell(x, h - 1)).collect(),
                    "left" => (0..h).map(|y| Cell(0, y)).collect(),
                    _ => (0..h).map(|y| Cell(w - 1, y)).collect(),
                };
                // The connection counts as reached through its edge cells: it is reachable without her when any is.
                let any_open = edge.iter().any(|e| open.contains(e));
                let any_shut = edge.iter().any(|e| shut.contains(e));
                assert!(!any_open || any_shut, "{}: the connection {} is cut off by her", p.id, c.direction);
                ways.extend(edge.into_iter().filter(|e| open.contains(e)).map(|e| (format!("edge {}", c.direction), e)));
            }
            assert!(ways.iter().any(|(_, c)| reached(&open, *c)), "{}: no way out is reachable from her cell at all (the test would prove nothing)", p.id);
            for (name, c) in ways {
                assert!(seals || !reached(&open, c) || reached(&shut, c) || c == p.at, "{}: {name} at {c:?} is reachable without her and not with her", p.id);
            }
        }
    }

    /// OS-3: the gifts as data. Each gift's kind, level and badge are FireRed's script commands: the people's conditions name
    /// the badge, the script gives that species at that level, offers only a kind the player did not choose at OAK's, and
    /// sets its own flag once. All three are put on their maps (Vermilion's since 0.13.0, T-9).
    #[test]
    fn the_three_gifts_are_what_the_design_says() {
        let rows = [
            ("CERULEAN_BULBASAUR", "cerulean", "SPECIES_BULBASAUR", 12, "FLAG_BADGE02_GET", 0, "FLAG_GAME_GIFT_BULBASAUR_CERULEAN", true),
            ("ROUTE24_CHARMANDER", "route24", "SPECIES_CHARMANDER", 14, "FLAG_BADGE02_GET", 2, "FLAG_GAME_GIFT_CHARMANDER_ROUTE24", true),
            ("VERMILION_SQUIRTLE", "vermilion", "SPECIES_SQUIRTLE", 16, "FLAG_BADGE03_GET", 1, "FLAG_GAME_GIFT_SQUIRTLE_VERMILION", true),
        ];
        let actors = crate::actors::Data::source();
        let script = |label: &str| file().scripts.iter().find(|s| s.label == label).unwrap();
        for (id, map, species, level, badge, own_var, flag, built) in rows {
            let p = person(id);
            assert_eq!((p.map.as_str(), p.built), (map, built), "{id}");
            assert_eq!(p.built, p.not_built.is_none(), "{id}: an unbuilt person says why");
            assert_eq!(crate::starter::var_of(species.trim_start_matches("SPECIES_")), Some(own_var), "{id}: the player's own kind is {own_var} in OAK's lab");
            assert_eq!(conditions(p).unwrap(), [Cond::Flag { id: term16(badge, &[Access::Read], "").unwrap(), set: true }], "{id}: only once its badge is held");
            let main = script(&p.script);
            let all: Vec<&str> = file().scripts.iter().filter(|s| s.label.starts_with(&p.script)).flat_map(|s| s.commands.iter().map(String::as_str)).collect();
            assert!(main.commands.iter().any(|c| c.starts_with(&format!("goto_if_eq VAR_STARTER_MON, {own_var},"))), "{id}: the player's own kind gets no gift");
            assert_eq!(all.iter().filter(|c| c.starts_with("givemon ")).collect::<Vec<_>>(), [&format!("givemon {species}, {level}").as_str()], "{id}: one gift, its kind and level");
            assert!(main.commands.iter().any(|c| c.starts_with(&format!("goto_if_set {flag},"))) && all.contains(&format!("setflag {flag}").as_str()), "{id}: once");
            assert_eq!(actors.maps[map].objects.iter().any(|o| o.script == p.script), built, "{id}: put on its map only when built");
        }
    }

    // ---- the gifts as the player meets them ----

    /// A game of `rules` in which the player holds `badges`, chose `starter` at OAK's (VAR_STARTER_MON) and has `team` Pokemon.
    fn game(core: &CoreData, rules: Rules, badges: &[&str], starter: u16, team: usize) -> State {
        let mut state = State::new(core, 42, 1234);
        state.rules = Some(rules);
        for b in badges {
            state.events.flag_set(term(b).unwrap().0 as u16);
        }
        state.events.var_set(crate::starter::VAR_STARTER_MON, starter).unwrap();
        let rattata = core.ids["SPECIES_RATTATA"];
        while state.party.len() < team {
            let mon = crate::core::Pokemon::create(core, &mut state.rng, rattata, 5, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
            state.party.push(mon);
        }
        state
    }
    /// The player talks to whoever stands on `map` where the script is, through the game's own parts: the presence rule,
    /// the world, `Game::interact`, then the runner with every question answered YES for the gift and NO for a nickname.
    /// Returns the texts shown, by address, and whether anyone was there to talk to.
    fn talk(field: &Scripts, core: &CoreData, actor_data: &crate::actors::Data, world: &mut World, state: &mut State, map: &str, script: &str) -> Option<Vec<u32>> {
        talk_with(field, core, actor_data, world, state, map, script, false).map(|(shown, _)| shown)
    }
    /// `talk`, with the nickname question answered `nickname` (YES or NO); also the specials the script asked for, by name, with
    /// VAR_0x8004 (the party slot) as they were asked.
    #[allow(clippy::too_many_arguments)]
    fn talk_with(field: &Scripts, core: &CoreData, actor_data: &crate::actors::Data, world: &mut World, state: &mut State, map: &str, script: &str, nickname: bool) -> Option<(Vec<u32>, Vec<(String, u16)>)> {
        let mut specials = Vec::new();
        let mut actors = Actors::default();
        actors.load(actor_data, map, state, &[]).unwrap();
        actors.sync(world, state);
        let at = world.map(map).npcs.iter().find(|n| n.script == script)?.at;
        let mut game = Game::new(world, map);
        game.field_scripts = true;
        let towards = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|d| world.map(map).terrain_walkable(at.offset(*d)) && !world.map(map).npcs.iter().any(|n| n.at == at.offset(*d))).unwrap();
        game.position = at.offset(towards);
        game.facing = Cell(-towards.0, -towards.1);
        game.interact(world);
        let (label, _) = game.pending_script.clone().expect("a script to run");
        assert_eq!(label, script);
        let mut vm = Vm::start(field, &label).unwrap();
        let (mut shown, mut questions) = (Vec::new(), 0);
        for _ in 0..1024 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return Some((shown, specials)),
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Choice(crate::field::Request::YesNo { .. })) => {
                    // The first question is the gift's (YES); the nickname's is answered as asked.
                    state.events.var_set(0x800d, u16::from(questions == 0 || nickname)).unwrap();
                    questions += 1;
                }
                Step::Host(Host::Special { name, destination }) => {
                    specials.push((name, state.events.var_get(0x8004).unwrap()));
                    state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                }
                _ => {}
            }
        }
        panic!("{script} did not end");
    }

    /// TD-5 through the real path: A on the bed in the player's room (from the cell east of it) runs the bed's script; under GAME TIME it asks one
    /// question, until night in the day and until morning at night, fades out and in, and moves the game's clock to 20:00 or 07:00 and
    /// changes nothing else; NO leaves the clock alone; under PC CLOCK and ALWAYS DAY the bed only says it is a bed.
    #[test]
    fn the_bed_rests_until_night_or_morning_and_changes_nothing_else() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let world = world();
        let mut game = Game::new(&world, "bedroom");
        game.field_scripts = true;
        game.position = Cell(3, 5);
        game.facing = Cell(-1, 0);
        game.interact(&world);
        assert_eq!(game.pending_script.as_ref().map(|s| s.0.as_str()), Some(crate::BED_SCRIPT), "A on the bed");
        let mut away = Game::new(&world, "bedroom");
        away.field_scripts = true;
        away.position = Cell(5, 5);
        away.facing = Cell(-1, 0);
        away.interact(&world);
        assert!(away.pending_script.is_none(), "not from across the room");
        let play = |state: &mut State, answer: bool| -> (Vec<u32>, Vec<u8>) {
            let mut vm = Vm::start(&field, crate::BED_SCRIPT).unwrap();
            let (mut shown, mut fades) = (Vec::new(), Vec::new());
            for _ in 0..256 {
                match vm.run(&field, &core, state, 64).unwrap() {
                    Step::End => return (shown, fades),
                    Step::Host(Host::Message(a)) => shown.push(a),
                    Step::Host(Host::Choice(crate::field::Request::YesNo { .. })) => drop(state.events.var_set(0x800d, u16::from(answer)).unwrap()),
                    Step::Host(Host::FadeScreen { mode, .. }) => fades.push(mode),
                    _ => {}
                }
            }
            panic!("the bed's script did not end");
        };
        let mut state = State::new(&core, 1, 1);
        assert_eq!(state.day_time, 10 * 3600);
        let before = (state.money, state.party.len(), state.play_seconds);
        let (shown, fades) = play(&mut state, true);
        assert_eq!((shown, fades, state.day_time), (vec![field.labels["OwnScene_Text_BedUntilNight"], field.labels["OwnScene_Text_NightFell"]], vec![1, 0], 20 * 3600), "rested until night");
        let (shown, fades) = play(&mut state, true);
        assert_eq!((shown, fades, state.day_time), (vec![field.labels["OwnScene_Text_BedUntilMorning"], field.labels["OwnScene_Text_MorningCame"]], vec![1, 0], 7 * 3600), "rested until morning");
        let (shown, fades) = play(&mut state, false);
        assert_eq!((shown, fades, state.day_time), (vec![field.labels["OwnScene_Text_BedUntilNight"]], vec![], 7 * 3600), "NO changes nothing");
        assert_eq!((state.money, state.party.len(), state.play_seconds), before, "nothing else is healed or changed");
        for mode in [crate::daynight::DayNight::PcClock, crate::daynight::DayNight::AlwaysDay] {
            state.rules = Some(Rules { day_night: Some(mode), ..Rules::modern() });
            let (shown, fades) = play(&mut state, true);
            assert_eq!((shown, fades, state.day_time), (vec![field.labels["OwnScene_Text_BedPlain"]], vec![], 7 * 3600), "{mode:?}");
        }
    }

    /// OS-3, OS-4 through the real path, under BOTH presets: after the CASCADEBADGE the girl in Cerulean City offers a
    /// BULBASAUR to a player who chose SQUIRTLE or CHARMANDER: YES, the "obtained" line after FireRed's fanfare, the nickname
    /// question (FireRed's own text), a level 12 BULBASAUR in the team, the POKeDEX marked, her flag set; talked to again she only
    /// talks and gives nothing. Before the badge she is not there. To a player who chose BULBASAUR she is there and says one line.
    #[test]
    fn the_girl_in_cerulean_gives_her_bulbasaur_once_after_the_badge() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let (girl, bulbasaur) = (person("CERULEAN_BULBASAUR"), core.ids["SPECIES_BULBASAUR"]);
        for rules in [Rules::firered(), Rules::modern()] {
            for starter in [1, 2] {
                let mut state = game(&core, rules, &[], starter, 1);
                assert!(talk(&field, &core, &actor_data, &mut world, &mut state, "cerulean", &girl.script).is_none(), "not there before the badge");
                state.events.flag_set(term("FLAG_BADGE02_GET").unwrap().0 as u16);
                let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "cerulean", &girl.script).expect("there after the badge");
                assert_eq!(shown[0], field.labels["OwnScene_Text_CeruleanGirlOffer"]);
                assert!(shown.contains(&field.labels["OwnScene_Text_ObtainedBulbasaur"]) && shown.contains(&field.labels["Text_GiveNicknameToThisMon"]), "{shown:?}");
                assert_eq!((state.party.len(), state.party[1].species, state.party[1].level), (2, bulbasaur, 12), "{rules:?}");
                assert!(state.pokedex.caught_national(1), "the POKeDEX is marked");
                assert!(state.events.flag_get(term(&format!("FLAG_GAME_GIFT_BULBASAUR_CERULEAN")).unwrap().0 as u16));
                let again = talk(&field, &core, &actor_data, &mut world, &mut state, "cerulean", &girl.script).unwrap();
                assert_eq!((again, state.party.len()), (vec![field.labels["OwnScene_Text_CeruleanGirlGiven"]], 2), "once");
            }
            // The player's own kind is never given: she is there and talks, one line.
            let mut state = game(&core, rules, &["FLAG_BADGE02_GET"], 0, 1);
            let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "cerulean", &girl.script).unwrap();
            assert_eq!((shown, state.party.len()), (vec![field.labels["OwnScene_Text_CeruleanGirlOwnKind"]], 1));
        }
    }

    /// The nickname question answered YES, as a player does: FireRed's own scripts go on to the nickname screen of the right
    /// Pokemon, the team's (VAR_0x8004 is the new one's slot) or, with the team full, the box's (after FireRed's fade, the special
    /// that names a box Pokemon), and the gift is made and flagged as with NO.
    #[test]
    fn a_nickname_can_be_given_to_the_gift_in_the_team_or_in_the_box() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        for (id, map, flag) in [("CERULEAN_BULBASAUR", "cerulean", "FLAG_GAME_GIFT_BULBASAUR_CERULEAN"), ("ROUTE24_CHARMANDER", "route24", "FLAG_GAME_GIFT_CHARMANDER_ROUTE24")] {
            let p = person(id);
            let mut state = game(&core, Rules::modern(), &["FLAG_BADGE02_GET"], 1, 2);
            let (shown, specials) = talk_with(&field, &core, &actor_data, &mut world, &mut state, map, &p.script, true).unwrap();
            assert!(shown.contains(&field.labels["Text_GiveNicknameToThisMon"]));
            assert_eq!(specials, [("ChangePokemonNickname".to_string(), 2)], "{id}: the new Pokemon is slot 2 of the team");
            assert!((state.party.len(), state.events.flag_get(term(flag).unwrap().0 as u16)) == (3, true));
            let mut state = game(&core, Rules::firered(), &["FLAG_BADGE02_GET"], 1, 6);
            let (shown, specials) = talk_with(&field, &core, &actor_data, &mut world, &mut state, map, &p.script, true).unwrap();
            assert!(shown.contains(&field.labels["Text_MonSentToBoxInSomeonesPC"]), "{id}: and then FireRed's box line");
            assert_eq!(specials.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["ChangeBoxPokemonNickname"], "{id}");
            assert!(state.party.len() == 6 && state.storage.boxes.iter().flatten().flatten().count() == 1 && state.events.flag_get(term(flag).unwrap().0 as u16));
        }
    }

    /// The same for Route 24's boy and his CHARMANDER at level 14 (to a player who chose BULBASAUR or SQUIRTLE), and, with the
    /// team full, the gift goes to the PC's box with FireRed's own box line and the flag is set; with the boxes full too, nothing is
    /// given, FireRed's "no more room" line is said, and the flag stays clear so he can be asked again.
    #[test]
    fn the_boy_on_route_24_gives_his_charmander_to_the_team_or_the_box() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let (boy, charmander) = (person("ROUTE24_CHARMANDER"), core.ids["SPECIES_CHARMANDER"]);
        let flag = term("FLAG_GAME_GIFT_CHARMANDER_ROUTE24").unwrap().0 as u16;
        for rules in [Rules::firered(), Rules::modern()] {
            for starter in [0, 1] {
                let mut state = game(&core, rules, &["FLAG_BADGE02_GET"], starter, 6);
                let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "route24", &boy.script).unwrap();
                assert!(shown.contains(&field.labels["Text_MonSentToBoxInSomeonesPC"]), "FireRed's box line: {shown:?}");
                let boxed: Vec<_> = state.storage.boxes.iter().flatten().flatten().collect();
                let in_box = boxed[0].clone().into_pokemon(&core).unwrap();
                assert_eq!((state.party.len(), boxed.len(), in_box.species, in_box.level), (6, 1, charmander, 14), "{rules:?}");
                assert!(state.events.flag_get(flag) && state.pokedex.caught_national(4));
            }
            let mut state = game(&core, rules, &["FLAG_BADGE02_GET"], 1, 6);
            let filler = state.party[0].clone();
            for b in state.storage.boxes.iter_mut() {
                for slot in b.iter_mut() {
                    *slot = Some(filler.clone().into());
                }
            }
            let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "route24", &boy.script).unwrap();
            assert!(shown.contains(&field.labels["Text_NoMoreRoomForPokemon"]), "{shown:?}");
            assert!(!state.events.flag_get(flag) && !state.pokedex.caught_national(4), "nothing given, he can be asked again");
            let mut state = game(&core, rules, &["FLAG_BADGE02_GET"], 0, 3);
            talk(&field, &core, &actor_data, &mut world, &mut state, "route24", &boy.script).unwrap();
            assert_eq!((state.party.len(), state.party[3].level), (4, 14), "a team with room takes it into the team");
        }
        // The one who chose CHARMANDER at OAK's is told one line and given nothing.
        let mut state = game(&core, Rules::modern(), &["FLAG_BADGE02_GET"], 2, 1);
        let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "route24", &boy.script).unwrap();
        assert_eq!((shown, state.party.len()), (vec![field.labels["OwnScene_Text_Route24BoyOwnKind"]], 1));
    }

    /// T-9 (D-457): after the THUNDERBADGE the woman on Vermilion's square gives a SQUIRTLE at level 16 to a player who chose BULBASAUR
    /// or CHARMANDER, under both presets: YES, the "obtained" line, the nickname question, the Pokemon in the team (or, with the team full,
    /// in the PC's box with FireRed's box line), the POKeDEX marked, her flag set; talked to again she only talks; before the badge she is not
    /// there; to the player who chose SQUIRTLE she says one line and gives nothing; with the boxes full nothing is given and she can be asked
    /// again.
    #[test]
    fn the_woman_in_vermilion_gives_her_squirtle_once_after_the_badge() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let (woman, squirtle) = (person("VERMILION_SQUIRTLE"), core.ids["SPECIES_SQUIRTLE"]);
        let flag = term("FLAG_GAME_GIFT_SQUIRTLE_VERMILION").unwrap().0 as u16;
        for rules in [Rules::firered(), Rules::modern()] {
            for starter in [0, 2] {
                let mut state = game(&core, rules, &["FLAG_BADGE02_GET"], starter, 1);
                assert!(talk(&field, &core, &actor_data, &mut world, &mut state, "vermilion", &woman.script).is_none(), "not there before the THUNDERBADGE");
                state.events.flag_set(term("FLAG_BADGE03_GET").unwrap().0 as u16);
                let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "vermilion", &woman.script).expect("there after the badge");
                assert_eq!(shown[0], field.labels["OwnScene_Text_VermilionWomanOffer"]);
                assert!(shown.contains(&field.labels["OwnScene_Text_ObtainedSquirtle"]) && shown.contains(&field.labels["Text_GiveNicknameToThisMon"]), "{shown:?}");
                assert_eq!((state.party.len(), state.party[1].species, state.party[1].level), (2, squirtle, 16), "{rules:?}");
                assert!(state.pokedex.caught_national(7) && state.events.flag_get(flag), "the POKeDEX is marked and her flag is set");
                let again = talk(&field, &core, &actor_data, &mut world, &mut state, "vermilion", &woman.script).unwrap();
                assert_eq!((again, state.party.len()), (vec![field.labels["OwnScene_Text_VermilionWomanGiven"]], 2), "once");
                // The team full: the box, with FireRed's own line.
                let mut full = game(&core, rules, &["FLAG_BADGE03_GET"], starter, 6);
                let shown = talk(&field, &core, &actor_data, &mut world, &mut full, "vermilion", &woman.script).unwrap();
                assert!(shown.contains(&field.labels["Text_MonSentToBoxInSomeonesPC"]), "{shown:?}");
                let boxed: Vec<_> = full.storage.boxes.iter().flatten().flatten().collect();
                let in_box = boxed[0].clone().into_pokemon(&core).unwrap();
                assert_eq!((full.party.len(), boxed.len(), in_box.species, in_box.level), (6, 1, squirtle, 16), "{rules:?}");
                assert!(full.events.flag_get(flag));
            }
            // The boxes full too: nothing is given and the flag stays clear.
            let mut state = game(&core, rules, &["FLAG_BADGE03_GET"], 0, 6);
            let filler = state.party[0].clone();
            for b in state.storage.boxes.iter_mut() {
                for slot in b.iter_mut() {
                    *slot = Some(filler.clone().into());
                }
            }
            let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "vermilion", &woman.script).unwrap();
            assert!(shown.contains(&field.labels["Text_NoMoreRoomForPokemon"]), "{shown:?}");
            assert!(!state.events.flag_get(flag) && !state.pokedex.caught_national(7), "nothing given, she can be asked again");
        }
        // The one who chose SQUIRTLE at OAK's is told one line and given nothing.
        let mut state = game(&core, Rules::modern(), &["FLAG_BADGE03_GET"], 1, 1);
        let shown = talk(&field, &core, &actor_data, &mut world, &mut state, "vermilion", &woman.script).unwrap();
        assert_eq!((shown, state.party.len()), (vec![field.labels["OwnScene_Text_VermilionWomanOwnKind"]], 1));
    }

    // ---- 0.17.0: the KEY STONE and the Mega Stones (MEGA-evolution.md MG-12a, MG-13a) ----

    /// The names the Mega scenes give numbers to are the item table's own (mega.rs numbers them from 400 in `KEYS` order).
    #[test]
    fn the_mega_item_names_are_the_item_table_s_numbers() {
        let core = CoreData::source();
        let mut seen = 0;
        for n in file().names.iter().filter(|n| n.name.starts_with("ITEM_") && n.name != "ITEM_LINKING_CORD" && !n.name.ends_with("REPEL")) {
            assert_eq!(u32::from(core.ids[&n.name]), term(&n.name).unwrap().0, "{}", n.name);
            seen += 1;
        }
        assert_eq!(seen, 23, "the KEY STONE, fifteen stones, the four fossils, the two tickets and the METAL COAT or PRISM SCALE the later scenes name");
    }

    fn has(core: &CoreData, state: &State, item: &str) -> bool {
        state.bag.has(core, core.ids[item], 1)
    }
    const MEGA_GIFTS: [&str; 5] = ["ITEM_KEY_STONE", "ITEM_VENUSAURITE", "ITEM_CHARIZARDITE_X", "ITEM_CHARIZARDITE_Y", "ITEM_BLASTOISINITE"];

    /// MG-13a through the real path, from the player's own input. (1) The battle with GIOVANNI in the Hideout is won (the script of
    /// FireRed's own, run from the talk; the trainer's flag is set as the battle sets it) and what he says after it is followed, in
    /// the same script, by the KEY STONE and the stones of the three first partners, each with its receipt, in the bag, the count of
    /// gifts at five. (2) A save already past the Hideout (the battle won, the stones never given) meets him again beside his own cell
    /// and the next talk gives them; he is not there before the Hideout is won, and not again once they are given.
    #[test]
    fn giovanni_hands_over_the_key_stone_and_the_first_partners_stones_and_a_save_past_him_gets_them_on_the_next_talk() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let (step, hide_rockets, trainer_flag) = (term("VAR_GAME_MEGA_GIFT_STEP").unwrap().0 as u16, term("FLAG_HIDE_CELADON_ROCKETS").unwrap().0 as u16, 0x500 + 348);
        let waits = person("HIDEOUT_GIOVANNI_WAITS");
        // (1) The fight is won, then his words; the script is FireRed's from its first command (the hook is inside it).
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        state.events.flag_set(trainer_flag);
        let mut vm = Vm::start(&field, "RocketHideout_B4F_EventScript_Giovanni").unwrap();
        let mut shown = Vec::new();
        for _ in 0..256 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::Message(a)) => shown.push(a),
                _ => {}
            }
        }
        let at = |label: &str| shown.iter().position(|a| *a == field.labels[label]).unwrap_or_else(|| panic!("{label} not said: {shown:?}"));
        assert!(at("RocketHideout_B4F_Text_GiovanniPostBattle") < at("OwnScene_Text_GiovanniStones"), "his words after the battle, then the stones");
        assert!(at("OwnScene_Text_GiovanniStones") < at("OwnScene_Text_ReceivedKeyStone") && at("OwnScene_Text_ReceivedKeyStone") < at("OwnScene_Text_ReceivedBlastoisinite"));
        for item in MEGA_GIFTS {
            assert!(has(&core, &state, item), "{item} is in the bag");
        }
        assert_eq!(core.pocket(core.ids["ITEM_KEY_STONE"]), Some(1), "KEY ITEMS");
        assert_eq!(core.pocket(core.ids["ITEM_VENUSAURITE"]), Some(0), "ITEMS");
        assert_eq!(state.events.var_get(step).unwrap(), 5);
        assert!(state.events.flag_get(hide_rockets), "his own script went on: FireRed's flags are set");
        // (2) A save past the Hideout: won, nothing given. Not there before it is won.
        let mut late = game(&core, Rules::modern(), &[], 0, 1);
        assert!(talk(&field, &core, &actor_data, &mut world, &mut late, &waits.map, &waits.script).is_none(), "not there before the Hideout is won");
        late.events.flag_set(hide_rockets);
        // No room in KEY ITEMS: he says so, gives nothing and counts nothing.
        let kept = late.bag.pockets[1].clone();
        let full: Vec<u16> = core.items.keys().copied().filter(|&i| i != 0 && core.pocket(i) == Some(1) && i != core.ids["ITEM_KEY_STONE"]).collect();
        for f in full {
            let State { bag, events, .. } = &mut late;
            bag.add(&core, events, f, 1);
        }
        let shown = talk(&field, &core, &actor_data, &mut world, &mut late, &waits.map, &waits.script).expect("he waits");
        assert_eq!(shown.last(), Some(&field.labels["OwnScene_Text_GiovanniStonesNoRoom"]));
        assert!(!has(&core, &late, "ITEM_KEY_STONE") && late.events.var_get(step).unwrap() == 0 && !has(&core, &late, "ITEM_VENUSAURITE"));
        late.bag.pockets[1] = kept;
        // The next talk: the five gifts, in order, each once.
        let shown = talk(&field, &core, &actor_data, &mut world, &mut late, &waits.map, &waits.script).expect("he waits");
        assert_eq!(shown.iter().filter(|a| **a == field.labels["OwnScene_Text_GiovanniStones"]).count(), 1);
        for (n, item) in MEGA_GIFTS.iter().enumerate() {
            assert_eq!(late.bag.pockets.iter().flatten().filter(|s| s.item == core.ids[*item]).map(|s| s.quantity).sum::<u16>(), 1, "{item}: one, no second (gift {n})");
        }
        assert_eq!(late.events.var_get(step).unwrap(), 5);
        assert!(talk(&field, &core, &actor_data, &mut world, &mut late, &waits.map, &waits.script).is_none(), "he is gone once they are given");
    }

    /// D-579: under FireRed original (the MEGA EVOLUTION rule off) no person who gives the KEY STONE or a stone is there, whatever FireRed's
    /// flags hold; under Modern each of the 15 stones and the KEY STONE has a giver in the scenes.
    #[test]
    fn the_mega_stones_come_only_with_the_mega_evolution_rule_and_all_fifteen_have_a_source() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let mut sources = HashSet::new();
        for p in file().people.iter().filter(|p| p.id.starts_with("MEGA_STONE_") || p.id.starts_with("MEGA_GIFT_STONE_") || p.id == "HIDEOUT_GIOVANNI_WAITS" || p.id == "MEWTWO_STONES") {
            let script = file().scripts.iter().find(|s| s.label == p.script).unwrap();
            for c in &script.commands {
                if let Some(item) = c.strip_prefix("checkitemspace ").and_then(|c| c.split(',').next()) {
                    sources.insert(item.to_string());
                }
            }
            // Everything FireRed's flags and variables could hold is set, and the person still is not there without the rule.
            let mut fr = game(&core, Rules::firered(), &[], 0, 1);
            for w in &p.when {
                if let (Some(f), Some(true)) = (&w.flag, w.set) {
                    fr.events.flag_set(term(f).unwrap().0 as u16);
                }
            }
            fr.events.var_set(term("VAR_GAME_MEGA_GIFT_STEP").unwrap().0 as u16, if p.id == "HIDEOUT_GIOVANNI_WAITS" { 0 } else { 5 }).ok();
            assert!(talk(&field, &core, &actor_data, &mut world, &mut fr, &p.map, &p.script).is_none(), "{}: not there under FireRed original", p.id);
        }
        // Giovanni's own script after the battle gives nothing under FireRed original.
        let mut fr = game(&core, Rules::firered(), &[], 0, 1);
        fr.events.flag_set(0x500 + 348);
        let mut vm = Vm::start(&field, "RocketHideout_B4F_EventScript_Giovanni").unwrap();
        for _ in 0..256 {
            if matches!(vm.run(&field, &core, &mut fr, 64).unwrap(), Step::End) {
                break;
            }
        }
        assert!(!has(&core, &fr, "ITEM_KEY_STONE") && !has(&core, &fr, "ITEM_VENUSAURITE"), "FireRed original: Giovanni gives no stone");
        let stones: Vec<String> = crate::mega::KEYS.iter().map(|k| crate::mega::form_named(k).unwrap().stone.clone()).collect();
        assert_eq!(stones.len(), 15);
        for stone in stones.iter().chain(["ITEM_KEY_STONE".to_string()].iter()) {
            let have = sources.contains(stone) || file().scripts.iter().any(|s| (s.label.starts_with("OwnScene_Hideout_Stone") || s.label.starts_with("OwnScene_MewtwoStones")) && s.commands.iter().any(|c| c.starts_with("checkitemspace ") && c.contains(stone.as_str())));
            assert!(have, "{stone} has a giver under Modern");
        }
    }

    /// MG-12a: the six people of the Fuchsia stretch each give their stone once, from a talk; they are there once the Hideout is won;
    /// talked to again each only says the stone is given; with no room in the bag nothing is given and the flag stays clear.
    #[test]
    fn the_stone_givers_of_the_fuchsia_stretch_give_theirs_once() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let givers: Vec<&Person> = file().people.iter().filter(|p| p.id.starts_with("MEGA_STONE_")).collect();
        assert_eq!(givers.len(), 6);
        let mut stones = HashSet::new();
        for p in givers {
            let kind = p.id.trim_start_matches("MEGA_STONE_");
            let flag = term(&format!("FLAG_GAME_MEGA_STONE_{kind}")).unwrap().0 as u16;
            let script = file().scripts.iter().find(|s| s.label == p.script).unwrap();
            let item = script.commands.iter().find_map(|c| c.strip_prefix("checkitemspace ")).and_then(|c| c.split(',').next()).unwrap().to_string();
            assert!(stones.insert(item.clone()) && crate::mega::is_stone(&item), "{item}: one of the 15 stones, once");
            let mut state = game(&core, Rules::modern(), &[], 0, 1);
            assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "{kind}: not there before the Hideout is won");
            state.events.flag_set(term("FLAG_HIDE_CELADON_ROCKETS").unwrap().0 as u16);
            let shown = talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).unwrap_or_else(|| panic!("{kind}: there"));
            assert!(has(&core, &state, &item) && state.events.flag_get(flag), "{kind}");
            let receipt = script.commands.iter().find_map(|c| c.strip_prefix("giveitem_msg ")).and_then(|c| c.split(',').next()).unwrap();
            assert!(shown.contains(&field.labels[receipt]), "{kind}: its receipt line");
            assert_eq!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).unwrap(), [field.labels["OwnScene_Text_MegaStoneGiven"]], "{kind}: once");
            assert_eq!(state.bag.pockets[0].iter().filter(|s| s.item == core.ids[&item]).map(|s| s.quantity).sum::<u16>(), 1);
        }
    }

    /// Talks to Professor OAK in his lab once the POKéDEX is National (FireRed's own ProfOak script, the lab's scene at 9) as the field
    /// runs it: every offer answered `take`, every nickname question NO, the POKéDEX's specials as the field answers them. Returns the texts.
    fn oak_talk(field: &Scripts, core: &CoreData, state: &mut State, take: bool) -> Vec<u32> {
        let mut vm = Vm::start(field, "PalletTown_ProfessorOaksLab_EventScript_ProfOak").unwrap();
        let (mut shown, nickname) = (Vec::new(), field.labels["Text_GiveNicknameToThisMon"]);
        for _ in 0..4096 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return shown,
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Choice(crate::field::Request::YesNo { .. })) => {
                    state.events.var_set(0x800d, u16::from(take && shown.last() != Some(&nickname))).unwrap();
                }
                Step::Host(Host::Special { name, destination }) => {
                    let dest = destination.unwrap_or(0x800d);
                    match name.as_str() {
                        "GetPokedexCount" => {
                            let national = state.events.var_get(0x8004).unwrap() != 0;
                            let (seen, caught) = (state.pokedex.count(false, national), state.pokedex.count(true, national));
                            state.events.var_set(0x8005, seen).unwrap();
                            state.events.var_set(0x8006, caught).unwrap();
                            state.events.var_set(dest, u16::from(state.national_pokedex_enabled())).unwrap();
                        }
                        "IsNationalPokedexEnabled" => drop(state.events.var_set(dest, u16::from(state.national_pokedex_enabled())).unwrap()),
                        _ => drop(state.events.var_set(dest, 0).unwrap()),
                    }
                }
                _ => {}
            }
        }
        panic!("OAK's script did not end");
    }

    /// PX-10 through the real path (OAK's lab, FireRed's rating talk with the way in hooked): nothing before the National POKéDEX; with it,
    /// one Johto starter (CHIKORITA, level 5) when the player asks; another for every 20 kinds owned beyond 60; each once; the player may say
    /// no and be asked again; the team full, the box.
    #[test]
    fn oak_gives_a_johto_starter_with_the_national_pokedex_and_one_more_for_every_twenty_kinds() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let (chikorita, cyndaquil, totodile) = (core.ids["SPECIES_CHIKORITA"], core.ids["SPECIES_CYNDAQUIL"], core.ids["SPECIES_TOTODILE"]);
        let offer = |n: &str| field.labels[&format!("OwnScene_Text_OakJohto{n}")];
        let mut state = State::new(&core, 42, 1234);
        state.events.var_set(0x4055, 9).unwrap();
        let catch = |state: &mut State, up_to: u16| (1..=up_to).for_each(|s| state.pokedex.set_caught(s, 1).unwrap());
        catch(&mut state, 100);
        // Kanto's POKéDEX only: nothing, however many kinds.
        let shown = oak_talk(&field, &core, &mut state, true);
        assert!(!shown.contains(&offer("Chikorita")) && state.party.is_empty(), "before the National POKéDEX");
        state.enable_national_pokedex().unwrap();
        // The player says no to all three: nothing is given, the last line is said, and he can be asked again.
        let shown = oak_talk(&field, &core, &mut state, false);
        assert!(shown.contains(&offer("Chikorita")) && shown.contains(&offer("Cyndaquil")) && shown.contains(&offer("Totodile")), "{shown:?}");
        assert!(shown.contains(&field.labels["OwnScene_Text_OakJohtoDeclined"]) && state.party.is_empty());
        // The first: one starter (100 kinds owned would allow three, so the count is the ceiling: ask for what is open).
        let mut state = State::new(&core, 42, 1234);
        state.events.var_set(0x4055, 9).unwrap();
        state.enable_national_pokedex().unwrap();
        catch(&mut state, 60);
        assert_eq!(johto_starters_open(&state), 1);
        let shown = oak_talk(&field, &core, &mut state, true);
        assert!(shown.contains(&offer("Chikorita")) && shown.contains(&field.labels["OwnScene_Text_OakGaveChikorita"]), "{shown:?}");
        assert_eq!((state.party.len(), state.party[0].species, state.party[0].level), (1, chikorita, 5));
        assert!(state.pokedex.caught_national(152) && johto_starters_open(&state) == 0, "once, until 20 more kinds are owned");
        let again = oak_talk(&field, &core, &mut state, true);
        assert!(!again.contains(&offer("Cyndaquil")) && state.party.len() == 1, "{again:?}");
        // 20 more: the second (CHIKORITA is not asked again), then 20 more: the third.
        catch(&mut state, 80);
        assert_eq!(johto_starters_open(&state), 1);
        let shown = oak_talk(&field, &core, &mut state, true);
        assert!(!shown.contains(&offer("Chikorita")) && shown.contains(&offer("Cyndaquil")), "{shown:?}");
        assert_eq!(state.party.iter().map(|m| m.species).collect::<Vec<_>>(), [chikorita, cyndaquil]);
        catch(&mut state, 100);
        // A full team: the box, as every gift's.
        while state.party.len() < 6 {
            let mon = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_RATTATA"], 5, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
            state.party.push(mon);
        }
        let shown = oak_talk(&field, &core, &mut state, true);
        assert!(shown.contains(&offer("Totodile")) && shown.contains(&field.labels["Text_MonSentToBoxInSomeonesPC"]), "{shown:?}");
        let boxed: Vec<_> = state.storage.boxes.iter().flatten().flatten().collect();
        assert_eq!((state.party.len(), boxed.len(), boxed[0].clone().into_pokemon(&core).unwrap().species), (6, 1, totodile));
        // All three given: nothing more, however many kinds.
        catch(&mut state, 250);
        assert_eq!(johto_starters_open(&state), 0);
    }

    /// MG-12 through the real path: the Indigo Plateau's seller is there only once the League is won and under the MEGA EVOLUTION rule; his script
    /// says his line, opens the shop on the list its `pokemart` command names (the archive's own list, found by the shop as it finds FireRed's),
    /// and that list is the nine stones nobody gives (not the first partners' four, not MEWTWO's two, not the KEY STONE), each priced.
    #[test]
    fn the_indigo_plateau_seller_sells_the_stones_nobody_gives() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let shops = crate::shops::Shops::load(&crate::game_data("shops.json")).unwrap();
        let seller = person("INDIGO_STONE_SELLER");
        assert!(seller.built && seller.not_built.is_none() && seller.map == "indigo_center", "he stands in the Indigo Plateau's POKeMON CENTER, which is in the game");
        let there = |rules: Rules, cleared: bool| {
            let mut state = State::new(&core, 1, 2);
            state.rules = Some(rules);
            if cleared {
                state.events.flag_set(term("FLAG_SYS_GAME_CLEAR").unwrap().0 as u16);
            }
            conditions(seller).unwrap().iter().all(|c| c.holds(&state))
        };
        assert_eq!([there(Rules::modern(), true), there(Rules::modern(), false), there(Rules::firered(), true)], [true, false, false]);
        // His script, as the field runs it.
        let mut state = State::new(&core, 1, 2);
        let mut vm = Vm::start(&field, &seller.script).unwrap();
        let (mut shown, mut mart) = (Vec::new(), None);
        for _ in 0..64 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Pokemart(a)) => mart = Some(a),
                _ => {}
            }
        }
        assert_eq!(shown, [field.labels["OwnScene_Text_StoneSellerHello"], field.labels["OwnScene_Text_StoneSellerBye"]]);
        let label = shops.mart_at(&field, mart.expect("the shop opens")).expect("on a list of the archive");
        assert_eq!(label, STONE_SELLER_MART);
        let stock = shops.stock(label, &core).unwrap();
        let bought: Vec<String> = stock.iter().map(|i| crate::shops::item_name(&core, *i)).collect();
        assert_eq!(stock.len(), 9, "{bought:?}");
        assert!(stock.iter().all(|i| crate::shops::price(&core, *i) == crate::mega::STONE_PRICE && core.pocket(*i) == Some(0)), "{bought:?}");
        assert!(!stock.contains(&core.ids[crate::mega::KEY_STONE]));
        for form in ["venusaur_mega", "charizard_mega_x", "charizard_mega_y", "blastoise_mega", "mewtwo_mega_x", "mewtwo_mega_y"] {
            assert!(!stock.contains(&core.ids[&crate::mega::form_named(form).unwrap().stone]), "{form} is not for sale");
        }
        // The list in the archive is the stock, ending with ITEM_NONE.
        let at = field.labels[label] as usize;
        let words: Vec<u16> = field.bytes[at..at + 2 * (stock.len() + 1)].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        assert_eq!((&words[..9], words[9]), (&stock[..], 0));
    }

    // ---- 0.24.0: MEWTWO and its two stones (Modern only) ----

    /// Let's Go's placement (Bulbapedia, Let's Go walkthrough, section 17): the rival gives MEWTWONITE X and Y as a pair in Cerulean Cave
    /// once MEWTWO is caught; this game has no versions, so one save gets both. Through the real path: under the FireRed preset nobody is
    /// there (MEGA EVOLUTION is off) even with MEWTWO caught; under Modern nobody is there before MEWTWO is caught; once it is caught he
    /// gives both stones, the flags are set, and talked to again he only says they are given.
    #[test]
    fn the_two_mewtwo_stones_are_modern_only_and_wait_for_the_catch() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let p = person("MEWTWO_STONES");
        assert_eq!(p.map, "cerulean_cave_b1f");
        let (x, y) = ("ITEM_MEWTWONITE_X", "ITEM_MEWTWONITE_Y");
        let mewtwo = core.ids["SPECIES_MEWTWO"];
        let flags = [term("FLAG_GAME_MEWTWO_STONE_X").unwrap().0 as u16, term("FLAG_GAME_MEWTWO_STONE_Y").unwrap().0 as u16];
        // The FireRed preset: the rule is off, so he is not there, caught or not.
        let mut state = game(&core, Rules::firered(), &[], 0, 1);
        state.pokedex.set_caught(mewtwo, 0).unwrap();
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "FireRed: not there");
        assert!(!has(&core, &state, x) && !has(&core, &state, y));
        // Modern, MEWTWO not caught: not there; the gate is the catch, not the fight.
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "Modern, MEWTWO not caught: not there");
        state.pokedex.set_seen(mewtwo, 0).unwrap();
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "seen is not caught");
        // Modern, MEWTWO caught: both stones, once.
        state.pokedex.set_caught(mewtwo, 0).unwrap();
        let shown = talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).expect("there once MEWTWO is caught");
        for line in ["OwnScene_Text_MewtwoStonesOffer", "OwnScene_Text_MewtwoStoneReceivedX", "OwnScene_Text_MewtwoStoneReceivedY", "OwnScene_Text_MewtwoStonesAfter"] {
            assert!(shown.contains(&field.labels[line]), "{line}");
        }
        assert!(has(&core, &state, x) && has(&core, &state, y) && flags.iter().all(|f| state.events.flag_get(*f)));
        for stone in [x, y] {
            assert!(crate::mega::is_stone(stone));
            assert_eq!(state.bag.pockets[0].iter().filter(|s| s.item == core.ids[stone]).map(|s| s.quantity).sum::<u16>(), 1, "{stone}");
        }
        let again = talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).unwrap();
        assert_eq!(again, [field.labels["OwnScene_Text_MegaStoneGiven"]], "once");
        // Each stone is its own flag: one already given, the other is still given and the first is not given twice.
        let mut half = game(&core, Rules::modern(), &[], 0, 1);
        half.pokedex.set_caught(mewtwo, 0).unwrap();
        half.events.flag_set(flags[0]);
        talk(&field, &core, &actor_data, &mut world, &mut half, &p.map, &p.script).unwrap();
        assert!(!has(&core, &half, x) && has(&core, &half, y) && flags.iter().all(|f| half.events.flag_get(*f)));
    }
    /// The stones are the 15-stone table's own, in the order the two Mega forms need, and the person stands where nothing else is.
    #[test]
    fn the_mewtwo_stones_are_the_games_two_and_their_giver_has_a_cell() {
        let core = CoreData::source();
        for (name, number) in [("ITEM_MEWTWONITE_X", 414), ("ITEM_MEWTWONITE_Y", 415)] {
            assert_eq!((term(name).unwrap().0, u32::from(core.ids[name])), (number, number), "{name}");
            assert_eq!(crate::mega::form_for("mewtwo", name).map(|f| f.stone.as_str()), Some(name));
        }
        let conditions = conditions(person("MEWTWO_STONES")).unwrap();
        assert!(conditions.contains(&Cond::MegaEvolution { on: true }) && conditions.contains(&Cond::Caught { national: 150, on: true }), "{conditions:?}");
        let w = world();
        let map = w.map("cerulean_cave_b1f");
        let at = person("MEWTWO_STONES").at;
        assert!(map.terrain_walkable(at) && map.terrain_walkable(at.offset(Cell(0, 1))), "a walkable cell and a walkable front cell");
        assert!(map.warps.iter().any(|x| x.map == "cerulean_cave_1f"), "the B1F is reached from the 1F");
        assert!(w.map("cerulean").warps.iter().any(|x| x.map == "cerulean_cave_1f"), "Cerulean City's cave door leads in");
    }
    // ---- 0.19.0 stretch 7: the second fossil, the Lab's second revive, BILL's trip ----

    /// Runs the script at `label` as a player would, with the first `yes` questions answered YES and the rest NO (the specials answer
    /// 0). The texts shown by address, and the specials asked, in order.
    fn play(field: &Scripts, core: &CoreData, state: &mut State, label: &str, yes: usize) -> (Vec<u32>, Vec<String>) {
        let mut vm = Vm::start(field, label).unwrap();
        let (mut shown, mut specials, mut questions) = (Vec::new(), Vec::new(), 0);
        for _ in 0..4096 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return (shown, specials),
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Choice(crate::field::Request::YesNo { .. })) => {
                    state.events.var_set(0x800d, u16::from(questions < yes)).unwrap();
                    questions += 1;
                }
                Step::Host(Host::Special { name, destination }) => {
                    state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                    specials.push(name);
                }
                _ => {}
            }
        }
        panic!("{label} did not end");
    }

    /// PX-4: the man in Mt. Moon, who took the fossil the player left, gives it after the League and only then, once. He gives the one
    /// the player did not take (HELIX FOSSIL to a player of the DOME FOSSIL and the other way round).
    #[test]
    fn the_man_in_mt_moon_gives_the_fossil_he_took_after_the_league_once() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let (clear, got_helix, got_dome) = (term("FLAG_SYS_GAME_CLEAR").unwrap().0 as u16, term("FLAG_GOT_HELIX_FOSSIL").unwrap().0 as u16, term("FLAG_GOT_DOME_FOSSIL").unwrap().0 as u16);
        let (once, picked) = (term("FLAG_GAME_MIGUEL_SECOND_FOSSIL").unwrap().0 as u16, "MtMoon_B2F_EventScript_MiguelFossilPicked");
        for (took, gives) in [(got_helix, "ITEM_DOME_FOSSIL"), (got_dome, "ITEM_HELIX_FOSSIL")] {
            let mut state = game(&core, Rules::modern(), &[], 0, 1);
            state.events.flag_set(took);
            let (shown, _) = play(&field, &core, &mut state, picked, 0);
            assert_eq!(shown, [field.labels["MtMoon_B2F_Text_LabOnCinnabarRegeneratesFossils"]], "before the League he only talks");
            assert!(!has(&core, &state, gives) && !state.events.flag_get(once));
            state.events.flag_set(clear);
            let (shown, _) = play(&field, &core, &mut state, picked, 0);
            assert!(shown.contains(&field.labels["OwnScene_Text_MiguelSecondFossil"]), "{shown:?}");
            assert!(has(&core, &state, gives) && state.events.flag_get(once), "{gives}");
            let (shown, _) = play(&field, &core, &mut state, picked, 0);
            assert_eq!(shown, [field.labels["MtMoon_B2F_Text_LabOnCinnabarRegeneratesFossils"]], "once");
            assert_eq!(state.bag.pockets.iter().flatten().filter(|s| s.item == core.ids[gives]).map(|s| s.quantity).sum::<u16>(), 1);
        }
    }

    /// PX-4: the Cinnabar Lab revives the second fossil of the pair too: a player who revived the first and holds the other is offered it
    /// (FireRed's own show and revive scripts), it takes its time, and the Pokemon comes back (KABUTO from the DOME FOSSIL). A player
    /// with both revived and nothing in the bag hears FireRed's own goodbye.
    #[test]
    fn the_lab_revives_the_second_fossil_of_the_pair() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let scientist = "CinnabarIsland_PokemonLab_ExperimentRoom_EventScript_FossilScientist";
        let (state_var, which_var) = (term("VAR_MAP_SCENE_CINNABAR_ISLAND_POKEMON_LAB_EXPERIMENT_ROOM_REVIVE_STATE").unwrap().0 as u16, 0x4069);
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        // The HELIX FOSSIL was revived already (the player took it at Mt. Moon); the DOME FOSSIL came from the man after the League.
        state.events.flag_set(term("FLAG_GOT_HELIX_FOSSIL").unwrap().0 as u16);
        state.events.flag_set(0x2ED);
        let dome = core.ids["ITEM_DOME_FOSSIL"];
        assert!(state.bag.add(&core, &mut state.events, dome, 1));
        let (shown, _) = play(&field, &core, &mut state, scientist, 1);
        assert!(shown.contains(&field.labels["CinnabarIsland_PokemonLab_ExperimentRoom_Text_ThatFossilIsOfMonMakeItLiveAgain"]), "{shown:?}");
        assert!(!state.bag.has(&core, dome, 1), "handed over");
        assert_eq!((state.events.var_get(state_var).unwrap(), state.events.var_get(which_var).unwrap()), (1, 2), "reviving; the DOME FOSSIL is the second kind");
        // Still reviving: the scientist says it takes time. Then (the Entrance's walk turns 1 into 2) the Pokemon is given.
        let (shown, _) = play(&field, &core, &mut state, scientist, 0);
        assert_eq!(shown, [field.labels["CinnabarIsland_PokemonLab_ExperimentRoom_Text_TakesTimeGoForWalk"]]);
        state.events.var_set(state_var, 2).unwrap();
        let before = state.party.len();
        let (shown, _) = play(&field, &core, &mut state, scientist, 0);
        assert!(shown.contains(&field.labels["CinnabarIsland_PokemonLab_ExperimentRoom_Text_FossilMonBackToLife"]), "{shown:?}");
        assert_eq!(state.party.len(), before + 1);
        assert_eq!(state.party.last().unwrap().species, core.ids["SPECIES_KABUTO"]);
        assert!(state.events.flag_get(0x2EC), "FLAG_REVIVED_DOME");
        // Both revived and the bag empty of fossils: FireRed's own goodbye.
        state.events.flag_set(0x2EE); // FLAG_REVIVED_AMBER
        let (shown, _) = play(&field, &core, &mut state, scientist, 0);
        assert_eq!(shown, [field.labels["CinnabarIsland_PokemonLab_ExperimentRoom_Text_YouComeAgain"]]);
    }

    /// BILL's trip after the seventh badge: his YES outside is FireRed's own script to the Seagallop (his words, the boat's
    /// arrival, then `special DoSeagallopFerryScene` from CINNABAR to ONE ISLAND), and the NO is FireRed's own too.
    #[test]
    fn bills_yes_on_cinnabar_sails_the_seagallop_to_one_island() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        let (shown, specials) = play(&field, &core, &mut state, "CinnabarIsland_EventScript_AgreeSailToOneIsland", 0);
        assert_eq!(shown.first(), Some(&field.labels["CinnabarIsland_Text_AllRightLetsGo"]));
        assert!(shown.contains(&field.labels["CinnabarIsland_Text_MyPalsBoatArrived"]), "{shown:?}");
        assert_eq!(specials.last().map(String::as_str), Some("DoSeagallopFerryScene"), "{specials:?}");
        assert_eq!((state.events.var_get(0x8004).unwrap(), state.events.var_get(0x8006).unwrap()), (8, 1), "from CINNABAR to ONE ISLAND");
        let (shown, specials) = play(&field, &core, &mut state, "CinnabarIsland_EventScript_DeclineSailToOneIsland", 0);
        assert_eq!(shown, [field.labels["CinnabarIsland_Text_IllBeWaitingInPokeCenter"]]);
        assert!(!specials.iter().any(|s| s == "DoSeagallopFerryScene"));
    }

    /// Runs a sailor's script from the real data until the ferry sails (or the script ends): the player answers each list with the next of
    /// `answers` (the row it is asked for), the specials of the ferry answer as the field answers them (seagallop.rs; the player stands
    /// at `at` of `map`). Returns the texts shown, the rows of the menus the player was shown, and the sailing (VAR_0x8004 and VAR_0x8006)
    /// if the boat set out.
    fn sail(field: &Scripts, core: &CoreData, state: &mut State, label: &str, answers: &[u16], map: &str, x: i32) -> (Vec<u32>, Vec<Vec<String>>, Option<(u16, u16)>) {
        use crate::seagallop as sea;
        let mut vm = Vm::start(field, label).unwrap();
        let (mut shown, mut menus, mut next) = (Vec::new(), Vec::new(), 0);
        let answer = |next: &mut usize| {
            let a = answers[*next];
            *next += 1;
            a
        };
        for _ in 0..4096 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return (shown, menus, None),
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Choice(crate::field::Request::Multichoice { id, .. })) => {
                    menus.push(core.choice_lists.set(id).unwrap().rows.iter().map(|r| r.left.clone()).collect());
                    let a = answer(&mut next);
                    state.events.var_set(0x800d, a).unwrap();
                }
                Step::Host(Host::Special { name, destination }) => {
                    let var = |state: &State, n: u16| state.events.var_get(n).unwrap();
                    let result = match name.as_str() {
                        "DrawSeagallopDestinationMenu" => {
                            menus.push(sea::destination_rows(var(state, 0x8004), var(state, 0x8005)).0);
                            let a = answer(&mut next);
                            state.events.var_set(0x800d, a).unwrap();
                            continue;
                        }
                        "GetSelectedSeagallopDestination" => sea::selected_destination(var(state, 0x8004), var(state, 0x8005), var(state, 0x800d)),
                        "GetSeagallopNumber" => sea::number(var(state, 0x8004), var(state, 0x8006)),
                        "IsPlayerLeftOfVermilionSailor" => u16::from(sea::left_of_vermilion_sailor(map, x)),
                        "DoSeagallopFerryScene" => return (shown, menus, Some((var(state, 0x8004), var(state, 0x8006)))),
                        _ => 0,
                    };
                    state.events.var_set(destination.unwrap_or(0x800d), result).unwrap();
                }
                _ => {}
            }
        }
        panic!("{label} did not end");
    }

    /// ONE ISLAND's harbour before the RAINBOW PASS: the sailor asks FireRed's own list (the TRI-PASS's), each row sails where it says with the
    /// boat's own number, and the last row (and B) cancels.
    #[test]
    fn the_sailor_of_one_island_offers_the_tri_pass_places_and_sails() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        let one_island_scene = term("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F").unwrap().0 as u16;
        state.events.var_set(one_island_scene, 1).unwrap();
        let sailor = "OneIsland_Harbor_EventScript_Sailor";
        let (shown, menus, sailing) = sail(&field, &core, &mut state, sailor, &[0], "one_island_harbor", 8);
        assert_eq!(menus, [["TWO ISLAND", "THREE ISLAND", "EXIT"].map(String::from).to_vec()]);
        assert_eq!(sailing, Some((1, 2)), "ONE ISLAND to TWO ISLAND");
        assert!(shown.contains(&field.labels["Text_AllAboardSeagallopNum"]), "{shown:?}");
        let (_, _, sailing) = sail(&field, &core, &mut state, sailor, &[1], "one_island_harbor", 8);
        assert_eq!(sailing, Some((1, 3)));
        for cancel in [2, 127] {
            let (_, _, sailing) = sail(&field, &core, &mut state, sailor, &[cancel], "one_island_harbor", 8);
            assert_eq!(sailing, None, "{cancel}");
        }
    }

    /// The RAINBOW PASS (the Center's scene at 5): the sailor of any harbour shows the paged list of FireRed's DrawSeagallopDestinationMenu,
    /// OTHER turns the page, and a choice sails there; from VERMILION the player asked left of the pier walks back up on EXIT.
    #[test]
    fn the_rainbow_pass_lists_every_place_and_vermilions_sailor_walks_the_player_back() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        state.events.var_set(term("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F").unwrap().0 as u16, 5).unwrap();
        let sailor = "TwoIsland_Harbor_EventScript_Sailor";
        // The first page from TWO ISLAND, OTHER, the second page, OTHER back, the first page again, and THREE ISLAND (row 2 of VERMILION, ONE, THREE, FOUR).
        let (shown, menus, sailing) = sail(&field, &core, &mut state, sailor, &[4, 3, 2], "two_island_harbor", 8);
        let first = ["VERMILION", "ONE ISLAND", "THREE ISLAND", "FOUR ISLAND", "OTHER", "EXIT"].map(String::from).to_vec();
        let second = ["FIVE ISLAND", "SIX ISLAND", "SEVEN ISLAND", "OTHER", "EXIT"].map(String::from).to_vec();
        assert_eq!(menus, [first.clone(), second, first]);
        assert_eq!(sailing, Some((2, 3)), "TWO ISLAND to THREE ISLAND");
        assert!(shown.contains(&field.labels["Text_AllAboardSeagallopNum"]));
        // VERMILION is the first row of the first page.
        let (_, _, sailing) = sail(&field, &core, &mut state, sailor, &[0], "two_island_harbor", 8);
        assert_eq!(sailing, Some((2, 0)), "VERMILION");
        // VERMILION's sailor: the boat is 7; EXIT with the player left of the pier makes him walk up, from the pier he just stays.
        state.events.var_set(term("VAR_MAP_SCENE_VERMILION_CITY").unwrap().0 as u16, 3).unwrap();
        let ferry = "VermilionCity_EventScript_FerrySailor";
        let (shown, menus, sailing) = sail(&field, &core, &mut state, ferry, &[0], "vermilion", 23);
        assert_eq!(menus.len(), 1);
        assert_eq!(menus[0][..4], ["ONE ISLAND", "TWO ISLAND", "THREE ISLAND", "FOUR ISLAND"]);
        assert_eq!(sailing, Some((0, 1)));
        assert!(shown.contains(&field.labels["VermilionCity_Text_Seagallop7Departing"]), "{shown:?}");
        let (_, _, sailing) = sail(&field, &core, &mut state, ferry, &[5], "vermilion", 23);
        assert_eq!(sailing, None, "EXIT");
    }

    /// One harbour's arrival, from FireRed's sSeag table (seagallop.c): a warp to the harbour's map (its group and number) at (8, 5).
    fn lands_at(place: u16, map: [u8; 2], at: (u16, u16)) {
        let field = Scripts::source();
        let core = CoreData::source();
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        let label = crate::seagallop::arrival_script(place).expect("the place has its arrival");
        let mut vm = Vm::start(&field, label).unwrap();
        match vm.run(&field, &core, &mut state, 64).unwrap() {
            Step::Host(Host::Warp { map: m, x, y, .. }) => assert_eq!((m, (x, y)), (map, at), "{label}"),
            other => panic!("{label}: {other:?}"),
        }
    }

    /// FOUR ISLAND's harbour (SEAGALLOP_FOUR_ISLAND: MAP_FOUR_ISLAND_HARBOR, 8, 5), 0.23.0.
    #[test]
    fn the_seagallop_lands_at_four_island_harbor() {
        lands_at(crate::seagallop::FOUR_ISLAND, [35, 5], (8, 5));
    }
    /// FIVE ISLAND's harbour (MAP_FIVE_ISLAND_HARBOR, 8, 5).
    #[test]
    fn the_seagallop_lands_at_five_island_harbor() {
        lands_at(crate::seagallop::FIVE_ISLAND, [36, 2], (8, 5));
    }
    /// SIX ISLAND's harbour (MAP_SIX_ISLAND_HARBOR, 8, 5).
    #[test]
    fn the_seagallop_lands_at_six_island_harbor() {
        lands_at(crate::seagallop::SIX_ISLAND, [37, 2], (8, 5));
    }
    /// SEVEN ISLAND's harbour (MAP_SEVEN_ISLAND_HARBOR, 8, 5).
    #[test]
    fn the_seagallop_lands_at_seven_island_harbor() {
        lands_at(crate::seagallop::SEVEN_ISLAND, [31, 6], (8, 5));
    }

    /// The two tickets' places stay shut until FireRed's own checks pass (VermilionCity_EventScript_CheckHasMysticTicket and its Aurora twin): the
    /// ship's flag and the ticket in the bag, both. Without both the RAINBOW PASS's list is the only one the sailor shows; with both the sailor
    /// asks SEVII ISLANDS or the ticket's place, and that place sails with its own boat's number.
    #[test]
    fn the_tickets_open_navel_rock_and_birth_island_behind_the_ships_flags() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let ferry = "VermilionCity_EventScript_FerrySailor";
        // FLAG_ENABLE_SHIP_NAVEL_ROCK and FLAG_ENABLE_SHIP_BIRTH_ISLAND (flags.h: SYS_FLAGS + 0x4A and 0x4B).
        const SYS_FLAGS: u16 = 0x800;
        let ready = |flag: Option<u16>, item: Option<&str>| {
            let mut state = game(&core, Rules::modern(), &[], 0, 1);
            for (name, value) in [("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F", 5), ("VAR_MAP_SCENE_VERMILION_CITY", 3)] {
                state.events.var_set(term(name).unwrap().0 as u16, value).unwrap();
            }
            if let Some(flag) = flag {
                state.events.flag_set(flag);
            }
            if let Some(item) = item {
                let State { bag, events, .. } = &mut state;
                assert!(bag.add(&core, events, core.ids[item], 1), "{item}");
            }
            state
        };
        // Each ticket's boat has its own departing line (EventScript_SailToNavelRock, _SailToBirthIsland: the 10 and the 12), not the ferries' "All aboard".
        for (flag, item, place, row, departing) in [
            (SYS_FLAGS + 0x4A, "ITEM_MYSTIC_TICKET", crate::seagallop::NAVEL_ROCK, "NAVEL ROCK", "VermilionCity_Text_Seagallop10Departing"),
            (SYS_FLAGS + 0x4B, "ITEM_AURORA_TICKET", crate::seagallop::BIRTH_ISLAND, "BIRTH ISLAND", "VermilionCity_Text_Seagallop12Departing"),
        ] {
            // The ticket without the ship's flag, the flag without the ticket, and the other ticket's pair: the paged list, no ticket's list.
            for mut state in [ready(None, Some(item)), ready(Some(flag), None)] {
                let (_, menus, _) = sail(&field, &core, &mut state, ferry, &[5], "vermilion", 23);
                assert!(menus.iter().all(|m| !m.iter().any(|r| r == row)) && menus[0][0] == "ONE ISLAND", "{flag:#x}: {menus:?}");
            }
            let mut state = ready(Some(flag), Some(item));
            let (shown, menus, sailing) = sail(&field, &core, &mut state, ferry, &[1], "vermilion", 23);
            assert_eq!(menus, [["SEVII ISLANDS", row, "EXIT"].map(String::from).to_vec()], "{flag:#x}");
            assert_eq!(sailing, Some((crate::seagallop::VERMILION_CITY, place)), "{row}");
            assert!(shown.contains(&field.labels[departing]), "{shown:?}");
        }
    }
    /// BUG-96db4d66: the tickets as the game gives them (the Hall of Fame's, Celio's) open the two islands at Vermilion's sailor: each comes with its
    /// ship's flag, as FireRed's own gift sets them (post_battle_event_funcs.c 55-63). Before, the tickets came alone and the sailor never listed
    /// NAVEL ROCK or BIRTH ISLAND.
    #[test]
    fn the_tickets_the_hall_of_fame_gives_open_the_two_islands_at_the_sailor() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let ferry = "VermilionCity_EventScript_FerrySailor";
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        for (name, value) in [("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F", 5), ("VAR_MAP_SCENE_VERMILION_CITY", 3)] {
            state.events.var_set(term(name).unwrap().0 as u16, value).unwrap();
        }
        assert_eq!(state.give_event_tickets(&core), 2);
        for flag in [0x84A, 0x84B, 0x2A7, 0x2A8] {
            assert!(state.events.flag_get(flag), "flag {flag:#x} comes with the tickets");
        }
        let (_, menus, _) = sail(&field, &core, &mut state, ferry, &[5], "vermilion", 23);
        let rows: Vec<&String> = menus.iter().flatten().collect();
        assert!(rows.iter().any(|r| *r == "NAVEL ROCK") && rows.iter().any(|r| *r == "BIRTH ISLAND"), "the sailor lists both islands: {menus:?}");
    }

    /// BUG-bad20c8a: a save made from v0.17.0 to v0.20.6 holds the tickets the Hall of Fame gave WITHOUT their flags (`give_event_tickets` set none, and
    /// since 1.0.0 sets them only when it adds the ticket). On load a held ticket gets its ship's flag and received flag, so the sailor lists the islands;
    /// a ticket not held gets none; a second repair changes nothing.
    #[test]
    fn a_ticket_held_without_its_flags_gets_them_at_load_and_a_ticket_not_held_gets_none() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let ferry = "VermilionCity_EventScript_FerrySailor";
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        for (name, value) in [("VAR_MAP_SCENE_ONE_ISLAND_POKEMON_CENTER_1F", 5), ("VAR_MAP_SCENE_VERMILION_CITY", 3)] {
            state.events.var_set(term(name).unwrap().0 as u16, value).unwrap();
        }
        state.repair_event_ticket_flags(&core);
        assert!([0x84A, 0x84B, 0x2A7, 0x2A8].iter().all(|f| !state.events.flag_get(*f)), "no ticket held: no flag");
        // The old release's gift: the tickets in the Bag, no flag (a scratch copy of the events takes the add's own marks).
        let mut scratch = state.events.clone();
        for name in ["ITEM_MYSTIC_TICKET", "ITEM_AURORA_TICKET"] {
            assert!(state.bag.add(&core, &mut scratch, core.ids[name], 1));
        }
        assert!([0x84A, 0x84B, 0x2A7, 0x2A8].iter().all(|f| !state.events.flag_get(*f)), "the old save has the tickets and no flag");
        for rules in [Rules::modern(), Rules::firered()] {
            let mut s = state.clone();
            s.rules = Some(rules);
            let (_, menus, _) = sail(&field, &core, &mut s, ferry, &[5], "vermilion", 23);
            assert!(!menus.iter().flatten().any(|r| *r == "NAVEL ROCK"), "{rules:?}: before the repair the sailor lists no island: {menus:?}");
        }
        state.repair_event_ticket_flags(&core);
        for flag in [0x84A, 0x84B, 0x2A7, 0x2A8] {
            assert!(state.events.flag_get(flag), "flag {flag:#x}");
        }
        for rules in [Rules::modern(), Rules::firered()] {
            let mut s = state.clone();
            s.rules = Some(rules);
            let (_, menus, _) = sail(&field, &core, &mut s, ferry, &[5], "vermilion", 23);
            let rows: Vec<&String> = menus.iter().flatten().collect();
            assert!(rows.iter().any(|r| *r == "NAVEL ROCK") && rows.iter().any(|r| *r == "BIRTH ISLAND"), "{rules:?}: the sailor lists both islands: {menus:?}");
        }
        let once = serde_json::to_string(&state.events).unwrap();
        state.repair_event_ticket_flags(&core);
        assert_eq!(serde_json::to_string(&state.events).unwrap(), once, "a second repair changes nothing");
        // A 1.0.0 save that was given the tickets with their flags is unchanged by the repair.
        let mut given = game(&core, Rules::firered(), &[], 0, 1);
        assert_eq!(given.give_event_tickets(&core), 2);
        let was = serde_json::to_string(&given.events).unwrap();
        given.repair_event_ticket_flags(&core);
        assert_eq!(serde_json::to_string(&given.events).unwrap(), was, "a save that has the tickets and their flags is not changed");
        // Only the ticket held: a save with the MYSTICTICKET alone gets its pair of flags, not the other's.
        let mut one = game(&core, Rules::modern(), &[], 0, 1);
        let mut scratch = one.events.clone();
        assert!(one.bag.add(&core, &mut scratch, core.ids["ITEM_MYSTIC_TICKET"], 1));
        one.repair_event_ticket_flags(&core);
        assert!(one.events.flag_get(0x84A) && one.events.flag_get(0x2A8) && !one.events.flag_get(0x84B) && !one.events.flag_get(0x2A7));
    }

    /// NAVEL ROCK's harbour (MAP_NAVEL_ROCK_HARBOR, 8, 5) and BIRTH ISLAND's (MAP_BIRTH_ISLAND_HARBOR, 8, 5), 0.24.0.
    #[test]
    fn the_seagallop_lands_at_navel_rock_and_birth_island() {
        lands_at(crate::seagallop::NAVEL_ROCK, [2, 59], (8, 5));
        lands_at(crate::seagallop::BIRTH_ISLAND, [2, 58], (8, 5));
    }

    /// The ferry lands where it sailed: each arrival is a warp to the harbour of the place (the SEAGALLOP's own table).
    #[test]
    fn the_seagallop_lands_at_the_harbour_it_sailed_to() {
        let field = Scripts::source();
        let core = CoreData::source();
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        for (place, map, at) in [(0, [3, 5], (23, 32)), (1, [32, 4], (8, 5)), (2, [33, 4], (8, 5)), (3, [38, 0], (8, 5)), (8, [3, 8], (21, 7))] {
            let label = crate::seagallop::arrival_script(place).unwrap();
            let mut vm = Vm::start(&field, label).unwrap();
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::Host(Host::Warp { map: m, x, y, .. }) => assert_eq!((m, (x, y)), (map, at), "{label}"),
                other => panic!("{label}: {other:?}"),
            }
        }
    }

    /// 0.21.0: the two scripts a special calls into after its pages are read: the Hall of Fame's warp to the Plateau's door (SetWarpsToRollCredits:
    /// group 3, number 9, cell 11, 6) and the credits' end at Pallet Town (group 3, number 0, cell 6, 8: HEAL_LOCATION_PALLET_TOWN); each is the
    /// `warp` command, a 0xFF warp number and the cell, then `return`, and a special's call into them comes back to the script's next command.
    #[test]
    fn the_hall_of_fame_and_the_credits_warp_on_to_the_plateau_and_to_pallet() {
        let scripts = Scripts::source();
        let warp = scripts.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some("warp")).expect("FireRed has warp") as u8;
        let ret = scripts.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some("return")).expect("FireRed has return") as u8;
        for (label, group, num, x, y) in [("OwnScene_HallOfFame_Warp", 3u8, 9u8, 11u16, 6u16), ("OwnScene_Credits_End", 3, 0, 6, 8)] {
            let at = scripts.label(label).unwrap() as usize;
            let b = &scripts.bytes[at..at + 9];
            assert_eq!(b[0], warp, "{label}");
            assert_eq!((b[1], b[2], b[3]), (group, num, 0xFF), "{label}");
            assert_eq!((u16::from_le_bytes([b[4], b[5]]), u16::from_le_bytes([b[6], b[7]])), (x, y), "{label}");
            assert_eq!(b[8], ret, "{label}: it returns");
        }
    }
    // ---- 0.23.0 SV-12 to SV-14: Celio's gifts, the fossils and the tickets (Modern only) ----

    /// Runs `label` from its start as the field does: the YES/NO questions are answered by `answers` in order (a missing one is NO), the
    /// Pokedex count special is the field's own. The run stops quietly at a command of the original's later lines the runner lacks.
    fn run_script(field: &Scripts, core: &CoreData, state: &mut State, label: &str, answers: &[bool]) -> Vec<u32> {
        let (mut vm, mut shown, mut asked) = (Vm::start(field, label).unwrap(), Vec::new(), 0);
        for _ in 0..2048 {
            match vm.run(field, core, state, 64) {
                Err(_) | Ok(Step::End) => break,
                Ok(Step::Host(Host::Message(a))) => shown.push(a),
                Ok(Step::Host(Host::Choice(crate::field::Request::YesNo { .. }))) => {
                    state.events.var_set(0x800d, u16::from(answers.get(asked).copied().unwrap_or(false))).unwrap();
                    asked += 1;
                }
                Ok(Step::Host(Host::Special { name, destination })) => {
                    if name == "GetPokedexCount" {
                        let (seen, caught) = (state.pokedex.count(false, false), state.pokedex.count(true, false));
                        state.events.var_set(0x8005, seen).unwrap();
                        state.events.var_set(0x8006, caught).unwrap();
                    }
                    if let Some(d) = destination {
                        state.events.var_set(d, 0).unwrap();
                    }
                }
                Ok(_) => {}
            }
        }
        shown
    }
    fn own_kinds(state: &mut State, n: u16) {
        for k in 1..=n {
            state.pokedex.set_caught(k, 1).unwrap();
        }
    }
    const CELIO_LINK: &str = "OneIsland_PokemonCenter_1F_EventScript_GiveCelioSapphire";
    const CELIO_TALK: &str = "OneIsland_PokemonCenter_1F_EventScript_CelioGiveBillFact";
    const LAB_SCIENTIST: &str = "CinnabarIsland_PokemonLab_ExperimentRoom_EventScript_FossilScientist";
    const LAB_WHICH: u16 = 0x4069;
    const LAB_STATE: u16 = 0x406A;

    /// SV-12, SV-14 (Modern): at the link Celio offers one of TREECKO, TORCHIC and MUDKIP at level 5 and hands the MYSTIC and AURORA
    /// TICKETs once; the next of the three comes when 20 more kinds are owned than at the last gift, on his later talk, the third
    /// the same, and then no more. The own variables count the gifts and the kinds at the last one.
    #[test]
    fn celio_gives_one_at_the_link_and_the_next_each_twenty_kinds_later_under_modern() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        own_kinds(&mut state, 30);
        let flag = |n: &str| term(n).unwrap().0 as u16;
        let shown = run_script(&field, &core, &mut state, CELIO_LINK, &[true, false]);
        assert!(shown.contains(&field.labels["OwnScene_Text_CelioFirstStarter"]) && shown.contains(&field.labels["OwnScene_Text_CelioTickets"]), "{shown:?}");
        assert_eq!((state.party.len(), state.party[1].species, state.party[1].level), (2, core.ids["SPECIES_TREECKO"], 5));
        assert_eq!((state.events.var_get(0x40C5).unwrap(), state.events.var_get(0x40C4).unwrap()), (1, 30), "one gift, the kinds at that gift");
        assert!(state.events.flag_get(flag("FLAG_GAME_CELIO_TREECKO")));
        assert!(has(&core, &state, "ITEM_MYSTIC_TICKET") && has(&core, &state, "ITEM_AURORA_TICKET") && state.events.flag_get(flag("FLAG_GAME_EVENT_TICKETS")));
        // BUG-96db4d66: and the ships' flags that let Vermilion's sailor offer the islands
        assert!([0x84A, 0x84B, 0x2A7, 0x2A8].iter().all(|f| state.events.flag_get(*f)), "FLAG_ENABLE_SHIP_NAVEL_ROCK, _BIRTH_ISLAND, FLAG_RECEIVED_MYSTIC_TICKET and _AURORA_TICKET");
        // His later talk with 49 kinds: nothing; with 50 (20 more): the next, TORCHIC (TREECKO's flag is set), at level 5.
        own_kinds(&mut state, 49);
        run_script(&field, &core, &mut state, CELIO_TALK, &[true, false]);
        assert_eq!((state.party.len(), state.events.var_get(0x40C5).unwrap()), (2, 1), "19 more kinds is not 20");
        own_kinds(&mut state, 50);
        let shown = run_script(&field, &core, &mut state, CELIO_TALK, &[true, false]);
        assert!(shown.contains(&field.labels["OwnScene_Text_CelioMoreKinds"]), "{shown:?}");
        assert_eq!((state.party.len(), state.party[2].species, state.party[2].level), (3, core.ids["SPECIES_TORCHIC"], 5));
        assert_eq!((state.events.var_get(0x40C5).unwrap(), state.events.var_get(0x40C4).unwrap()), (2, 50));
        // The third, MUDKIP, at 70; nothing at 100 after it; the tickets were given once.
        own_kinds(&mut state, 70);
        run_script(&field, &core, &mut state, CELIO_TALK, &[true, false]);
        assert_eq!((state.party.len(), state.party[3].species, state.events.var_get(0x40C5).unwrap()), (4, core.ids["SPECIES_MUDKIP"], 3));
        own_kinds(&mut state, 100);
        run_script(&field, &core, &mut state, CELIO_TALK, &[true, false]);
        assert_eq!((state.party.len(), state.events.var_get(0x40C5).unwrap()), (4, 3), "three gifts and no more");
        assert_eq!(state.bag.pockets[1].iter().filter(|s| s.item == core.ids["ITEM_MYSTIC_TICKET"]).map(|s| s.quantity).sum::<u16>(), 1, "the tickets once");
    }

    /// PX-3: at the link Celio also hands over one PRISM SCALE (Modern), once, with the starter and the tickets; none under FireRed original.
    #[test]
    fn celio_hands_over_the_prism_scale_once_under_modern_and_never_under_firered_original() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let flag = |n: &str| term(n).unwrap().0 as u16;
        let scales = |state: &State| state.bag.pockets[0].iter().filter(|s| s.item == core.ids["ITEM_PRISM_SCALE"]).map(|s| s.quantity).sum::<u16>();
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        own_kinds(&mut state, 30);
        let shown = run_script(&field, &core, &mut state, CELIO_LINK, &[true, false]);
        assert!(shown.contains(&field.labels["OwnScene_Text_CelioPrismScale"]), "{shown:?}");
        assert!(scales(&state) == 1 && state.events.flag_get(flag("FLAG_GAME_PRISM_SCALE")));
        run_script(&field, &core, &mut state, CELIO_TALK, &[true, false]);
        assert_eq!(scales(&state), 1, "once");
        let mut original = game(&core, Rules::firered(), &[], 0, 1);
        own_kinds(&mut original, 30);
        run_script(&field, &core, &mut original, CELIO_LINK, &[true, false]);
        assert_eq!(scales(&original), 0, "FireRed original has no scale");
    }

    /// PX-4: the Game Corner's Pokemon prize clerk. Under Modern his list holds both versions' prizes (PINSIR, LeafGreen's, between DRATINI and
    /// SCYTHER) and PINSIR is bought for 2,500 coins at level 18 through FireRed's own confirm and give scripts; under FireRed original he asks
    /// FireRed's list (set 14) as ever.
    #[test]
    fn the_prize_clerk_offers_pinsir_beside_scyther_under_modern_and_firereds_list_under_firered_original() {
        let (field, core) = (Scripts::source(), CoreData::source());
        const CLERK: &str = "CeladonCity_GameCorner_PrizeRoom_EventScript_PrizeClerkMons";
        let buy = |rules: Rules, row: u16| {
            let mut state = game(&core, rules, &[], 0, 0);
            state.events.flag_set(0x243);
            state.coins = 3000;
            let (mut vm, mut sets, mut asked) = (Vm::start(&field, CLERK).unwrap(), Vec::new(), 0);
            for _ in 0..4096 {
                match vm.run(&field, &core, &mut state, 64) {
                    Err(e) => panic!("the clerk's script stopped: {e}"),
                    Ok(Step::End) => break,
                    Ok(Step::Host(Host::Choice(crate::field::Request::Multichoice { id, .. }))) => {
                        sets.push(id);
                        state.events.var_set(0x800d, row).unwrap();
                    }
                    // The first question is "You want this prize?" (YES); the nickname after it is answered NO.
                    Ok(Step::Host(Host::Choice(crate::field::Request::YesNo { .. }))) => {
                        state.events.var_set(0x800d, u16::from(asked == 0)).unwrap();
                        asked += 1;
                    }
                    Ok(_) => {}
                }
            }
            (state, sets)
        };
        // Modern: row 3 is PINSIR for 2,500 coins.
        let (state, sets) = buy(Rules::modern(), 3);
        assert_eq!(sets, vec![crate::added_items::PRIZES_BOTH_SET]);
        assert_eq!((state.coins, state.party.len()), (500, 1));
        assert_eq!((state.party[0].species, state.party[0].level), (core.ids["SPECIES_PINSIR"], 18));
        // Row 4 is SCYTHER, which stays 5,500 coins and level 25 (3,000 coins are not enough: nothing is given).
        let (state, _) = buy(Rules::modern(), 4);
        assert_eq!((state.coins, state.party.len()), (3000, 0));
        // FireRed original: FireRed's own list (14); its row 3 is SCYTHER, 5,500 coins: not enough either, and no PINSIR anywhere.
        let (state, sets) = buy(Rules::firered(), 3);
        assert_eq!(sets, vec![14]);
        assert_eq!(state.party.len(), 0);
        let (state, _) = buy(Rules::firered(), 2);
        assert_eq!((state.coins, state.party[0].species), (200, core.ids["SPECIES_DRATINI"]));
    }

    /// A refused offer gives nothing and counts nothing: the offer comes again on his next talk.
    #[test]
    fn celio_asks_again_after_a_no() {
        let (field, core) = (Scripts::source(), CoreData::source());
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        own_kinds(&mut state, 10);
        run_script(&field, &core, &mut state, CELIO_LINK, &[]);
        assert_eq!((state.party.len(), state.events.var_get(0x40C5).unwrap()), (1, 0), "three NOs, nothing given");
        run_script(&field, &core, &mut state, CELIO_TALK, &[false, true, false]);
        assert_eq!((state.party.len(), state.party[1].species, state.events.var_get(0x40C5).unwrap()), (2, core.ids["SPECIES_TORCHIC"], 1));
    }

    /// SV-13, SV-14: the two fossils lie in Ruin Valley only under Modern after the link, each taken once with its own flag; the lab
    /// takes a ROOT or CLAW FOSSIL on FireRed's pattern and gives LILEEP or ANORITH at level 5 when it is revived.
    #[test]
    fn the_fossils_of_ruin_valley_are_revived_at_the_lab_under_modern() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let link = term("FLAG_SYS_CAN_LINK_WITH_RS").unwrap().0 as u16;
        for (id, item, flag, which, species) in [("RUIN_VALLEY_ROOT_FOSSIL", "ITEM_ROOT_FOSSIL", "FLAG_GAME_FOSSIL_ROOT", 4, "SPECIES_LILEEP"), ("RUIN_VALLEY_CLAW_FOSSIL", "ITEM_CLAW_FOSSIL", "FLAG_GAME_FOSSIL_CLAW", 5, "SPECIES_ANORITH")] {
            let p = person(id);
            let mut state = game(&core, Rules::modern(), &[], 0, 1);
            assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "{id}: not there before the link");
            state.events.flag_set(link);
            talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).unwrap_or_else(|| panic!("{id}: there after the link"));
            assert!(has(&core, &state, item) && state.events.flag_get(term(flag).unwrap().0 as u16), "{id}: taken");
            assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "{id}: once");
            // At the lab: the fossil is handed over (YES), the lab is waiting, then revived (state 2) the kind comes at level 5.
            run_script(&field, &core, &mut state, LAB_SCIENTIST, &[true]);
            assert!(!has(&core, &state, item), "{id}: handed over");
            assert_eq!((state.events.var_get(LAB_STATE).unwrap(), state.events.var_get(LAB_WHICH).unwrap()), (1, which));
            state.events.var_set(LAB_STATE, 2).unwrap();
            run_script(&field, &core, &mut state, LAB_SCIENTIST, &[false]);
            assert_eq!((state.party.len(), state.party[1].species, state.party[1].level), (2, core.ids[species], 5), "{id}");
            assert_eq!(state.events.var_get(LAB_WHICH).unwrap(), 0, "{id}: the lab is free again");
        }
    }

    /// None of it appears under FireRed original: no gift, no tickets and no flag from Celio, no fossil lying in Ruin Valley even
    /// after the link, and a ROOT FOSSIL in the bag is not taken by the lab.
    #[test]
    fn none_of_celios_gifts_the_tickets_or_the_fossils_appear_under_firered_original() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let mut state = game(&core, Rules::firered(), &[], 0, 1);
        own_kinds(&mut state, 100);
        run_script(&field, &core, &mut state, CELIO_LINK, &[true, true, true, true]);
        run_script(&field, &core, &mut state, CELIO_TALK, &[true, true, true, true]);
        assert_eq!((state.party.len(), state.events.var_get(0x40C5).unwrap(), state.events.var_get(0x40C4).unwrap()), (1, 0, 0));
        for item in ["ITEM_MYSTIC_TICKET", "ITEM_AURORA_TICKET"] {
            assert!(!has(&core, &state, item), "{item}");
        }
        for n in ["FLAG_GAME_CELIO_TREECKO", "FLAG_GAME_CELIO_TORCHIC", "FLAG_GAME_CELIO_MUDKIP", "FLAG_GAME_EVENT_TICKETS"] {
            assert!(!state.events.flag_get(term(n).unwrap().0 as u16), "{n}");
        }
        state.events.flag_set(term("FLAG_SYS_CAN_LINK_WITH_RS").unwrap().0 as u16);
        for id in ["RUIN_VALLEY_ROOT_FOSSIL", "RUIN_VALLEY_CLAW_FOSSIL"] {
            let p = person(id);
            assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "{id}: not there under FireRed original");
        }
        let (fossil, State { bag, events, .. }) = (core.ids["ITEM_ROOT_FOSSIL"], &mut state);
        assert!(bag.add(&core, events, fossil, 1));
        run_script(&field, &core, &mut state, LAB_SCIENTIST, &[true, true]);
        assert!(has(&core, &state, "ITEM_ROOT_FOSSIL") && state.events.var_get(LAB_STATE).unwrap() == 0, "the lab offers nothing of it");
    }

    /// PX-9 through the real path (design: "after the National POKeDEX the cave holds one of its nine tables, the next one each time you arrive at
    /// Six Island by boat; a girl outside says what was heard inside today"). It starts at the landing (the script the Seagallop's arrival at Six Island
    /// runs), goes on to the wild draw in the cave (FireRed's nine headers, each of one kind, in the order of wild_encounters.json) and ends at the girl
    /// beside the door, whose one line names the kind. Before the National POKeDEX, and under FireRed original, the cave stays FireRed's (ZUBAT) and no
    /// girl stands there.
    #[test]
    fn the_altering_cave_steps_to_its_next_table_at_each_arrival_at_six_island() {
        use crate::encounter::{altering_variant, Data as Wild, EncounterState, LandStep};
        let (field, core, actor_data, wild) = (Scripts::source(), CoreData::source(), crate::actors::Data::source(), Wild::source());
        let mut world = world();
        let girl = person("OUTCAST_ISLAND_ALTERING_GIRL");
        let national = term("FLAG_SYS_NATIONAL_DEX").unwrap().0 as u16;
        let arrive = |state: &mut State| {
            let mut vm = Vm::start(&field, crate::seagallop::arrival_script(crate::seagallop::SIX_ISLAND).unwrap()).unwrap();
            assert!(matches!(vm.run(&field, &core, state, 64).unwrap(), Step::Host(Host::Warp { .. })), "the boat sets the player down");
        };
        let draw = |state: &State| -> String {
            let step = LandStep { eligible_terrain: true, variant: altering_variant(state), ..Default::default() };
            for seed in 0..64u32 {
                let mut rng = crate::core::Rng { state: seed.wrapping_mul(2654435761).wrapping_add(7), calls: 0 };
                let mut encounters = EncounterState::seeded(seed as u16);
                encounters.steps_since_encounter = 255;
                for _ in 0..400 {
                    if let Some((name, _)) = wild.land_step("six_island_altering_cave", &mut encounters, step, || u32::from(rng.next16())) {
                        return name;
                    }
                }
            }
            panic!("no encounter in the cave");
        };
        let kinds = ["Zubat", "Mareep", "Pineco", "Houndour", "Teddiursa", "Aipom", "Shuckle", "Stantler", "Smeargle"];
        // Before the National POKeDEX (Modern) and under FireRed original with it: FireRed's table, nobody at the door.
        let mut early = game(&core, Rules::modern(), &[], 0, 1);
        let mut original = game(&core, Rules::firered(), &[], 0, 1);
        original.events.flag_set(national);
        for state in [&mut early, &mut original] {
            for _ in 0..3 {
                arrive(state);
            }
            assert_eq!((draw(state), state.events.var_get(VAR_GAME_ALTERING_CAVE).unwrap()), ("Zubat".to_string(), 0));
            assert!(talk(&field, &core, &actor_data, &mut world, state, &girl.map, &girl.script).is_none(), "no girl at the door");
        }
        // After it: each arrival steps once; the ninth brings the first table back; the girl names what the cave draws.
        early.events.flag_set(national);
        for arrival in 1..=10usize {
            arrive(&mut early);
            let now = kinds[arrival % 9];
            assert_eq!(draw(&early), now, "arrival {arrival}");
            let shown = talk(&field, &core, &actor_data, &mut world, &mut early, &girl.map, &girl.script).expect("the girl is at the door");
            assert_eq!(shown, vec![field.labels[&format!("OwnScene_Text_AlteringGirl{}", arrival % 9)]], "arrival {arrival}");
        }
    }

    /// 0.25.0 (D-540) through the real path, from the player's own input: a save that has beaten the game (FLAG_SYS_GAME_CLEAR, set at
    /// the Hall of Fame) has a POKe BALL in the POWER PLANT's entrance hall; A on it puts a level 50 MELTAN in the team and the ball is
    /// gone for good. Before the Hall of Fame, and under FireRed original, there is no ball. MELMETAL is the METAL COAT used on it, as a stone is
    /// (the item-evolution table; the BAG's own part is item_flow's test).
    /// The proof starts at the A press on the ball (`talk_with`: the player on the cell in front of it, facing it, `Game::interact`).
    #[test]
    fn meltan_is_the_power_plants_gift_after_the_hall_of_fame_and_a_metal_coat_makes_melmetal() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let p = person("POWER_PLANT_MELTAN");
        assert_eq!((p.map.as_str(), p.kind.as_str()), ("power_plant", "OBJ_EVENT_GFX_ITEM_BALL"));
        let (clear, taken) = (term("FLAG_SYS_GAME_CLEAR").unwrap().0 as u16, term("FLAG_GAME_GIFT_MELTAN").unwrap().0 as u16);
        let (meltan, melmetal) = (core.ids["SPECIES_MELTAN"], core.ids["SPECIES_MELMETAL"]);
        // Under FireRed original the ball is never there, beaten or not; under Modern it waits for the Hall of Fame.
        let mut original = game(&core, Rules::firered(), &[], 0, 1);
        original.events.flag_set(clear);
        assert!(talk(&field, &core, &actor_data, &mut world, &mut original, &p.map, &p.script).is_none(), "no ball under FireRed original");
        let mut state = game(&core, Rules::modern(), &[], 0, 1);
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "no ball before the Hall of Fame");
        state.events.flag_set(clear);
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "no ball before the National POKeDEX");
        state.enable_national_pokedex().unwrap();
        // The script's first question is the nickname's, which the helper answers YES (the nickname path); the full-team refusal reads no shake line.
        let shown = talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).expect("the ball, after the Hall of Fame");
        assert!(shown.contains(&field.labels["OwnScene_Text_PowerPlantMeltanShakes"]), "the shake line, as it joins");
        assert!(shown.contains(&field.labels["OwnScene_Text_ObtainedMeltan"]), "its receipt line");
        let gift = &state.party[1];
        assert_eq!((state.party.len(), gift.species, gift.level), (2, meltan, 50));
        assert!(state.events.flag_get(taken) && state.pokedex.caught(meltan), "taken once, and in the POKeDEX");
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "the ball is gone");
        // MELMETAL: the METAL COAT used on it from the BAG (item_flow's own test walks the BAG), through the table every stone uses.
        assert_eq!(crate::item_use::stone_target(&core, meltan, core.ids["ITEM_METAL_COAT"]), Some(melmetal));
        assert_eq!(crate::item_use::stone_target(&core, meltan, core.ids["ITEM_FIRE_STONE"]), None);
    }

    /// MELTAN is kept whatever the team holds: with six in the team the gift goes to the PC (FireRed's own gift pattern, `givemon` result 1), still once, the
    /// flag set and the POKeDEX entry made.
    #[test]
    fn meltan_goes_to_the_pc_when_the_team_is_full_and_is_kept() {
        let (field, core, actor_data) = (Scripts::source(), CoreData::source(), crate::actors::Data::source());
        let mut world = world();
        let p = person("POWER_PLANT_MELTAN");
        let meltan = core.ids["SPECIES_MELTAN"];
        let mut state = game(&core, Rules::modern(), &[], 0, 6);
        state.events.flag_set(term("FLAG_SYS_GAME_CLEAR").unwrap().0 as u16);
        state.enable_national_pokedex().unwrap();
        talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).expect("the ball");
        assert_eq!(state.party.len(), 6, "the team is as it was");
        let stored = state.storage.boxes.iter().flatten().flatten().filter(|m| m.species == meltan).count();
        assert_eq!(stored, 1, "one MELTAN in the boxes");
        assert!(state.events.flag_get(term("FLAG_GAME_GIFT_MELTAN").unwrap().0 as u16) && state.pokedex.caught(meltan));
        assert!(talk(&field, &core, &actor_data, &mut world, &mut state, &p.map, &p.script).is_none(), "the ball is gone");
    }
}
