//! Draws the POKéMON screen (menu look step L3, BL-2978; design BL-2961 section 5, mock-up 2). The logic is
//! team_screen.rs. A light full screen with a flame header; the six cards on the left (selected, picked up,
//! fainted); on the right a panel for the highlighted Pokémon: big disc, name, gender, level, types, HP,
//! experience and what the next level needs, its four moves with PP, and SUMMARY and ITEM (SWITCH and NICKNAME have their own buttons).
//! Summary replaces the lower half of the panel with its three pages as tabs. NICKNAME shows the name entry.
//! What was drawn is kept in `Shown`, so the Team smoke can check it without reading pixels.
use super::team_screen::{self, Mode, PAGES, Team};
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, CardInfo, CardState, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{persistence, portraits, start_menu};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::{Data, Pokemon};

/// What the screen shows, in words: read by the Team smoke and the D-50 prompt checks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    /// One per card: the name, fainted, goes first, selected, picked up.
    pub cards: Vec<(String, bool, bool, bool, bool)>,
    /// The panel's lines, top to bottom.
    pub panel: Vec<String>,
    pub help: String,
    /// The prompt bar: glyph and action.
    pub prompts: Vec<(String, String)>,
    /// SKILLS under the JUDGE (JE-1): each stat's label and the word its IV gets; empty while the numbers show.
    pub judge: Vec<(String, String)>,
    /// SKILLS' EV chart (JE-3, Modern only): each spoke's label, its EVs and whether it is at its limit; empty under FireRed original.
    pub chart: Vec<(String, u8, bool)>,
    /// Which the chart draws (JE-3a): "IV" while the JUDGE words are shown, "EV" otherwise; empty with no chart.
    pub chart_label: &'static str,
    /// POKeRUS' marks (JE-6), one per card: "PKRS" while it has it now, "CURED" after, "" never.
    pub pokerus: Vec<&'static str>,
}

/// The HP each party card shows. HP that rises (a POTION, a REVIVE, a heal from a bag item or a script) runs up the bar at FireRed's pace
/// from the value it showed (`show::party_bar_value`: party_menu.c 1678, one HP a frame whatever the maximum) instead of jumping to the
/// new value (the owner, 2026-12-07: "it doesn't show the hp going up animation but rather just jumps to full"); HP that falls, another
/// Pokemon in the slot or a first sight shows at once.
#[derive(Default, Debug)]
pub(super) struct HpShown {
    /// Per slot: the kind and the HP shown now.
    seen: Vec<(u16, u16)>,
    /// Per slot: (from, to, game frames played) of a rise on the way.
    rise: Vec<Option<(u16, u16, u32)>>,
    /// A SOFTBOILED being played (fldeff_softboiled.c 53-60): the use's number, giver, taker, the HP each had, game frames played since the use, and
    /// the phase (0: before Task_SoftboiledRestoreHealth's frame; 1: from it on). None when none is.
    soft: Option<(u32, usize, usize, u16, u16, u32, u8)>,
    /// The number of the last SOFTBOILED taken in, so each is played once.
    soft_seen: u32,
}

impl PokemonScreen {
    /// SOFTBOILED's two bars are still running (the screen takes no input meanwhile, and its line waits).
    /// A use the screen has not taken in yet counts as running, so no key slips in between.
    pub(super) fn bars_running(&self, team: &Team) -> bool {
        self.hp_shown.soft.is_some() || team.soft_run.is_some_and(|r| r.0 != self.hp_shown.soft_seen)
    }
}

impl HpShown {
    /// One step of `frames` whole game frames (the party menu's tasks run once a game frame) over the party's (kind, HP, maximum) per slot:
    /// what each card shows now, and whether any still moves.
    pub(super) fn step(&mut self, party: &[(u16, u16, u16)], frames: u32, run: Option<(u32, usize, usize, u16, u16)>) -> (Vec<u16>, bool) {
        self.seen.resize(party.len(), (0, 0));
        self.rise.resize(party.len(), None);
        // A new SOFTBOILED starts: the giver's bar at its old HP, SE_USE_ITEM; the taker's holds where it was.
        let mut soft_started = false;
        if let Some((n, user, target, user_from, target_from)) = run {
            if n != self.soft_seen && user < party.len() && target < party.len() {
                self.soft_seen = n;
                self.soft = Some((n, user, target, user_from, target_from, 0, 0));
                self.seen[user] = (party[user].0, user_from);
                self.seen[target] = (party[target].0, target_from);
                self.rise[user] = None;
                self.rise[target] = None;
                super::sound_device::ask("item.use");
                soft_started = true;
            }
        }
        let mut soft_shown: Vec<(usize, u16)> = Vec::new();
        if let Some((n, user, target, user_from, target_from, played, phase)) = self.soft {
            // One count of frames from the use (fldeff_softboiled.c 57-66, party_menu.c 1674-1704). The use frame only installs the giver's
            // task (PartyMenuModifyHP), so nothing moves on it; its frames 1..=N take the giver's N HP one a frame (Task_PartyMenuModifyHP);
            // frame N + 1 is Task_SoftboiledRestoreHealth's own (the second SE_USE_ITEM and the taker's task installed, no bar moves); the
            // taker's first +1 is frame N + 2.
            let played = if soft_started { played } else { played + frames };
            let (user_to, target_to) = (party[user].1, party[target].1);
            let rest_at = u32::from(user_from.saturating_sub(user_to)) + 1;
            let at = played;
            let mut phase = phase;
            if phase == 0 && at >= rest_at {
                super::sound_device::ask("item.use");
                phase = 1;
            }
            let given = firered_native_prototype::show::party_bar_value(user_from, user_to, at);
            let taken = firered_native_prototype::show::party_bar_value(target_from, target_to, at.saturating_sub(rest_at));
            soft_shown.push((user, given));
            soft_shown.push((target, taken));
            self.soft = if phase == 1 && taken >= target_to { None } else { Some((n, user, target, user_from, target_from, played, phase)) };
        }
        let mut moving = self.soft.is_some();
        let shown = party
            .iter()
            .enumerate()
            .map(|(i, &(species, hp, _max))| {
                if let Some(&(_, v)) = soft_shown.iter().find(|(slot, _)| *slot == i) {
                    self.seen[i] = (species, v);
                    moving |= v != hp;
                    return v;
                }
                let (was_species, was) = self.seen[i];
                let now = if was_species != species || self.seen[i] == (0, 0) || hp <= was && self.rise[i].is_none() {
                    // A first sight, another Pokemon, or HP that did not rise: shown at once.
                    self.rise[i] = None;
                    hp
                } else {
                    // The frame the HP rises is the use frame: PartyMenuModifyHP only installs the task and the item's code puts the task's
                    // HP back to the old value (ItemUseCB_Medicine: ResetHPTaskData(taskId, 0, hp), party_menu.c 4514-4515, 1708-1717), so the
                    // card shows the old HP on it; Task_PartyMenuModifyHP adds the first 1 on the next frame (party_menu.c 1674-1688).
                    let mut started = false;
                    if hp > was && self.rise[i].is_none_or(|(_, to, _)| to != hp) {
                        self.rise[i] = Some((was, hp, 0));
                        started = true;
                    } else if hp <= was {
                        self.rise[i] = None;
                    }
                    match self.rise[i].as_mut() {
                        Some((from, to, played)) => {
                            if !started {
                                *played += frames;
                            }
                            let v = firered_native_prototype::show::party_bar_value(*from, *to, *played);
                            if v >= *to {
                                self.rise[i] = None;
                            }
                            v
                        }
                        None => hp,
                    }
                };
                self.seen[i] = (species, now);
                moving |= now != hp;
                now
            })
            .collect();
        (shown, moving)
    }
}

impl PokemonScreen {
    /// An HP bar still rising to the HP a Pokemon was given (FireRed's own frames: `show::bar_value`): what the cards show is not final yet.
    pub(super) fn hp_rising(&self) -> bool {
        self.hp_shown.rise.iter().any(Option::is_some)
    }

    /// The cards have not taken in the party's HP yet: the screen's own step (the next frame's) is what starts a bar's rise, so on the frame
    /// the HP was given `hp_rising` is still false and a picture taken then shows the old HP beside the new one (C06 team-use-healed: RATTATA's
    /// bar at 1/14 while the panel said 14/14). Only meaningful once the screen has stepped over this party (the same number of slots).
    pub(super) fn hp_behind(&self, party: &[(u16, u16)]) -> bool {
        self.hp_shown.seen.len() == party.len() && self.hp_shown.seen.iter().zip(party).any(|(s, p)| s != p)
    }
}

#[derive(Resource, Default)]
pub(super) struct PokemonScreen {
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
    hp_shown: HpShown,
    /// Seconds of game time (at the game's speed) not yet counted as a whole game frame (TICK_HZ) for the bars.
    frame_time: f64,
}

/// FireRed's type indexes of a kind ("{12, 3}" in the core data).
impl PokemonScreen {
    /// A SOFTBOILED's HP bars are running: the card's note waits for them (it is not drawn meanwhile).
    pub(super) fn note_hidden(&self) -> bool {
        self.hp_shown.soft.is_some()
    }
}

pub(super) fn types(data: &Data, species: u16) -> Vec<usize> {
    types_of(data, species, 0)
}
/// `types` for a kind's form (FV-4: the form's own, FIRERED's without FAIRY when the rules say so).
pub(super) fn types_of(data: &Data, species: u16, form: u8) -> Vec<usize> {
    let mut v: Vec<usize> = data
        .kind_row(species, form)
        .and_then(|s| s.fields.get("types"))
        .map(|raw| raw.trim_matches(|c: char| c == '{' || c == '}' || c.is_whitespace()).split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_default();
    v.dedup();
    v
}

/// A move's name as FireRed writes it (the imported text, else the symbol's words).
pub(super) fn move_name(data: &Data, id: u16) -> String {
    data.text.move_names.get(&id.to_string()).cloned().unwrap_or_else(|| firered_native_prototype::learn::move_label(data, id))
}

/// A move's full PP with the bonuses it has had (FireRed's CalculatePPWithBonus).
fn max_pp(data: &Data, m: &Pokemon, slot: usize) -> u8 {
    data.max_pp(m.moves[slot], m.pp_bonuses, slot)
}

/// What a move's power or accuracy reads when it has none (a status move's power): one dash.
pub(super) const NO_NUMBER: &str = "\u{2014}";

/// A move's power and accuracy as FireRed's summary shows them: a dash for none.
fn power_accuracy(data: &Data, id: u16) -> (String, String) {
    let field = |k: &str| data.moves.get(&id).and_then(|mv| mv.fields.get(k)).and_then(|v| v.trim().parse::<u16>().ok()).filter(|v| *v > 1);
    (field("power").map_or(NO_NUMBER.into(), |v| v.to_string()), field("accuracy").map_or(NO_NUMBER.into(), |v| v.to_string()))
}

/// A move's type index.
fn move_type(data: &Data, id: u16) -> usize {
    data.moves.get(&id).and_then(|mv| mv.fields.get("type")).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

/// One card of "Forget which move?" (FireRed's summary in its move-select mode, pokemon_summary_screen.c: the four known moves
/// and the move being learned as a fifth row, moveIds[4] at line 1053, printed with its name, type icon and PP at 2519-2526 and
/// 2926; A on that fifth row backs out, 3578-3589). One function builds them for every place the choice comes up: the level-up in a
/// battle or after an evolution, a TM or HM, a tutor, the Move Reminder, the team screen and the battle screen alike.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ForgetCard {
    /// The move being learned (the fifth card): marked NEW, in its own colour, and its button is "do not learn".
    pub new: bool,
    /// The move's name alone; the NEW card's mark is `title`'s (or the battle's tag).
    pub name: String,
    /// The type and the PP: "FLYING  PP 35/35" (the new move shows its full PP).
    pub count: String,
    /// The type word alone, and the PP as (now, full): the battle's card colours the PP by its fraction, as a move button does.
    pub kind: String,
    pub pp: (u8, u8),
}
impl ForgetCard {
    /// The name as a list row says it: the NEW card carries its mark.
    pub fn title(&self) -> String {
        self.name.clone()
    }
    /// The card's words on one line.
    pub fn words(&self) -> String {
        format!("{}  {}", self.title(), self.count)
    }
}

/// One move as the compare panel shows it: its name, type, POWER, ACCURACY, PP and FireRed's line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct MoveFacts {
    pub name: String,
    /// FireRed's type index.
    pub ty: usize,
    pub power: String,
    pub accuracy: String,
    /// The PP as the card says it: "29/30" for a known move, the full "30/30" for the new one.
    pub pp: String,
    /// The same PP as (now, full), for its colour.
    pub pp_pair: (u8, u8),
    pub line: String,
}
impl MoveFacts {
    /// The numbers' row: "POWER 40   ACCURACY 100   PP 29/30".
    pub fn numbers(&self) -> String {
        format!("{}   PP {}", self.numbers_before_pp(), self.pp)
    }
    /// The numbers' row without its PP (the battle's compare panel draws the PP as its own coloured span).
    pub fn numbers_before_pp(&self) -> String {
        format!("POWER {}   ACCURACY {}", self.power, self.accuracy)
    }
}
/// The compare panel's two columns: FORGET (the focused old move) and LEARN (the new one). `forget` is None while the
/// NEW card itself is focused: nothing is forgotten and `learn_name` is not learned.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Compare {
    pub forget: Option<MoveFacts>,
    pub learn: MoveFacts,
    /// What the FORGET column says when no move is chosen to go.
    pub kept: String,
}
fn move_facts(data: &Data, id: u16, pp: (u8, u8)) -> MoveFacts {
    let (power, accuracy) = power_accuracy(data, id);
    MoveFacts { name: move_name(data, id), ty: move_type(data, id), power, accuracy, pp: format!("{}/{}", pp.0, pp.1), pp_pair: pp, line: data.text.move_description(id).unwrap_or_default().to_string() }
}
/// The compare panel for `m` learning `new_id` with card `cursor` focused (0-3 an old move, 4 the new one). The one function
/// the battle's screen and the team screen's both read, so the two say the same.
pub(super) fn forget_compare(data: &Data, m: &Pokemon, new_id: u16, cursor: usize) -> Compare {
    // The new move's PP is full, said as the other four say theirs (x/y), (the new move never says NEW: its own colour sets it apart).
    let full = data.moves.get(&new_id).map_or(0, |x| x.pp);
    let mut learn = move_facts(data, new_id, (full, full));
    let forget = (cursor < 4 && m.moves[cursor] != 0).then(|| move_facts(data, m.moves[cursor], (m.pp[cursor], max_pp(data, m, cursor))));
    let kept = format!("{} keeps all four of its moves, and {} is not learned.", super::battle_screen::party_name_of(data, m), learn.name);
    Compare { forget, learn, kept }
}
fn move_type_word(data: &Data, id: u16) -> &'static str {
    t::TYPE_NAMES[move_type(data, id).min(18)]
}
/// The five cards of "Forget which move?" for `m` (four moves known) and the move `new_id` it is learning.
pub(super) fn forget_cards(data: &Data, m: &Pokemon, new_id: u16) -> Vec<ForgetCard> {
    let mut cards: Vec<ForgetCard> = (0..4)
        .map(|slot| {
            let id = m.moves[slot];
            let pp = (m.pp[slot], max_pp(data, m, slot));
            ForgetCard { new: false, name: move_name(data, id), count: format!("{}  PP {}/{}", move_type_word(data, id), pp.0, pp.1), kind: move_type_word(data, id).to_string(), pp }
        })
        .collect();
    let full = data.moves.get(&new_id).map_or(0, |x| x.pp);
    cards.push(ForgetCard { new: true, name: move_name(data, new_id), count: format!("{}  PP {full}/{full}", move_type_word(data, new_id)), kind: move_type_word(data, new_id).to_string(), pp: (full, full) });
    cards
}

/// Experience into this level as a share of the level, and what the next level needs.
fn experience(data: &Data, m: &Pokemon) -> (f32, u32) {
    let Some(info) = data.species.get(&m.species) else { return (0., 0) };
    let table = &data.experience[info.growth];
    let level = usize::from(m.level);
    if level >= 100 {
        return (1., 0);
    }
    let (here, next) = (table[level], table[level + 1]);
    ((m.experience.saturating_sub(here)) as f32 / (next - here).max(1) as f32, next.saturating_sub(m.experience))
}

/// FireRed's nature name for the personality.
fn nature(data: &Data, m: &Pokemon) -> String {
    data.text.nature_names.get((m.personality % 25) as usize).cloned().unwrap_or_default()
}

/// INFO's facts as label and value (BL-3025 point 1): kind with its number, ball, trainer, ID, nature and item (six, so the rows stay even).
/// `player`: the save's name, the original trainer of the player's own Pokémon (all of them today). `sized` (SZ-3, the rules' WILD SIZE AND AURA on):
/// its height and weight too, scaled by its height scalar, with its class word (XS, S, L, XL; none for AV) beside the height (eight rows, still even).
fn info_pairs(data: &Data, m: &Pokemon, player: &str, sized: bool) -> Vec<(String, String)> {
    let dex = data.kind_row(m.species, m.form).map_or(0, |s| s.dex);
    let mut rows = vec![
        ("KIND".into(), format!("No.{dex:03} {}{}", firered_native_prototype::forms::full_name(&team_screen::species_name(data, m.species), m.form), firered_native_prototype::fr_forms::unown::letter_of(data, m).map_or(String::new(), |l| format!(" {}", firered_native_prototype::fr_forms::unown::chip(l))))),
        // The ball it was caught in (MON_DATA_POKEBALL, which the summary page shows as the ball's own picture; here as its name).
        ("BALL".into(), firered_native_prototype::held_items::item_name(data, m.poke_ball)),
        ("OT".into(), m.ot_name_or(player).into()),
        ("IDNo.".into(), format!("{:05}", m.ot_id & 0xFFFF)),
        ("NATURE".into(), nature(data, m).to_uppercase()),
        ("ITEM".into(), held_name(data, m)),
    ];
    if sized {
        let (height, weight) = super::pokedex_screen::height_weight_sized(data, m.species, m.form, m.size);
        let height = match firered_native_prototype::size::Class::of(m.size).word() {
            Some(word) => format!("{height} {word}"),
            None => height,
        };
        rows.push(("HEIGHT".into(), height));
        rows.push(("WEIGHT".into(), weight));
    }
    rows
}

/// The item the Pokémon holds, as FireRed's summary writes it: its name, or NONE (gText_None).
fn held_name(data: &Data, m: &Pokemon) -> String {
    if m.held_item == 0 { "NONE".into() } else { firered_native_prototype::held_items::item_name(data, m.held_item) }
}

/// SKILLS' numbers as label and value: HP first, then the stat and experience lines ("ATTACK 12" is
/// ("ATTACK", "12")), eight in all so the two columns stay even.
fn skill_pairs(hp: u16, max_hp: u16, lines: &[String]) -> Vec<(String, String)> {
    let mut out = vec![("HP".to_string(), format!("{hp}/{max_hp}"))];
    for line in lines {
        let (label, value) = line.rsplit_once(' ').unwrap_or((line.as_str(), ""));
        out.push((label.to_string(), value.to_string()));
    }
    out
}

/// One label (soft ink) and its value (bold ink, the same size) at either end of a row `width` wide. `change`: what the
/// nature does to the stat (SU-6): both in red with a small up mark after the label when it raises it, in blue with a down
/// mark when it lowers it, so the colour is not the only sign.
fn pair_row(p: &mut ChildSpawnerCommands, kit: &Kit, label: String, value: String, width: Val, change: i16) {
    let tint = nature_tint(change);
    p.spawn(Node { width, padding: UiRect::right(px(t::PANEL_PAD)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|l| {
            l.spawn(kit.text(t::BODY, label, tint.unwrap_or(t::INK_SOFT)));
            if let Some(colour) = tint {
                // The game's own pointer glyph (Icon::Pointer), turned up or down.
                l.spawn((
                    ImageNode::new(kit.icons.get(Icon::Pointer)).with_color(colour),
                    Node { width: px(t::NATURE_MARK), height: px(t::NATURE_MARK), ..default() },
                    UiTransform { rotation: bevy::math::Rot2::degrees(if change > 0 { -90. } else { 90. }), ..default() },
                ));
            }
        });
        r.spawn(kit.text(t::ROW_NAME, value, tint.unwrap_or(t::INK)));
    });
}

/// INFO's row: the label in a column of its own width and its value right beside it, so a fact reads as one line
/// (the value used to sit at the far end of the panel, a whole panel away from its label).
fn info_row(p: &mut ChildSpawnerCommands, kit: &Kit, label: String, value: String, width: Val) {
    p.spawn(Node { width, align_items: AlignItems::Center, column_gap: px(t::PANEL_PAD), ..default() }).with_children(|r| {
        r.spawn((Node { width: px(t::INFO_LABEL_W), flex_shrink: 0., ..default() }, kit.text(t::BODY, label, t::INK_SOFT)));
        r.spawn(kit.text(t::ROW_NAME, value, t::INK));
    });
}

/// What the Pokémon's nature does to the stat a SKILLS label names: 1 raised, -1 lowered, 0 neither (FireRed's
/// sNatureStatTable through the data's own table). HP, experience and the like are never changed by a nature.
fn nature_change(data: &Data, m: &Pokemon, label: &str) -> i16 {
    let stat = match label {
        "ATTACK" => 1,
        "DEFENSE" => 2,
        "SPEED" => 3,
        "SP. ATK" => 4,
        "SP. DEF" => 5,
        _ => return 0,
    };
    data.natures.get((m.personality % 25) as usize).map_or(0, |n| n[stat - 1].signum())
}

/// The colour a nature's change gives a SKILLS row (SU-6): red for the stat it raises, blue for the one it lowers, none else.
fn nature_tint(change: i16) -> Option<Color> {
    match change {
        1 => Some(t::NATURE_UP),
        -1 => Some(t::NATURE_DOWN),
        _ => None,
    }
}

/// The mark word of a Pokemon's POKeRUS byte, for `Shown` (JE-6).
fn pokerus_word(byte: u8) -> &'static str {
    use firered_native_prototype::pokerus::{Mark, mark};
    match mark(byte) {
        Mark::Infected => "PKRS",
        Mark::Cured => "CURED",
        Mark::None => "",
    }
}

/// A bar between two points of the chart (its middle is the chart's), `thick` across, drawn as a node turned to lie on the line.
fn chart_bar(from: (f32, f32), to: (f32, f32), thick: f32, colour: Color) -> impl Bundle {
    let half = t::EV_CHART_BOX / 2.;
    let (mid, length, turn) = firered_native_prototype::judge::bar(from, to);
    (
        Node { position_type: PositionType::Absolute, left: px(half + mid.0 - length / 2.), top: px(half + mid.1 - thick / 2.), width: px(length), height: px(thick), ..default() },
        BackgroundColor(colour),
        UiTransform { rotation: bevy::math::Rot2::radians(turn), ..default() },
    )
}

/// The chart's spokes as the Summary shows them (JE-3, JE-3a): label, value and whether at the limit, the IVs while the JUDGE is shown
/// and the EVs otherwise.
fn chart_spokes(m: &Pokemon, judge_shown: bool) -> Vec<(String, u8, bool)> {
    use firered_native_prototype::judge::{Chart, STAT_LABELS, spokes_of};
    let chart = Chart::of(judge_shown);
    spokes_of(chart.values(m.ivs, m.evs), chart.limit()).iter().map(|s| (STAT_LABELS[s.stat].to_string(), s.evs, s.at_limit)).collect()
}

/// The chart of SKILLS (JE-3, STATS ST-6): a six-pointed chart, each spoke its stat's EVs out of 252 inside the ring that is the
/// limit, a sparkle at the tip of a stat at its limit, and the stats' names round it.
/// The EV chart's box on the SKILLS page (the smoke checks nothing covers it).
#[derive(Component)]
pub(super) struct EvChartBox;

fn ev_chart(p: &mut ChildSpawnerCommands, kit: &Kit, chart_of: firered_native_prototype::judge::Chart, values: [u8; 6]) {
    use firered_native_prototype::judge::{CHART_LABELS, point, spokes_of};
    let half = t::EV_CHART_BOX / 2.;
    let limit = chart_of.limit();
    let spokes = spokes_of(values, limit);
    p.spawn((EvChartBox, Node { width: px(t::EV_CHART_BOX), height: px(t::EV_CHART_BOX), flex_shrink: 0., ..default() })).with_children(|chart| {
        // The ring: the limit, six sides each as long as the radius.
        for k in 0..6 {
            let (a, b) = (point(spokes[k].angle, t::EV_CHART_RADIUS), point(spokes[(k + 1) % 6].angle, t::EV_CHART_RADIUS));
            chart.spawn(chart_bar(a, b, t::EV_RING_W, t::INK_SOFT));
        }
        // The fill: the whole polygon from the centre through the six tips, as rows (never a spoke that is missing at 0 EVs), the line over it.
        let tips = firered_native_prototype::judge::fill_of(values, limit, t::EV_CHART_RADIUS);
        // JE-3a: the small label saying which the chart draws, in the box's top left corner (the spoke labels stand round the ring).
        chart.spawn(Node { position_type: PositionType::Absolute, left: px(0.), top: px(0.), ..default() }).with_child(kit.text(t::BODY, chart_of.label(), t::INK_SOFT));
        for tri in &tips {
            for (x, y, w) in firered_native_prototype::judge::strips(tri, t::EV_FILL_ROW) {
                chart.spawn((
                    Node { position_type: PositionType::Absolute, left: px(half + x), top: px(half + y), width: px(w + 0.5), height: px(t::EV_FILL_ROW + 0.5), ..default() },
                    BackgroundColor(t::EV_FILL),
                ));
            }
        }
        for tri in &tips {
            chart.spawn(chart_bar(tri[1], tri[2], t::EV_OUTLINE_W, t::EV_SPOKE));
        }
        for s in &spokes {
            let label = point(s.angle, t::EV_LABEL_AT);
            chart
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    left: px(half + label.0 - t::EV_LABEL_W / 2.),
                    top: px(half + label.1 - t::EV_LABEL_H / 2.),
                    width: px(t::EV_LABEL_W),
                    height: px(t::EV_LABEL_H),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_child(kit.text(t::BODY, CHART_LABELS[s.stat], if s.at_limit { t::GOLD } else { t::INK_SOFT }));
            if s.at_limit {
                // The sparkle: two gold squares, one turned, at the tip, edged so it shows on the gold spoke.
                let tip = point(s.angle, t::EV_CHART_RADIUS);
                for turn in [0., std::f32::consts::FRAC_PI_4] {
                    let mid = tip;
                    chart.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(half + mid.0 - t::EV_SPARKLE / 2.),
                            top: px(half + mid.1 - t::EV_SPARKLE / 2.),
                            width: px(t::EV_SPARKLE),
                            height: px(t::EV_SPARKLE),
                            border: UiRect::all(px(t::EV_RING_W)),
                            ..default()
                        },
                        BackgroundColor(t::GOLD),
                        BorderColor::all(t::INK),
                        UiTransform { rotation: bevy::math::Rot2::radians(turn), ..default() },
                    ));
                }
            }
        }
    });
}

/// One column of the compare panel: the head word, then the move's name with its type badge, its numbers and its line, wrapped in
/// the column. `facts` None is the FORGET column of the NEW card: `kept` says nothing is forgotten.
fn compare_column(p: &mut ChildSpawnerCommands, kit: &Kit, head: &str, facts: Option<&MoveFacts>, kept: &str) {
    p.spawn(Node { flex_grow: 1., flex_basis: px(0.), min_width: px(0.), flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|col| {
        col.spawn(kit.text(t::NUMBER, head, t::INK_SOFT));
        match facts {
            Some(f) => {
                col.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|r| {
                    r.spawn(kit.text(t::ROW_NAME, f.name.clone(), t::INK));
                    parts::type_chip(r, kit, f.ty);
                });
                col.spawn(kit.text(t::NUMBER, f.numbers(), t::INK));
                col.spawn(kit.text(t::BODY_SMALL, f.line.clone(), t::INK_SOFT));
            }
            None => {
                col.spawn(kit.text(t::BODY_SMALL, kept.to_string(), t::INK_SOFT));
            }
        }
    });
}

/// The word a party card shows beside the name (GetMonAilment: FNT, a status, else PKRS): the badge the battle's boxes draw, by the
/// one part (`ui_parts::status_badge`).
pub(super) fn card_status(p: &Pokemon) -> Option<&'static str> {
    firered_native_prototype::pokerus::ailment(p.hp, p.status, p.pokerus)
}

/// A teaching chooser's word for a party member (party_menu.c GetTutorTextForMon / GetTmHmCompatibilityText): ABLE, NOT ABLE, or LEARNED when it
/// already knows the move. None outside a tutor's or a TM's chooser.
pub(super) fn verdict(team: &Team, data: &Data, p: &Pokemon, rules: firered_native_prototype::core::Rules) -> Option<&'static str> {
    use firered_native_prototype::core::{MOVETUTOR_FRENZY_PLANT, MOVETUTOR_HYDRO_CANNON};
    use firered_native_prototype::tm_case::{self, Teach};
    if !matches!(team.mode, Mode::UseItem) || team.give {
        return None;
    }
    if let Some(tutor) = team.tutor {
        let finals = rules.ultimate_finals();
        if p.is_egg || !data.can_learn_tutor_as(p.species, tutor, finals) {
            return Some("NOT ABLE");
        }
        let brink = (MOVETUTOR_FRENZY_PLANT..=MOVETUTOR_HYDRO_CANNON).contains(&tutor);
        let tutor = if brink && finals { data.cape_brink_tutor_of(p.species, true).unwrap_or(tutor) } else { tutor };
        return Some(if data.tutor_move(tutor).is_some_and(|mv| p.moves.contains(&mv)) { "LEARNED" } else { "ABLE" });
    }
    let (v, _) = tm_case::check(data, p, team.item?)?;
    Some(match v {
        _ if p.is_egg => "NOT ABLE",
        Teach::Cannot => "NOT ABLE",
        Teach::Knows => "LEARNED",
        Teach::Can(_) => "ABLE",
    })
}

/// The move a tutor or a TM chooser is teaching (the one the highlighted Pokemon would learn): shown on the right panel.
pub(super) fn teaching_move(team: &Team, data: &Data, p: &Pokemon, rules: firered_native_prototype::core::Rules) -> Option<u16> {
    use firered_native_prototype::core::{MOVETUTOR_FRENZY_PLANT, MOVETUTOR_HYDRO_CANNON};
    if !matches!(team.mode, Mode::UseItem) || team.give {
        return None;
    }
    if let Some(tutor) = team.tutor {
        let finals = rules.ultimate_finals();
        let brink = (MOVETUTOR_FRENZY_PLANT..=MOVETUTOR_HYDRO_CANNON).contains(&tutor);
        let tutor = if brink && finals { data.cape_brink_tutor_of(p.species, true).unwrap_or(tutor) } else { tutor };
        return data.tutor_move(tutor);
    }
    data.tm_hm_move(team.item?)
}

/// The big disc's size on a mode's page: the smaller one where many rows stand under it.
fn disc_size(mode: &Mode) -> f32 {
    match mode {
        Mode::Summary(0) | Mode::Summary(2) | Mode::MovesMenu(_) | Mode::Forget(_) | Mode::ForgetAsk(..) | Mode::Remember(_) | Mode::RememberForget(..) | Mode::Teach(..) => t::COMPACT_DISC,
        _ => t::BIG_DISC,
    }
}

/// The highlighted move on the MOVES page and its menus: the Summary's own cursor, or the one FORGET A MOVE is on.
fn highlighted(team: &Team, known: usize) -> usize {
    match team.mode {
        Mode::Forget(c) | Mode::ForgetAsk(c, _) => c,
        _ => team.move_cursor,
    }
    .min(known.saturating_sub(1))
}

/// The ability's name and FireRed's line, from the one line `panel_lines` makes of them ("BLAZE: Ups FIRE moves in a pinch.").
fn ability_parts(line: &str) -> (&str, &str) {
    line.split_once(": ").unwrap_or((line, ""))
}

/// The ability the Pokémon has (its kind's first or second, by its ability bit) and FireRed's line for it.
fn ability(data: &Data, m: &Pokemon) -> (String, String) {
    let Some(info) = data.kind_row(m.species, m.form) else { return Default::default() };
    let id = usize::from(if m.ability_num == 1 && info.abilities[1] != 0 { info.abilities[1] } else { info.abilities[0] });
    (data.text.ability_names.get(id).cloned().unwrap_or_default(), data.text.ability_descriptions.get(id).cloned().unwrap_or_default())
}

/// The two tab keys as one prompt glyph ("LB / RB", on the keyboard "Q / E": OPTION's own pair, its tabs).
fn tab_keys(pad_ui: bool, lb: &str, rb: &str) -> String {
    if pad_ui { format!("{lb} / {rb}") } else { "Q / E".into() }
}

/// The prompt bar for the mode and the device in use (D-47, D-50: no keyboard key with controller prompts).
pub(super) fn prompts(team: &Team, pad_ui: bool, pad: &super::gamepad::Pad, rules: firered_native_prototype::core::Rules, judge_ready: bool, can_nickname: bool, moves_known: usize) -> Vec<(String, String)> {
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let (a, b, _x, lb, rb) = if pad_ui {
        (pad.name(Gb::South), pad.name(Gb::East), pad.name(Gb::West), pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger))
    } else {
        // Esc closes the whole screen here, so BACK is Shift alone.
        (super::prompt_keys::OK, "Shift", "T", "Q", "E")
    };
    let select = if pad_ui { pad.name(Gb::Select) } else { "N" };
    let updown = if pad_ui { "D-pad Up / Down" } else { "Up / Down" };
    // A line waits (item_flow: "wants to learn", "not compatible"): A goes on, whatever the mode under it.
    if team.note.is_some() {
        return vec![p(a, "OK")];
    }
    match &team.mode {
        Mode::Name(_) if pad_ui => vec![p(a, "TYPE"), p(b, "DELETE"), p(lb, "PAGE"), p(pad.name(Gb::Start), "OK")],
        Mode::Name(_) => vec![p("Type", "NAME"), p("Backspace", "DELETE"), p("Enter", "OK"), p("Esc", "CANCEL")],
        // SU-1: the bar names the keys that work. LB / RB turn the tabs (left and right too); up and down go to the
        // team's other Pokemon, on the MOVES page to its other moves. A only where it does something (SU-3).
        // A move is picked up: up and down choose the place, A or SELECT puts it there, B puts it back.
        Mode::Summary(2) if team.swapping.is_some() => vec![p(updown, "CHOOSE"), p(a, "SWITCH HERE"), p(b, "PUT BACK")],
        Mode::Summary(2) if rules.remember_moves && moves_known > 1 && !team.boxed => vec![p(&tab_keys(pad_ui, lb, rb), "PAGE"), p(updown, "MOVE"), p(a, "MOVE MEMORY"), p(select, "SWITCH"), p(b, "BACK")],
        Mode::Summary(2) if moves_known > 1 && !team.boxed => vec![p(&tab_keys(pad_ui, lb, rb), "PAGE"), p(updown, "MOVE"), p(select, "SWITCH"), p(b, "BACK")],
        Mode::Summary(2) if rules.remember_moves && !team.boxed => vec![p(&tab_keys(pad_ui, lb, rb), "PAGE"), p(updown, "MOVE"), p(a, "MOVE MEMORY"), p(b, "BACK")],
        Mode::Summary(2) => vec![p(&tab_keys(pad_ui, lb, rb), "PAGE"), p(updown, "MOVE"), p(b, "BACK")],
        // JE-1: the JUDGE's key on SKILLS once the aide has given it (Modern); it turns the numbers into words and back.
        Mode::Summary(1) if judge_ready => vec![p(&tab_keys(pad_ui, lb, rb), "PAGE"), p(updown, "POKéMON"), p(a, if team.judge { "STATS" } else { "JUDGE" }), p(b, "BACK")],
        Mode::Summary(_) => vec![p(&tab_keys(pad_ui, lb, rb), "PAGE"), p(updown, "POKéMON"), p(b, "BACK")],
        Mode::MovesMenu(_) => vec![p(a, "OK"), p(b, "BACK")],
        Mode::Forget(_) if team.deleter => vec![p(a, "CHOOSE"), p(b, "CANCEL")],
        Mode::Forget(_) => vec![p(a, "FORGET"), p(b, "BACK")],
        Mode::ForgetAsk(..) => vec![p(firered_native_prototype::list_move::YES_NO.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "NO")],
        Mode::TeachAsk(_) | Mode::TeachStop(_) | Mode::SwitchAsk(_) | Mode::MailSend(_) | Mode::MailLose(_) => vec![p(firered_native_prototype::list_move::YES_NO.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "NO")],
        Mode::MailWriting => Vec::new(),
        Mode::UseItem if team.give => vec![p(a, "GIVE"), p(b, "BACK"), p(lb, "PREVIOUS"), p(rb, "NEXT")],
        Mode::ItemMenu(_) | Mode::MailMenu(_) | Mode::HmMenu(_) => vec![p(team_screen::ACTIONS_SHAPE.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "BACK")],
        Mode::Choose => {
            let mut bar = vec![p(a, "CHOOSE"), p(b, "CANCEL"), p(lb, "PREVIOUS"), p(rb, "NEXT")];
            // D-566: a trade's chooser offers the boxes too.
            if team.trade_boxes {
                bar.push(p(if pad_ui { pad.name(Gb::North) } else { "X" }, "BOXES"));
            }
            bar
        }
        Mode::UseItem => vec![p(a, "USE"), p(b, "BACK"), p(lb, "PREVIOUS"), p(rb, "NEXT")],
        Mode::UseMove(_) => vec![p(a, "OK"), p(b, "BACK")],
        Mode::Teach(..) => vec![p(a, "FORGET"), p(b, "DO NOT LEARN")],
        Mode::Remember(_) => vec![p(a, "REMEMBER"), p(b, "BACK")],
        Mode::RememberForget(..) => vec![p(a, "FORGET"), p(b, "BACK")],
        Mode::Actions(_) => vec![p(team_screen::ACTIONS_SHAPE.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "BACK"), p(lb, "PREVIOUS"), p(rb, "NEXT")],
        Mode::List if team.picked.is_some() => vec![p(a, "MOVE HERE"), p(b, "PUT BACK")],
        Mode::List => {
            let mut bar = vec![p(a, "OK")];
            // SELECT (View on a pad, N on keys) starts a switch on the highlighted card (FireRed's party menu), as the game's SELECT does elsewhere.
            if !team.order {
                bar.push(p(if pad_ui { pad.name(Gb::Select) } else { "N" }, "SWITCH"));
            }
            if rules.boxes_from_menu {
                bar.push(p(if pad_ui { pad.name(Gb::North) } else { "X" }, "BOXES"));
            }
            if can_nickname && !team.order {
                bar.push(p(if pad_ui { pad.name(Gb::RightTrigger2) } else { "F" }, "NICKNAME"));
            }
            bar.push(p(b, "BACK"));
            bar
        }
    }
}

/// FireRed's help line for the mode (party_menu.c gText_ChoosePokemon and friends).
pub(super) fn help(team: &Team, data: &Data, party: &[Pokemon]) -> String {
    let name = party.get(team.cursor).map(|m| super::battle_screen::party_name_of(data, m)).unwrap_or_default();
    let words = |w: &str| firered_native_prototype::item_use::expand(firered_native_prototype::item_use::word(data, w), "", "");
    match &team.mode {
        Mode::UseItem if team.tutor.is_some() || team.item.is_some_and(|i| data.tm_hm_move(i).is_some()) => words("gText_TeachWhichPokemon"),
        Mode::UseItem if team.give => firered_native_prototype::held_items::GIVE_TO_WHICH.into(),
        Mode::UseItem => words("gText_UseOnWhichPokemon"),
        Mode::SwitchAsk(_) => {
            let held = party.get(team.cursor).map(|m| firered_native_prototype::held_items::item_name(data, m.held_item)).unwrap_or_default();
            firered_native_prototype::held_items::already_pages(&name, &held)[1].clone()
        }
        Mode::ItemMenu(_) => "Do what with an item?".into(),
        // party_menu.c PARTY_MSG_DO_WHAT_WITH_MAIL (gText_DoWhatWithMail).
        Mode::MailMenu(_) => firered_native_prototype::mail::DO_WHAT_WITH_MAIL_LINE.into(),
        Mode::MailWriting => String::new(),
        Mode::MailSend(_) => firered_native_prototype::mail::SEND_TO_PC_LINE.into(),
        Mode::MailLose(_) => firered_native_prototype::mail::MESSAGE_LOST_LINE.into(),
        Mode::HmMenu(_) => "Use which move?".into(),
        Mode::TeachAsk(_) | Mode::TeachStop(_) => {
            let (name, mv) = team.teaching.map_or_else(Default::default, |(slot, _, mv)| (party.get(slot).map(|m| super::battle_screen::party_name_of(data, m)).unwrap_or_default(), move_name(data, mv)));
            let label = if matches!(team.mode, Mode::TeachStop(_)) { "gText_StopLearningMove2" } else { "gText_PkmnNeedsToReplaceMove" };
            firered_native_prototype::item_use::pages(firered_native_prototype::item_use::word(data, label), &name, &mv).pop().unwrap_or_default()
        }
        Mode::UseMove(_) => {
            // ItemUseCB_PPUp asks "Boost PP of which?"; the PP restoring items "Restore which move?" (party_menu.c 4620, 4709).
            let boost = team.item.and_then(|i| firered_native_prototype::item_use::row(data, i)).is_some_and(|r| firered_native_prototype::item_use::kind(r) != firered_native_prototype::item_use::Kind::HealPp);
            words(if boost { "gText_BoostPp" } else { "gText_RestoreWhichMove" })
        }
        // The item flow has just said "{1} wants to learn the move {2}." and FireRed asks only this (item_flow's own line).
        Mode::Teach(..) => "Which move should be forgotten?".into(),
        Mode::RememberForget(new_id, _) => format!("{name} wants to learn {}. Which move should it forget?", move_name(data, *new_id)),
        Mode::List if team.picked.is_some() => "Move to where?".into(),
        // gText_ChoosePokemon (strings.c 309): the line of the list and of the script's chooser.
        Mode::List | Mode::Choose => "Choose a POKéMON.".into(),
        Mode::Actions(_) => format!("Do what with {name}?"),
        // Up and down move the highlighted move here, so the way to the other Pokemon is said (SU-1).
        Mode::Summary(2) if team.swapping.is_some() => "Switch which?".to_string(),
        Mode::Summary(2) => format!("{name}'s moves. INFO or SKILLS: Up / Down change POKéMON."),
        Mode::Summary(1) if team.judge => format!("The JUDGE rates each of {name}'s stats."),
        Mode::Summary(_) => format!("{name}'s summary."),
        Mode::Name(_) => format!("{name}'s nickname?"),
        Mode::Remember(_) => format!("Which move should {name} remember?"),
        Mode::Forget(_) => "Which move should be forgotten?".into(),
        Mode::MovesMenu(_) => format!("Do what with {name}'s moves?"),
        // FireRed's question (FuchsiaCity_House3_Text_MonsMoveShouldBeForgotten).
        Mode::ForgetAsk(c, _) => {
            let mv = party.get(team.cursor).and_then(|m| team_screen::known_slots(m).get(*c).map(|s| move_name(data, m.moves[*s]))).unwrap_or_default();
            format!("Hm! {name}'s {mv}? That move should be forgotten?")
        }
    }
}

/// The panel's lines for the highlighted Pokémon (also what `Shown` records).
pub(super) fn panel_lines(team: &Team, data: &Data, m: &Pokemon, player: &str) -> Vec<String> {
    let mut out = vec![format!("{} Lv{}", super::battle_screen::party_name_of(data, m), m.level), format!("HP {}/{}", m.hp, m.stats[0])];
    match &team.mode {
        Mode::Summary(0) => {
            let mut kind = firered_native_prototype::forms::full_name(&team_screen::species_name(data, m.species), m.form);
            if let Some(letter) = firered_native_prototype::fr_forms::unown::letter_of(data, m) {
                kind = format!("{kind} {}", firered_native_prototype::fr_forms::unown::chip(letter));
            }
            let dex = data.kind_row(m.species, m.form).map_or(0, |s| s.dex);
            out.push(format!("No. {dex:03} {kind}"));
            // The original trainer: the player for every Pokemon caught, given or bought; the other trainer's name for one from an in-game trade.
            out.push(format!("OT {}  IDNo. {:05}", m.ot_name_or(player), m.ot_id & 0xFFFF));
            out.push(format!("{} nature.", nature(data, m)));
        }
        Mode::Summary(1) => {
            for (label, v) in ["ATTACK", "DEFENSE", "SP. ATK", "SP. DEF", "SPEED"].iter().zip([m.stats[1], m.stats[2], m.stats[4], m.stats[5], m.stats[3]]) {
                out.push(format!("{label} {v}"));
            }
            let (_, next) = experience(data, m);
            out.push(format!("EXP. POINTS {}", m.experience));
            out.push(format!("NEXT LV. {next}"));
            let (name, line) = ability(data, m);
            out.push(format!("{name}: {line}"));
        }
        // MOVES (SU-2): the known moves with their PP, then the highlighted one's POWER, ACCURACY and FireRed's line.
        Mode::Summary(_) | Mode::MovesMenu(_) | Mode::Forget(_) | Mode::ForgetAsk(..) => {
            let slots = team_screen::known_slots(m);
            for slot in &slots {
                out.push(format!("{}  PP {}/{}", move_name(data, m.moves[*slot]), m.pp[*slot], max_pp(data, m, *slot)));
            }
            if let Some(slot) = slots.get(highlighted(team, slots.len())) {
                let id = m.moves[*slot];
                let (power, accuracy) = power_accuracy(data, id);
                out.push(format!("POWER {power}  ACCURACY {accuracy}"));
                out.push(data.text.move_description(id).unwrap_or_default().to_string());
            }
        }
        // REMEMBER MOVES: each move it can remember, its numbers, and whether the battles run it yet.
        Mode::Remember(_) => {
            for id in super::team_screen::remember_list(team, data, m) {
                let (power, accuracy) = power_accuracy(data, id);
                out.push(format!("{}  PP {}  POWER {power}  ACCURACY {accuracy}", move_name(data, id), data.moves.get(&id).map_or(0, |x| x.pp)));
            }
        }
        // "Forget which move?" for a move being learned: the five cards, then the focused one's details and the NEW one's.
        Mode::Teach(new_id, cursor) | Mode::RememberForget(new_id, cursor) => {
            let cards = forget_cards(data, m, *new_id);
            let cursor = *cursor;
            out.extend(cards.iter().map(ForgetCard::words));
            let compare = forget_compare(data, m, *new_id, cursor);
            out.push(compare.forget.as_ref().map_or_else(|| compare.kept.clone(), |f| format!("{}  {}  {}  {}", f.name, f.numbers(), t::TYPE_NAMES[f.ty.min(18)], f.line)));
            out.push(format!("{}  {}  {}  {}", compare.learn.name, compare.learn.numbers(), t::TYPE_NAMES[compare.learn.ty.min(18)], compare.learn.line));
        }
        _ => {
            for slot in (0..4).filter(|s| m.moves[*s] != 0) {
                out.push(format!("{}  PP {}/{}", move_name(data, m.moves[slot]), m.pp[slot], max_pp(data, m, slot)));
            }
        }
    }
    out
}

/// A move's category chip under the split (BL-2989 G2): its word and colour, or none with the split off. E-2b: the
/// class is the rules' own (Modern's table, battle::category, as the battle plays it), whatever battle came before.
fn category_chip(data: &Data, id: u16, split: bool) -> Option<(&'static str, Color)> {
    use firered_native_prototype::battle::Category;
    if !split {
        return None;
    }
    let key = data.ids.iter().find(|(k, v)| **v == id && k.starts_with("MOVE_")).map(|(k, _)| k.clone())?;
    Some(match firered_native_prototype::battle::category(&key)? {
        Category::Physical => ("PHYSICAL", t::CATEGORY_PHYSICAL),
        Category::Special => ("SPECIAL", t::CATEGORY_SPECIAL),
        Category::Status => ("STATUS", t::CATEGORY_STATUS),
    })
}

/// Text on the header's accent fill.
fn kit_on_header(accent: Accent) -> Color {
    accent.text()
}

/// Draws the screen while it is open; redraws when what it shows changes.
#[allow(clippy::too_many_arguments)]
/// The key a party slot's picture is kept under (start_menu.rs): the kind's model, or "egg".
fn slot_key(data: &Data, m: &Pokemon) -> String {
    if m.is_egg { "egg".to_string() } else { super::models::pokemon_key(data, m) }
}

pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<PokemonScreen>,
    team: Res<Team>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    portraits: Res<portraits::Portraits>,
    battle: Res<super::battle_screen::Screen>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    server: Res<AssetServer>,
    time: Option<Res<Time>>,
    prefs: Res<super::Preferences>,
) {
    let screen = &mut *screen;
    if !team.open {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.hp_shown = HpShown::default();
        screen.frame_time = 0.;
        screen.drawn = None;
        screen.shown = Shown::default();
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let party = &session.state.party;
    let Some(m) = party.get(team.cursor.min(party.len().saturating_sub(1))) else { return };
    let data = &session.data;
    let pad_ui = pad.shows_pad();
    let lead = party.iter().position(|p| p.hp > 0);
    let rules = session.state.rules();
    let judge_ready = firered_native_prototype::judge::unlocked(&session.state);
    let on_skills = matches!(team.mode, Mode::Summary(1));
    let teaching = teaching_move(&team, data, m, rules);
    let shown = Shown {
        cards: party
            .iter()
            .enumerate()
            .map(|(i, p)| (super::battle_screen::party_name_of(data, p), p.hp == 0, lead == Some(i), i == team.cursor, team.picked == Some(i)))
            .collect(),
        panel: panel_lines(&team, data, m, session.state.player_name()),
        // The line says what was done once the bars have run (a SOFTBOILED's two bars, one after the other).
        help: team.note.clone().filter(|_| screen.hp_shown.soft.is_none()).unwrap_or_else(|| help(&team, data, party)),
        prompts: prompts(&team, pad_ui, &pad, rules, judge_ready, !m.is_egg, team_screen::known_slots(m).len()),
        judge: if on_skills && team.judge && judge_ready {
            firered_native_prototype::judge::STAT_LABELS.iter().zip(firered_native_prototype::judge::words(m.ivs)).map(|(label, word)| (label.to_string(), word.to_string())).collect()
        } else {
            Vec::new()
        },
        chart: if on_skills && rules.modern_extras() { chart_spokes(m, team.judge && judge_ready) } else { Vec::new() },
        chart_label: if on_skills && rules.modern_extras() { firered_native_prototype::judge::Chart::of(team.judge && judge_ready).label() } else { "" },
        pokerus: party.iter().map(|p| pokerus_word(p.pokerus)).collect(),
    };
    let swapping = team.swapping;
    // Whole game frames since the last draw (TICK_HZ at the game's speed, as the field counts its own): the party menu's tasks run once a frame.
    screen.frame_time += time.map_or(0., |t| t.delta_secs_f64()) * f64::from(prefs.game_speed.max(1));
    let mut frames = 0u32;
    while screen.frame_time >= 1. / firered_native_prototype::TICK_HZ {
        screen.frame_time -= 1. / firered_native_prototype::TICK_HZ;
        frames += 1;
    }
    let (hps, moving) = screen.hp_shown.step(&party.iter().map(|p| (p.species, p.hp, p.stats[0])).collect::<Vec<_>>(), frames, team.soft_run);
    let state = format!("{shown:?} {swapping:?} {hps:?} {moving} {:?} {:?} {} {}", team.mode, team.actions, portraits.done, party.iter().map(|p| format!("{}/{}/{}", p.species, p.held_item, p.follows)).collect::<Vec<_>>().join(","));
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let runnable = super::battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Flame;
    let cards: Vec<(CardInfo, CardState)> = party
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let info = CardInfo {
                name: super::battle_screen::party_name_of(data, p),
                level: p.level,
                hp: hps[i],
                max_hp: p.stats[0],
                gender: start_menu::gender(data, p),
                // GetMonAilment (party_menu.c 1755-1768): FNT, a status, else PKRS (JE-6).
                status: card_status(p),
                portrait: Some(portraits.picture_of(&server, i, &slot_key(data, p))),
                // A move tutor's chooser marks each card ABLE or NOT ABLE (party_menu.c, CanLearnTutorMove), as FireRed's boxes do.
                tag: match verdict(&team, data, p, rules) {
                    Some(word) => Some(word),
                    // FP-1: a small FOLLOWING chip on the card of the Pokemon that walks behind the player. The top card needs no FIRST tag.
                    None => (p.follows && rules.following_pokemon()).then_some("FOLLOWING"),
                },
                held: firered_native_prototype::held_items::mark(data, p.held_item),
            };
            let info = if p.is_egg { super::ui_parts::egg_card(info, portraits.egg_icon()) } else { info };
            let state = if team.picked == Some(i) {
                CardState::PickedUp
            } else if p.hp == 0 && !p.is_egg && i == team.cursor {
                CardState::FaintedSelected
            } else if p.hp == 0 && !p.is_egg {
                CardState::Fainted
            } else if i == team.cursor {
                CardState::Selected
            } else {
                CardState::Normal
            };
            (info, state)
        })
        .collect();
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Pokemon, "POKéMON", |r| {
                // BR-9: an egg's summary is one page, with no tabs (FireRed's egg summary has no pages).
                if let (Mode::Summary(page), false) = (&team.mode, m.is_egg) {
                    let (lb, rb) = if pad_ui { (pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)) } else { ("Q", "E") };
                    parts::tabs(r, &kit, accent, &PAGES, *page, lb, rb);
                }
            });
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                // The six cards.
                body.spawn(Node { width: px(t::CARD_W), flex_shrink: 0., flex_direction: FlexDirection::Column, row_gap: px(t::GAP_CARDS), ..default() }).with_children(|col| {
                    // The cards that fit above the text box, the window sliding with the cursor (list_window.rs): the box's Summary steps
                    // through a whole box, which is taller than the screen, and a taller column would push the panel's bottom off it.
                    let height = super::list_window::layout_height(window.width(), window.height());
                    let at_once = super::list_window::rows_shown(height, cards.len(), t::CARD_H, t::GAP_CARDS);
                    let top = super::list_window::window_top(team.cursor, at_once, cards.len());
                    let (above, below) = super::list_window::hints(top, at_once, cards.len());
                    if let Some(h) = above {
                        col.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                    }
                    for (info, state) in cards.iter().skip(top).take(at_once) {
                        parts::card(col, &kit, info, *state, accent);
                    }
                    if let Some(h) = below {
                        col.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                    }
                });
                // The panel for the highlighted Pokémon.
                parts::panel(
                    body,
                    Node { flex_grow: 1., padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
                    |p| {
                        if let Mode::Name(entry) = &team.mode {
                            parts::text_entry(p, &kit, entry, accent, Some(portraits.picture_of(&server, team.cursor, &slot_key(data, m))));
                            return;
                        }
                        // BR-9: an egg's panel is its name and FireRed's two lines (how long it will be, where it came from): no level, HP, moves or item.
                        if m.is_egg {
                            p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                                parts::big_disc(top, &kit, Some(portraits.picture_of(&server, team.cursor, &slot_key(data, m))));
                                top.spawn(kit.text(t::DETAIL_NAME, "EGG", t::INK));
                            });
                            p.spawn(kit.text(t::BODY, firered_native_prototype::breeding::hatch_line(data, m.friendship), t::INK));
                            p.spawn(kit.text(t::BODY_SMALL, firered_native_prototype::breeding::origin_line(data), t::INK_SOFT));
                            return;
                        }
                        // The name, types, HP, item and experience: beside the portrait, or in SKILLS's right column over the EV chart.
                        let identity = |id: &mut ChildSpawnerCommands| {
                                id.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|n| {
                                    n.spawn(kit.text(t::DETAIL_NAME, super::battle_screen::party_name_of(data, m), t::INK));
                                    if let Some(g) = start_menu::gender(data, m) {
                                        parts::gender_chip(n, &kit, g);
                                    }
                                    // SH-6: the shiny mark, a small red star.
                                    if m.is_shiny() {
                                        parts::shiny_chip(n, &kit);
                                    }
                                    // FV-11: the form's word beside the name.
                                    if let Some(word) = firered_native_prototype::forms::chip(m.form) {
                                        parts::form_chip(n, &kit, word);
                                    }
                                    // An UNOWN's letter beside its name (fr_forms::unown).
                                    if let Some(letter) = firered_native_prototype::fr_forms::unown::letter_of(data, m) {
                                        parts::form_chip(n, &kit, &firered_native_prototype::fr_forms::unown::chip(letter));
                                    }
                                    // FireRed's summary shows the status icon beside the name (shorter than the name's line: no move).
                                    if let Some(word) = firered_native_prototype::pokerus::ailment(m.hp, m.status, m.pokerus) {
                                        parts::status_badge(n, kit.fonts, word, t::CARD_BADGE_H);
                                    }
                                    // The cured mark (pokemon_summary_screen.c 4684-4742, pokerus_cured): it has had POKeRUS and has none now.
                                    if firered_native_prototype::pokerus::mark(m.pokerus) == firered_native_prototype::pokerus::Mark::Cured {
                                        parts::small_chip(n, &kit, "PKRS CURED", t::INK_SOFT);
                                    }
                                    n.spawn(kit.text(t::DETAIL_NUMBER, format!("Lv{}", m.level), t::INK_SOFT));
                                });
                                id.spawn(Node { column_gap: px(t::CHIP_GAP), ..default() }).with_children(|ty| {
                                    for x in types_of(data, m.species, m.form) {
                                        parts::type_chip(ty, &kit, x);
                                    }
                                });
                                // The reminder folds the stats lines away (its picture is small, D-590).
                                if !matches!(team.mode, Mode::Remember(_)) {
                                id.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|hp| {
                                    hp.spawn(kit.text(t::NUMBER, "HP", t::INK_SOFT));
                                    parts::hp_bar(hp, m.hp, m.stats[0], None);
                                    hp.spawn(kit.text(t::NUMBER, format!("{}/{}", m.hp, m.stats[0]), t::INK));
                                });
                                // The held item (FireRed's summary: ITEM, under the experience), or NONE.
                                id.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|it| {
                                    it.spawn(kit.text(t::NUMBER, "ITEM", t::INK_SOFT));
                                    it.spawn(kit.text(t::NUMBER, held_name(data, m), t::INK));
                                });
                                let (share, next) = experience(data, m);
                                id.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|xp| {
                                    xp.spawn(kit.text(t::NUMBER, "EXP", t::INK_SOFT));
                                    parts::exp_bar(xp, share, None);
                                    xp.spawn(kit.text(t::NUMBER, format!("{next} to Lv{}", m.level.saturating_add(1).min(100)), t::INK));
                                });
                                }
                        };
                        // SKILLS with the EV chart (JE-3): the portrait over the stats on the left, and the right column is the identity, the
                        // ability and the chart, large and centred in what is left, so every line clears the help bar.
                        if matches!(team.mode, Mode::Summary(1)) && !shown.chart.is_empty() {
                            let lines = &shown.panel[2..];
                            p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), flex_grow: 1., ..default() }).with_children(|cols| {
                                cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::SKILLS_DISC_GAP), flex_shrink: 0., ..default() }).with_children(|left| {
                                    parts::big_disc(left, &kit, Some(portraits.picture_of(&server, team.cursor, &slot_key(data, m))));
                                    left.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::SKILLS_STAT_GAP), ..default() }).with_children(|grid| {
                                        for (label, value) in skill_pairs(m.hp, m.stats[0], &lines[..lines.len().min(7)]) {
                                            let change = nature_change(data, m, &label);
                                            // JE-1: under the JUDGE a stat shows the word its IV gets, never the number.
                                            let value = shown.judge.iter().find(|(l, _)| *l == label).map_or(value, |(_, word)| word.clone());
                                            pair_row(grid, &kit, label, value, Val::Auto, change);
                                        }
                                    });
                                });
                                cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|right| {
                                    right.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|id| identity(id));
                                    if let Some(line) = lines.get(7) {
                                        let (name, said) = ability_parts(line);
                                        parts::ability_card(right, &kit, name, said);
                                    }
                                    right.spawn(Node { flex_grow: 1., justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|mid| {
                                        let chart_of = firered_native_prototype::judge::Chart::of(!shown.judge.is_empty());
                                        ev_chart(mid, &kit, chart_of, chart_of.values(m.ivs, m.evs))
                                    });
                                });
                            });
                            return;
                        }
                        // "Forget which move?" has no picture: the five moves and the compare panel need the panel's height.
                        if matches!(team.mode, Mode::Teach(..) | Mode::RememberForget(..)) {
                            p.spawn(kit.text(t::DETAIL_NAME, super::battle_screen::party_name_of(data, m), t::INK));
                        } else {
                            let size = if teaching.is_some() {
                                t::COMPACT_DISC
                            } else if matches!(team.mode, Mode::Remember(_)) {
                                // The list wins the space (D-590): the picture shrinks, never under REMINDER_DISC_MIN, and the stats lines fold away.
                                super::list_window::reminder_disc(super::list_window::layout_height(window.width(), window.height()))
                            } else {
                                disc_size(&team.mode)
                            };
                            p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                                parts::big_disc_sized(top, &kit, Some(portraits.picture_of(&server, team.cursor, &slot_key(data, m))), size);
                                top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|id| identity(id));
                            });
                        }
                        // The lower half: moves and actions, or a Summary page.
                        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., min_height: px(0.), overflow: Overflow::clip(), ..default() }).with_children(|low| {
                            let lines = &shown.panel[2..];
                            match team.mode {
                                // Moves: a type chip, the move's name and its PP.
                                Mode::List | Mode::Actions(_) | Mode::ItemMenu(_) | Mode::MailMenu(_) | Mode::HmMenu(_) | Mode::SwitchAsk(_) | Mode::MailSend(_) | Mode::MailLose(_) | Mode::MailWriting | Mode::Choose | Mode::UseItem | Mode::TeachAsk(_) | Mode::TeachStop(_) => {
                                    // The move being taught, above the Pokemon's own: its type, class, name, numbers and FireRed's line.
                                    if let Some(id) = teaching {
                                        let (power, accuracy) = power_accuracy(data, id);
                                        low.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|r| {
                                            parts::small_chip(r, &kit, "TEACHING", t::GOLD);
                                            parts::type_chip(r, &kit, move_type(data, id));
                                            if let Some((word, colour)) = category_chip(data, id, rules.split) {
                                                parts::small_chip(r, &kit, word, colour);
                                            }
                                            r.spawn(kit.text(t::ROW_NAME, move_name(data, id), t::INK));
                                            r.spawn(Node { flex_grow: 1., ..default() });
                                            r.spawn(kit.text(t::NUMBER, format!("POWER {power}  ACCURACY {accuracy}"), t::INK_SOFT));
                                        });
                                        low.spawn(kit.text(t::BODY_SMALL, data.text.move_description(id).unwrap_or_default().to_string(), t::INK_SOFT));
                                    }
                                    for slot in team_screen::known_slots(m) {
                                        let id = m.moves[slot];
                                        low.spawn(Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), ..default() }).with_children(|r| {
                                            parts::type_chip(r, &kit, move_type(data, id));
                                            if let Some((word, colour)) = category_chip(data, id, rules.split) {
                                                parts::small_chip(r, &kit, word, colour);
                                            }
                                            r.spawn(kit.text(t::ROW_NAME, move_name(data, id), t::INK));
                                            r.spawn(Node { flex_grow: 1., ..default() });
                                            r.spawn(kit.text(t::NUMBER, format!("PP {}/{}", m.pp[slot], max_pp(data, m, slot)), t::pp_colour(t::pp_state(m.pp[slot], max_pp(data, m, slot)), false, t::INK)));
                                        });
                                    }
                                }
                                // MOVES (SU-2) and what opens from it: the four moves with type and PP, the highlighted one
                                // marked and, under them, its POWER, ACCURACY and FireRed's line. MOVE MEMORY's small menu
                                // (SU-3) stands over the right of the rows.
                                Mode::Summary(2) | Mode::MovesMenu(_) | Mode::Forget(_) | Mode::ForgetAsk(..) => {
                                    let slots = team_screen::known_slots(m);
                                    let hl = highlighted(&team, slots.len());
                                    for (k, slot) in slots.iter().enumerate() {
                                        let id = m.moves[*slot];
                                        low.spawn((
                                            Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), padding: UiRect::axes(px(t::MOVE_ROW_PAD.0), px(t::MOVE_ROW_PAD.1)), ..default() },
                                            BackgroundColor(if team.swapping == Some(k) { accent.main().with_alpha(0.35) } else if k == hl { t::PAPER_2 } else { Color::NONE }),
                                            BorderRadius::all(px(t::MOVE_ROW_PAD.0)),
                                        ))
                                        .with_children(|r| {
                                            parts::type_chip(r, &kit, move_type(data, id));
                                            if let Some((word, colour)) = category_chip(data, id, rules.split) {
                                                parts::small_chip(r, &kit, word, colour);
                                            }
                                            r.spawn(kit.text(t::ROW_NAME, move_name(data, id), t::INK));
                                            r.spawn(Node { flex_grow: 1., ..default() });
                                            r.spawn(kit.text(t::NUMBER, format!("PP {}/{}", m.pp[*slot], max_pp(data, m, *slot)), t::pp_colour(t::pp_state(m.pp[*slot], max_pp(data, m, *slot)), false, t::INK)));
                                        });
                                    }
                                    if let [numbers, line] = &lines[slots.len().min(lines.len())..] {
                                        low.spawn(kit.text(t::ROW_NAME, numbers.replace("  ", "   "), t::INK));
                                        low.spawn(kit.text(t::BODY_SMALL, line.clone(), t::INK_SOFT));
                                    }
                                    if let Mode::MovesMenu(cursor) = team.mode {
                                        // The shared list part's own look (ui_parts::choice_panel), over the right of the rows.
                                        let rows: Vec<(String, String)> = team_screen::MOVES_MENU.iter().map(|l| (l.to_string(), String::new())).collect();
                                        let view = parts::ListView { rows: &rows, columns: 1, first: 0, shown: rows.len(), cursor, arrows: (false, false) };
                                        parts::choice_panel(low, &kit, &view, accent, (percent(t::MOVES_MENU_LEFT), px(0.)), (), |_| ());
                                    }
                                }
                                // REMEMBER MOVES: the list as rows, the highlighted move's line under it.
                                Mode::Remember(cursor) => {
                                    let list = team_screen::remember_list(&team, data, m);
                                    if list.is_empty() {
                                        low.spawn(kit.text(t::BODY, "There are no moves to remember.", t::INK_SOFT));
                                    }
                                    // The rows that fit the panel above the text box (list_window.rs), the window sliding with the cursor.
                                    let height = super::list_window::layout_height(window.width(), window.height());
                                    let fixed = super::list_window::reminder_fixed(height);
                                    let at_once = super::list_window::rows_in(super::list_window::panel_room(height, fixed), list.len(), t::ROW_H, t::CARD_ROW_GAP);
                                    let top = super::list_window::window_top(cursor, at_once, list.len());
                                    let (above, below) = super::list_window::hints(top, at_once, list.len());
                                    if let Some(h) = above {
                                        low.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                                    }
                                    for (k, id) in list.iter().enumerate().skip(top).take(at_once) {
                                        let can = runnable.contains(id);
                                        let word = category_chip(data, *id, rules.split).map(|(w, _)| format!("{w}  ")).unwrap_or_default();
                                        let count = if can { format!("{word}PP {}", data.moves.get(id).map_or(0, |x| x.pp)) } else { "NOT YET".into() };
                                        parts::list_row(low, &kit, super::ui_icons::Icon::Tm, &move_name(data, *id), &count, k == cursor, accent, t::REMEMBER_ROW_W);
                                    }
                                    if let Some(h) = below {
                                        low.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                                    }
                                    if let Some(id) = list.get(cursor) {
                                        low.spawn(kit.text(t::BODY_SMALL, data.text.move_description(*id).unwrap_or_default().to_string(), t::INK_SOFT));
                                    }
                                }
                                Mode::Teach(new_id, cursor) | Mode::RememberForget(new_id, cursor) => {
                                    // The four old moves and the NEW one as the MOVES page's rows, the focused one marked; "do not learn" is B, or A on NEW.
                                    let ids = [m.moves[0], m.moves[1], m.moves[2], m.moves[3], new_id];
                                    // The rows that fit above the text box with the compare panel under them (list_window.rs), the window sliding with the cursor.
                                    let height = super::list_window::layout_height(window.width(), window.height());
                                    let at_once = super::list_window::rows_in(super::list_window::panel_room(height, super::list_window::forget_fixed()), ids.len(), super::list_window::move_row_h(), t::CARD_ROW_GAP);
                                    let first = super::list_window::window_top(cursor, at_once, ids.len());
                                    let (above, below) = super::list_window::hints(first, at_once, ids.len());
                                    if let Some(h) = above {
                                        low.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                                    }
                                    for (k, id) in ids.iter().enumerate().skip(first).take(at_once) {
                                        let new = k == 4;
                                        low.spawn((
                                            Node { align_items: AlignItems::Center, column_gap: px(t::CHIP_GAP), padding: UiRect::axes(px(t::MOVE_ROW_PAD.0), px(t::MOVE_ROW_PAD.1)), ..default() },
                                            BackgroundColor(if k == cursor { t::PAPER_2 } else if new { t::GOLD.with_alpha(0.28) } else { Color::NONE }),
                                            BorderRadius::all(px(t::MOVE_ROW_PAD.0)),
                                        ))
                                        .with_children(|r| {
                                            parts::type_chip(r, &kit, move_type(data, *id));
                                            if let Some((word, colour)) = category_chip(data, *id, rules.split) {
                                                parts::small_chip(r, &kit, word, colour);
                                            }
                                            r.spawn(kit.text(t::ROW_NAME, move_name(data, *id), t::INK));
                                            r.spawn(Node { flex_grow: 1., ..default() });
                                            let count = if new {
                                                if k == cursor { "DO NOT LEARN".to_string() } else { format!("PP {0}/{0}", data.moves.get(id).map_or(0, |x| x.pp)) }
                                            } else {
                                                format!("PP {}/{}", m.pp[k], max_pp(data, m, k))
                                            };
                                            let colour = if new { t::INK } else { t::pp_colour(t::pp_state(m.pp[k], max_pp(data, m, k)), false, t::INK) };
                                            r.spawn(kit.text(t::NUMBER, count, colour));
                                        });
                                    }
                                    if let Some(h) = below {
                                        low.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                                    }
                                    // One compare panel: FORGET the focused old move, LEARN the new one, two aligned columns.
                                    let compare = forget_compare(data, m, new_id, cursor);
                                    low.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), margin: UiRect::top(px(t::CARD_ROW_GAP)), ..default() }).with_children(|cols| {
                                        compare_column(cols, &kit, "FORGET", compare.forget.as_ref(), &compare.kept);
                                        compare_column(cols, &kit, "LEARN", Some(&compare.learn), "");
                                    });
                                }
                                Mode::UseMove(cursor) => {
                                    for slot in 0..4 {
                                        let id = m.moves[slot];
                                        if id != 0 {
                                            parts::list_row(low, &kit, super::ui_icons::Icon::Tm, &move_name(data, id), &format!("PP {}/{}", m.pp[slot], max_pp(data, m, slot)), slot == cursor, accent, t::REMEMBER_ROW_W);
                                        }
                                    }
                                }
                                // INFO (BL-3025 point 1): each fact as a label and its value, one per row.
                                Mode::Summary(0) => {
                                    // KIND, the longest value, has a row to itself; the rest stand two to a row, so the page is five rows, not eight.
                                    low.spawn(Node { width: percent(100.), flex_wrap: FlexWrap::Wrap, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|grid| {
                                        for (i, (label, value)) in info_pairs(data, m, session.state.player_name(), rules.wild_size()).into_iter().enumerate() {
                                            info_row(grid, &kit, label, value, if i == 0 { percent(100.) } else { percent(50.) });
                                        }
                                    });
                                }
                                // SKILLS (BL-3025 point 1): HP and the five stats, then experience, as label and number
                                // pairs in two even columns; the ability under them.
                                Mode::Summary(1) => {
                                    // The stats on the left, the EV chart beside them (JE-3, Modern only).
                                    low.spawn(Node { column_gap: px(t::SKILLS_COLUMN_GAP), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                                        row.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1., row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|left| {
                                            // The two columns have a gap between them, so a value is never read as the next label's.
                                            left.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(t::CARD_ROW_GAP), column_gap: px(t::SKILLS_COLUMN_GAP), ..default() }).with_children(|grid| {
                                                for (label, value) in skill_pairs(m.hp, m.stats[0], &lines[..lines.len().min(7)]) {
                                                    let change = nature_change(data, m, &label);
                                                    // JE-1: under the JUDGE a stat shows the word its IV gets, never the number.
                                                    let value = shown.judge.iter().find(|(l, _)| *l == label).map_or(value, |(_, word)| word.clone());
                                                    pair_row(grid, &kit, label, value, percent(47.), change);
                                                }
                                            });
                                            if let Some(line) = lines.get(7) {
                                                let (name, said) = ability_parts(line);
                                                parts::ability_card(left, &kit, name, said);
                                            }
                                        });
                                        if !shown.chart.is_empty() {
                                            let chart_of = firered_native_prototype::judge::Chart::of(!shown.judge.is_empty());
                                            ev_chart(row, &kit, chart_of, chart_of.values(m.ivs, m.evs));
                                        }
                                    });
                                }
                                _ => {
                                    for line in lines {
                                        low.spawn(kit.text(t::BODY, line.clone(), t::INK));
                                    }
                                }
                            }
                        });
                        if let Mode::ItemMenu(i) = team.mode {
                            p.spawn(parts::choice_node(team_screen::ACTIONS_SHAPE)).with_children(|r| {
                                for (k, label) in team_screen::ITEM_MENU.iter().enumerate() {
                                    parts::panel_button_with(r, &kit, label, k == i, accent, (Button, team_screen::Hit(k)));
                                }
                            });
                        } else if let Mode::MailMenu(i) = team.mode {
                            p.spawn(parts::choice_node(team_screen::ACTIONS_SHAPE)).with_children(|r| {
                                for (k, label) in team_screen::MAIL_MENU.iter().enumerate() {
                                    parts::panel_button_with(r, &kit, label, k == i, accent, (Button, team_screen::Hit(k)));
                                }
                            });
                        } else if let Mode::HmMenu(i) = team.mode {
                            p.spawn(parts::choice_node(firered_native_prototype::list_move::Shape::Column)).with_children(|r| {
                                for (k, field_move) in team.hm_moves.iter().enumerate() {
                                    parts::panel_button_with(r, &kit, firered_native_prototype::field_move::FIELD_MOVES[*field_move].1, k == i, accent, (Button, team_screen::Hit(k)));
                                }
                            });
                        } else if let Mode::TeachAsk(yes) | Mode::TeachStop(yes) | Mode::ForgetAsk(_, yes) | Mode::SwitchAsk(yes) | Mode::MailSend(yes) | Mode::MailLose(yes) = team.mode {
                            p.spawn(parts::choice_node(firered_native_prototype::list_move::YES_NO)).with_children(|r| {
                                parts::panel_button(r, &kit, "YES", yes, accent);
                                parts::panel_button(r, &kit, "NO", !yes, accent);
                            });
                        } else if !matches!(team.mode, Mode::Summary(_) | Mode::MovesMenu(_) | Mode::Forget(_) | Mode::Remember(_) | Mode::RememberForget(..) | Mode::Choose | Mode::UseItem | Mode::UseMove(_) | Mode::Teach(..) | Mode::MailWriting) {
                            p.spawn(parts::choice_node(team_screen::ACTIONS_SHAPE)).with_children(|r| {
                                for (i, a) in team.list().iter().enumerate() {
                                    parts::panel_button_with(r, &kit, a.label(), team.mode == Mode::Actions(i), accent, (Button, team_screen::Hit(i)));
                                }
                            });
                        }
                    },
                );
            });
            // FireRed's Summary has no text box: nothing covers the panel there, unless it has something to say (a note).
            if !matches!(team.mode, Mode::Summary(_)) || team.note.is_some() {
                parts::help_line(root, &kit, &shown.help);
            }
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    screen.root = Some(root);
    screen.shown = shown;
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The owner's find of 2026-12-07 ("healing with an item like potion in bag ... just jumps to full"): on the party screen a card's HP that
    /// rises runs up from the HP it showed over several frames at FireRed's pace (one HP a frame, ending exactly on the new value); HP that
    /// falls, a new Pokemon in the slot and a first sight show at once. Every heal source reaches the card as an HP rise, so one rule serves
    /// a POTION, a REVIVE, an ETHER-less heal from a script, or a Pokemon Center's.
    /// C06 team-use-healed: on the frame a heal is given, the cards have not stepped yet (`hp_rising` is false, the bar shows the old HP), so
    /// the screen says it is behind the party until its step has taken the new HP in; a picture taken before that shows 1/14 beside 14/14.
    #[test]
    fn the_screen_is_behind_the_party_until_its_step_took_the_new_hp_in() {
        let mut screen = PokemonScreen::default();
        assert!(!screen.hp_behind(&[(19, 1)]), "before its first step the screen has no slots to compare");
        screen.hp_shown.step(&[(19, 1, 14)], 1, None);
        assert!(!screen.hp_behind(&[(19, 1)]) && !screen.hp_rising());
        assert!(screen.hp_behind(&[(19, 14)]) && !screen.hp_rising(), "the heal is given: behind, though no bar is rising yet");
        let mut frames = 0;
        while screen.hp_behind(&[(19, 14)]) || screen.hp_rising() {
            screen.hp_shown.step(&[(19, 14, 14)], 1, None);
            frames += 1;
            assert!(frames < 60, "the bar ends on the new HP");
        }
        assert_eq!(screen.hp_shown.seen, vec![(19, 14)]);
    }

    #[test]
    fn a_cards_hp_runs_up_when_it_rises_and_drops_at_once() {
        let mut h = HpShown::default();
        assert_eq!(h.step(&[(25, 10, 100), (4, 50, 100)], 1, None).0, vec![10, 50], "a first sight shows at once");
        // A POTION: 10 -> 30 on slot 0. The use frame shows the old 10 (ResetHPTaskData, party_menu.c 4514-4515); then one HP a frame
        // (Task_PartyMenuModifyHP, party_menu.c 1678), the 20th frame after the use showing 30.
        let mut seen = Vec::new();
        for _ in 0..60 {
            let (v, moving) = h.step(&[(25, 30, 100), (4, 50, 100)], 1, None);
            seen.push(v[0]);
            assert_eq!(v[1], 50);
            if !moving {
                break;
            }
        }
        assert_eq!(seen, (10..=30).collect::<Vec<u16>>());
        // A hit shows at once; so does another Pokemon in the slot.
        assert_eq!(h.step(&[(25, 12, 100), (4, 50, 100)], 1, None).0[0], 12);
        assert_eq!(h.step(&[(7, 90, 100), (4, 50, 100)], 1, None).0[0], 90);
        // The party menu moves one HP a frame whatever the maximum (party_menu.c 1678): a REVIVE to 20 of 20 from 0. The use frame shows 0
        // and still moves; frames 1 to 19 after it move; the 20th shows 20 and is the first that does not.
        let mut h = HpShown::default();
        h.step(&[(25, 0, 20)], 1, None);
        let frames = (0..200).take_while(|_| h.step(&[(25, 20, 20)], 1, None).1).count();
        assert_eq!(frames, 20, "a REVIVE to 20 of 20 shows 20 on the 20th frame after the use");
    }

    /// SOFTBOILED's two bars, frame by frame from the use (fldeff_softboiled.c 57-66, party_menu.c 1674-1704): the use frame moves nothing;
    /// frames 1 to N take the giver's N (a fifth of its maximum) one HP a frame while the taker holds; frame N + 1 is
    /// Task_SoftboiledRestoreHealth's and moves nothing; from frame N + 2 the taker rises one a frame until it has N or is full.
    #[test]
    fn softboiled_runs_the_givers_bar_then_one_still_frame_then_the_takers() {
        // CHANSEY 100/100 gives 20 to PIKACHU at 5 of 50: after the use 80 and 25.
        let mut h = HpShown::default();
        h.step(&[(113, 100, 100), (25, 5, 50)], 1, None);
        let after = [(113, 80, 100), (25, 25, 50)];
        let mut seen = vec![h.step(&after, 1, Some((1, 0, 1, 100, 5))).0];
        while h.soft.is_some() {
            seen.push(h.step(&after, 1, Some((1, 0, 1, 100, 5))).0);
            assert!(seen.len() < 100, "the bars never ended: {seen:?}");
        }
        let mut want: Vec<Vec<u16>> = vec![vec![100, 5]];
        want.extend((1..=20).map(|k| vec![100 - k, 5]));
        want.push(vec![80, 5]);
        want.extend((1..=20).map(|k| vec![80, 5 + k]));
        assert_eq!(seen, want);
    }

    /// The category chip (BL-2989 G2, design section 3: each move shows its category under the split): under Modern's rule BITE is PHYSICAL and SWIFT SPECIAL
    /// and GROWL STATUS; under FireRed original's none is shown.
    pub(crate) fn a_moves_category_chip_is_shown_only_under_the_split() {
        use firered_native_prototype::core::{Data, Rules};
        let data = Data::source();
        for (rules, chips) in [(Rules::modern(), [Some("PHYSICAL"), Some("SPECIAL"), Some("STATUS")]), (Rules::firered(), [None, None, None])] {
            let got = ["MOVE_BITE", "MOVE_SWIFT", "MOVE_GROWL"].map(|m| category_chip(&data, data.ids[m], rules.split).map(|(word, _)| word));
            assert_eq!(got, chips, "{rules:?}");
        }
        // Design section 6: on every move: under FireRed original none has one, under Modern each of FireRed's moves has one of the three words.
        for (name, id) in data.ids.iter().filter(|(k, v)| k.starts_with("MOVE_") && **v != 0 && data.moves.contains_key(*v)) {
            assert_eq!(category_chip(&data, *id, false), None, "{name} under FireRed original");
            let word = category_chip(&data, *id, true).map(|(word, _)| word);
            assert!(matches!(word, Some("PHYSICAL" | "SPECIAL" | "STATUS")), "{name} under Modern: {word:?}");
        }
    }

    /// MOVE MEMORY (BL-3012, the rules' row): the MOVES page's bar names A as MOVE MEMORY under Modern's rule and has no A prompt under FireRed original's, for a
    /// Pokemon that knows one move and for one that knows several.
    pub(crate) fn the_moves_page_names_move_memory_only_under_the_move_memory_row() {
        use firered_native_prototype::core::Rules;
        let team = Team { mode: super::super::team_screen::Mode::Summary(2), ..Team::default() };
        let pad = super::super::gamepad::Pad::default();
        for known in [1, 4] {
            for pad_ui in [true, false] {
                let has_memory = |rules: Rules| prompts(&team, pad_ui, &pad, rules, false, true, known).iter().any(|(_, what)| what == "MOVE MEMORY");
                assert!(has_memory(Rules::modern()), "Modern: MOVE MEMORY is on offer (known {known}, pad {pad_ui})");
                assert!(!has_memory(Rules::firered()), "FireRed original: no MOVE MEMORY (known {known}, pad {pad_ui})");
            }
        }
    }

    /// NICKNAME has its own button (RT, F on the keyboard) on the list, named in the bar for the device in use, and the bar names it only
    /// for a Pokemon that is not an egg; the button's key is the one the team screen reads.
    #[test]
    fn the_lists_bar_names_nicknames_own_button() {
        use bevy::input::gamepad::GamepadButton as Gb;
        let team = Team::default();
        let pad = super::super::gamepad::Pad::default();
        let rules = firered_native_prototype::core::Rules::modern();
        let nick = |pad_ui: bool, can: bool| prompts(&team, pad_ui, &pad, rules, false, can, 4).into_iter().find(|(_, w)| w == "NICKNAME");
        assert_eq!(nick(true, true), Some((pad.name(Gb::RightTrigger2).to_string(), "NICKNAME".to_string())));
        assert_eq!(nick(false, true).map(|(k, _)| k), Some("F".to_string()));
        assert_eq!(super::super::team_screen::NICKNAME_KEY, KeyCode::KeyF);
        assert_eq!(nick(true, false), None, "an egg cannot be named");
    }

    /// The list's prompt bar names SWITCH on SELECT (View on a pad, N on keys) and, with every cue the list can show, fits the 1280-wide layout
    /// (16:9 and 16:10 both lay out 1280 wide).
    #[test]
    fn the_lists_bar_names_switch_and_fits_the_screen() {
        use bevy::input::gamepad::GamepadButton as Gb;
        let faces: Vec<ttf_parser::Face> = [t::POPPINS_MEDIUM, t::POPPINS_BOLD].iter().map(|f| ttf_parser::Face::parse(f, 0).unwrap()).collect();
        let width = |text: &str, size: f32| -> f32 {
            faces.iter().map(|face| text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / f32::from(face.units_per_em()) * size).fold(0., f32::max)
        };
        let team = Team::default();
        let pad = super::super::gamepad::Pad::default();
        let rules = firered_native_prototype::core::Rules::modern();
        for pad_ui in [true, false] {
            let bar = prompts(&team, pad_ui, &pad, rules, false, true, 4);
            let switch = bar.iter().find(|(_, w)| w == "SWITCH").expect("the list names SWITCH");
            assert_eq!(switch.0, if pad_ui { pad.name(Gb::Select) } else { "N" });
            assert_eq!(super::super::team_screen::SELECT_KEY, KeyCode::KeyN);
            let need: f32 = 2. * t::MARGIN
                + bar.iter().map(|(g, a)| {
                    let glyph = if g.chars().count() == 1 { t::GLYPH } else { t::GLYPH.max(width(g, t::GLYPH_WIDE_TEXT.size) + 2. * t::GLYPH_PAD) };
                    glyph + t::PROMPT_INNER_GAP + width(a, t::PROMPT.size)
                }).sum::<f32>()
                + (bar.len() - 1) as f32 * t::PROMPT_GAP
                + 260.; // the version mark's room at the left end
            assert!(need <= 1280., "the list's bar needs {need} of 1280 (pad {pad_ui})");
        }
        let held = Team { picked: Some(0), ..Team::default() };
        assert!(prompts(&held, true, &pad, rules, false, true, 4).iter().all(|(_, w)| w != "SWITCH"), "a picked-up card shows MOVE HERE, not SWITCH");
    }

    /// The owner's 0.17.0 photos (INFO's WEIGHT on the card's edge, MOVES' last row into the description): on each summary page the
    /// content (the panel's padding, the disc over its rows, the rows) is no taller than the card, at the window sizes the game lays out
    /// (the UI scale makes 1280x720 and 1920x1080 one layout, 1280x800 and 1920x1200 another), and INFO's widest value fits its half row.
    #[test]
    fn every_summary_pages_content_fits_its_card() {
        use super::super::display::ui_scale;
        let line = |ty: t::Type| ty.size * t::DIALOGUE_LINE;
        let row = line(t::BODY).max(line(t::ROW_NAME));
        let rows = |n: f32, gap: f32| n * row + (n - 1.) * gap;
        let info_rows = 1. + (8f32 - 1.) / 2.;
        let info = 2. * t::PANEL_PAD + disc_size(&Mode::Summary(0)) + t::PANEL_ROW_GAP + rows(info_rows.ceil(), t::CARD_ROW_GAP);
        // SKILLS: the disc over its stat rows (eight, two apart), whole in one column.
        // The ability stands under them as a card of its own: the label row (the chip) and two lines of FireRed's line.
        let ability_card = 2. * t::ABILITY_PAD + t::TYPE_CHIP_H.max(line(t::NUMBER)) + t::ABILITY_GAP + 2. * line(t::BODY_SMALL);
        // With the chart the card stands in the right column (identity, card, chart), so the left column is the disc over seven rows;
        // the right column must hold the card and the identity.
        let skills = (2. * t::PANEL_PAD + disc_size(&Mode::Summary(1)) + t::SKILLS_DISC_GAP + rows(7., t::SKILLS_STAT_GAP)).max(2. * t::PANEL_PAD + ability_card + 3. * row);
        // MOVES: four rows (the chip, or the name, and the row's padding), then POWER and ACCURACY and up to three lines of FireRed's line.
        let move_row = t::TYPE_CHIP_H.max(line(t::ROW_NAME)) + 2. * t::MOVE_ROW_PAD.1;
        let moves = 2. * t::PANEL_PAD + disc_size(&Mode::Summary(2)) + t::PANEL_ROW_GAP + 4. * move_row + 3. * t::CARD_ROW_GAP + t::CARD_ROW_GAP + line(t::ROW_NAME) + t::CARD_ROW_GAP + 3. * line(t::BODY_SMALL);
        for (w, h) in [(1280., 720.), (1280., 800.), (1920., 1080.), (1920., 1200.)] {
            let logical_h = h / ui_scale(w, h);
            let card = logical_h - t::HEADER_H - t::SCREEN_TOP_GAP - t::SCREEN_BOTTOM_GAP;
            for (page, content) in [("INFO", info), ("SKILLS", skills), ("MOVES", moves)] {
                assert!(content <= card, "{w}x{h}: {page} is {content} tall in a card {card} tall");
            }
        }
        // INFO's half row: the label, the gap and the widest value, in the game's fonts, inside half the panel's width.
        let faces: Vec<ttf_parser::Face> = [t::POPPINS_MEDIUM, t::POPPINS_BOLD].iter().map(|f| ttf_parser::Face::parse(f, 0).unwrap()).collect();
        let width = |text: &str, size: f32| -> f32 {
            faces.iter().map(|face| text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / f32::from(face.units_per_em()) * size).fold(0., f32::max)
        };
        let half = (1280. - 2. * t::MARGIN - t::CARD_W - t::SCREEN_COLUMN_GAP - 2. * t::PANEL_PAD) / 2.;
        let data = Data::source();
        let widest_ball = (1..=100u16).map(|i| firered_native_prototype::held_items::item_name(&data, i)).max_by(|a, b| width(a, t::ROW_NAME.size).total_cmp(&width(b, t::ROW_NAME.size))).unwrap_or_default();
        for value in [widest_ball.as_str(), "WWWWWWWWWW", "99999", "MODEST", "13'09\" XL", "9999.9 lbs."] {
            let need = t::INFO_LABEL_W + t::PANEL_PAD + width(value, t::ROW_NAME.size);
            assert!(need <= half, "{value:?} needs {need} of the half row's {half}");
        }
    }

    /// The owner's tutor photo: pressing A led to a screen whose rows ran past the card. The teaching chooser (the compact disc, the move being
    /// taught, the four known moves) and "Forget which move?" (the name, five rows, the compare panel with FireRed's line at three rows) are
    /// no taller than the card, at the window sizes the game lays out; and the cards' ABLE / NOT ABLE / LEARNED fit their row.
    #[test]
    fn the_teaching_chooser_and_the_forget_screen_fit_the_card() {
        use super::super::display::ui_scale;
        let line = |ty: t::Type| ty.size * t::DIALOGUE_LINE;
        let move_row = t::TYPE_CHIP_H.max(line(t::ROW_NAME));
        let chooser = 2. * t::PANEL_PAD + t::COMPACT_DISC + t::PANEL_ROW_GAP + (move_row + t::CARD_ROW_GAP + 3. * line(t::BODY_SMALL)) + t::CARD_ROW_GAP + 4. * move_row + 3. * t::CARD_ROW_GAP;
        let pad_row = move_row + 2. * t::MOVE_ROW_PAD.1;
        let compare = line(t::NUMBER) + t::CARD_ROW_GAP + move_row + t::CARD_ROW_GAP + line(t::NUMBER) + t::CARD_ROW_GAP + 3. * line(t::BODY_SMALL);
        let forget = 2. * t::PANEL_PAD + line(t::DETAIL_NAME) + t::PANEL_ROW_GAP + 5. * pad_row + 4. * t::CARD_ROW_GAP + t::CARD_ROW_GAP + t::CARD_ROW_GAP + compare;
        for (w, h) in [(1280., 720.), (1280., 800.), (1920., 1080.), (1920., 1200.)] {
            let card = h / ui_scale(w, h) - t::HEADER_H - t::SCREEN_TOP_GAP - t::SCREEN_BOTTOM_GAP;
            assert!(chooser <= card, "{w}x{h}: the teaching chooser is {chooser} tall in a card {card} tall");
            assert!(forget <= card, "{w}x{h}: FORGET A MOVE is {forget} tall in a card {card} tall");
        }
        let faces: Vec<ttf_parser::Face> = [t::POPPINS_MEDIUM, t::POPPINS_BOLD].iter().map(|f| ttf_parser::Face::parse(f, 0).unwrap()).collect();
        let width = |text: &str, size: f32| -> f32 {
            faces.iter().map(|face| text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / f32::from(face.units_per_em()) * size).fold(0., f32::max)
        };
        let column = t::CARD_W - t::PAD_DISC - t::PAD_END - t::CARD_DISC - t::CARD_GAP;
        let (name, level) = (width("CHARIZARD", t::CARD_NAME.size), width("Lv", t::LEVEL_LABEL.size) + t::LEVEL_GAP + width("100", t::LEVEL.size));
        for word in ["ABLE", "NOT ABLE", "LEARNED"] {
            assert!(width(word, t::VERDICT.size) <= column, "{word} fits the HP row");
            assert!(name + level + t::CHIP_GAP * 2. + t::SMALL_CHIP_H <= column);
        }
    }

    /// The owner's 0.17.0 photo: FIRST + FOLLOWING ran past the card. Every pill a card can carry, with the longest name, a gender sign, a status
    /// badge and a three-digit level, fits the card's text column, in the game's fonts.
    #[test]
    fn every_pill_a_card_can_carry_fits_the_card() {
        let faces: Vec<ttf_parser::Face> = [t::POPPINS_MEDIUM, t::POPPINS_BOLD].iter().map(|f| ttf_parser::Face::parse(f, 0).unwrap()).collect();
        let width = |text: &str, size: f32| -> f32 {
            faces.iter().map(|face| text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / f32::from(face.units_per_em()) * size).fold(0., f32::max)
        };
        let data = Data::source();
        let longest = data.ids.iter().filter(|(k, _)| k.starts_with("SPECIES_")).map(|(_, id)| super::team_screen::species_name(&data, *id)).filter(|n| !n.contains(' ') || n.len() <= 10).max_by(|a, b| width(a, t::CARD_NAME.size).total_cmp(&width(b, t::CARD_NAME.size))).unwrap_or_default();
        let column = t::CARD_W - t::PAD_DISC - t::PAD_END - t::CARD_DISC - t::CARD_GAP;
        let level = width("Lv", t::LEVEL_LABEL.size) + t::LEVEL_GAP + width("100", t::LEVEL.size);
        let badge = t::CARD_BADGE_H * t::BADGE_ASPECT;
        const MIN_BAR: f32 = 80.;
        for tag in ["ABLE", "NOT ABLE", "FOLLOWING"] {
            let chip = width(tag, t::SMALL_CHIP.size) + 2. * t::SMALL_CHIP_PAD;
            // The name row: the name, the sign, the status and the level. The HP row: the tag, the bar (at least this wide) and the numbers.
            let name_row = width(&longest, t::CARD_NAME.size) + 2. * t::CHIP_GAP + t::SMALL_CHIP_H + badge + t::CHIP_GAP + level;
            let hp_row = chip + 2. * t::CHIP_GAP + MIN_BAR + t::HP_NUMBERS_W;
            assert!(name_row <= column, "the name row needs {name_row} of the card's {column} ({longest:?})");
            assert!(hp_row <= column, "{tag:?}: the HP row needs {hp_row} of the card's {column}");
        }
    }

    /// The owner's 0.17.0 photo: a poisoned CHARMELEON's row showed no status. A poisoned party member's card, built as the screen builds
    /// it (`card_status`), draws the PSN badge, and a healthy one draws none.
    #[test]
    fn a_poisoned_party_members_row_draws_the_psn_badge() {
        let data = Data::source();
        let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
        let mut mon = Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHARMELEON"], 19, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap();
        let (fonts, icons) = (Fonts { bold: Handle::default(), medium: Handle::default() }, Icons::default());
        let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
        for (status, want) in [(1u32 << 3, true), (0, false)] {
            mon.status = status;
            let info = CardInfo { name: "CHARMELEON".into(), level: mon.level, hp: mon.hp, max_hp: mon.stats[0], gender: None, status: card_status(&mon), portrait: None, tag: None, held: firered_native_prototype::held_items::Mark::None };
            let mut world = World::new();
            world.commands().spawn(Node::default()).with_children(|b| parts::card(b, &kit, &info, CardState::Normal, Accent::Flame));
            world.flush();
            let words: Vec<String> = world.query::<&Text>().iter(&world).map(|t| t.0.clone()).collect();
            assert_eq!(words.iter().any(|w| w == "PSN"), want, "status {status:#x}: {words:?}");
        }
    }

    /// E-2b point 2 (D-360): the Summary and the moves screen show the rules' own numbers: a kind's types, a move's
    /// type, power, accuracy and class, from the data the save's MODERN BATTLES row chose (core::Data::use_modern_numbers,
    /// as Session::follow_rules sets it), and FireRed's again with the row off. PP stays FireRed's (MP-1 is 0.8.1's).
    #[test]
    fn the_summary_and_moves_screen_show_the_rules_numbers() {
        let mut data = Data::source();
        let id = |k: &str| data.ids[k];
        let (clefairy, future, charm, bite, thunderbolt) =
            (id("SPECIES_CLEFAIRY"), id("MOVE_FUTURE_SIGHT"), id("MOVE_CHARM"), id("MOVE_BITE"), id("MOVE_THUNDERBOLT"));
        let firered = |data: &Data| {
            assert_eq!(types(data, clefairy), vec![0], "CLEFAIRY NORMAL");
            assert_eq!(power_accuracy(data, future), ("80".to_string(), "90".to_string()));
            assert_eq!(move_type(data, charm), 0, "CHARM NORMAL");
            assert_eq!(category_chip(data, bite, false), None, "no class without the split");
            assert_eq!(data.moves[&future].pp, 15);
        };
        firered(&data);
        data.use_modern_numbers(true);
        assert_eq!(types(&data, clefairy), vec![18], "CLEFAIRY FAIRY");
        assert_eq!(power_accuracy(&data, future), ("120".to_string(), "100".to_string()));
        assert_eq!(move_type(&data, charm), 18, "CHARM FAIRY");
        assert_eq!(category_chip(&data, bite, true).map(|c| c.0), Some("PHYSICAL"), "BITE is physical under the split");
        assert_eq!(category_chip(&data, thunderbolt, true).map(|c| c.0), Some("SPECIAL"));
        assert_eq!(category_chip(&data, charm, true).map(|c| c.0), Some("STATUS"));
        assert_eq!(data.moves[&future].pp, 10, "MP-1: Modern's PP");
        data.use_modern_numbers(false);
        firered(&data);
    }

    /// MA-W point 4: the Summary, the moves screen and the team screen show an added move's name, type, power,
    /// accuracy, PP, class and line from the shipped table, as they show FireRed's: the same numbers under either rule
    /// set (an added move has no FireRed numbers), the class with the split only, as for every move.
    #[test]
    fn an_added_move_shows_on_the_team_screens_under_both_rules() {
        let mut data = Data::source();
        let id = |d: &Data, k: &str| d.ids[k];
        let (air, moon, plot) = (id(&data, "MOVE_AIR_SLASH"), id(&data, "MOVE_MOONBLAST"), id(&data, "MOVE_NASTY_PLOT"));
        let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
        let mut p = Pokemon::create(&data, &mut rng, id(&data, "SPECIES_PIDGEY"), 30, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap();
        p.moves = [air, moon, plot, 0];
        p.pp_bonuses = 0b00_00_00_01;
        for modern in [false, true] {
            data.use_modern_numbers(modern);
            assert_eq!(move_name(&data, air), "AIR SLASH");
            assert_eq!(move_type(&data, air), 2, "FLYING");
            assert_eq!(power_accuracy(&data, air), ("75".to_string(), "95".to_string()));
            assert_eq!(max_pp(&data, &p, 0), 18, "15 and one PP UP");
            assert_eq!(move_type(&data, moon), 18, "MOONBLAST FAIRY");
            assert_eq!(power_accuracy(&data, plot), (NO_NUMBER.to_string(), NO_NUMBER.to_string()));
            assert_eq!(max_pp(&data, &p, 2), 20);
            assert!(data.text.move_description(air).is_some_and(|l| !l.is_empty()));
            let class = |m| category_chip(&data, m, modern).map(|c| c.0);
            if modern {
                assert_eq!((class(air), class(moon), class(plot)), (Some("SPECIAL"), Some("SPECIAL"), Some("STATUS")));
            } else {
                assert_eq!((class(air), class(plot)), (None, None), "no class without the split");
            }
        }
    }

    /// SU-6: a nature that raises a stat and lowers another colours exactly those two SKILLS rows (raised red, lowered blue);
    /// a neutral nature colours none; HP, experience and the rest never. FireRed's table (pokemon.c sNatureStatTable) through
    /// the data's own: MODEST raises SP. ATK and lowers ATTACK, HARDY changes nothing.
    #[test]
    fn a_nature_colours_the_stat_it_raises_red_and_the_one_it_lowers_blue() {
        let data = Data::source();
        let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
        let mut m = Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHARMANDER"], 13, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap();
        m.personality = 15;
        assert_eq!(data.text.nature_names[15].to_uppercase(), "MODEST");
        let labels = ["HP", "ATTACK", "DEFENSE", "SP. ATK", "SP. DEF", "SPEED", "EXP. POINTS", "NEXT LV."];
        let tints: Vec<Option<Color>> = labels.iter().map(|l| nature_tint(nature_change(&data, &m, l))).collect();
        assert_eq!(tints, [None, Some(t::NATURE_DOWN), None, Some(t::NATURE_UP), None, None, None, None]);
        m.personality = 0;
        assert!(labels.iter().all(|l| nature_tint(nature_change(&data, &m, l)).is_none()), "HARDY: nothing coloured");
    }

    /// SKILLS as label and number pairs (BL-3025 point 1): HP first, eight in all for two even columns.
    #[test]
    fn skills_are_label_and_number_pairs_with_hp_first() {
        let lines: Vec<String> = ["ATTACK 12", "DEFENSE 11", "SP. ATK 14", "SP. DEF 13", "SPEED 10", "EXP. POINTS 135", "NEXT LV. 44"].map(String::from).to_vec();
        let p = skill_pairs(19, 20, &lines);
        assert_eq!(p.len(), 8);
        assert_eq!(p[0], ("HP".to_string(), "19/20".to_string()));
        assert_eq!(p[3], ("SP. ATK".to_string(), "14".to_string()));
        assert_eq!(p[6], ("EXP. POINTS".to_string(), "135".to_string()));
        assert_eq!(p[7], ("NEXT LV.".to_string(), "44".to_string()));
    }
}
