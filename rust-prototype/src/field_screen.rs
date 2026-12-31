//! Presentation/interaction adapter for the original field VM. No guest CPU.
use super::{persistence::Session, Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::{
    actors::{Actors, Data as ActorData},
    battle::Ghost,
    choice_list::{ChoiceList, Opened, Request},
    core::State,
    field::{Data, Host, Step, Vm},
};

/// What took the last Pokemon: FireRed words each loss on its own (battle_message.c: PLAYERWHITEOUT2 after a wild one,
/// PLAYERPAIDPRIZEMONEY after a trainer; white_out.inc's Text_WhitedOutLostMoney when the poison does it in the field).
#[derive(Clone, Copy)]
pub(super) enum Lost {
    Wild,
    Trainer,
    Poison,
}

/// FireRed's pages of a whiteout that took `loss` (none taken: it says only that he whited out). After a battle the battle
/// itself has said that he is out of usable Pokemon; the poison's whiteout says it here.
fn whiteout_lines(player: &str, lost: Lost, loss: u32) -> Vec<String> {
    let mut pages = Vec::new();
    if matches!(lost, Lost::Poison) {
        pages.push(format!("{player} is out of usable\nPOKéMON!"));
    }
    if loss > 0 {
        let sum = firered_native_prototype::money(loss);
        pages.push(match lost {
            Lost::Trainer => format!("{player} paid {sum} as the prize\nmoney…"),
            Lost::Wild | Lost::Poison => format!("{player} panicked and lost {sum}…"),
        });
        pages.push("… … … …".to_owned());
    }
    pages.push(format!("{player} whited out!"));
    pages
}

#[test]
fn each_whiteout_says_firered_s_own_lines() {
    let sum = firered_native_prototype::money(16);
    let after = |first: String| vec![first, "… … … …".to_owned(), "AAA whited out!".to_owned()];
    assert_eq!(whiteout_lines("AAA", Lost::Wild, 16), after(format!("AAA panicked and lost {sum}…")));
    assert_eq!(whiteout_lines("AAA", Lost::Trainer, 16), after(format!("AAA paid {sum} as the prize\nmoney…")));
    let out = "AAA is out of usable\nPOKéMON!".to_owned();
    assert_eq!(whiteout_lines("AAA", Lost::Poison, 16), [vec![out.clone()], after(format!("AAA panicked and lost {sum}…"))].concat());
    assert_eq!(whiteout_lines("AAA", Lost::Wild, 0), ["AAA whited out!"]);
    assert_eq!(whiteout_lines("AAA", Lost::Trainer, 0), ["AAA whited out!"]);
    assert_eq!(whiteout_lines("AAA", Lost::Poison, 0), [out, "AAA whited out!".to_owned()]);
}

/// heal_location.c:sWhiteoutRespawnHealCenterMapIdxs and
/// SetWhiteoutRespawnWarpAndHealerNpc. Unsupported locations stay explicit until
/// their source maps are imported.
/// The one whiteout (BL-2926), for a lost wild battle, a lost trainer battle and poison alike:
/// money by FireRed's rule, the team healed, the player moved to the last place they healed
/// through Simulation::place, and FireRed's lines (`whiteout_lines`), then where he ran to.
/// A healing problem is returned for the text box, and the player is still moved. A respawn place that
/// is not loaded is returned the same way, as the only page, and nothing is moved, healed or charged.
pub(super) fn white_out(
    simulation: &mut Simulation,
    state: &mut firered_native_prototype::core::State,
    data: &firered_native_prototype::core::Data,
    field: &mut Field,
    lost: Lost,
) -> (Vec<String>, Option<String>) {
    // The place first: a heal location whose map is not loaded stops here by name; nothing is moved, healed or charged.
    let (map, cell) = match simulation.world.respawn(state.respawn) {
        Ok(place) => place,
        Err(e) => return (vec![e.clone()], Some(e)),
    };
    let (loss, problem) = match state.whiteout(data) {
        Ok(loss) => (loss, None),
        Err(e) => (0, Some(format!("Healing after the whiteout failed: {e}"))),
    };
    state.quest_warped = true;
    let home = map == "home";
    // BL-2959: after the two lines, the nurse (or Mom at home) plays FireRed's own scene
    // (white_out.inc), run by the same script engine as talking to her.
    field.after_whiteout = Some(if home { "EventScript_AfterWhiteOutMomHeal" } else { "EventScript_AfterWhiteOutHeal" }.into());
    // The player's own name, as every line says it (#114): the save's, RED only by default.
    let player = state.player_name().to_string();
    let mut pages = if std::mem::take(&mut field.whiteout_said) { Vec::new() } else { whiteout_lines(&player, lost, loss) };
    pages.push(
        if home {
            format!("{player} scurried back home, protecting the exhausted and fainted POKéMON from further harm…")
        } else {
            format!("{player} scurried to a POKéMON CENTER, protecting the exhausted and fainted POKéMON from further harm…")
        },
    );
    field.whiteout_to = Some((map, cell));
    // After a battle the one line left is said on black, the place built behind it; poisoned out, he reads where he fell first.
    if !matches!(lost, Lost::Poison) {
        whiteout_arrives(field, simulation);
    }
    (pages, problem)
}

/// The healer's scene after a whiteout (BL-2959), once the whiteout's lines are read and the room, built behind the last of them, has
/// faded in whole: FireRed starts her words after its fade (field_screen_effect.c; BUG-5e1a7c2d: MOM spoke over a half dark room).
fn after_whiteout_scene(field: &mut Field, simulation: &mut Simulation) {
    if field.after_whiteout.is_none() || field.whiteout_to.is_some() {
        return;
    }
    if simulation.game.dialogue.is_some() || simulation.game.busy() || simulation.game.pending_script.is_some() {
        return;
    }
    // The line on black is read: the room fades in (field_screen_effect.c state 6).
    if field.fade.is_held() {
        field.fade.start(super::script_music::FADE_FROM_BLACK, 0);
    }
    if field.fade.active() || !simulation.game.fade_done {
        return;
    }
    let Some(script) = field.after_whiteout.take() else { return };
    // The healer speaks: her name on the text box, as when talking to her.
    let map = simulation.world.map(&simulation.game.map);
    let name = map.npcs.iter().find(|n| map.service(n) == Some(firered_native_prototype::Service::Heal)).map_or(String::new(), |n| n.name.clone());
    simulation.game.pending_script = Some((script, name));
}

#[cfg(test)]
impl Field {
    pub(super) fn set_whiteout_to(&mut self, map: &str, cell: firered_native_prototype::Cell) {
        self.whiteout_to = Some((map.to_string(), cell));
    }
}

/// The move of a whiteout, behind a black screen, once no line but the last (where he scurried to) is up.
pub(super) fn whiteout_arrives(field: &mut Field, simulation: &mut Simulation) {
    if simulation.game.dialogue.as_ref().is_some_and(|(_, pages, at)| field.whiteout_to.is_some() && *at + 1 < pages.len()) {
        return;
    }
    let Some((map, cell)) = field.whiteout_to.take() else { return };
    field.fade.hold_black();
    // Turned north, to the nurse behind her counter and at home to Mom (field_screen_effect.c Task_RushInjuredPokemonToCenter).
    simulation.place(&map, cell, Some(firered_native_prototype::Cell(0, -1)));
    field.last_step_cell = Some((map, cell));
    // A way through like any door's: the dark stands until the place's room is drawn (fade.rs), however soon the line is read
    // (BUG-5e1a7bd4: MOM's room came in with no floor).
    simulation.went_through = true;
}


/// What a line the field shows waits for (Field::text_wait).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextWait {
    Button,
    Nothing,
}

/// Whether a script stopped at `waiting` is waiting for the player's button.
fn button_wait(waiting: Option<&Host>) -> bool {
    matches!(waiting, None | Some(Host::WaitMessage | Host::WaitButton | Host::Choice(_)))
}

use firered_native_prototype::SPEAKER_FROM_SCRIPT;

impl Field {
    /// The nurse's script waits on her machine (FLDEFF_POKECENTER_HEAL).
    pub(super) fn healing(&self) -> bool {
        matches!(self.waiting, Some(Host::WaitFieldEffect(FLDEFF_POKECENTER_HEAL)))
    }

    #[cfg(test)]
    pub(super) fn wait_for_heal(&mut self, on: bool) {
        self.waiting = on.then_some(Host::WaitFieldEffect(FLDEFF_POKECENTER_HEAL));
    }

    /// A trade's chooser took the boxed Pokemon at (box, place).
    pub(super) fn set_trade_from(&mut self, b: usize, i: usize) {
        self.trade_from = Some((b, i));
    }
}

/// The Pokemon a trade sends (D-566): the party's in `slot`, or the boxed one (box, place) the chooser took from the boxes, read where it sits.
fn trade_sent_in(from: Option<(usize, usize)>, data: &firered_native_prototype::core::Data, state: &firered_native_prototype::core::State, slot: usize) -> Option<firered_native_prototype::core::Pokemon> {
    match from {
        Some((b, i)) => state.storage.boxes.get(b)?.get(i)?.clone()?.into_pokemon(data).ok(),
        None => state.party.get(slot).cloned(),
    }
}
fn trade_sent(field: &Field, session: &Session, slot: usize) -> Option<firered_native_prototype::core::Pokemon> {
    trade_sent_in(field.trade_from, &session.data, &session.state, slot)
}

/// Whether the player came onto `here` by his own step: not while he stands where a script set him down (`set_down`, forgotten once he
/// has left).
fn stepped_onto<T: PartialEq>(set_down: &mut Option<T>, here: &T) -> bool {
    if set_down.as_ref().is_some_and(|cell| cell != here) {
        *set_down = None;
    }
    set_down.is_none()
}

/// The name on an ordinary trainer's box: class and name, as FireRed's own challenge line has them (YOUNGSTER BEN). The leaders,
/// the ELITE FOUR, the CHAMPION, the rival and TEAM ROCKET's boss keep the names they are known by.
fn trainer_tag(trainer: &firered_native_prototype::core::Trainer) -> Option<String> {
    let known = ["LEADER", "ELITE FOUR", "CHAMPION", "RIVAL", "BOSS"].contains(&trainer.cls.as_str());
    (!known && !trainer.cls.is_empty() && !trainer.name.is_empty()).then(|| format!("{} {}", trainer.cls, trainer.name))
}

/// Whom a script names by its command (D-569): the person an `applymovement` moves or a `turnobject` turns; nothing else names anyone.
fn host_speaker(map: &firered_native_prototype::Map, host: &Host) -> Option<String> {
    match host {
        Host::ApplyMovement { id, .. } => person_name(map, *id),
        Host::Object { command, id, .. } if command == "turnobject" => person_name(map, *id),
        _ => None,
    }
}

/// The name of the person with this local id on the map (None for the player, the camera, no one, or a person with no name).
fn person_name(map: &firered_native_prototype::Map, id: u16) -> Option<String> {
    (id != 0).then(|| map.npcs.iter().find(|n| n.local_id == id).filter(|n| !firered_native_prototype::actors::Data::is_inanimate(&n.graphics)).map(|n| n.name.clone()).filter(|n| !n.is_empty())).flatten()
}

/// The speaker a line names itself ("OAK: Be patient, BLUE."), which goes before D-569's "the last person the script moved or turned": one
/// person, one name, so the box reads what the line says, on every map, and the other lines of his scene read the same (the map's PROF OAK
/// is the line's OAK). A box with no speaker (a sign, the game's own line) stays without one unless the line's name is a person's there.
fn line_speaker(page: &str, map: &firered_native_prototype::Map, names: &[String; 2], rule: &str) -> String {
    let as_lines = |name: &str| if name.replace('.', "").eq_ignore_ascii_case("prof oak") { "OAK".to_string() } else { name.to_string() };
    let Some((said, _)) = page.split_once(": ") else { return as_lines(rule) };
    let rival = said.eq_ignore_ascii_case(&names[1]);
    let capitals = said.len() <= 16 && said.chars().any(char::is_alphabetic) && said.chars().all(|c| c.is_uppercase() || " .'\u{2019}".contains(c));
    if !rival && !capitals {
        return as_lines(rule);
    }
    let words = |name: &str| name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let line = words(said);
    let there = || map.npcs.iter().filter(|n| !firered_native_prototype::actors::Data::is_inanimate(&n.graphics))
        .any(|n| { let person = words(&n.name); !line.is_empty() && line.iter().all(|w| person.contains(w)) });
    if rule.is_empty() && !there() {
        return String::new();
    }
    // The rival's own name stays as the player wrote it.
    if rival { names[1].clone() } else { said.to_string() }
}

#[derive(Resource)]
pub(super) struct Field {
    pub(super) data: Data,
    pub(super) vm: Option<Vm>,
    before: Option<State>,
    name: String,
    /// The speaker follows the script (`SPEAKER_FROM_SCRIPT`): each person it moves or turns becomes the one named.
    name_auto: bool,
    /// The places already named in the log for a script's cell their layer does not name.
    unnamed: std::collections::HashSet<String>,
    pub(super) waiting: Option<Host>,
    /// D-570(2): the closing card (closing_card.rs) is shown after the credits' last page when armed; `card` is the seconds it has been on screen.
    card_armed: bool,
    card: Option<f32>,
    /// The scripted battle `special StartOldManTutorialBattle` plays (the old man's lesson unless a test names another row).
    pub(super) lesson_row: Option<&'static super::scripted_battle::Row>,
    /// The list a script asked for (choice_list.rs, LP-12), open or suspended; drawn by choice_screen.rs.
    pub(super) choice: Option<ChoiceList>,
    /// The answer the player gave it this frame (choice_screen::controls): the value and whether the list closes.
    pub(super) choice_answer: Option<(u16, bool)>,
    /// The real buttons of the device in use, by the Game Boy name a table line's {BUTTON:X} mark uses (own_words.rs, OW-3).
    buttons: std::collections::HashMap<String, String>,
    remaining: f64,
    message_ack: bool,
    /// The name tag of the line in the box: the person whose script it is, none for a system text (`field::SYSTEM_TEXTS`).
    speaker: String,
    /// What the line in the box waits for: a button (the default: the wait mark and the Continue prompt show, #255) or
    /// nothing (fishing's dots: neither shows).
    pub(super) text_wait: TextWait,
    /// The wild battle about to start is a fished one: on water, for the conditions that ask (the DIVE BALL under MODERN).
    pub(super) wild_on_water: bool,
    /// gBattleOutcome (include/constants/battle.h 76-85) of the last battle a script waited for: what `GetBattleOutcome` answers.
    pub(super) battle_outcome: u16,
    /// The last page a script's message left on screen: FireRed keeps it in the box under a yes / no or a
    /// multiple choice that follows (cleared by closemessage).
    last_page: String,
    comparison: u8,
    pub actors: Actors,
    pub(super) actor_data: ActorData,
    fixture: Option<firered_native_prototype::World>,
    entry: std::collections::VecDeque<u8>,
    /// The map's OnTransition script is running: FireRed makes the map's people after it (Actors::make_from_templates).
    transition: bool,
    /// A map was just entered: the player is held, as FireRed holds him, until the map's entry scripts and its OnFrame
    /// table have been looked at; a scene they start then starts where the player came in.
    entering: bool,
    /// The map whose people and layout the field has taken in (set where the field loads them, in `update`): until it is the map the player is on,
    /// the field will still rebuild the place (its people, the layout reset), so the place is not as it will be drawn (scenery_loaded.rs).
    pub(super) taken_in: String,
    /// The game's count of warps taken when the field last loaded a map: a warp since is a map load, whatever map it
    /// lands on (BL-3205).
    warps_seen: u32,
    /// Where the player stood (the map and his cell) when the running script took him, and whether that script has
    /// moved him since (a movement of his own on the grid). In free movement he stands between cells: a script that
    /// does not move him leaves him exactly where he stood (BL-3200).
    stood: Option<(String, firered_native_prototype::Cell)>,
    player_walked: bool,
    /// The gap between where he stood and the cell a script's walk starts him from, walked off at a walk's pace as
    /// that walk begins (never jumped).
    slide: [f32; 2],
    /// FireRed's after-whiteout script, started once the whiteout's lines are read (BL-2959).
    pub after_whiteout: Option<String>,
    blocked: std::collections::HashSet<String>,
    coord_cell: Option<(String, firered_native_prototype::Cell)>,
    /// The cell a script left the player on (its walk or its warp): no coordinate trigger fires there until he has left it.
    set_down: Option<(String, firered_native_prototype::Cell)>,
    /// The title is over the game (`Preferences::title`): the game behind it is nobody's, and no trainer sees it.
    title_up: bool,
    selected: u16,
    /// The person the running script last moved or turned (never the player or the camera): a battle it starts is that person's, where
    /// no VAR_LAST_TALKED names one (LADY SELPHY's own scene).
    moved: u16,
    /// The person the running script last WALKED (an `applymovement` of a person; a turn is not one): who came to RED, for the camera.
    came: u16,
    /// One who came up to RED on another side than FireRed's, until one of the two steps (`met`): the way RED looks at him, the
    /// way FireRed's RED looked at him, and whether RED has yet to be turned (`held_turn`).
    meet: Option<(u16, (firered_native_prototype::Cell, firered_native_prototype::Cell, bool))>,
    /// Who a script's movement has walked, and the one walking out of view before the script takes them away.
    walked: Vec<u16>,
    leaving: Option<u16>,
    /// A door the script holds open: one who goes through it goes unseen there (CLEFAIRY into BILL's machine).
    door_open: bool,
    /// A field move chosen in the party card (the object it works on, the party slot of its Pokemon), until the script it starts
    /// has begun.
    pub(super) field_move: Option<(u16, usize)>,
    /// The kind of the lent default Pokemon a field move chosen on a card runs with (field_move.rs FH-18; its slot is LENT_SLOT).
    pub(super) field_lent: Option<u16>,
    /// The field move's scene while it plays.
    pub(super) fx: Option<FieldMoveFx>,
    /// D-585: a technique's use whose line is up or whose scene plays (field_move_use.rs).
    pub(super) hm_use: Option<super::field_move_use::HmUse>,
    /// The screen shake of the field move's scene this frame, in tiles (field_fx.rs).
    pub(super) fx_shake: f32,
    /// The scenes of Navel Rock and Birth Island under way (legend.rs): the screen's shaking, the wing beats, the rock's bursting and the
    /// triangle's journey.
    pub(super) legend: firered_native_prototype::legend::Stage,
    /// DIG chosen in the party card: where it takes the player. The escape effect (escape_scene.rs) starts from it once the
    /// Pokemon's scene is released.
    pub(super) dig: Option<firered_native_prototype::escape::Destination>,
    /// The town map screen (town_map_screen.rs): 1 asked for (a script's `ShowTownMap`, or FLY chosen in the party card), 2 open, 0
    /// none; a script's `waitstate` waits while it is not 0. `town_map_fly` is the party slot of a FLY.
    pub(super) town_map: u8,
    pub(super) town_map_fly: Option<usize>,
    /// The map was opened from the main menu while FLY is usable here (owner D-1056): choosing a place flies there.
    pub(super) town_map_menu_fly: bool,
    /// The map asked for is the Town Map item's (the only one with a switch button), not a wall map.
    pub(super) town_map_item: bool,
    /// The HALL OF FAME's record screen (hall_of_fame_screen.rs): 1 asked for (`EnterHallOfFame`, or the PC's row), 2 open, 0 none; a script's
    /// `waitstate` waits while it is not 0. `hof_pc` is set when it was asked for by the PC (the other teams can be turned to).
    pub(super) hall_of_fame: u8,
    pub(super) hof_pc: bool,
    /// The PC's HALL OF FAME row was taken (hof_pc.c HallOfFamePCBeginFade): when its screen (or its line) is done the PC's list is asked again
    /// (ReshowPCMenuAfterHallOfFamePC: CreatePCMenu and the startup prompt), and its answer is the script's.
    pub(super) hof_reshow: bool,
    /// HallOfFamePCBeginFade's fade to black is running: the HALL OF FAME's PC screen opens when it is over (Task_WaitFadeAndSetCallback).
    pub(super) hof_fade: bool,
    /// FLASH chosen in the party card (fldeff_flash.c FieldCallback_Flash): the Pokemon's scene is playing; once it is released
    /// FldEff_UseFlash lights the cave (the flag) and runs EventScript_FldEffFlash.
    pub(super) flash_use: bool,
    /// CUT chosen in the party card before the Dotted Hole's door in Ruin Valley (fldeff_cut.c SetUpFieldMove_Cut, CutMoveRuinValleyCheck): the
    /// Pokemon's scene is playing; once it is over the door opens (CutMoveOpenDottedHoleDoor).
    pub(super) dotted_door: bool,
    /// SWEET SCENT chosen in the party card: the frames of the scent since the Pokemon's scene was released (64 of them, then the encounter).
    pub(super) sweet_use: Option<firered_native_prototype::field_move::Scent>,
    /// TELEPORT chosen in the party card (fldeff_teleport.c): where the last heal spot is, the way he faces, and whether the spin out has begun.
    pub(super) teleport_use: Option<(firered_native_prototype::escape::Destination, firered_native_prototype::Cell, bool)>,
    /// SURF began (A at the water, or the party card's SURF): the Pokemon's scene is playing; once it is released he jumps onto the
    /// water on it (surf_field.rs).
    pub(super) surf_use: Option<firered_native_prototype::surf::Surfer>,
    /// A fall onto the water of the Seafoam Islands' B3F or B4F has just landed him: the carrier is still to be chosen (surf_field::land_from_fall).
    pub(super) fall_landing: bool,
    /// WATERFALL began (A at the waterfall, or the party card's WATERFALL): the Pokemon's scene is playing; once it is released he
    /// climbs (waterfall.rs, surf_field.rs).
    pub(super) waterfall_use: bool,
    /// AnimateFlash's circle growing (flash.rs), while the script waits for it. darkness.rs draws it.
    pub(super) flash_open: Option<firered_native_prototype::flash::Opening>,
    /// What the running script's lock / lockall / release did to the people (actors::Hold).
    hold: firered_native_prototype::actors::Hold,
    before_game: Option<firered_native_prototype::Game>,
    before_actors: Option<Actors>,
    actor_time: f64,
    /// The field's game frames so far: one for each pass of the update's TICK_HZ loop. The field's weather (Task_WeatherMain, a task of the
    /// overworld's frame) runs on exactly these (`weather_screen::step`).
    pub(super) game_frames: u64,
    pub(super) script_label: String,
    /// Why the last script ended early (end_early), for the tests that ask.
    pub(super) ended_because: String,
    /// The song a shown text ends with ({PLAY_BGM}{MUS_x}): played when its last page is on the screen (`note_text_song`).
    text_song: Option<u16>,
    /// The song the map gets back after a TEACHY TV lesson's battle (MUS_FOLLOW_ME): asked for in `update`, where the music is.
    tv_song: Option<u16>,
    /// The TEACHY TV was opened from the BAG (USE on it): SELECT does not leave its list then (TeachyTvOptionListController: callback != CB2_BagMenuFromStartMenu).
    pub(super) tv_from_bag: bool,
    /// Sound hooks the TEACHY TV asks for this frame (sound_hooks.rs), played where the field's sounds are.
    tv_hooks: Vec<&'static str>,
    /// The money box is up (showmoneybox until hidemoneybox); S-6's shop draws it.
    pub(super) money_box: bool,
    /// The frames the lift's ride has left (special AnimateElevator, then waitstate): the script goes on when they are over.
    elevator_frames: u32,
    /// The Seagallop's crossing (special DoSeagallopFerryScene, then waitstate): the frames it has left and the place it sails to
    /// (VAR_0x8006); when they are over the script goes on at the place's arrival (seagallop.rs).
    pub(super) ferry_frames: u32,
    ferry_to: u16,
    /// The boat sails east (seagallop::eastbound), for the picture of the crossing (ferry_screen.rs).
    pub(super) ferry_east: bool,
    /// The frames of the ride that have gone (the shake's count), and the floor the current-floor window names while it is up.
    pub(super) elevator_elapsed: u32,
    pub(super) lift_floor: Option<&'static str>,
    /// setholewarp and setdivewarp (overworld.c gFixedHoleWarp, gFixedDiveWarp): the maps a fall through a hole and a dive lead to.
    pub(super) fixed_hole: Option<[u8; 2]>,
    pub(super) fixed_dive: Option<[u8; 2]>,
    /// The Pokemon League room's lighting (DoPokemonLeagueLightingEffect, league.rs): the palette it shows, ticked a game frame at a time.
    /// None outside the League rooms. The renderer reads `step` for the room's tint.
    pub(super) league_light: Option<firered_native_prototype::league::Lighting>,
    /// The coins box is up (showcoinsbox until hidecoinsbox): field_hud.rs draws it with the money box.
    pub(super) coins_box: bool,
    /// The berry powder vendor's POWDER window is up (field_hud.rs draws it with what the player holds).
    pub(super) powder_box: bool,
    /// The slot machine being played (slot_screen.rs), while a `playslotmachine` waits.
    pub(super) slots: Option<firered_native_prototype::slots::Game>,
    /// A close look at a thing is shown (the model key of the exhibit row the script's special named, until it closes it): exhibit.rs
    /// draws it. A script's own state: `stop` clears it, however the script ends.
    exhibit: Option<String>,
    /// The diploma's picture is up (diploma_screen.rs draws it; true for the National one), until the script that opened it ends.
    diploma: Option<bool>,
    /// A trainer that has seen the player, its scene under way (S-5): the "!", then its walk up, then its script.
    pub(super) sighting: Option<Sighting>,
    /// The song a trainer plays now that he has spotted the player or been talked to (battle_setup.c PlayTrainerEncounterMusic,
    /// by FireRed's number): from his "!" (or his first line) until the battle starts its own. music.rs plays it.
    pub(super) encounter: Option<u16>,
    /// The Pokémon a script shows (FireRed's showmonpic, S-4's choosing scene, mon_pic.rs), until hidemonpic or the
    /// script's end.
    pub(super) mon_pic: Option<u16>,
    pub encounter_data: firered_native_prototype::encounter::Data,
    pub last_step_cell: Option<(String, firered_native_prototype::Cell)>,
    /// FldEffPoison_Start was called this frame: the mosaic pulse begins (mosaic.rs takes it).
    pub(super) poison_fx: bool,
    /// Who was waving for a rematch when an offer of the VS SEEKER ended on a step: EventScript_VsSeekerChargingDone turns each to a
    /// random facing (VsSeekerResetObjectMovementAfterChargeComplete).
    seeker_waved: Vec<u16>,
    encounters: firered_native_prototype::encounter::EncounterState,
    cries: firered_native_prototype::encounter::AmbientCry,
    /// The map and cell he stood on last frame: the step from it to this one may splash (`sound_hooks::splashes`).
    splash_from: Option<(String, firered_native_prototype::Cell)>,
    wild_mon: Option<firered_native_prototype::core::Pokemon>,
    wild_party_slot: usize,
    /// Team slots that fought the current wild foe, as a bit set (D-42 shared experience).
    participants: u8,
    /// The benched participants' experience for the foe has been credited.
    exp_credited: bool,
    /// The battle's end has been said (say_battle_end): once per battle.
    end_said: bool,
    /// The battle said the lost battle's money and "whited out!" (say_battle_end): the field's whiteout does not say them again.
    whiteout_said: bool,
    /// Where a poisoned-out player goes once the lines said where he fell are read (`whiteout_arrives`).
    whiteout_to: Option<(String, firered_native_prototype::Cell)>,
    /// The save's player and rival names ({PLAYER}, {RIVAL}) for the scripts' texts (Y-6), kept from the session.
    pub names: [String; 2],
    /// The one in battle has been offered its level-up moves at the battle's end (BL-2967).
    learned: bool,
    /// An in-game trade's Pokemon, made by `special CreateInGameTradePokemon` (gEnemyParty[0]) and taken by `special DoInGameTradeScene`.
    trade_mon: Option<firered_native_prototype::core::Pokemon>,
    /// A trade's conversation is on (`GetInGameTradeSpeciesInfo` ran): the next `ChoosePartyMon` is the trade's chooser (D-566).
    trade_pending: bool,
    /// The sent Pokemon is a boxed one (box, place), chosen from the boxes under Modern (D-566): read and written in the box, never in the party.
    trade_from: Option<(usize, usize)>,
    trainer_party_slot: usize,
    /// A trainer battle (BL-2951): the trainer's Pokémon still to come, in party order, and the trainer's
    /// name as the battle text shows it.
    trainer_bench: std::collections::VecDeque<firered_native_prototype::battle::Mon>,
    /// The trainer's party order (ROAR and WHIRLWIND draw over it): each benched Pokemon's party index, in step with
    /// trainer_bench; the party index of the one in battle; the party's size (the fainted ones keep their places).
    trainer_bench_index: std::collections::VecDeque<usize>,
    /// BL-3150: the one of trainer_bench the trainer chose to send next, chosen before BATTLE STYLE SHIFT's question
    /// names it (FireRed chooses first, then asks).
    next_foe_pick: Option<usize>,
    trainer_active_index: usize,
    trainer_party_len: usize,
    /// The trainer's fainted Pokemon with their party indexes (ASSIST draws from their moves too).
    trainer_fainted: Vec<(usize, firered_native_prototype::battle::Mon)>,
    trainer_label: String,
    /// BATTLE STYLE SHIFT (N-7): the question is up after a trainer's Pokémon fainted; its next one waits
    /// until the player has switched or kept theirs.
    shift_pending: bool,
    /// A double battle (R-2 D-7): the battler whose empty place the team chooser is open for (B-8), None when it is not open.
    double_fill: Option<usize>,
    /// The PC's screen coming on and going off (FireRed's AnimatePcTurnOn / AnimatePcTurnOff), drawn by pc_screen.rs.
    pub(super) pc: firered_native_prototype::pc_menu::Screen,
    /// The player's PC's item storage while its script waits for it (item_pc.rs): the lists it asks are the field's own.
    pub(super) item_pc: Option<firered_native_prototype::item_pc::Flow>,
    /// The TEACHY TV while it is on (teachy_tv.rs's flow: its list and texts are the field's own list and text box), and the key item's request to open it.
    pub(super) tv: Option<TvPlay>,
    pub(super) tv_open: bool,
    /// How many messages the field has shown (each script `Host::Message`, each new thing the item PC says): the box's printer starts a new
    /// message when this has moved, even when the pages are the same ones again (AddTextPrinter is called for each).
    pub(super) messages: u64,
    /// The item PC's last show was its quantity question (an arrow on it is the same message).
    item_pc_was_asking: bool,
    /// The Easy Chat screen while its script waits for it (easy_chat_flow.rs): a screen of its own, run a game frame at a time.
    easy_chat: Option<firered_native_prototype::easy_chat_flow::Flow>,
    /// The blinking cursor a braille sign shows at the end of a line while it waits (BrailleCursorToggle): its x and y in the window, if up.
    pub(super) braille_cursor: Option<(u16, u16)>,
    /// BRAILLE READING (core::Rules::braille_reading): the page of the braille sign up now and the words it was written with, under Modern only.
    pub(super) braille_reading: Option<(String, Vec<String>)>,
    /// Its keys as ReadKeys gives them (joypad.rs), the time not yet run as whole game frames, and the presses that came and went
    /// between two game frames (a tap shorter than a frame still reaches the next one).
    easy_chat_pad: firered_native_prototype::joypad::Joypad,
    easy_chat_time: f64,
    easy_chat_taps: u16,
    /// The MAILBOX asked for a mail's card (item_pc.rs `Out::ReadMail`): mail_card.rs shows it and sets `mail_read_done` when A or B closes it.
    pub(super) mail_read_request: Option<firered_native_prototype::mail::Mail>,
    mail_read_open: bool,
    pub(super) mail_read_done: bool,
    /// The MAILBOX asked who is given the mail in this slot (`Out::GiveMail`): the POKéMON screen opens as the chooser and sets `mail_give_done` when it closes.
    pub(super) mail_give_request: Option<usize>,
    mail_give_open: bool,
    pub(super) mail_give_done: bool,
    /// The screen's fade a script asked for (script_music.rs); it ends with the script, in `stop`, as everything a script lit.
    pub(super) fade: super::script_music::ScriptFade,
    /// A script opened the party chooser while its fade held the screen black: FireRed's field comes back from the menu with
    /// FadeInFromBlack (FieldCB_ContinueScript), so the room fades in before the script's next line (the Day Care's cry).
    fade_in_after_choice: bool,
    /// D-582: the Route 5 Day Care's hand-over is over and the scene around it starts: the Pokemon's kind, leaving or taking back, the man's
    /// cell, the cell the Pokemon stands on and the door (day_care_walk.rs); follow_field takes it and draws the Pokemon.
    pub(super) day_care_walk: Option<(u16, bool, firered_native_prototype::Cell, firered_native_prototype::Cell, firered_native_prototype::Cell)>,
    /// Bill's teleporter scene (Route 25's Sea Cottage): the machines' lamps, the cable's ball and the sliding doors, drawn
    /// by teleporter_screen.rs.
    pub(super) teleporter: firered_native_prototype::teleporter_scene::Scene,
    /// The S.S. ANNE leaving (Vermilion's harbour): the ship, its wake and its smoke, drawn by ss_anne_screen.rs.
    pub(super) departure: firered_native_prototype::ss_anne_scene::Departure,
    /// The player's own effect at a warp (warp_fx.rs): the spin out, the spin in, the fall. One frame a tick.
    pub(super) warp_fx: Option<firered_native_prototype::warp_fx::Effect>,
    /// The warp that waits for the spin out to end (map, tile, and the way the spin in ends facing), made by `WaitWarpFx`.
    pub(super) warp_then: Option<([u8; 2], u16, u16, Option<firered_native_prototype::Cell>)>,
    /// What the effect shows now: the rise above his cell, the camera's shake, whether he is hidden.
    pub(super) warp_frame: firered_native_prototype::warp_fx::Frame,
}
impl Field {
    /// The present person nearest to this place (a map object's local id), for a run that starts a battle with them.
    pub(super) fn person_nearest(&self, at: [f32; 2]) -> Option<u16> {
        self.actors.actors.iter().filter(|a| a.present && a.visible && a.object.local_id != 0)
            .filter_map(|a| self.actors.displayed(a.object.local_id).map(|(p, _)| (a.object.local_id, (p[0] - at[0]).hypot(p[1] - at[1]))))
            .min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
    }
    /// How far the lift's ride has moved the picture, in tiles (16 GBA pixels to a tile; lift::shake_pixels): 0 while it is not riding.
    pub(super) fn lift_shake(&self) -> f32 {
        let landing = self.warp_frame.shake_px / 16.;
        if self.elevator_frames == 0 {
            return self.fx_shake + landing;
        }
        firered_native_prototype::lift::shake_pixels(self.elevator_elapsed) as f32 / 16. + self.fx_shake + landing
    }
    /// How far the warp's effect has the player above his tile, in tiles (16 pixels to a tile).
    pub(super) fn warp_rise(&self) -> f32 {
        self.warp_frame.rise_px / 16.
    }
    /// The fall's first frames: he is not drawn.
    pub(super) fn warp_hidden(&self) -> bool {
        self.warp_frame.hidden
    }
    /// Starts an effect: he looks as its first frame has him from now on (the map's first frame is drawn before it is stepped).
    fn begin_warp_fx(&mut self, effect: firered_native_prototype::warp_fx::Effect) {
        self.warp_frame = effect.first_look();
        self.warp_fx = Some(effect);
    }
    /// One frame of the warp's effect (warp_fx.rs): he turns, rises or falls; the sound is returned for the caller to play.
    fn warp_step(&mut self, facing: &mut firered_native_prototype::Cell) -> Option<&'static str> {
        let effect = self.warp_fx.as_mut()?;
        let f = effect.step();
        if let Some(d) = f.facing {
            *facing = d;
        }
        let sound = f.sound;
        let done = f.done;
        self.warp_frame = f;
        if done {
            self.warp_fx = None;
            self.warp_frame = Default::default();
        }
        sound
    }

    /// How far the scenes of legend.rs pan the camera (ShakeScreen's, the rock burst's), in tiles: across to the camera's right and down.
    pub(super) fn legend_pan(&self) -> (f32, f32) {
        let (x, y) = self.legend.pan();
        (x as f32 / 16., y as f32 / 16.)
    }

    /// A script applies the movement at `address` to the person `id`: the bows in it are counted for them (actors.rs).
    fn count_bows(&mut self, id: u16, address: u32) {
        self.actors.count_bows(&self.data, id, address);
    }
    /// Whether the line in the box waits for a button press: a script's own wait for one (waitmessage, waitbutton, a list)
    /// or no wait at all (a line of the game's own). A line held up by anything else a script waits for (an effect, a
    /// movement, a sound) waits for no button: the wait mark and the Continue prompt are not shown (FireRed's waitmessage
    /// is not a button wait).
    pub(super) fn waits_for_button(&self) -> bool {
        self.text_wait == TextWait::Button && button_wait(self.waiting.as_ref())
    }
    /// PlayTrainerEncounterMusic, the one place that decides song or none for a trainer who spotted the player and one who was
    /// talked to alike: his song begins, unless the battle's mode (the one his own `trainerbattle` names) is one of FireRed's two that
    /// play none (TRAINER_BATTLE_CONTINUE_SCRIPT_NO_MUSIC and ..._DOUBLE_NO_MUSIC), or a song is already playing (a sighting began it).
    pub(super) fn start_encounter_music(&mut self, data: &firered_native_prototype::core::Data, trainer: u16, mode: u8) {
        if matches!(mode, 1 | 8) || self.encounter.is_some() {
            return;
        }
        self.encounter = data.encounter_song(trainer);
    }
    /// The local id of the person talked to (the nurse, for the healing scene).
    pub(super) fn selected_person(&self) -> u16 {
        self.selected
    }
    /// Every trainer a map's objects make that can see a player (its script starts with the trainer's battle, as
    /// `first_seeing` reads it), by the game's own data and not by who stands there now: its hide flag clear, where it
    /// stands, the lines it looks along (one for a trainer that faces one way, all four for one that turns or walks)
    /// and how far, and its trainer number. The story smoke's training rule reads it (0.12.0 G-2).
    pub(super) fn stands_on(&self, map: &str, state: &State) -> Vec<Stand> {
        use firered_native_prototype::{actors, EAST, NORTH, SOUTH, WEST};
        let Some(m) = self.actor_data.maps.get(map) else { return Vec::new() };
        m.objects
            .iter()
            .filter(|o| o.flag == 0 || !state.events.flag_get(o.flag))
            .filter_map(|o| {
                let trainer = Vm::start(&self.data, &o.script).ok()?.peek_trainer(&self.data)?;
                let looks = match actors::kind(o.movement) {
                    actors::Kind::Stand => vec![actors::facing(o.movement)],
                    _ => vec![NORTH, SOUTH, WEST, EAST],
                };
                Some(Stand { script: o.script.clone(), trainer, at: o.at, looks, sight: o.trainer_sight })
            })
            .collect()
    }
    /// The field of a world with FireRed's layer on the made zones: the actor data's own cells are moved with it (world_layer.rs).
    pub fn on(mut self, world: &firered_native_prototype::World) -> Self {
        if let Some(laid) = &world.laid {
            laid.lay_actors(&mut self.actor_data);
            if laid.holds("safari_meadow") {
                self.encounter_data.add_safari_meadow();
            }
        }
        self
    }
    pub fn new(seed: u16) -> Self {
        Self {
            data: Data::source(),
            vm: None,
            before: None,
            name: String::new(),
            name_auto: false,
            unnamed: Default::default(),
            waiting: None,
            card_armed: false,
            card: None,
            lesson_row: None,
            choice: None,
            choice_answer: None,
            buttons: Default::default(),
            remaining: 0.,
            message_ack: false,
            speaker: String::new(),
            text_wait: TextWait::Button,
            wild_on_water: false,
            battle_outcome: 0,
            last_page: String::new(),
            comparison: 0,
            actors: Actors::default(),
            actor_data: ActorData::source(),
            fixture: None,
            entry: Default::default(),
            transition: false,
            entering: false,
            taken_in: String::new(),
            warps_seen: 0,
            stood: None,
            player_walked: false,
            slide: [0.; 2],
            after_whiteout: None,
            blocked: Default::default(),
            coord_cell: None,
            set_down: None,
            title_up: false,
            selected: 0,
            moved: 0,
            came: 0,
            meet: None,
            walked: Vec::new(),
            leaving: None,
            door_open: false,
            hold: Default::default(),
            before_game: None,
            before_actors: None,
            actor_time: 0.,
            game_frames: 0,
            script_label: String::new(),
            ended_because: String::new(),
            text_song: None,
            tv_song: None,
            tv_from_bag: false,
            tv_hooks: Vec::new(),
            money_box: false,
            elevator_frames: 0,
            ferry_frames: 0,
            ferry_to: 0,
            ferry_east: false,
            elevator_elapsed: 0,
            lift_floor: None,
            fixed_hole: None,
            fixed_dive: None,
            league_light: None,
            coins_box: false,
            powder_box: false,
            slots: None,
            exhibit: None,
            diploma: None,
            sighting: None,
            encounter: None,
            mon_pic: None,
            field_move: None,
            field_lent: None,
            fx: None,
            legend: Default::default(),
            dig: None,
            town_map: 0,
            town_map_fly: None,
            town_map_menu_fly: false,
            town_map_item: false,
            hall_of_fame: 0,
            hof_pc: false,
            hof_reshow: false,
            hof_fade: false,
            flash_use: false,
            dotted_door: false,
            sweet_use: None,
            teleport_use: None,
            hm_use: None,
            fx_shake: 0.,
            surf_use: None,
            fall_landing: false,
            waterfall_use: false,
            flash_open: None,
            encounter_data: firered_native_prototype::encounter::Data::source(),
            last_step_cell: None,
            poison_fx: false,
            seeker_waved: Vec::new(),
            encounters: firered_native_prototype::encounter::EncounterState::seeded(seed),
            cries: Default::default(),
            splash_from: None,
            wild_mon: None,
            wild_party_slot: 0,
            participants: 0,
            exp_credited: false,
            end_said: false,
            whiteout_said: false,
            whiteout_to: None,
            names: [firered_native_prototype::core::DEFAULT_PLAYER_NAME.into(), firered_native_prototype::core::DEFAULT_RIVAL_NAME.into()],
            learned: false,
            trade_mon: None,
            trade_pending: false,
            trade_from: None,
            trainer_party_slot: 0,
            trainer_bench: Default::default(),
            trainer_bench_index: Default::default(),
            next_foe_pick: None,
            trainer_active_index: 0,
            trainer_party_len: 0,
            trainer_fainted: Vec::new(),
            trainer_label: String::new(),
            shift_pending: false,
            double_fill: None,
            pc: Default::default(),
            item_pc: None,
            tv: None,
            tv_open: false,
            messages: 0,
            item_pc_was_asking: false,
            easy_chat: None,
            braille_cursor: None,
            braille_reading: None,
            easy_chat_pad: Default::default(),
            easy_chat_time: 0.,
            easy_chat_taps: 0,
            mail_read_request: None,
            mail_read_open: false,
            mail_read_done: false,
            mail_give_request: None,
            mail_give_open: false,
            mail_give_done: false,
            fade: Default::default(),
            fade_in_after_choice: false,
            day_care_walk: None,
            teleporter: Default::default(),
            departure: Default::default(),
            warp_fx: None,
            warp_then: None,
            warp_frame: Default::default(),
        }
    }
    /// A host step (battle result, movement, ...) is still pending.
    pub(super) fn waiting_on_host(&self) -> bool {
        self.waiting.is_some()
    }
    /// The size of the trainer's party in the battle that is on (0 before any trainer battle), for the party balls.
    pub(super) fn foe_party_len(&self) -> usize {
        self.trainer_party_len
    }
    /// The kinds the other side brings to the battle that is on, known from its start: what the models are loaded and warmed by
    /// (a later one was first asked for as it came out, its flame 1.3 s late).
    pub(super) fn foe_kinds(&self, screen: &super::battle_screen::Screen) -> Vec<String> {
        if !screen.active {
            return Vec::new();
        }
        // (a single's bench is the field's; a double's whole party stands in the battle's own order)
        let mut kinds: Vec<String> = self.trainer_bench.iter().chain(&screen.battle.party_order[1]).chain(screen.battle.mons.get(1)).map(|m| m.kind_key()).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    }
    /// The trainer's party slot of the Pokemon in battle.
    pub(super) fn foe_active_index(&self) -> usize {
        self.trainer_active_index
    }
    /// The trainer's party balls (party_balls.rs): the one in battle (its live HP and status), the ones still to come and the fainted ones,
    /// each in its own place of the trainer's party order.
    pub(super) fn foe_balls(&self, hp: u16, status: u32) -> [super::party_balls::Ball; super::party_balls::SLOTS] {
        let bench: Vec<(usize, u16, u32)> = self.trainer_bench_index.iter().zip(self.trainer_bench.iter()).map(|(i, m)| (*i, m.hp, m.status)).collect();
        let fainted: Vec<usize> = self.trainer_fainted.iter().map(|(i, _)| *i).collect();
        super::party_balls::foe_balls(self.trainer_party_len, (self.trainer_active_index, hp, status), &bench, &fainted)
    }
    /// D-570(2): seconds the credits' closing card has been on screen, None when it is not.
    pub(super) fn card(&self) -> Option<f32> {
        self.card
    }
    /// The reel's closing-card take (reel.rs, harness only: no player's game calls it): the card on screen at `seconds` of its own clock. The script
    /// runner ticks that clock and runs only while a script does, so the take sets it by the frames it has asked.
    pub(super) fn show_card(&mut self, seconds: f32) {
        self.card = Some(seconds);
    }
    pub fn active(&self) -> bool {
        self.vm.is_some()
    }
    /// The field is still taking a map in: its entry scripts are not all looked at, or a screen fade of a script is running or held. The map
    /// is not what the player sees until this is over (scenery_loaded.rs waits for it).
    pub(super) fn in_transition(&self) -> bool {
        self.entering || !self.entry.is_empty() || self.fade.active() || self.fade.is_held()
    }
    /// A test's way to have the field mid-entry.
    #[cfg(test)]
    pub(super) fn take_in(&mut self, map: &str) {
        self.taken_in = map.to_string();
    }
    #[cfg(test)]
    pub(super) fn begin_entering(&mut self) {
        self.entering = true;
    }
    #[cfg(test)]
    pub(super) fn entering_over(&mut self) {
        self.entering = false;
    }
    /// The model key of the thing shown in a close look (exhibit.rs), while the script that opened it is still running.
    pub(super) fn exhibit(&self) -> Option<&str> {
        self.exhibit.as_deref().filter(|_| self.vm.is_some())
    }
    /// Whether the diploma's picture is up and for which dex (true: the National one), while the script that opened it is still running.
    pub(super) fn diploma(&self) -> Option<bool> {
        self.diploma.filter(|_| self.vm.is_some())
    }
    /// The script that took the player has not moved him: he is on the map and the cell it found him on, and it has
    /// given him no movement of his own.
    fn stands_where_he_stood(&self, game: &firered_native_prototype::Game) -> bool {
        !self.player_walked && self.stood.as_ref().is_some_and(|(map, cell)| *map == game.map && *cell == game.position)
    }
    /// The person the running script speaks for (the one talked to), 0 when none.
    pub(super) fn spoken_to(&self) -> u16 {
        self.selected
    }
    /// A map is being entered: its entry scripts and its ON_FRAME table have not all been looked at yet (the player is held).
    pub fn entering(&self) -> bool {
        self.entering
    }
    /// The label the running script's next command lies after, for a log; empty with no script.
    pub(super) fn standing_at(&self) -> String {
        let Some(pc) = self.vm.as_ref().and_then(|v| v.pc) else { return String::new() };
        match self.data.labels.iter().filter(|(_, at)| **at <= pc).max_by_key(|(label, at)| (**at, (*label).clone())) {
            Some((label, at)) => format!("{label}+{:#x}", pc - at),
            None => format!("{pc:#x}"),
        }
    }
    /// The number of the trainer a person's script battles (None where it battles nobody): what a high flyer's landing question reads
    /// to know who has not yet been fought and watches the way (flight_field.rs, FL-10).
    pub(super) fn trainer_of(&self, script: &str) -> Option<u16> {
        Vm::start(&self.data, script).ok().and_then(|vm| vm.peek_trainer(&self.data))
    }
    /// The map's present objects whose script battles `trainer`: his own figures, whoever started the battle.
    pub(super) fn objects_of_trainer(&self, trainer: u16) -> Vec<u16> {
        self.actors.actors.iter().filter(|a| a.present && self.trainer_of(&a.object.script) == Some(trainer)).map(|a| a.object.local_id).collect()
    }
    /// The running script moves or turns the person `id` (0 no one, 0xff RED, 0x7f the camera).
    fn moves(&mut self, id: u16) {
        if !matches!(id, 0 | 0x7f | 0xff) {
            self.moved = id;
        }
    }
    /// Who walked in the running script, never RED or the camera (BUG-94fa66d0).
    pub(super) fn came(&self) -> Option<u16> {
        Some(self.came).filter(|&id| !matches!(id, 0 | 0x7f | 0xff))
    }
    /// The foe's own figures on the map, whatever their models: the objects whose script battles `trainer`, and the object whose script
    /// starts this battle: in a script no talk began (LADY SELPHY's own scene) whom the script last moved, since VAR_LAST_TALKED then
    /// still holds the last A press of any map; else VAR_LAST_TALKED (the one talked to, or whom the script names by it).
    fn foe_figures(&self, trainer: u16, state: &State) -> Vec<u16> {
        let named = state.events.var_get(0x800f).ok().filter(|&id| !matches!(id, 0 | 0x7f | 0xff));
        let by = if self.selected == 0 && self.moved != 0 { self.moved } else { named.unwrap_or(self.moved) };
        let mut figures = self.objects_of_trainer(trainer);
        if by != 0 && !figures.contains(&by) {
            figures.push(by);
        }
        figures
    }
    /// A trainer's sighting scene is under way (the player has no control; no other scene starts).
    pub fn sighting(&self) -> bool {
        self.sighting.is_some()
    }
    /// Whether the Easy Chat screen is reading the keys (Task_RunEasyChat's state 1: the fields, the footer, the groups, the words and its
    /// own yes/no questions), not running a command, fading or gone.
    #[cfg(test)]
    pub(super) fn easy_chat_screen_up(&self) -> bool {
        use firered_native_prototype::easy_chat_flow::Run;
        self.easy_chat.as_ref().is_some_and(|f| f.run == Run::Input)
    }
    /// The Easy Chat screen is open (its script waits for it): its keys are its own, START (Tab) included, so no panel opens over it.
    pub(super) fn easy_chat_open(&self) -> bool {
        self.easy_chat.is_some()
    }
    /// The Easy Chat screen as a hidden run sees it between two keys (ride_smoke `easychat`): reading the keys (state 1), no press waiting
    /// for its next game frame, its fade-in over. None while the screen is not up.
    pub(super) fn easy_chat_settled(&self) -> Option<&firered_native_prototype::easy_chat_flow::Flow> {
        use firered_native_prototype::easy_chat_flow::Run;
        self.easy_chat.as_ref().filter(|f| f.run == Run::Input && self.easy_chat_taps == 0 && !f.fade.active)
    }
    /// A hidden run gives the Mystery Event Club's woman a profile (ride_smoke `easychat`): FireRed's own EventScript_GiveProfile
    /// (data/scripts/mystery_event_club.inc), which sets the type, fades to black, opens the screen and says what she says after it.
    pub(super) fn easy_chat_script_for_still(&mut self) -> Result<(), String> {
        self.vm = Some(Vm::start(&self.data, "EventScript_GiveProfile")?);
        Ok(())
    }
    /// The Easy Chat screen as it is drawn now (easy_chat_draw.rs), None while it is not up.
    pub(super) fn easy_chat_view(&self, session: &Session) -> Option<firered_native_prototype::easy_chat_flow::View> {
        self.easy_chat.as_ref().map(|f| f.view())
    }
    /// Where the running script is (its next byte), for the softlock watch's fingerprint; 0 with no script.
    pub(super) fn vm_place(&self) -> u32 {
        self.vm.as_ref().and_then(|v| v.pc).unwrap_or(0)
    }
    /// The running script's label, for the softlock watch's line (none with no script).
    pub(super) fn vm_label(&self) -> String {
        self.vm.as_ref().and_then(|v| v.pc).and_then(|pc| self.data.labels.iter().filter(|(_, a)| **a <= pc).max_by_key(|(_, a)| **a).map(|(l, _)| l.clone())).unwrap_or_else(|| "none".to_string())
    }
    /// Where a script that will not let go stands, in words, for a check's failure line (BUG-62b49e98): the script's label and next byte, the
    /// command it stands at, what the field waits on and for how long, whether a person is still walking, and the screen's fade, entry and warp.
    pub fn stall_report(&self) -> String {
        let at = self.vm.as_ref().and_then(|v| v.pc);
        let command = at.and_then(|pc| self.data.bytes.get(pc as usize)).and_then(|o| self.data.handlers.get(*o as usize)).map_or("none", |h| h.strip_prefix("ScrCmd_").unwrap_or(h));
        format!(
            "script {} at {:?} command {}, waiting {:?} ({:.2} s left), a person still walking {} (tasks held by [{}]), fade active {} held {}, entry steps left {}, warp effect {}",
            self.vm_label(),
            at,
            command,
            self.waiting,
            self.remaining,
            self.actors.busy(),
            self.actors.task_holders(),
            self.fade.active(),
            self.fade.is_held(),
            self.entry.len(),
            self.warp_fx.is_some()
        )
    }
    /// What the field is waiting for, in words (the story smoke's stop line).
    pub fn waiting_on(&self) -> String {
        format!("{:?}", self.waiting)
    }
    /// The trainer of a sighting under way, and whether it is walking up yet (TS-4's camera follows it).
    pub fn sighting_focus(&self) -> Option<(u16, bool)> {
        self.sighting.as_ref().map(|s| (s.id, s.walking))
    }
    /// A list is open and takes the player's input (not suspended): the controller's buttons are the list's.
    pub fn wants_choice(&self) -> bool {
        (matches!(self.waiting, Some(Host::Choice(_))) || self.item_pc.is_some() || self.easy_chat.is_some()) && self.choice.as_ref().is_some_and(ChoiceList::is_open)
    }
    /// The script's list, open or suspended, for the part that draws it and the prompt bar.
    pub fn choice(&self) -> Option<&ChoiceList> {
        self.choice.as_ref()
    }
    pub(super) fn choice_mut(&mut self) -> Option<&mut ChoiceList> {
        self.choice.as_mut()
    }
    /// The player answered the open list: the value to write into VAR_RESULT and whether the list closes.
    pub(super) fn answer_choice(&mut self, value: u16, closes: bool) {
        self.choice_answer = Some((value, closes));
    }
    pub fn reset_world(&mut self, simulation: &mut Simulation) {
        if let Some(world) = self.fixture.take() {
            simulation.world = world;
            simulation.dirty = true;
        }
    }
    fn stop(&mut self) {
        // The object a script belongs to is the script's own: no script, no one selected.
        self.selected = 0;
        self.moved = 0;
        self.came = 0;
        self.walked.clear();
        self.leaving = None;
        self.door_open = false;
        self.hold = Default::default();
        self.transition = false;
        self.vm = None;
        // A circle still opening when the script ends any way is open (the flag is set: the level is full light).
        self.flash_open = None;
        self.money_box = false;
        self.elevator_frames = 0;
        self.ferry_frames = 0;
        self.legend = Default::default();
        self.elevator_elapsed = 0;
        self.lift_floor = None;
        self.coins_box = false;
        self.powder_box = false;
        self.slots = None;
        self.sighting = None;
        self.mon_pic = None;
        self.waiting = None;
        self.choice = None;
        self.choice_answer = None;
        // What a script opened ends with it, however it ends: a close look at a thing, and the last page it left in the box.
        self.exhibit = None;
        self.diploma = None;
        self.last_page.clear();
        self.before = None;
        self.before_game = None;
        self.before_actors = None;
        self.actors.clear_tasks();
        // A scene a script began ends with it (the ship has been taken off the map by then, when the script ran to its end).
        self.departure.clear();
        // RemoveCameraObject: the camera is the player's again, whatever ended the script.
        self.actors.remove_camera();
        // What a script lit or opened ends with it, in this one place (an end, an early end, "I'm stuck"): the PC's screen goes dark.
        // (The choice list above, the held message and the camera object are the same rule.)
        self.pc.clear();
        self.item_pc = None;
        self.item_pc_was_asking = false;
        self.easy_chat = None;
        self.braille_cursor = None;
        self.braille_reading = None;
        // A fade that was still going stops at once, and a colour it held is gone.
        self.fade.abandon();
    }
    /// The player's PC's item storage is up (its script waits for it).
    pub(super) fn item_pc_active(&self) -> bool {
        self.item_pc.is_some()
    }
    /// What the item storage says is printed at once (`item_pc::Phase::prints_at_once`, with the item_pc.c lines): the quantity question, the "Withdrew X" and "no more room" lines and every list's
    /// line but the top menu's "What would you like to do?", which is typed at TEXT SPEED.
    pub(super) fn item_pc_at_once(&self) -> bool {
        self.item_pc.as_ref().is_some_and(|f| f.phase.prints_at_once())
    }
    /// The item storage asks a quantity: the arrows' repeat is the game's list repeat (menu_repeat.rs), as FireRed's JOY_REPT.
    pub(super) fn item_pc_asking(&self) -> bool {
        self.item_pc.as_ref().is_some_and(|f| f.phase.amount().is_some())
    }
    /// The amount of the quantity box as the page ends with it (`item_pc::amount_text`), while the quantity is asked.
    pub(super) fn item_pc_amount(&self) -> Option<String> {
        self.item_pc.as_ref().and_then(|f| f.phase.amount()).map(firered_native_prototype::item_pc::amount_text)
    }
    /// I'm stuck (BL-2932): ends a running or waiting script where it is, so a player stuck because a
    /// script waits can act again after the move.
    ///
    /// A script cut short never half happened (BILL's scene: the computer's script sets "helped" long before it brings BILL
    /// back, and a cut between left the ticket out of reach for good): the game goes back to what it was when the script
    /// began (its flags, vars, items and people), one of the states the script's own start could be played from again.
    /// An early end by an error stays as Y-11 has it (what was done stays done).
    pub fn abandon(&mut self, simulation: &mut Simulation, state: &mut State) {
        if self.vm.is_some() {
            if let Some(before) = self.before.take() {
                *state = before;
            }
            if let Some(actors) = self.before_actors.take() {
                self.actors = actors;
            }
        }
        self.stop();
        self.entering = false;
        self.remaining = 0.;
        self.message_ack = false;
        self.wild_mon = None;
        simulation.game.script_locked = false;
        simulation.game.pending_script = None;
        simulation.game.dialogue = None;
    }
    /// A test run with MAP SCENES off (a still, a look; a player always has them on): the map's ON_LOAD script sets its tiles, so a gate, a
    /// barrier or a door stands as a player finds it on entering. Nothing walks, talks or starts by itself, and the save is not written.
    fn load_tiles(&mut self, simulation: &mut Simulation, session: &Session, map: &str) -> Result<(), String> {
        if !self.actor_data.maps.contains_key(map) {
            return Ok(());
        }
        // Tag 1 is MAP_SCRIPT_ON_LOAD.
        let Some(address) = self.actor_data.table(&self.data, map, 1, &session.state)? else {
            return Ok(());
        };
        let label = self.data.labels.iter().find(|(_, a)| **a == address).map(|(s, _)| s.clone()).ok_or("Unlabelled scene")?;
        let mut vm = Vm::start(&self.data, &label)?;
        let mut state = session.state.clone();
        for _ in 0..64 {
            match vm.run(&self.data, &session.data, &mut state, 64)? {
                Step::Budget => {}
                Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => {
                    let cell = simulation.world.script_cell(map, firered_native_prototype::Cell(i32::from(x), i32::from(y)));
                    if let (Some(cell), Some(m)) = (cell, simulation.world.maps.iter_mut().find(|m| m.id == map)) {
                        m.set_metatile(cell, metatile, impassable);
                    }
                }
                // The end, or a command that needs the field running: what is set by now stands.
                _ => break,
            }
        }
        Ok(())
    }
    fn scene(
        &mut self,
        simulation: &mut Simulation,
        session: &mut Session,
        enabled: bool,
    ) -> Result<(), String> {
        if self.active() {
            // (the last of these frames leaves where the script put him)
            self.set_down = Some((simulation.game.map.clone(), simulation.game.position));
            return Ok(());
        }
        // A warp taken since the last load is a map load too, also onto the same map (FireRed's LoadMapFromWarp).
        let warped = std::mem::replace(&mut self.warps_seen, simulation.game.warps) != simulation.game.warps;
        if !enabled {
            let map = simulation.game.map.clone();
            if self.actors.map != map || !self.actors.fixture || warped {
                begin_map_load(session, &simulation.world, &map);
            }
            if let Some(fixture) = self.fixture.take() {
                simulation.world = fixture;
                simulation.dirty = true;
                self.actors = Actors::default();
                self.entry.clear();
            }
            // MAP SCENES off: no map script, trigger or trainer starts by itself, but the people still
            // move by their own movement types (PA-5, 0.9.0 C-3).
            let map = simulation.game.map.clone();
            // (A warp onto the same map loads its people afresh too: nobody stands on, or steps into, the cell the player was placed on.)
            if self.actors.map != map || !self.actors.fixture || warped {
                self.actors.send_home(&mut simulation.world);
                self.actors.load_fixture(&self.actor_data, &map, &mut simulation.world);
                self.actors.add_own(&self.actor_data, &session.state, &mut simulation.world);
                self.load_tiles(simulation, session, &map)?;
                simulation.dirty = true;
            }
            self.taken_in = map;
            return Ok(());
        }
        if self.fixture.is_none() {
            self.fixture = Some(simulation.world.clone());
        }
        if !session.actor_initialized {
            let mut reset = Vm::start(&self.data, "EventScript_ResetAllMapFlags")?;
            if reset.run(&self.data, &session.data, &mut session.state, 1024)? != Step::End {
                return Err("Map initialization did not finish".into());
            }
            session.actor_initialized = true;
        }
        let map = simulation.game.map.clone();
        if self.actors.map != map || self.actors.fixture || warped {
            begin_map_load(session, &simulation.world, &map);
            // FireRed loads a map's layout fresh at every entry (overworld.c LoadMapFromWarp): what a script changed with
            // `setmetatile` last visit is gone, and the map's OnLoad script (run below) puts back what the flags say. The
            // Vermilion Gym's beams are on at every entry until the script's flags say otherwise.
            if let Some(pristine) = self.fixture.as_ref().and_then(|w| w.maps.iter().find(|m| m.id == map)) {
                if let Some(m) = simulation.world.maps.iter_mut().find(|m| m.id == map) {
                    // (A second layout, setmaplayoutindex, changes the behaviours and the terrains too: the stopped currents of B3F and B4F.)
                    // (`set_metatile` gives a cell the new metatile's behaviour, terrain and encounter type, all put back here.)
                    if m.cells != pristine.cells
                        || m.tiles != pristine.tiles
                        || m.behaviors != pristine.behaviors
                        || m.terrains != pristine.terrains
                        || m.encounter_types != pristine.encounter_types
                    {
                        m.cells.clone_from(&pristine.cells);
                        m.tiles.clone_from(&pristine.tiles);
                        m.behaviors.clone_from(&pristine.behaviors);
                        m.terrains.clone_from(&pristine.terrains);
                        m.encounter_types.clone_from(&pristine.encounter_types);
                    }
                }
            }
            // RC-10: the map left behind shows its people back at their places, as its neighbour draws them.
            self.actors.send_home(&mut simulation.world);
            self.actors.load(
                &self.actor_data,
                &map,
                &session.state,
                session.actors.get(&map).map_or(&[], Vec::as_slice),
            )?;
            self.actors.sync(&mut simulation.world, &session.state);
            simulation.dirty = true;
            self.entry = std::collections::VecDeque::from([3, 1, 4, 5]);
            self.blocked.clear();
            self.coord_cell = None;
            // FallWarpEffect_7 (field_effect.c 1283-1287, run by FieldCB_FallWarpExit, 1155): a player who fell through a hole onto water in the Seafoam Islands' B3F or B4F is on
            // the current: VAR_TEMP_1 is 1, which the two maps' OnFrame tables answer (the current carries him on unless both of its boulders
            // are in place). The map load above cleared the temporary variables, so it is set after it.
            if std::mem::take(&mut simulation.game.fell)
                && matches!(map.as_str(), "seafoam_islands_b3f" | "seafoam_islands_b4f")
                && firered_native_prototype::surfable_behavior(simulation.world.map(&map).behavior(simulation.game.position))
            {
                session.state.events.var_set(0x4001, 1)?;
                // SetPlayerAvatarTransitionFlags(PLAYER_AVATAR_FLAG_SURFING): he lands on the water surfing, with FH-17's Pokemon (as
                // ForcePlayerToStartSurfing); the arrival rule (surf::keep) leaves him on foot on these two floors' water otherwise. The carrier is
                // chosen by surf_field::land_from_fall, with the model-fit test surf::keep applies (the kind whose made model can carry him).
                self.fall_landing = true;
            }
            // FireRed gives the player no step before the map's entry scripts and its OnFrame scenes have run: a way
            // through ends with the player held (not a step while the screen is dark), so a scripted walk starts
            // where the player came in and ends on FireRed's cell.
            self.entering = true;
        }
        self.taken_in = map.clone();
        if simulation.game.motion.is_some() || simulation.game.dialogue.is_some() {
            // A line that is up when the map loads (the whiteout's, after a lost battle) is answered first: the entry
            // scripts wait behind it, and the hold does not lock the player while it is up, or A could never close it.
            if self.entering && self.vm.is_none() && simulation.game.dialogue.is_some() {
                simulation.game.script_locked = false;
            }
            return Ok(());
        }
        // The hold: no step before the entry scripts and the ON_FRAME table have been looked at (released below).
        if self.entering {
            simulation.game.script_locked = true;
        }
        // S-5: a trainer that has seen the player: its "!", its walk up, then its own script (its line, the battle).
        if let Some(sighting) = self.sighting.as_mut() {
            simulation.game.script_locked = true;
            self.entering = false;
            if let Some(label) = sighting.advance(&mut self.actors) {
                self.sighting = None;
                if !self.blocked.contains(&label) && simulation.game.pending_script.is_none() {
                    simulation.game.pending_script = Some((label, SPEAKER_FROM_SCRIPT.into()));
                }
            }
            return Ok(());
        }
        let mut address = None;
        let mut entry_tag = None;
        while let Some(tag) = self.entry.pop_front() {
            if let Some(p) = self
                .actor_data
                .table(&self.data, &map, tag, &session.state)?
            {
                address = Some(p);
                entry_tag = Some(tag);
                break;
            }
        }
        // A loaded save's people, once the map's own entry has made them (FireRed's continue restores its object events whole and runs
        // no OnTransition after them), and before anyone looks for the player.
        if address.is_none() {
            if let Some((of, people)) = session.loaded_standing.take() {
                if of == self.actors.map {
                    let here = simulation.world.map(&of);
                    self.actors.stand(&people, |c| here.terrain_walkable(c) || firered_native_prototype::surfable_behavior(here.behavior(c)));
                    self.actors.sync(&mut simulation.world, &session.state);
                    simulation.dirty = true;
                }
            }
        }
        let cell = (map.clone(), simulation.game.position);
        // FireRed's order (field_control_avatar.c ProcessPlayerFieldInput 209-227): CheckForTrainersWantingBattle first, then the OnFrame
        // table (TryRunOnFrameMapScript), then the step's coord events (TryStartStepBasedScript): a trainer who sees the player on a
        // trigger's cell has him before the trigger's scene does (FL-11: nothing on the ground happens to a high flyer).
        let fresh = address.is_none() && !self.title_up && self.coord_cell.as_ref() != Some(&cell) && simulation.game.sky.is_none();
        if fresh {
            if let Some((i, distance)) = first_seeing(&self.actors, &self.data, &simulation.world, &map, simulation.game.position, &session.state) {
                let trainer = &self.actors.actors[i];
                let (id, facing, script) = (trainer.object.local_id, trainer.facing, trainer.object.script.clone());
                self.coord_cell = Some(cell);
                self.actors.exclaim(id);
                // ConfigureAndSetUpOneTrainerBattle runs the approach script at once, and it begins with
                // PlayTrainerEncounterMusic: the song starts with the "!", in the mode the trainer's own command names.
                if let Some((trainer_id, mode)) = Vm::start(&self.data, &script).ok().and_then(|vm| Some((vm.peek_trainer(&self.data)?, vm.peek_battle_mode(&self.data)?))) {
                    self.start_encounter_music(&session.data, trainer_id, mode);
                }
                self.sighting = Some(Sighting::new(id, (distance - 1) as u8, script));
                simulation.game.script_locked = true;
                // TS-5: the player turns to face the trainer, under every preset (the owner: Modern's turn looks right,
                // so FireRed original's rules turn him too, where trainer_see.c leaves him facing the way he was).
                simulation.game.facing = firered_native_prototype::Cell(-facing.0, -facing.1);
                return Ok(());
            }
        }
        if address.is_none() {
            address = self.actor_data.table(&self.data, &map, 2, &session.state)?;
        }
        // FireRed runs a step's script only after the player's own step (field_control_avatar.c ProcessPlayerFieldInput, `tookStep`).
        let own = stepped_onto(&mut self.set_down, &cell);
        if fresh && own && address.is_none() {
            self.coord_cell = Some(cell);
            // A made zone has no FireRed people or triggers of its own.
            let here = self.actor_data.maps.get(&map).map(|m| m.coord_at(simulation.game.position, simulation.game.elevation, &session.state)).transpose()?.flatten();
            if let Some(coord) = here {
                address = Some(self.data.label(&coord.script)?);
            }
        }
        if let Some(p) = address {
            let label = self
                .data
                .labels
                .iter()
                .find(|(_, a)| **a == p)
                .map(|(s, _)| s.clone())
                .ok_or("Unlabelled scene")?;
            if !self.blocked.contains(&label) && simulation.game.pending_script.is_none() {
                simulation.game.pending_script = Some((label, SPEAKER_FROM_SCRIPT.into()));
                simulation.game.script_locked = true;
                // Tag 3 is MAP_SCRIPT_ON_TRANSITION.
                self.transition = entry_tag == Some(3);
            }
        }
        // The hold ends once the entry scripts are done and the OnFrame table has been looked at: with no script
        // started, the player is free; a scene started holds him itself, to its end.
        if self.entering && self.entry.is_empty() && entry_tag.is_none() {
            self.entering = false;
            if simulation.game.pending_script.is_none() && self.vm.is_none() {
                simulation.game.script_locked = false;
            }
        }
        Ok(())
    }
    /// The map's people and triggers, for `--scene`'s first step.
    pub(super) fn line_map(&self, map: &str) -> Option<&firered_native_prototype::actors::Map> {
        self.actor_data.maps.get(map)
    }
    /// Whether a coordinate trigger or a trainer's sight waits on the cell he stands on.
    fn waits_here(&self, simulation: &Simulation, session: &Session) -> bool {
        let game = &simulation.game;
        if game.motion.is_some() || game.sky.is_some() {
            return false;
        }
        let trigger = self.actor_data.maps.get(&game.map).is_some_and(|m| !matches!(m.coord_at(game.position, game.elevation, &session.state), Ok(None)));
        let seen = self.actors.map == game.map && first_seeing(&self.actors, &self.data, &simulation.world, &game.map, game.position, &session.state).is_some();
        trigger || seen
    }
    fn target(&self, map: Option<[u8; 2]>) -> Result<(), String> {
        if let Some(number) = map {
            if self.actor_data.map_id(number)? != self.actors.map {
                return Err("Off-map object operation not ported".into());
            }
        }
        Ok(())
    }
    fn text(&self, address: u32) -> Result<Vec<String>, String> {
        let vm = self.vm.as_ref().ok_or("No current script")?;
        // A text the script shows in place of the original (the aide's last line under EXP. SHARE ON, A-149).
        if let Some((at, raw)) = vm.text_override.as_ref().filter(|(at, _)| *at == address) {
                return decode_pages(raw, &vm.strings, &self.names);
        }
        // `msgbox gStringVar4`: the text a special wrote (the Trainer Tower's speeches).
        if let Some(raw) = vm.string4.as_ref().filter(|_| self.data.imports.get(&address).is_some_and(|name| name == "gStringVar4")) {
            return decode_pages(&(raw.clone() + "$"), &vm.strings, &self.names);
        }
        // The game's own line in place of FireRed's, with the device's real button names filled in (OW-1, OW-3).
        if let Some(line) = self.data.own_line(address) {
            let line = firered_native_prototype::own_words::fill(line, &|name| self.buttons.get(name).cloned())?;
            return decode_pages(&line, &vm.strings, &self.names);
        }
        let (raw, _) = split_text_song(self.data.text(address)?);
        decode_pages(&raw, &vm.strings, &self.names)
    }
    /// The song the original text at `address` starts as it ends ({PLAY_BGM}{MUS_x}, a gym leader's intro), if it has one.
    fn song_of_text(&self, address: u32) -> Option<u16> {
        self.data.text(address).ok().and_then(|t| split_text_song(t).1)
    }
}

/// FireRed's text control {PLAY_BGM}{MUS_x} (the text printer's EXT_CTRL_CODE_PLAY_BGM: PlayBGM of the song, with nothing saved; one
/// text spells it {PLAY_BGM MUS_x}): the words without it, and the song's number. A gym leader's intro ends with it
/// (`MUS_ENCOUNTER_GYM_LEADER`), which is why his script says NO_MUSIC: the song is the text's. A name the song table does not know
/// is left in the text (not ported, an error as every control not ported is).
fn split_text_song(raw: &str) -> (String, Option<u16>) {
    let whole = |raw: &str| (raw.to_string(), None);
    let Some(at) = raw.find("{PLAY_BGM") else { return whole(raw) };
    let after = &raw[at + "{PLAY_BGM".len()..];
    let (name, end) = if let Some(rest) = after.strip_prefix("}{") {
        let Some(close) = rest.find('}') else { return whole(raw) };
        (&rest[..close], at + "{PLAY_BGM}{".len() + close + 1)
    } else if let Some(rest) = after.strip_prefix(' ') {
        let Some(close) = rest.find('}') else { return whole(raw) };
        (&rest[..close], at + "{PLAY_BGM ".len() + close + 1)
    } else {
        return whole(raw);
    };
    let Some(song) = firered_native_prototype::sound::song_number(name) else { return whole(raw) };
    (format!("{}{}", &raw[..at], &raw[end..]), Some(song))
}

/// A shown text's song starts when its last page is on the screen (FireRed's printer reaches the control as it prints the end), or
/// when the box is gone.
fn note_text_song(field: &mut Field, simulation: &Simulation, script_music: &mut super::script_music::ScriptMusic) {
    let Some(song) = field.text_song else { return };
    let on_last = simulation.game.dialogue.as_ref().is_none_or(|(_, pages, at)| *at + 1 >= pages.len());
    if on_last {
        field.text_song = None;
        let default = simulation.world.map(&simulation.game.map).music;
        script_music.command(firered_native_prototype::field::MusicCmd::Play { song, save: false }, default);
    }
}

/// Before the field's update: the names of the device's buttons for a text's {BUTTON:X} mark. X is an action of the field's own
/// prompt bar (MOVE, RUN, TALK, MENU, TEAM) and the name is the one the bar shows for it on the device in use, so a text and the
/// bar never disagree (OW-3).
pub(super) fn note_device(mut field: ResMut<Field>, pad: Res<super::gamepad::Pad>) {
    let named: std::collections::HashMap<String, String> =
        super::field_hud::prompts(pad.shows_pad(), &pad, false, None, true).into_iter().map(|(glyph, action)| (action, glyph)).collect();
    if field.buttons != named {
        field.buttons = named;
    }
}

/// The controls of an original text that only choose how the letters look: {FONT_NORMAL}, {FONT_MALE}, {FONT_FEMALE}, {FONT_SMALL}
/// (the JP games' way of marking who speaks), {COLOR x} and {SHADOW x} (the speaker's colours). The words are the same
/// whichever they are, and the game shows its one font, so they are dropped (Daisy's "There you go! All done." says
/// {FONT_NORMAL} and {FONT_FEMALE}); every other control stays "not ported".
fn strip_look_controls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        match after.find('}') {
            Some(close) if is_look_control(&after[1..close]) => rest = &after[close + 1..],
            _ => {
                out.push('{');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_look_control(inner: &str) -> bool {
    // {KUN} is FireRed's empty string in English (gExpandedPlaceholder_Kun); {PAUSE n}, {PAUSE_MUSIC} and {RESUME_MUSIC} are the
    // printer's waits and the song's pause (the game shows its pages at once, so they leave nothing in the words).
    inner.starts_with("FONT_") && !inner.contains(' ')
        || inner.starts_with("COLOR ")
        || inner.starts_with("SHADOW ")
        || inner == "KUN"
        || inner == "PAUSE_MUSIC"
        || inner == "RESUME_MUSIC"
        || inner.strip_prefix("PAUSE 0x").is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// An original text as the field shows it: split into pages, line breaks, the player's and rival's
/// names and the script's string variables filled in. Err for a placeholder or control code that is
/// not ported (the game does not show those).
pub(super) fn decode_pages(raw: &str, strings: &[String], names: &[String; 2]) -> Result<Vec<String>, String> {
    let mut text = raw.trim_end_matches('$').replace("{PLAYER}", &names[0]).replace("{RIVAL}", &names[1]);
    // {PLUS} is the Control Pad glyph "+" (the Joyful Game Corner man's DODRIO BERRY-PICKING card: "the + Control Pad").
    text = text.replace("{PLUS}", "+");
    for (i, value) in strings.iter().enumerate() {
        text = text.replace(&format!("{{STR_VAR_{}}}", i + 1), value);
    }
    let text = strip_look_controls(&text);
    if text.contains('{') || text.contains('}') {
        return Err("Unported original text placeholder/control".into());
    }
    // Existing native dialogue presents instant pages; print/fanfare timing is deferred.
    Ok(text
        .split("\\p")
        .flat_map(|page| {
            let page = page.replace("\\n", "\n").replace("\\l", "\n").replace("\\\"", "\"");
            // FireRed's box shows two lines: a longer page scrolls on, two lines at a time (Y-16).
            let pages = firered_native_prototype::intro::scroll_pages(&page);
            if pages.is_empty() { vec![page] } else { pages }
        })
        .collect())
}

/// A trainer's Pokémon as the battle takes them, in order (trainer_parties.h): its kinds at their levels with the fixed
/// IVs and its own moves; the Oak's-lab rivals with the battle data's rival personality (their first-battle tutorial).
/// The story's trainer battles and the rival practice battle share it (BL-3113, D-296 RB-1).
pub(super) fn trainer_foes(
    battle_data: &firered_native_prototype::battle::Data,
    data: &firered_native_prototype::core::Data,
    trainer: u16,
) -> Result<(firered_native_prototype::core::Trainer, std::collections::VecDeque<firered_native_prototype::battle::Mon>), String> {
    trainer_foes_with(battle_data, data, trainer, None)
}
/// `trainer_foes` with the trainer's Mega Evolution (0.17.0, mega_teams): the team holds its stone, a Pokemon of the kind put in
/// the place of the closest one where the team has none (D-521, D-533), the team no larger.
pub(super) fn trainer_foes_with(
    battle_data: &firered_native_prototype::battle::Data,
    data: &firered_native_prototype::core::Data,
    trainer: u16,
    mega: Option<&firered_native_prototype::mega_teams::Row>,
) -> Result<(firered_native_prototype::core::Trainer, std::collections::VecDeque<firered_native_prototype::battle::Mon>), String> {
    let mut t = data.trainer(trainer).cloned().ok_or_else(|| format!("Trainer {trainer} is not in the game data"))?;
    if let Some(row) = mega {
        firered_native_prototype::mega_teams::apply(data, &mut t, row)?;
    }
    let kind_key = |id: u16| super::models::species_key(data, id);
    // The personality's name hash is of the kind's id name, as before: a key, not a shown name.
    let names = |id: u16| data.species_id_name(id);
    let personalities: Vec<u32> = if matches!(trainer, 326..=328) { vec![battle_data.rival_personality; t.party.len()] } else { t.personalities(names) };
    let mut foes = std::collections::VecDeque::new();
    for ((kind, level, iv, item, moves), personality) in t.party.iter().zip(personalities) {
        let key = kind_key(*kind);
        let index = battle_data.species.iter().position(|s| s.name.eq_ignore_ascii_case(&key)).ok_or_else(|| format!("Trainer {trainer}'s {key} is not battle-ready"))?;
        let fixed = u16::from(*iv) * 31 / 255;
        let mut mon = firered_native_prototype::battle::Mon::create_at_level(battle_data, index, u16::from(*level), [fixed; 6], [0; 6], personality)?;
        // E-1c (D-362 points 1 and 2): the trainer's own moves, else FireRed's for its kind and level
        // (GiveMonInitialMoveset, core::Data::initial_moves), each through the one gate: a move the engine claims
        // under the battle's rules. One it does not claim yet stays out (it opens with its script); none at all keeps
        // the battle data's list.
        let claimed = |m: &str| battle_data.moves.contains_key(m) || firered_native_prototype::engine::active().is_some_and(|all| firered_native_prototype::engine::claims(all, m, battle_data.modern_numbers));
        let name = |m: u16| data.ids.iter().find(|(k, v)| **v == m && k.starts_with("MOVE_")).map(|(k, _)| k.clone());
        // Point 6 (D-364): with no set moves, the last four OPEN moves of its level-up list; a set move not open yet is
        // left out; STRUGGLE only if none is left. No trainer is ever "cannot be fought".
        let own: Vec<u16> = if moves.is_empty() {
            data.initial_moves_where(*kind, *level, |m| name(m).is_some_and(|n| claimed(&n))).into_iter().filter(|&m| m != 0).collect()
        } else {
            moves.clone()
        };
        let names: Vec<String> = own.iter().filter_map(|&m| name(m)).filter(|m| claimed(m)).collect();
        if names.is_empty() {
            mon.moves = vec![firered_native_prototype::battle::STRUGGLE.to_string()];
            mon.pp = vec![1];
        } else {
            mon.pp = names.iter().map(|m| battle_data.move_data(m).map_or(0, |mv| mv.pp)).collect();
            mon.moves = names;
        }
        // The trainer's own held item (CreateNPCTrainerParty: MON_DATA_HELD_ITEM from the party's heldItem).
        mon.held_item = (*item != 0)
            .then(|| data.ids.iter().find(|(k, v)| **v == *item && k.starts_with("ITEM_")).map(|(k, _)| k.clone()))
            .flatten();
        mon.held_item_id = *item;
        mon.held_item_name = data.items.get(item).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("").to_string();
        foes.push_back(mon);
    }
    Ok((t, foes))
}

/// The first team Pokémon with HP above 0, as the battle takes it (its slot and battle copy).
pub(super) fn first_usable(
    battle_data: &firered_native_prototype::battle::Data,
    data: &firered_native_prototype::core::Data,
    party: &[firered_native_prototype::core::Pokemon],
) -> Result<(usize, firered_native_prototype::battle::Mon), String> {
    let slot = party.iter().position(|p| p.hp != 0).ok_or("Trainer battle requires a usable party Pokémon")?;
    Ok((slot, firered_native_prototype::battle::Mon::from_pokemon(battle_data, data, &party[slot])?))
}

/// The rival practice battle ("Rival battle", B / Y; BL-3113, D-296 RB-1 to RB-3): the first team Pokémon with HP above
/// 0 against the first Pokémon of the lab rival FireRed pairs with the recorded starter (starter::rival_trainer; trainer
/// 326 when none is recorded), built as start_trainer_battle builds the story's, with the first battle's tutorial gates.
/// Nothing is changed in the save: no POKeDEX mark, no random number drawn. Err with the line to show when no team
/// Pokémon can battle.
pub(super) fn practice_rival(
    battle_data: &firered_native_prototype::battle::Data,
    data: &firered_native_prototype::core::Data,
    state: &firered_native_prototype::core::State,
) -> Result<firered_native_prototype::battle::Battle, String> {
    if !state.party.iter().any(|p| p.hp != 0) {
        return Err(PRACTICE_NO_TEAM.into());
    }
    let trainer = firered_native_prototype::starter::rival_trainer(data, state).unwrap_or(326);
    let (_, mut foes) = trainer_foes(battle_data, data, trainer)?;
    let first = foes.pop_front().ok_or("Trainer has no Pokémon")?;
    let (slot, player_mon) = first_usable(battle_data, data, &state.party)?;
    // Both parties in party order, so ROAR and WHIRLWIND work here as in the story; nothing is written back (RB-3).
    let order: Vec<firered_native_prototype::battle::Mon> =
        state.party.iter().map(|p| firered_native_prototype::battle::Mon::from_pokemon(battle_data, data, p).unwrap_or_else(|_| {
            let mut m = player_mon.clone();
            m.hp = 0;
            m
        })).collect();
    let rival: Vec<firered_native_prototype::battle::Mon> = std::iter::once(first.clone()).chain(foes).collect();
    let (mine, theirs) = (player_mon.name.to_uppercase(), first.name.to_uppercase());
    let mut battle = firered_native_prototype::battle::Battle::from_matchup(battle_data, player_mon, first, state.rng.state);
    // The practice battle's own first lines (it is not the director's: the screen shows the log).
    battle.log = vec![format!("RIVAL sent out {theirs}! Go, {mine}!"), "OAK: A battle is won by reducing your opponent's HP to zero.".into()];
    // The caller's data follows the save's rules (Screen::follow_rules); the battle takes the rules of that data.
    battle.set_modern_rules(battle_data.modern_numbers);
    battle.set_modern_abilities(state.rules().abilities() && battle_data.modern_numbers);
    set_mega(&mut battle, data, state, battle_data.modern_numbers);
    battle.set_badges(badge_bits(state));
    battle.set_obedience_badges(real_badge_bits(state));
    battle.set_owner(state.trainer_id, state.player_name());
    battle.flags = 0;
    battle.first_battle = true;
    battle.party_order = [order, rival];
    battle.party_active = [slot, 0, 0, 0];
    Ok(battle)
}
/// RB-3's line: no team Pokémon can battle, so no practice battle opens.
pub(super) const PRACTICE_NO_TEAM: &str = "There is no POKéMON on your team that can battle.";

/// The battle's rule ground for a battle starting where the player stands (BattleSetup_GetTerrainId; design
/// BATTLE-B0 section 1): CAMOUFLAGE, NATURE POWER and SECRET POWER read it.
fn rule_ground(simulation: &Simulation) -> u8 {
    simulation.world.map(&simulation.game.map).battle_ground(simulation.game.position)
}
/// The Trainer Tower's battle waits as a trainer battle of this mode and this row of the trainers' table (made for each battle by
/// `start_tower_battle`; no real trainer has either number). Its end is the trainer battle's, with no money, no pickup, no flag and no
/// whiteout (a loss goes on to the script's WarpToLobbyLost).
const TOWER_MODE: u8 = 200;
const TOWER_TRAINER: u16 = 1000;
/// DoTrainerTowerBattle (trainer_tower.c): the Tower's foes (`trainer_tower::Encounter`) fight as a trainer's party: a row of the table
/// for the opponent's name, class and picture, the foes' kinds, levels, held items and moves (their IVs as one number, their EVs and
/// personalities as a trainer's are made), a double battle when the floor is one. BATTLE_TYPE_TRAINER_TOWER: no experience, and the row pays
/// no money (class money 0).
fn start_tower_battle(
    field: &mut Field,
    battle: &mut super::battle_screen::Screen,
    session: &mut Session,
    encounter: &firered_native_prototype::trainer_tower::Encounter,
) -> Result<(), String> {
    let party: Vec<(u16, u8, u8, u16, Vec<u16>)> = encounter
        .foes
        .iter()
        .map(|p| {
            let iv = ((u32::from(p.ivs[0]) * 255 + 30) / 31).min(255) as u8;
            (p.species, p.level, iv, p.held_item, p.moves.iter().copied().filter(|m| *m != 0).collect())
        })
        .collect();
    session.data.trainers.insert(
        TOWER_TRAINER.to_string(),
        firered_native_prototype::core::Trainer {
            key: "TRAINER_TRAINER_TOWER".into(),
            pic: encounter.pic.clone().unwrap_or_default(),
            cls: encounter.class_name.clone(),
            name: encounter.name.clone(),
            double: encounter.double,
            female: false,
            money: 0,
            encounter: String::new(),
            party,
            items: Vec::new(),
        },
    );
    if encounter.double {
        start_double_battle(field, battle, session, TOWER_TRAINER)?;
    } else {
        start_trainer_battle(field, battle, session, TOWER_TRAINER)?;
    }
    battle.battle.no_exp = true;
    Ok(())
}
fn start_trainer_battle(
    field: &mut Field,
    battle: &mut super::battle_screen::Screen,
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
    battle.battle.foe_rank = t.rank();
    battle.battle.foe_items = t
        .items
        .iter()
        .filter_map(|id| firered_native_prototype::battle::FoeItem::from_id(&session.data.ids, *id))
        .collect();
    battle.opening = super::battle_director::opening_lines(Some(&field.trainer_label), &battle.battle.mons[1].name);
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
    battle.foe_people = field.foe_figures(trainer, &session.state);
    battle.learn.clear();
    Ok(())
}
/// How a trainer's battle played out in `headless_trainer_fight`: whether the player's team won, and, for a loss, who beat it and with how many of
/// the trainer's Pokemon still standing (or the engine's own error).
#[cfg(test)]
pub(super) struct Fought {
    pub won: bool,
    pub why: String,
    pub turns: u32,
}

/// A trainer's single battle played by the battle code alone (no window, no director, no keys): the team the state holds against the trainer's
/// party, the field's own steps between turns (`team_in_battle`, `next_foe`: the replacements, the foe's next Pokemon, the experience), the
/// move the story smoke's walker would press (`story_smoke::best_move`) and the first Pokemon able when the chooser opens. The caller keeps the team
/// as it was (the fight changes HP, PP, experience).
#[cfg(test)]
pub(super) fn headless_trainer_fight(session: &mut Session, trainer: u16) -> Result<Fought, String> {
    use super::battle_screen::{Action, Screen};
    let mut field = Field::new(0);
    let mut screen = Screen::new(true);
    start_trainer_battle(&mut field, &mut screen, session, trainer)?;
    let (mut turns, mut idle) = (0u32, 0u32);
    for _ in 0..20_000 {
        field.wild_party_slot = field.trainer_party_slot;
        sync_trainer_bench(&mut field, &mut screen.battle, session);
        team_in_battle(&mut field, &mut screen, session);
        field.trainer_party_slot = field.wild_party_slot;
        next_foe(&mut field, &mut screen, session, false);
        screen.learn.clear();
        screen.evolve_after.clear();
        if !screen.error.is_empty() {
            return Ok(Fought { won: false, why: format!("the battle stopped with an error: {}", screen.error), turns });
        }
        match screen.battle.winner {
            Some(0) if field.trainer_bench.is_empty() => return Ok(Fought { won: true, why: String::new(), turns }),
            Some(1) => {
                let foe = &screen.battle.mons[1];
                let left = field.trainer_bench.len() + usize::from(foe.hp > 0);
                return Ok(Fought { won: false, why: format!("lost to {} L{} ({left} of the trainer's {} Pokemon still standing)", foe.name, foe.level, field.trainer_party_len), turns });
            }
            _ => {}
        }
        if let Some(ask) = screen.use_next.as_mut().filter(|u| u.answer.is_none()) {
            ask.answer = Some(true);
            continue;
        }
        if screen.team.is_some() {
            let party = session.state.party.len();
            match (0..party).find(|&i| screen.sendable(i, session)) {
                Some(slot) => screen.act(Action::Slot(slot), session),
                None => return Ok(Fought { won: false, why: "the chooser is open and no Pokemon can be sent in".into(), turns }),
            }
            continue;
        }
        if screen.battle.winner.is_some() || screen.double_pick.is_some() {
            idle += 1;
            if idle > 50 {
                return Ok(Fought { won: false, why: format!("the battle stood still (winner {:?})", screen.battle.winner), turns });
            }
            continue;
        }
        idle = 0;
        if screen.auto_move(session, true) {
            turns += 1;
            continue;
        }
        let slot = match super::story_smoke::best_move(&screen) {
            KeyCode::Digit2 => 1,
            KeyCode::Digit3 => 2,
            KeyCode::Digit4 => 3,
            KeyCode::Digit5 => return Ok(Fought { won: false, why: "no move left that can hurt the foe".into(), turns }),
            _ => 0,
        };
        screen.act(Action::Move(slot), session);
        turns += 1;
    }
    Ok(Fought { won: false, why: "the battle went on past 20000 steps".into(), turns })
}

/// R-2 D-7 (C-6, B-1): a double trainer battle (trainerbattle mode 4: trainerbattle_double, one trainer with both Pokemon out). Each
/// side's first two able Pokemon in party order are the two places (`Battle::from_double`; SetBattlePartyIds,
/// battle_controllers.c 290-352): the player's from the team, the trainer's from its party. The rest of the trainer's party (none,
/// for every double trainer in the data: B-9) is not read. The player's whole team goes in as the battle's party order, so a
/// replacement can come from it (B-8). The battle's turns stop at each faint for the field (`Battle::exp_stops`: B-10's EXP, B-8's
/// replacement), which `double_in_battle` serves.
fn start_double_battle(
    field: &mut Field,
    battle: &mut super::battle_screen::Screen,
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
    battle.battle.foe_rank = t.rank();
    // The trainer's bag as BattleAI_HandleItemUseBeforeAISetup fills battleHistory (battle_ai_script_commands.c 276-283): its items in order,
    // none left out, and the count they started at; the AI's ShouldUseItem takes each from its place.
    battle.battle.foe_item_slots = Default::default();
    battle.battle.foe_items_no = 0;
    for id in t.items.iter().filter(|id| **id != 0).take(4) {
        let at = usize::from(battle.battle.foe_items_no);
        battle.battle.foe_item_slots[at] = firered_native_prototype::battle::FoeItem::from_data(&session.data, *id);
        battle.battle.foe_items_no += 1;
    }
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
    battle.foe_people = field.foe_figures(trainer, &session.state);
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
fn double_in_battle(field: &mut Field, screen: &mut super::battle_screen::Screen, session: &mut Session) {
    if !screen.battle.double {
        return;
    }
    // The player's Pokemon that left the field by choice this turn (`DoubleAction::Switch`) go back to their team entries as `left_field`
    // kept them (the write-back a single battle's chosen switch makes), and the newcomers are in the experience record.
    for slot in std::mem::take(&mut screen.battle.switched_out) {
        if let (Some(out), Some(pmon)) = (screen.battle.party_order[0].get(slot), session.state.party.get_mut(slot)) {
            out.sync_to_pokemon(pmon);
        }
    }
    // The kinds the trainer sent in by its own choice (AI_TrySwitchOrUseItem's switch) are seen, as the ones it sends in for a faint are.
    for (species, personality) in std::mem::take(&mut screen.battle.foe_sent_out) {
        if let Some(kind) = session.data.ids.get(&format!("SPECIES_{}", species.to_ascii_uppercase())).copied() {
            let _ = session.state.pokedex.set_seen(kind, personality);
        }
    }
    screen.party_slot = screen.battle.party_active[0];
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
        let owed = |screen: &super::battle_screen::Screen, places: [usize; 2]| places.into_iter().find(|&b| screen.battle.replacement_owed.get(b).copied().unwrap_or(false));
        // The trainer's own replacement (OpponentHandleChoosePokemon: GetMostSuitableMonToSwitchInto, the first able one if none): FireRed's
        // every double trainer has two Pokemon, so this stands for a battle of the data that gives one a third (the replacement is built
        // as FireRed has it, not refused).
        if let Some(b) = owed(screen, [1, 3]) {
            bring_double_foe(field, screen, session, b);
            if !screen.error.is_empty() {
                break;
            }
            continue;
        }
        if owed(screen, [0, 2]).is_some() {
            // The first of the places is asked; the next is asked when this one is filled.
            let b = owed(screen, [0, 2]).unwrap_or(0);
            let first = screen.battle.reserve(0).first().copied().unwrap_or(0);
            field.double_fill = Some(b);
            screen.team = Some(super::battle_screen::TeamPick { forced: true, cursor: first, note: None, baton: None, item: None });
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

/// A double battle's foe place `b` fell and the trainer has another Pokemon: the one FireRed's choice makes
/// (`engine::double_foe_replacement`, the first able one in party order when the engine's data is not there) comes in, saying
/// "TRAINER sent out X!" (BattleScript_FaintedMonSendOutNew), and is seen in the POKeDEX.
fn bring_double_foe(field: &Field, screen: &mut super::battle_screen::Screen, session: &mut Session, b: usize) {
    let slot = match firered_native_prototype::engine::active() {
        Some(all) => firered_native_prototype::engine::double_foe_replacement(&mut screen.battle, all, b).unwrap_or_else(|e| {
            eprintln!("[battle] the trainer's choice: {e}");
            None
        }),
        None => screen.battle.reserve(1).first().copied(),
    };
    let Some(slot) = slot.or_else(|| screen.battle.reserve(1).first().copied()) else {
        screen.error = format!("battler {b} is owed a replacement and its trainer has nobody to send in");
        return;
    };
    let next = screen.battle.party_order[1][slot].clone();
    if let Some(kind) = session.data.ids.get(&format!("SPECIES_{}", next.species.to_ascii_uppercase())).copied() {
        let _ = session.state.pokedex.set_seen(kind, next.personality);
    }
    let line = format!("{} sent out {}!", field.trainer_label, next.shown_name());
    if let Err(e) = screen.battle.replace_double(&screen.data, b, slot, line) {
        screen.error = e;
    }
}

/// B-8: the team chooser's pick comes in for the empty place of battler `b` (BattleScript_FaintedMonSendOutNew, battle_scripts_1.s
/// 2866-2878). The one that fell goes back to its team place as it is (down), and the one coming in is the team's Pokemon as it
/// stands now, so experience it got from the bench is in it.
fn fill_double_place(screen: &mut super::battle_screen::Screen, session: &mut Session, b: usize, slot: usize) {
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
fn give_double_exp(screen: &mut super::battle_screen::Screen, session: &mut Session) {
    use firered_native_prototype::{battle::Mon, core::Pokemon, engine_items};
    let owed = std::mem::take(&mut screen.battle.exp_owed);
    let Session { data, state, .. } = &mut *session;
    let engine = firered_native_prototype::engine::active().is_some();
    let team_share = state.rules().exp_share();
    let state_rules = state.rules();
    let runnable = super::battle_screen::runnable_moves(data, &screen.data, screen.modern);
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
                .map_or_else(|_| super::battle_screen::party_name_of(data, &state.party[slot]), |m| m.name)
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
                        let lines = super::battle_screen::learn_lines(data, slot, &name, &steps, &mut screen.learn);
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
/// - Yours faints with others healthy: "X fainted!" and the battle goes on. In a wild battle "Use next
///   POKéMON?" comes first, a trainer's battle asks none. Then the chooser asks "Who will you send in?", no
///   way back, its cursor on the first healthy one, one left or many. A whiteout only when the whole team
///   has fainted.
/// - The foe faints: the experience is shared between the participants still standing (Cmd_getexp);
///   the benched ones are credited here.
pub(super) fn send_in(
    mut field: ResMut<Field>,
    mut battle: ResMut<super::battle_screen::Screen>,
    mut session: ResMut<Session>,
    prefs: Res<Preferences>,
    director: Res<super::battle_director::Director>,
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
    let ready = director.ready_for_a_turn(&battle.battle);
    battle.auto_move(&mut session, ready);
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
///   (sText_PlayerWhiteoutAgainstTrainer), then the money and "whited out!"; the field says only where he scurried to.
fn say_battle_end(field: &mut Field, battle: &mut super::battle_screen::Screen, session: &Session) {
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
    let script_text = |field: &Field, address: u32| -> Vec<(String, Option<String>)> {
        // One person's text is one string: each page but the last goes on to the next (engine::continues_string).
        let pages = if address == 0 { Vec::new() } else { field.text(address).unwrap_or_default() };
        let last = pages.len().saturating_sub(1);
        pages.into_iter().enumerate().map(|(i, l)| (l, Some(if i < last { firered_native_prototype::engine::SPEECH_ID } else { firered_native_prototype::engine::SPEECH_LAST_ID }.to_string()))).collect()
    };
    // OAK's strings page by page as engine::say_oak says them: a page followed by "\\p" carries the page mark (it goes on in its string), the
    // last one the string's own id.
    let oak = |id: &'static str| {
        let pages = firered_native_prototype::engine::string_pages(id, player);
        let last = pages.len().saturating_sub(1);
        pages.into_iter().enumerate().map(move |(i, l)| (l, Some(if i < last { firered_native_prototype::engine::page_id(id) } else { id.to_string() })))
    };
    let mut lines: Vec<(String, Option<String>)> = Vec::new();
    match battle.battle.winner {
        Some(0) => {
            // A trainer's next Pokemon is still to come (next_foe sends it in).
            if trainer.is_some() && !field.trainer_bench.is_empty() {
                return;
            }
            if let Some(trainer) = trainer {
                lines.push((firered_native_prototype::engine::trainer_end_line(true, player, &field.trainer_label), Some("STRINGID_PLAYERDEFEATEDTRAINER1".to_string())));
                lines.extend(script_text(field, field.vm.as_ref().map_or(0, |vm| vm.battle_defeat_text)));
                let base = session.data.trainer(trainer).map_or(0, |t| t.prize());
                let prize = if battle.battle.prize_doubled { base * 2 } else { base };
                if mode != firered_native_prototype::master_trainers::DUEL_MODE {
                    lines.push((format!("{player} got {}\nfor winning!", firered_native_prototype::money(prize)), Some("STRINGID_PLAYERGOTMONEY".to_string())));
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
                    lines.push((format!("{player} is out of\nusable POKéMON!"), Some("STRINGID_PLAYERWHITEOUT".to_string())));
                }
                if trainer.is_some() {
                    lines.push((firered_native_prototype::engine::trainer_end_line(false, player, &field.trainer_label), Some("STRINGID_PLAYERLOSTAGAINSTENEMYTRAINER".to_string())));
                }
                // ... then the money and "whited out!", still in the battle (STRINGID_PLAYERWHITEOUT2 / PLAYERPAIDPRIZEMONEY).
                if mode != firered_native_prototype::master_trainers::DUEL_MODE && mode != TOWER_MODE {
                    let lost = if trainer.is_some() { Lost::Trainer } else { Lost::Wild };
                    let pages = whiteout_lines(player, lost, session.state.whiteout_money_loss());
                    let last = pages.len() - 1;
                    lines.extend(pages.into_iter().enumerate().map(|(i, l)| (l, Some(if i < last { firered_native_prototype::engine::SPEECH_ID } else { firered_native_prototype::engine::SPEECH_LAST_ID }.to_string()))));
                    field.whiteout_said = true;
                }
            }
        }
        _ => return,
    }
    field.end_said = true;
    for (text, id) in lines {
        battle.battle.say(text, id.as_deref());
    }
}

/// The battle-flow smoke's trainer battle (BL-2951): started as a script's trainerbattle would start it
/// (single battle, the script waiting), each of the trainer's Pokémon on 1 HP when `weak`.
pub(super) fn begin_trainer_battle_for_smoke(
    trainer: u16,
    weak: bool,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::battle_screen::Screen,
) -> Result<(), String> {
    begin_trainer_battle_from_person_for_smoke(trainer, 0, weak, field, simulation, session, battle)
}

/// The same, started as the script of the person `person` (a map object's local id; 0 none) would start it: the person stands in the
/// battle as the foe's trainer does (the battle scene's own run, 0.16.0).
pub(super) fn begin_trainer_battle_from_person_for_smoke(
    trainer: u16,
    person: u16,
    weak: bool,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::battle_screen::Screen,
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

/// The foe's member `slot` (0 the one in battle, then the bench in its order) given `status`; false with no such member.
pub(super) fn set_foe_status_for_smoke(slot: usize, status: u32, field: &mut Field, battle: &mut super::battle_screen::Screen) -> bool {
    let mon = match slot {
        0 => battle.battle.mons.get_mut(1),
        n => field.trainer_bench.get_mut(n - 1),
    };
    match mon {
        Some(m) => {
            m.status = status;
            true
        }
        None => false,
    }
}

/// The battle-flow smoke's double battle (R-2 D-8's pictures): started as the trainerbattle of mode 4 would start it, the left foe on
/// 1 HP so the first move empties its place.
pub(super) fn begin_double_battle_for_smoke(
    trainer: u16,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::battle_screen::Screen,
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
pub(super) fn begin_script_for_smoke(label: &str, field: &mut Field, simulation: &mut Simulation) -> Result<(), String> {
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
fn next_foe(field: &mut Field, battle: &mut super::battle_screen::Screen, session: &mut Session, shift: bool) {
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
        let [about, question] = super::battle_screen::shift_pages(&field.trainer_label, &next.name, &session.state.player_name());
        b.say(about, Some("STRINGID_ENEMYABOUTTOSWITCHPKMN#"));
        b.say(question, Some("STRINGID_ENEMYABOUTTOSWITCHPKMN"));
        b.winner = None;
        // The first page stays up above the question while the chooser is open (the owner: which Pokemon is coming next).
        battle.about = Some(super::battle_screen::shift_pages(&field.trainer_label, &next.name, &session.state.player_name())[0].clone());
        field.shift_pending = true;
        // The party screen is not opened yet: the fainted line waits for its button, the two lines follow, then the YES/NO box
        // (Cmd_yesnobox); YES opens the party screen (team_in_battle), NO lets the foe's next Pokémon come in.
        battle.use_next = Some(super::battle_screen::UseNext { cursor: 0, answer: None, first, shift: true });
        return;
    }
    bring_next_foe(field, battle, session);
}

/// BL-3150: which of the trainer's Pokémon still to come it sends in: FireRed's choice (engine::most_suitable_switch_in,
/// the one in battle leaving); the first in party order when the engine's data is not there.
fn foe_pick(field: &Field, battle: &super::battle_screen::Screen) -> usize {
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
fn sync_trainer_bench(field: &mut Field, b: &mut firered_native_prototype::battle::Battle, session: &mut Session) {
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
fn bring_next_foe(field: &mut Field, battle: &mut super::battle_screen::Screen, session: &mut Session) {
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
fn keep_parties(field: &Field, battle: &mut firered_native_prototype::battle::Battle, party: &[firered_native_prototype::core::Pokemon], data: &firered_native_prototype::core::Data, battle_data: &firered_native_prototype::battle::Data, rules_exp_share: bool) {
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
fn forced_switch_back(field: &mut Field, battle: &mut firered_native_prototype::battle::Battle, state: &mut firered_native_prototype::core::State, data: &firered_native_prototype::core::Data) {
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
const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;

/// D-582: the walk around the Route 5 Day Care's hand-over, from what the finished script did to the save: a Pokemon kept that was not (left) or
/// one no longer kept (taken back). Its own script, and (kind, leaving, the man's cell, the Pokemon's cell, the door).
#[allow(clippy::type_complexity)]
fn day_care_hand_over(
    field: &Field,
    session: &Session,
    simulation: &Simulation,
    scripted: bool,
) -> Option<(String, (u16, bool, firered_native_prototype::Cell, firered_native_prototype::Cell, firered_native_prototype::Cell))> {
    use firered_native_prototype::{day_care_walk, Cell};
    let map = simulation.world.map(&simulation.game.map);
    if !scripted || map.source != "Route5_PokemonDayCare" {
        return None;
    }
    let before = field.before.as_ref()?.route5_day_care.as_ref().map(|k| k.mon.species);
    let after = session.state.route5_day_care.as_ref().map(|k| k.mon.species);
    let (species, leaving) = match (before, after) {
        (None, Some(s)) => (s, true),
        (Some(s), None) => (s, false),
        _ => return None,
    };
    let man = field.actors.actors.iter().find(|a| a.present && a.object.local_id == 1)?.at;
    let player = simulation.game.position;
    let door = day_care_walk::door_for(man, player);
    day_care_walk::plan(map, man, door, leaving, player)?;
    let seed = [Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().map(|d| man.offset(d)).find(|c| map.terrain_walkable(*c) && *c != player)?;
    Some((day_care_walk::script_for(door, man, leaving), (species, leaving, man, seed, door)))
}

/// gBattleOutcome for a script's `GetBattleOutcome` (include/constants/battle.h 76-85): B_OUTCOME_WON 1, B_OUTCOME_LOST 2,
/// B_OUTCOME_RAN 4, B_OUTCOME_CAUGHT 7; 0 while no battle has ended.
/// A script's warp (`warp`, and the warp `setwarp` set up once its script is over: FireRed's WarpIntoMap): the map by FireRed's group and number, the
/// tile, and the map's entry scripts that follow as with any warp.
/// The cell a script names as `x`, `y` on `map`: FireRed's, so on a laid zone the zone's (world_layer.rs "FireRed cell to plan cell").
fn on_zone(world: &firered_native_prototype::World, map: &str, x: u16, y: u16) -> firered_native_prototype::Cell {
    let at = firered_native_prototype::Cell(i32::from(x), i32::from(y));
    world.laid.as_ref().map_or(at, |laid| laid.exact(map, at))
}

/// The whiteout's two lines ("... whited out!", "... scurried back home ..."): nobody speaks them, so no name tag (BUG-5e1a7b9f).
fn whiteout_box(pages: Vec<String>) -> (String, Vec<String>, usize) {
    (String::new(), pages, 0)
}

#[test]
fn the_whiteout_s_lines_wear_no_name() {
    assert_eq!(whiteout_box(vec!["AAA whited out!".into()]), (String::new(), vec!["AAA whited out!".to_owned()], 0));
}

/// The closing lines: nobody speaks them, so they wear no name (BUG-5e1a7b9f: PROF. OAK's stayed on them); whoever spoke last
/// (`speaker`, `auto`) is let go of.
fn credits_lines(speaker: &mut String, auto: &mut bool, player: &str) -> (String, Vec<String>, usize) {
    speaker.clear();
    *auto = false;
    let pages = vec![
        "THE END".to_string(),
        format!("{player} is the POKéMON LEAGUE CHAMPION!"),
        "POKéMON FIRERED REFORGED 3D, a fan-made game with FireRed's own world, people and rules.".to_string(),
        "The world is read from the pret/pokefirered decompilation.".to_string(),
        format!("Thank you for playing, {player}!"),
    ];
    (speaker.clone(), pages, 0)
}

#[test]
fn the_credits_lines_wear_no_name() {
    let (mut speaker, mut auto) = ("PROF. OAK".to_string(), true);
    let (name, pages, at) = credits_lines(&mut speaker, &mut auto, "AAA");
    assert_eq!((name.as_str(), speaker.as_str(), auto, at), ("", "", false, 0));
    assert_eq!((pages.len(), pages[4].as_str()), (5, "Thank you for playing, AAA!"));
}

/// Who came to RED once the list of `id` runs (the camera's speaker): a person only, so that RED's own turn to him, or the camera's
/// list, leaves who walked (Route 22's approach from below turns RED after BLUE has walked up).
fn walked(came: u16, id: u16) -> u16 {
    if matches!(id, 0 | 0x7f | 0xff) { came } else { id }
}

#[test]
fn red_s_own_list_leaves_who_walked_up() {
    assert_eq!(walked(0, 5), 5);
    assert_eq!(walked(5, 3), 3, "the last person walked");
    assert_eq!((walked(5, 0xff), walked(5, 0x7f), walked(5, 0)), (5, 5, 5), "the player, the camera, no one");
}

/// What a person's step leaves done, in the system that moved him and before the next game tick reads the cells (BUG-5e1a7bcb).
fn people_came_to_rest(field: &mut Field, s: &mut Simulation, state: &mut firered_native_prototype::core::State) {
    super::surf_field::truck_comes_to_rest(field, s, state);
}

/// What is left of a held meeting once the list of `walker` steps: nothing where he is RED or the one who came up.
fn met<T>(held: Option<(u16, T)>, walker: u16) -> Option<(u16, T)> {
    held.filter(|(who, _)| walker != 0xff && walker != *who)
}

#[test]
fn a_meeting_is_held_until_one_of_the_two_steps() {
    assert_eq!(met(Some((3, ())), 5), Some((3, ())), "somebody else walks");
    assert_eq!((met(Some((3, ())), 3), met(Some((3, ())), 0xff)), (None, None));
}

/// Where RED is turned at the end of a wait while a meeting is held: to the one who came up (`red`), the first time and whenever
/// his own list has turned him to FireRed's side of that one (`theirs`: Pewter's aide). A turn anywhere else is the story's: kept.
fn held_turn<T: Copy + PartialEq>(red: T, theirs: T, facing: T, fresh: bool) -> Option<T> {
    (fresh || facing == theirs || facing == red).then_some(red)
}

#[test]
fn a_turn_the_story_wants_is_kept_while_two_have_met() {
    let (red, theirs, door) = ('n', 'w', 's');
    assert_eq!(held_turn(red, theirs, door, true), Some(red), "the first time, however he walked in");
    assert_eq!((held_turn(red, theirs, theirs, false), held_turn(red, theirs, red, false)), (Some(red), Some(red)));
    assert_eq!(held_turn(red, theirs, door, false), None, "a third person, a door, an item");
}

/// Whether the script's next command, at `pc`, walks the player away: applymovement LOCALID_PLAYER with a list that takes a step.
/// BUG-5e1a7b9a: a turn on the spot leaves no cell (Silph Co. 11F, RED faces GIOVANNI), so nobody may walk into his.
fn player_walks_next(handlers: &[String], bytes: &[u8], pc: Option<u32>) -> bool {
    let next = pc.and_then(|at| bytes.get(at as usize..at as usize + 7));
    next.is_some_and(|b| {
        handlers.get(usize::from(b[0])).is_some_and(|h| h == "ScrCmd_applymovement") && u16::from_le_bytes([b[1], b[2]]) == 0xff
            && firered_native_prototype::actors::takes_a_step(bytes, u32::from_le_bytes([b[3], b[4], b[5], b[6]]))
    })
}

/// BUG-5e1a7b8a: the credits on the Plateau order BLUE out of the door and RED out of his way in two commands, one after the other.
#[cfg(test)]
#[test]
fn a_walk_of_red_s_that_comes_next_is_seen_ahead_of_it() {
    let scripts = firered_native_prototype::field::Data::source();
    let op = scripts.handlers.iter().position(|h| h == "ScrCmd_applymovement").expect("FireRed has applymovement") as u8;
    let start = scripts.label("IndigoPlateau_Exterior_EventScript_Credits").expect("the credits' script") as usize;
    // The first pair: the rival's command (7 bytes), then the player's.
    let first = (start..start + 200).find(|&at| scripts.bytes[at] == op && scripts.bytes[at + 7] == op && scripts.bytes[at + 8] == 0xff).expect("the two movements");
    let next = |at: usize| player_walks_next(&scripts.handlers, &scripts.bytes, Some(at as u32));
    assert!(next(first + 7), "after BLUE's command RED's comes");
    assert!(!next(first + 14), "after RED's, the wait");
    assert!(!next(first), "a person's is none of his");
    assert!(!player_walks_next(&scripts.handlers, &scripts.bytes, None));
}

/// BUG-5e1a7b9a, over every command of the player's own that is read: a turn on the spot is no walking away.
#[cfg(test)]
#[test]
fn a_turn_on_the_spot_is_no_walk_of_red_s() {
    let scripts = firered_native_prototype::field::Data::source();
    let op = scripts.handlers.iter().position(|h| h == "ScrCmd_applymovement").expect("FireRed has applymovement") as u8;
    let list = scripts.label("SilphCo_11F_Movement_PlayerFaceGiovanni").expect("RED's turn to GIOVANNI");
    let want: Vec<u8> = [op, 0xff, 0].into_iter().chain(list.to_le_bytes()).collect();
    let sites: Vec<usize> = scripts.bytes.windows(want.len()).enumerate().filter(|(_, w)| *w == want.as_slice()).map(|(at, _)| at).collect();
    assert!(!sites.is_empty(), "the command is in FireRed's scripts");
    for at in sites {
        assert!(!player_walks_next(&scripts.handlers, &scripts.bytes, Some(at as u32)), "a turn leaves no cell (at {at:#x})");
    }
    // Every pair in FireRed's scripts, another's movement and then the player's: what is taken walks, what is refused watches.
    let lists: std::collections::HashMap<u32, &str> = scripts.labels.iter().filter(|(n, _)| n.contains("Movement")).map(|(n, &at)| (at, n.as_str())).collect();
    let (mut taken, mut refused) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for (at, w) in scripts.bytes.windows(14).enumerate() {
        let list = u32::from_le_bytes([w[10], w[11], w[12], w[13]]);
        let pair = w[0] == op && w[1..3] != [0xff, 0] && w[7..10] == [op, 0xff, 0];
        if let Some(&name) = pair.then(|| lists.get(&list)).flatten() {
            if player_walks_next(&scripts.handlers, &scripts.bytes, Some(at as u32 + 7)) { taken.insert(name) } else { refused.insert(name) };
        }
    }
    println!("walks away: {taken:?}\nstays: {refused:?}");
    assert!(refused.contains("SilphCo_11F_Movement_PlayerFaceGiovanni") && !taken.is_empty());
    assert!(refused.iter().all(|n| n.contains("Watch") || n.contains("Face") || n.contains("WalkInPlace")), "stays: {refused:?}");
    assert!(taken.iter().all(|n| !n.contains("WalkInPlace")), "walks away: {taken:?}");
}

fn warp_by_script(field: &mut Field, simulation: &mut Simulation, session: &mut Session, number: [u8; 2], x: u16, y: u16) -> Result<(), String> {
    let mut target_map = field.actor_data.map_id(number)?.to_string();
    field.league_light = None;
    let mut at = firered_native_prototype::Cell(x as i32, y as i32);
    if let Some(laid) = simulation.world.laid.as_ref() {
        match laid.way_through(&target_map, at) {
            Some((own, door)) => (target_map, at) = (own.to_owned(), door),
            None => at = laid.cell(simulation.world.map(&target_map), at),
        }
    }
    // The one move function (BL-2935): tile, facing, height and free movement together.
    simulation.place(&target_map, at, Some(firered_native_prototype::Cell(0, -1)));
    // The load is made here, below: the warp `place` counted for a placement onto the same map is seen already, so the field does not load it again.
    field.warps_seen = simulation.game.warps;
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
    field.set_down = Some((simulation.game.map.clone(), simulation.game.position));
    field.entering = true;
    simulation.game.script_locked = true;
    simulation.game.dialogue = None;
    Ok(())
}

fn battle_outcome(battle: &firered_native_prototype::battle::Battle) -> u16 {
    match battle.winner {
        Some(0) if battle.caught => 7,
        Some(0) => 1,
        Some(1) => 2,
        Some(2) => 4,
        _ => 0,
    }
}

/// Whether the map's OnResume takes the static Pokemon out as the battle gives the screen back (`outcome`: `battle_outcome`).
fn static_gone(outcome: u16, map_source: &str) -> bool {
    outcome == 7 || (outcome != 2 && matches!(map_source, "Route12" | "Route16"))
}

/// The legendaries stay standing after a win or a flight, until their script's own fade takes them (EventScript_RemoveStaticMon,
/// EventScript_MonFlewAway): their maps' TryRemove asks `GetBattleOutcome` for CAUGHT. Route 12's and 16's SNORLAX do not ask.
#[test]
fn a_static_pokemon_leaves_on_the_way_back_only_as_its_map_says() {
    for map in ["MtEmber_Summit", "PowerPlant", "SeafoamIslands_B4F", "CeruleanCave_B1F", "NavelRock_Summit", "NavelRock_Base", "BirthIsland_Exterior"] {
        assert!(static_gone(7, map), "{map}: caught");
        assert!(!static_gone(1, map) && !static_gone(4, map) && !static_gone(2, map), "{map}: its script's fade takes it, or it stays");
    }
    for map in ["Route12", "Route16"] {
        assert!(static_gone(1, map) && static_gone(4, map) && static_gone(7, map) && !static_gone(2, map), "{map}");
    }
}

fn party_heal_back(field: &mut Field, battle: &mut firered_native_prototype::battle::Battle, state: &mut firered_native_prototype::core::State) {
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

fn team_in_battle(field: &mut Field, battle: &mut super::battle_screen::Screen, session: &mut Session) {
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
            screen.team = Some(super::battle_screen::TeamPick { forced: false, cursor: ask.first, note: None, baton: None, item: None });
        }
    }
    // "Use next POKéMON?" (BattleScript_HandleFaintedMon): waits for its answer; YES goes on to the party screen, NO tries to run
    // (Cmd_jumpifplayerran): away, the battle ends; not, "Can't escape!" and the party screen follows.
    if let Some(ask) = screen.use_next.clone() {
        let Some(yes) = ask.answer else { return };
        screen.use_next = None;
        let ran = !yes && screen.battle.run_after_faint() == firered_native_prototype::battle::RunResult::Escaped;
        if !ran {
            // FireRed opens the party screen whatever is left, one healthy Pokemon too (openpartyscreen BS_FAINTED).
            screen.team = Some(super::battle_screen::TeamPick { forced: true, cursor: ask.first, note: None, baton: None, item: None });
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
                b.say(super::battle_screen::USE_NEXT_LINE, Some("STRINGID_USENEXTPKMN"));
                screen.use_next = Some(super::battle_screen::UseNext { cursor: 0, answer: None, first, shift: false });
                return;
            }
            // The party screen whatever is left, one healthy Pokemon too (openpartyscreen BS_FAINTED).
            screen.team = Some(super::battle_screen::TeamPick { forced: true, cursor: first, note: None, baton: None, item: None });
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
        let runnable = super::battle_screen::runnable_moves(data, &screen.data, screen.modern);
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
                .map_or_else(|_| super::battle_screen::party_name_of(data, &state.party[slot]), |m| m.name)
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
                        let lines = super::battle_screen::learn_lines(data, slot, &name, &steps, &mut screen.learn);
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

/// ES-2's one line when the EXP. SHARE row shares with the rest of the team.
pub(super) const TEAM_SHARE_LINE: &str = "The rest of your team gained EXP. Points thanks to the EXP. SHARE!";
/// Its line's id: a page that waits for A like FireRed's own "Foe fainted!" and "gained EXP. Points!" pages (the owner: it must not pass by
/// itself). A page id is any id that ends in the page mark (`engine::page_id`).
pub(super) const TEAM_SHARE_ID: &str = "MODERN_TEAM_SHARE#";

/// The one in battle at a won battle's end: its levels from this battle are on its battle copy; the team
/// copy takes them, and the moves of those levels are learned, owed or asked (BL-2967, D-57).
fn learn_in_battle(
    screen: &mut super::battle_screen::Screen,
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
    let runnable = super::battle_screen::runnable_moves(data, &screen.data, screen.modern);
    let name = screen.battle.mons[0].name.to_uppercase();
    match firered_native_prototype::learn::level_up(data, m, before, |id| runnable.contains(&id)) {
        Ok(steps) => {
            let lines = super::battle_screen::learn_lines(data, slot, &name, &steps, &mut screen.learn);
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
fn ask_first(screen: &mut super::battle_screen::Screen, data: &firered_native_prototype::core::Data) {
    let Some(ask) = screen.learn.front() else { return };
    let intro = super::battle_screen::learn_intro(&ask.name, &firered_native_prototype::learn::move_label(data, ask.move_id));
    screen.battle.say_all(intro);
}

/// The player's badges as the battle reads them (S-8): bit n set when FLAG_BADGE0{n+1}_GET is set (the flags the
/// TRAINER CARD reads, from trainer_card::FIRST_BADGE_FLAG).
pub(super) fn badge_bits(state: &firered_native_prototype::core::State) -> u8 {
    // BADGE STAT BOOSTS off (today's games, MODERN's default): the badges boost nothing, so the battle is told of none.
    if !state.rules().badge_boost() {
        return 0;
    }
    (0..8u16).filter(|n| state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + n)).fold(0, |bits, n| bits | (1 << n))
}

/// The badges the player holds, whatever the rules say about stat boosts: what a traded Pokemon's obedience reads (IsMonDisobedient), under both presets.
pub(super) fn real_badge_bits(state: &firered_native_prototype::core::State) -> u8 {
    (0..8u16).filter(|n| state.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + n)).fold(0, |bits, n| bits | (1 << n))
}

/// MEGA EVOLUTION as a battle starts (MG-1, MG-4): the rules row (on only with MODERN BATTLES' numbers, as every Modern rule here)
/// and whether the bag holds the KEY STONE. The other side's Key Stone is the trainer logic's, never given here.
/// TRAINERS and WILD POKEMON (0.19.0 TA-1, TA-2): how this battle's foes choose their moves, from the rows and the trainer's class (`class`, None
/// for a wild Pokemon).
pub(super) fn set_ai(battle: &mut firered_native_prototype::battle::Battle, state: &firered_native_prototype::core::State, class: Option<&str>) {
    let rules = state.rules();
    battle.smart_ai = firered_native_prototype::ai_smart::Rules {
        smart_trainers: rules.smart_trainers(),
        sensible_wild: rules.sensible_wild(),
        level: class.map(firered_native_prototype::ai_smart::level_of_class).unwrap_or_default(),
    };
}
pub(super) fn set_mega(battle: &mut firered_native_prototype::battle::Battle, data: &firered_native_prototype::core::Data, state: &firered_native_prototype::core::State, modern: bool) {
    battle.set_mega_rule(state.rules().mega_evolution() && modern);
    battle.set_key_stone(0, state.bag.has(data, firered_native_prototype::mega::KEY_STONE_ITEM, 1));
}

/// A map cell's encounter type for water (TILE_ENCOUNTER_WATER): the player surfing on it meets the map's water table.
const WATER_TERRAIN: u8 = 2;

/// What a throw at this wild kind needs of the game (CT-1, CT-6d, CT-6i): its types, whether it was caught before, and
/// the kinds caught, from the POKeDEX.
fn wild_catch_context(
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
pub(super) fn set_catch_rules(
    battle: &mut firered_native_prototype::battle::Battle,
    context: firered_native_prototype::battle::CatchContext,
    state: &firered_native_prototype::core::State,
) {
    battle.set_catch_context(context);
    battle.modern_catch = state.rules().catch_formula();
}

pub(super) fn begin_wild_battle(
    species_name: &str,
    level: u8,
    party_slot: usize,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::battle_screen::Screen,
) -> Result<(), String> {
    begin_wild_battle_as(species_name, level, party_slot, Ghost::None, None, field, simulation, session, battle)
}

/// RM-5, RM-6 (StartRoamerBattle, battle_setup.c; CreateRoamerMonInstance): the battle with the player's roamer, from its saved record (its
/// personality, all six IVs, HP and status), fought as a legendary one (MUS_VS_LEGEND and the blur) in which it flees every turn
/// unless trapped (battle.rs `roamer`). The result goes back to the record when the battle ends (the end of `field_update`'s battle block).
pub(super) fn begin_roamer_battle(
    party_slot: usize,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::battle_screen::Screen,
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
fn marowak_with_scope(session: &mut Session) -> Result<firered_native_prototype::core::Pokemon, String> {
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
pub(super) fn has_silph_scope(session: &Session) -> bool {
    session.data.ids.get("ITEM_SILPH_SCOPE").is_some_and(|&item| session.state.bag.has(&session.data, item, 1))
}

/// `begin_wild_battle` for a Pokemon Tower battle (battle_setup.c DoGhostBattle, StartMarowakBattle): `ghost` says which
/// kind, and `made` is the foe when a script made it (the MAROWAK of the scope's branch), else it is made from the kind's
/// land rules as any wild one.
pub(super) fn begin_wild_battle_as(
    species_name: &str,
    level: u8,
    party_slot: usize,
    ghost: Ghost,
    made: Option<firered_native_prototype::core::Pokemon>,
    field: &mut Field,
    simulation: &mut Simulation,
    session: &mut Session,
    battle: &mut super::battle_screen::Screen,
) -> Result<(), String> {
    battle.follow_rules(session.state.rules().split);
    // A kind the script made itself (`made`: the legendaries, a static Pokemon) is looked up by its id when the battle is built; one asked
    // for by name is found by its letters alone (the text's "HO-OH" is the battle data's "Ho_Oh", "MR. MIME" its "Mr_Mime").
    let letters = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase();
    if made.is_none() && !battle.data.species.iter().any(|s| letters(&s.name) == letters(species_name)) {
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
        super::battle_director::opening_lines(None, &battle.battle.mons[1].name)
    } else {
        super::battle_director::ghost_opening_lines(ghost == Ghost::Unveiled)
    };
    battle.trainer_graphics = None;
    battle.trainer_graphics2 = None;
    battle.trainer_pic = None;
    battle.foe_people.clear();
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
pub(super) struct Stand {
    pub script: String,
    pub trainer: u16,
    pub at: firered_native_prototype::Cell,
    pub looks: Vec<firered_native_prototype::Cell>,
    pub sight: u8,
}

/// A trainer that has seen the player (TRAINERS-who-see-you.md T-b, trainer_see.c): the "!" over it for a second,
/// then its walk to the tile beside the player at walking pace, then its own script (its first line, the battle).
#[derive(Clone, Debug)]
pub(super) struct Sighting {
    id: u16,
    steps: u8,
    script: String,
    walking: bool,
}

impl Sighting {
    fn new(id: u16, steps: u8, script: String) -> Self {
        Self { id, steps, script, walking: false }
    }
    /// One frame of the scene (the actors tick after it): the walk starts when the "!" is gone; the trainer's script,
    /// once it has walked up.
    fn advance(&mut self, actors: &mut Actors) -> Option<String> {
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
fn first_seeing(actors: &Actors, data: &Data, world: &firered_native_prototype::World, map: &str, player: firered_native_prototype::Cell, state: &firered_native_prototype::core::State) -> Option<(usize, i32)> {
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
                // CheckPathBetweenTrainerAndPlayer's last cell: an elevation mismatch is answered before who stands there.
                let m = world.map(map);
                let (his, theirs) = (actor.current_elevation(m), m.elevation(player));
                if his != 0 && theirs != 0 && theirs != 15 && his != theirs {
                    break;
                }
                return Some((i, d));
            }
            let step = firered_native_prototype::Cell(actor.at.0 + actor.facing.0 * (d - 1), actor.at.1 + actor.facing.1 * (d - 1));
            if firered_native_prototype::collision(world, map, step, actor.current_elevation(world.map(map)), actor.facing) != firered_native_prototype::Collision::None {
                break;
            }
        }
    }
    None
}

/// Saffron City is built (0.19.0, story stretch 6): its four gates (Route 5's south gate, Route 6's north, Route 7's east, Route 8's
/// west) run FireRed's own scripts: the guard refuses without the TEA ("Oh, wait there, the road's closed.") and, with it, takes it
/// and opens all four (VAR_MAP_SCENE_ROUTE5_ROUTE6_ROUTE7_ROUTE8_GATES 1). While it is false (a build without the city) each gate gives
/// the own refusal whatever the player holds. Each row: FireRed's three trigger scripts of the gate (the cells in front of the guard)
/// and the own script that says the refusal as FireRed's `GuardTrigger` does without the TEA.
pub(super) const SAFFRON_BUILT: bool = true;
pub(super) const SAFFRON_GATES: [([&str; 3], &str); 4] = [
    (["Route5_SouthEntrance_EventScript_GuardTriggerLeft", "Route5_SouthEntrance_EventScript_GuardTriggerMid", "Route5_SouthEntrance_EventScript_GuardTriggerRight"], "OwnScene_Route5Gate_Closed"),
    (["Route6_NorthEntrance_EventScript_GuardTriggerLeft", "Route6_NorthEntrance_EventScript_GuardTriggerMid", "Route6_NorthEntrance_EventScript_GuardTriggerRight"], "OwnScene_Route6Gate_Closed"),
    (["Route7_EastEntrance_EventScript_GuardTriggerTop", "Route7_EastEntrance_EventScript_GuardTriggerMid", "Route7_EastEntrance_EventScript_GuardTriggerBottom"], "OwnScene_Route7Gate_Closed"),
    (["Route8_WestEntrance_EventScript_GuardTriggerTop", "Route8_WestEntrance_EventScript_GuardTriggerMid", "Route8_WestEntrance_EventScript_GuardTriggerBottom"], "OwnScene_Route8Gate_Closed"),
];
/// The script to start for `label`: a Saffron gate's trigger gives its refusal while Saffron is not built, any other as it is.
pub(super) fn saffron_gate_in(label: String, built: bool) -> String {
    if built {
        return label;
    }
    match SAFFRON_GATES.iter().find(|(triggers, _)| triggers.contains(&label.as_str())) {
        Some((_, closed)) => (*closed).to_string(),
        None => label,
    }
}

/// The line a player reads when a script ends early (Y-11).
pub(super) const ENDS_EARLY: &str = "This part of the story is not in the game yet, so it ends here.";

/// Y-11 (BL-2872-story-opening.md): a script that meets something the runner cannot do yet never strands the player.
/// It ends where it is; what it already did stays done (never discarded); the player is free again; one plain line
/// says so; the log names the script and what stopped it. The script does not start again on this map until the
/// map changes (Field::blocked), so a script that starts by itself cannot loop.
/// A script has ended. On the grid the player is on his cell. In free movement he stands where he stood when the
/// script took him, unless it moved him (a walk of his own, a warp, a new place): only then is he put on the cell it
/// left him on. Pressing A to talk or to read never moves him (BL-3200); he faces what the script left him facing.
fn free_after_script(field: &Field, simulation: &mut Simulation) {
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

pub(super) fn end_early(field: &mut Field, session: &Session, game: &mut firered_native_prototype::Game, error: &str) {
    let label = field.script_label.clone();
    field.ended_because = error.to_string();
    eprintln!("Original field script ended early (Y-11) at {label}: {error}");
    // A smoke run that reaches a thing FireRed has and the game does not build fails: the panic leaves no result file.
    if super::smoke_report::in_smoke() && firered_native_prototype::own_words::unported_fault(error) {
        panic!("a smoke reached an unported original thing at {label}: {error} (map {}, cell {}, {})", game.map, game.position.0, game.position.1);
    }
    // A release build shows no console: the cause is kept in crash-log.txt beside the saves (the time, version, map and the last input
    // are the entry's own), so the next stop names it.
    firered_native_prototype::crash_log::record("script ended early", &format!("{label}: {error} (map {}, cell {}, {})", game.map, game.position.0, game.position.1));
    field.blocked.insert(label);
    field.stop();
    field.entering = false;
    mirror(session, game);
    game.script_locked = false;
    game.dialogue = Some(("Original field script".into(), vec![ENDS_EARLY.into()], 0));
}

/// GetLeadMonFriendship's bands (field_specials.c:163).
fn friendship_band(f: u8) -> u16 {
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
fn massage(data: &firered_native_prototype::core::Data, m: &mut firered_native_prototype::core::Pokemon) {
    m.adjust_friendship(data, firered_native_prototype::core::FriendshipEvent::Massage);
}

/// A party Pokemon's name as FireRed shows it: its nickname, else its kind's name.
fn mon_name(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    m.nickname.clone().unwrap_or_else(|| data.species_label(m.species))
}

fn mirror(session: &Session, game: &mut firered_native_prototype::Game) {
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
const FLDEFF_USE_CUT_ON_TREE: u16 = 2;
/// FLDEFF_USE_SURF: EventScript_UseSurf's effect (field_effect.c UseSurfEffect_1 to _5): the scene, then the jump (surf_field.rs).
const FLDEFF_USE_SURF: u16 = 9;
/// FLDEFF_USE_STRENGTH: EventScript_StrengthBoulder's effect (fldeff_strength.c): the scene, then the script's `waitstate` goes on.
const FLDEFF_USE_STRENGTH: u16 = 40;
/// FLDEFF_USE_ROCK_SMASH: the same scene, the rock's (fldeff_rocksmash.c).
const FLDEFF_USE_ROCK_SMASH: u16 = 37;
/// FLDEFF_USE_WATERFALL: FireRed's own script for the HM starts the climb with it (field_effect.c Task_UseWaterfall).
const FLDEFF_USE_WATERFALL: u16 = 43;

/// The field move's scene for the effect a script started (`dofieldeffect`): the Pokemon of the party slot `setfieldeffectargument`
/// stored (or the technique's lent default, field_move.rs FH-18, for LENT_SLOT) comes out beside RED; the script's `waitstate` waits
/// for its release. WATERFALL's script ends with it started (Task_UseWaterfall), so the player is held until the climb (surf_field.rs).
fn begin_field_move_scene(effect: u16, field: &mut Field, simulation: &mut Simulation, session: &Session) {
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
pub(super) struct FieldMoveFx {
    pub slot: usize,
    pub species: u16,
    pub move_id: u16,
    pub target: firered_native_prototype::Cell,
    pub frames: u32,
    released: bool,
    /// FLY: the Pokemon stays out and carries RED (escape_scene.rs); `frames` stops at the end of its coming out.
    pub flying: bool,
    /// The height in tiles of the Pokemon carrying RED up and away (and down again), None while it stands beside him.
    pub bird: Option<f32>,
}

/// The GBA keys of the Easy Chat screen from the keyboard (the controller's buttons arrive as these keys): A, B, START, SELECT and the D-pad.
pub(super) fn easy_chat_input(keys: &ButtonInput<KeyCode>, down: impl Fn(&ButtonInput<KeyCode>, KeyCode) -> bool) -> u16 {
    use firered_native_prototype::joypad::*;
    let map: [(u16, &[KeyCode]); 8] = [
        (A_BUTTON, &[KeyCode::Space, KeyCode::Enter, KeyCode::KeyZ]),
        (B_BUTTON, &[KeyCode::Escape, KeyCode::Backspace, KeyCode::ShiftLeft, KeyCode::KeyX]),
        (START_BUTTON, &[KeyCode::Tab, KeyCode::KeyP]),
        (SELECT_BUTTON, &[KeyCode::KeyO]),
        (DPAD_UP, &[KeyCode::ArrowUp, KeyCode::KeyW]),
        (DPAD_DOWN, &[KeyCode::ArrowDown, KeyCode::KeyS]),
        (DPAD_LEFT, &[KeyCode::ArrowLeft, KeyCode::KeyA]),
        (DPAD_RIGHT, &[KeyCode::ArrowRight, KeyCode::KeyD]),
    ];
    map.iter().filter(|(_, ks)| ks.iter().any(|k| down(keys, *k))).fold(0, |bits, (bit, _)| bits | bit)
}

/// The Easy Chat screen while its script waits, a game frame at a time at the game's speed (CB2_EasyChatScreen once a frame, ReadKeys
/// before it): the keys held this frame (and any press that came and went since the last game frame), the sounds it plays. True when the
/// screen has been left, with what it leaves for the script set (easy_chat_2.c 187-197).
fn easy_chat_step(field: &mut Field, session: &mut Session, keys: &ButtonInput<KeyCode>, sound: &mut super::sound_device::SoundPlayer, delta: f64) -> Result<bool, String> {
    use firered_native_prototype::easy_chat_flow::{FLAG_PROFILE_SET, TYPE_PROFILE};
    // Called only while the script waits on ShowEasyChatScreen, which opened the screen: none open is a fault, named.
    let mut flow = field.easy_chat.take().ok_or_else(|| "ShowEasyChatScreen: the script waits on an Easy Chat screen that is not open".to_string())?;
    let Session { data, state, .. } = &mut *session;
    field.easy_chat_taps |= easy_chat_input(keys, |k, c| k.just_pressed(c));
    field.easy_chat_time += delta;
    while field.easy_chat_time >= 1. / firered_native_prototype::TICK_HZ && !flow.done() {
        field.easy_chat_time -= 1. / firered_native_prototype::TICK_HZ;
        let input = easy_chat_input(keys, |k, c| k.pressed(c)) | std::mem::take(&mut field.easy_chat_taps);
        field.easy_chat_pad.read(input);
        for _ in flow.frame(&field.easy_chat_pad, data, state) {
            // SE_SELECT, through the hook table (menu_sounds.rs: FireRed's one menu sound).
            sound.sounds.hook("menu.cursor");
        }
    }
    if flow.done() {
        field.easy_chat_time = 0.;
        if flow.kind == TYPE_PROFILE {
            state.events.flag_set(FLAG_PROFILE_SET);
        }
        state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, flow.result)?;
        state.events.var_set(0x8004, flow.passphrase_answer())?;
        return Ok(true);
    }
    field.easy_chat = Some(flow);
    Ok(false)
}

/// The TEACHY TV while it plays: its flow, the state put aside for a lesson's battle, and whether that battle is on.
pub(super) struct TvPlay {
    flow: super::teachy_tv::Flow,
    saved: Option<super::teachy_tv_battle::Saved>,
    battling: bool,
    /// B was held in the lesson's battle (battle_main.c 1454): the battle was quit, the outcome a draw.
    quit: bool,
    /// The POKe DUDE's walk and his grass on the TV's screen (teachy_tv_host.rs), and which of its steps the flow waits for: he walks in before he speaks (`arriving`),
    /// walks into the grass before the battle (`walking`), and walks home after the lesson's last words (`leaving`).
    choreo: firered_native_prototype::teachy_tv_host::Choreo,
    arriving: bool,
    walking: bool,
    leaving: bool,
    /// TTVcmd_End after a lesson: the static for 64 frames before the list.
    settling: bool,
    /// Opened from the BAG: SELECT does not quit the list.
    from_bag: bool,
    /// A text lesson's BAG demonstration while it runs (teachy_tv_bag.rs), and whether it has been shown (its words come after it).
    bag: Option<super::teachy_tv_bag::Demo>,
    bag_done: bool,
    /// The TMs lesson's TM CASE (teachy_tv_bag.rs `TmCase`) after its BAG, whether B ended it, and whether its two texts were said over it (the lesson's words then go straight on).
    tm: Option<super::teachy_tv_bag::TmCase>,
    words_said: bool,
    /// The fades round the demonstration (teachy_tv_bag.rs `Curtain`) and what comes when the screen has gone black (`fade_to`).
    curtain: Option<super::teachy_tv_bag::Curtain>,
    fade_to: Option<DemoNext>,
}

/// What follows the demonstration's fade to black: the BAG's end goes to the TM CASE (TMs) or to the lesson's words, B back to the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DemoNext {
    Words,
    TmCase,
    List,
}

impl Field {
    /// The TEACHY TV is on (its list, a lesson's text or its battle): its screen is drawn (teachy_tv_screen.rs).
    pub(super) fn tv_on(&self) -> bool {
        self.tv.is_some()
    }

    /// What the TV's screen draws now behind its frame (`Choreo::draws`), and whether the title's picture is over it (the 134 frames after the first 64 of a lesson's start).
    /// The BAG the TEACHY TV's demonstration shows now, if it runs (bag_screen.rs `demo_sync` sets the screen from it).
    pub(super) fn tv_bag_view(&self) -> Option<super::teachy_tv_bag::Shown> {
        let tv = self.tv.as_ref()?;
        if tv.curtain.as_ref().is_some_and(|c| !c.shows_bag()) {
            return None;      // the TV is still fading out
        }
        match (&tv.tm, &tv.bag) {
            (Some(tm), _) => Some(super::teachy_tv_bag::Shown::TmCase { cursor: tm.cursor, shaded: tm.shaded() }),
            (None, Some(d)) => Some(super::teachy_tv_bag::Shown::Bag(d.view().clone())),
            _ => None,
        }
    }
    /// The part of a lesson where the host moves and no words are up (for the rig's tests).
    #[cfg(test)]
    pub(super) fn tv_moving(&self) -> Option<&'static str> {
        self.tv.as_ref().and_then(|tv| if tv.arriving { Some("arriving") } else if tv.walking { Some("walking") } else if tv.leaving { Some("leaving") } else { None })
    }
    /// How black the fade over the TV and the BAG is now (0 clear, 1 black), while a demonstration's curtain is up.
    pub(super) fn tv_fade(&self) -> Option<f32> {
        self.tv.as_ref().and_then(|tv| tv.curtain.as_ref()).map(|c| c.black()).filter(|b| *b > 0.)
    }
    pub(super) fn tv_scene(&self) -> Option<(Vec<firered_native_prototype::teachy_tv_host::Draw>, bool)> {
        self.tv.as_ref().map(|tv| (tv.choreo.draws(), tv.choreo.step == firered_native_prototype::teachy_tv_host::Step::TitleShown))
    }
}

/// Puts up what the TEACHY TV's flow asks now: the POKe DUDE's pages in the text box, or the list of lessons.
fn tv_show(field: &mut Field, simulation: &mut Simulation) {
    use super::teachy_tv::Out;
    let Some(tv) = field.tv.as_ref() else { return };
    field.messages += 1;
    if tv.arriving || tv.leaving || tv.settling {
        return;      // (the host walks in before he speaks, and home after his last words: tv_step shows the next thing when he is there)
    }
    match tv.flow.out() {
        Out::Say(pages) => {
            field.choice = None;
            field.waiting = None;
            simulation.game.dialogue = Some(("POK\u{e9} DUDE".into(), pages, 0));
        }
        Out::List { lines, cursor } => {
            let rows = lines.iter().map(|l| firered_native_prototype::choice_list::Row { left: (*l).to_string(), right: String::new() }).collect();
            field.choice = Some(ChoiceList::from_rows(rows, cursor, Some(firered_native_prototype::choice_list::SCR_MENU_CANCEL), (1, 1)));
            field.choice_answer = None;
            simulation.game.dialogue = None;
            field.waiting = Some(Host::Choice(Request::PcMenu));
        }
        // (the BAG demonstration of a text lesson: its screen is not drawn yet; its own words are said as the TV's text, then the lesson goes on)
        Out::Demo(lesson) => {
            field.choice = None;
            field.waiting = None;
            if !tv.bag_done {
                simulation.game.dialogue = None;      // the BAG runs first (tv_step); its words come after it
                return;
            }
            let pages = if tv.words_said { Vec::new() } else { super::teachy_tv::demo_pages(lesson) };
            simulation.game.dialogue = (!pages.is_empty()).then(|| ("POK\u{e9} DUDE".into(), pages, 0));      // (REGISTER says nothing over its bag)
        }
        Out::Battle(_) | Out::Done => {}
    }
}

/// The TEACHY TV is asked for (the key item): its list comes up and the field holds.
fn tv_open(field: &mut Field, simulation: &mut Simulation, session: &Session) {
    let has_case = session.data.ids.get("ITEM_TM_CASE").is_some_and(|id| session.state.bag.has(&session.data, *id, 1));
    let choreo = firered_native_prototype::teachy_tv_host::Choreo::new(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern());
    field.tv = Some(TvPlay { flow: super::teachy_tv::Flow::new(has_case), saved: None, battling: false, quit: false, choreo, arriving: false, walking: false, leaving: false, settling: false, from_bag: std::mem::take(&mut field.tv_from_bag), bag: None, bag_done: false, tm: None, words_said: false, curtain: None, fade_to: None });
    simulation.game.script_locked = true;
    // PlayNewMapMusic(MUS_TEACHY_TV_MENU) as the list comes up (teachy_tv.c TeachyTvMainCallback, mode 0)
    field.tv_song = Some(super::teachy_tv::MUS_TEACHY_TV_MENU);
    tv_show(field, simulation);
}

/// teachy_tv.c TeachyTvRenderMsgAndSwitchClusterFuncs: B in a lesson ends it: the host and his grass are put away, the list's song starts, the static fills the
/// screen 64 frames (TTVcmd_End), then the list is back on this lesson.
fn tv_stop_lesson(field: &mut Field, simulation: &mut Simulation, mut tv: TvPlay) -> bool {
    tv.flow.interrupted();
    simulation.game.dialogue = None;
    tv.settling = true;
    tv.choreo = firered_native_prototype::teachy_tv_host::Choreo::settling(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern());
    field.tv_song = Some(super::teachy_tv::MUS_TEACHY_TV_MENU);
    field.tv_hooks.push("menu.back");
    field.tv = Some(tv);
    tv_show(field, simulation);
    true
}

/// One frame of the TEACHY TV. True while it holds the field (its list or text is up); false while a lesson's battle plays (the battle's own
/// systems run) or when it is not on. A lesson's battle is a wild battle on the lesson's party, and RED's whole state is put back after it.
fn tv_step(field: &mut Field, simulation: &mut Simulation, session: &mut Session, battle: &mut super::battle_screen::Screen, keys: &ButtonInput<KeyCode>, printing: bool) -> bool {
    use super::teachy_tv::Out;
    if std::mem::take(&mut field.tv_open) && field.tv.is_none() {
        tv_open(field, simulation, session);
    }
    let Some(mut tv) = field.tv.take() else { return false };
    // B on any frame the host moves (walking in, into the grass, home) ends the lesson as B in its words does
    if (tv.arriving || tv.walking || tv.leaving) && keys.any_just_pressed([KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyX]) {
        (tv.arriving, tv.walking, tv.leaving) = (false, false, false);
        return tv_stop_lesson(field, simulation, tv);
    }
    if tv.arriving || tv.leaving {
        // teachy_tv.c TTVcmd_TransitionRender... to NpcMoveAndSetupTextPrinter: the title, then he walks in; DudeTurnLeft and DudeMoveLeft: he walks home
        use firered_native_prototype::teachy_tv_host::{Choreo, Step};
        tv.choreo.tick();
        if tv.arriving && tv.choreo.step == Step::Talk {
            tv.arriving = false;
            field.tv = Some(tv);
            tv_show(field, simulation);
            return true;
        }
        if tv.leaving && tv.choreo.step == Step::End {
            tv.leaving = false;
            tv.flow.said();
            // TTVcmd_End: the song of the list starts, the static fills the screen for 64 frames, then the list
            tv.settling = matches!(tv.flow.out(), Out::List { .. });
            tv.choreo = if tv.settling {
                field.tv_song = Some(super::teachy_tv::MUS_TEACHY_TV_MENU);
                Choreo::settling(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern())
            } else {
                Choreo::new(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern())
            };
            field.tv = Some(tv);
            tv_show(field, simulation);
            return true;
        }
        field.tv = Some(tv);
        return true;
    }
    if tv.settling {
        tv.choreo.tick();
        if tv.choreo.step == firered_native_prototype::teachy_tv_host::Step::Title {
            tv.settling = false;
            field.tv = Some(tv);
            tv_show(field, simulation);
            return true;
        }
        field.tv = Some(tv);
        return true;
    }
    if tv.walking {
        tv.choreo.tick();
        if tv.choreo.step == firered_native_prototype::teachy_tv_host::Step::Battle {
            tv.walking = false;
        }
        field.tv = Some(tv);
        return true;
    }
    if tv.battling {
        // BATTLE_TYPE_POKEDUDE: B held in the lesson's battle quits it (battle_main.c 1454); the party is put back as after any lesson.
        if battle.active && keys.any_pressed([KeyCode::Escape, KeyCode::Backspace, KeyCode::ShiftLeft, KeyCode::KeyX]) {
            tv.quit = true;
            battle.active = false;
            field.waiting = None;
        }
        if battle.active || field.waiting.is_some() {
            field.tv = Some(tv);
            return false;
        }
        tv.battling = false;
        battle.lesson = None;
        battle.demo = None;
        if let Some(saved) = tv.saved.take() {
            super::teachy_tv_battle::restore(session, saved);
        }
        simulation.game.script_locked = true;
        field.tv_song = super::teachy_tv::after_lesson_song(tv.quit);
        let drew = std::mem::take(&mut tv.quit);
        tv.choreo = if drew {
            // B: the TV is back on its list at once, the host put away with his grass (TeachyTvRenderMsgAndSwitchClusterFuncs)
            firered_native_prototype::teachy_tv_host::Choreo::new(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern())
        } else {
            let mut c = std::mem::replace(&mut tv.choreo, firered_native_prototype::teachy_tv_host::Choreo::new(vec![]));
            c.battle_over();      // TeachyTvSetupPostBattleWindowAndObj: he stands at the talking place again, the picture put back
            c
        };
        tv.flow.battle_ended(drew);
        field.tv = Some(tv);
        tv_show(field, simulation);
        return true;
    }
    if let Out::Demo(lesson) = tv.flow.out() {
        // item_menu.c Task_Bag_TeachyTv*: the BAG runs its script (the player's own bag is never touched: bag_screen.rs show_demo), the TV fading out before it
        // and the screen fading to black after it; B leaves to the list through the same fade (Task_BButtonInterruptTeachyTv)
        if tv.bag.is_none() && tv.tm.is_none() && !tv.bag_done {
            tv.bag = super::teachy_tv_bag::Demo::new(lesson);
            tv.bag_done = tv.bag.is_none();
            tv.curtain = tv.bag.as_ref().map(|_| super::teachy_tv_bag::Curtain::from_tv());
            tv.fade_to = None;
            simulation.game.dialogue = None;
        }
        if tv.bag.is_some() || tv.tm.is_some() {
            use super::teachy_tv_bag::{Curtain, TmEvent};
            let curtain = tv.curtain.get_or_insert_with(Curtain::fading_in);
            curtain.tick();
            if tv.fade_to.is_none() && keys.any_just_pressed([KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyX]) {
                // the TV is back on its list at this lesson (SetTeachyTvControllerModeToResume), after the fade
                tv.fade_to = Some(DemoNext::List);
                curtain.leave();
                simulation.game.dialogue = None;
                field.tv_hooks.push("menu.back");
            }
            if let Some(next) = tv.fade_to {
                if tv.curtain.as_ref().is_some_and(Curtain::gone) {
                    let from_tm_case = tv.tm.is_some();
                    tv.bag = None;
                    tv.fade_to = None;
                    match next {
                        DemoNext::TmCase => {
                            tv.tm = Some(super::teachy_tv_bag::TmCase::new());      // item_menu.c exitCB = Pokedude_InitTMCase
                            tv.curtain = Some(Curtain::fading_in());
                        }
                        DemoNext::List => {
                            tv.tm = None;
                            tv.curtain = None;
                            tv.bag_done = false;
                            tv.flow.interrupted();
                            tv.choreo = firered_native_prototype::teachy_tv_host::Choreo::new(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern());
                            field.tv = Some(tv);
                            tv_show(field, simulation);
                            return true;
                        }
                        DemoNext::Words => {
                            tv.tm = None;
                            tv.curtain = None;
                            tv.bag_done = true;
                            tv.words_said = from_tm_case;
                            field.tv = Some(tv);
                            tv_show(field, simulation);
                            return true;
                        }
                    }
                }
                field.tv = Some(tv);
                return true;
            }
            let running = tv.curtain.as_ref().is_some_and(Curtain::running);
            let mut finished = false;
            let mut to_tm_case = false;
            if let Some(tm) = tv.tm.as_mut() {
                // tm_case.c Task_Pokedude_Run: the TM CASE moves its cursor, the POKe DUDE speaks over it twice (A or B turns each page)
                let key = !printing && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter));
                if let Some((_, pages, index)) = simulation.game.dialogue.as_mut() {
                    if key {
                        if *index + 1 < pages.len() {
                            *index += 1;
                        } else {
                            simulation.game.dialogue = None;
                            tm.ack();
                        }
                    }
                } else if running {
                    match tm.tick() {
                        TmEvent::Moved => field.tv_hooks.push("menu.cursor"),
                        TmEvent::Say(n) => {
                            let text = if n == 1 { super::teachy_tv::TEXT_T_M_TYPES } else { super::teachy_tv::TEXT_READ_T_M_DESCRIPTION };
                            simulation.game.dialogue = Some(("POK\u{e9} DUDE".into(), super::teachy_tv::pages(text), 0));
                        }
                        TmEvent::Done => finished = true,
                        TmEvent::None => {}
                    }
                }
            } else if let Some(demo) = tv.bag.as_mut() {
                if running {
                    if let Some(hook) = demo.tick() {
                        field.tv_hooks.push(hook);      // the script's own sound (item_menu.c Task_Bag_TeachyTv*: SE_BAG_POCKET, SE_BAG_CURSOR, SE_SELECT)
                    }
                    if demo.done() {
                        finished = true;
                        to_tm_case = demo.view().tm_case;
                    }
                }
            }
            if finished {
                tv.fade_to = Some(if to_tm_case { DemoNext::TmCase } else { DemoNext::Words });
                if let Some(c) = tv.curtain.as_mut() {
                    c.leave();
                }
            }
            field.tv = Some(tv);
            return true;
        }
    } else {
        tv.bag_done = false;
        tv.words_said = false;
    }
    if matches!(tv.flow.out(), Out::Say(_)) && tv.flow.in_lesson() && keys.any_just_pressed([KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyX]) {
        return tv_stop_lesson(field, simulation, tv);
    }
    if tv.choreo.noisy() {
        tv.choreo.noise_tick();      // TeachyTvOptionListController: the list's static is drawn again every frame
    }
    let advance = !printing && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter));
    match tv.flow.out() {
        Out::Done => {
            field.choice = None;
            field.waiting = None;
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            // The field is back: the map's own song again (the TV's tune was a new map song, PlayNewMapMusic).
            field.tv_song = Some(simulation.world.map(&simulation.game.map).music);
            return true;
        }
        Out::Say(_) | Out::Demo(_) => match simulation.game.dialogue.as_mut() {
            Some((_, pages, index)) => {
                if advance {
                    if *index + 1 < pages.len() {
                        *index += 1;
                    } else {
                        simulation.game.dialogue = None;
                    }
                }
            }
            None => {
                if tv.flow.at_last_words() {
                    tv.leaving = true;
                    tv.choreo.walk_back();
                    field.tv = Some(tv);
                    return true;
                }
                tv.flow.said();
                field.tv = Some(tv);
                tv_show(field, simulation);
                return true;
            }
        },
        Out::List { .. } => {
            // SELECT (the key N; the pad's View tap presses it, gamepad.rs view_gesture) leaves the list when the TV was not opened from the BAG (the same as B: SE_SELECT, TeachyTvQuitBeginFade)
            if super::teachy_tv::select_quits(tv.from_bag) && keys.just_pressed(super::team_screen::SELECT_KEY) && field.choice_answer.is_none() {
                field.choice_answer = Some((firered_native_prototype::choice_list::SCR_MENU_CANCEL, true));
                field.tv_hooks.push("menu.confirm");
            }
            if let Some((value, _)) = field.choice_answer.take() {
                field.choice = None;
                field.waiting = None;
                tv.flow.answer((value != firered_native_prototype::choice_list::SCR_MENU_CANCEL).then_some(usize::from(value)));
                tv.arriving = tv.flow.in_lesson();      // a lesson was chosen: the title, then he walks in and says hello
                if tv.arriving {
                    tv.choreo = firered_native_prototype::teachy_tv_host::Choreo::new(firered_native_prototype::teachy_tv_art::Art::source().grass_pattern());
                }
                field.tv = Some(tv);
                tv_show(field, simulation);
                return true;
            }
        }
        Out::Battle(_) if tv.choreo.step == firered_native_prototype::teachy_tv_host::Step::Talk => {
            // StartAnimNpcWalkIntoGrass, DudeMoveUp, DudeMoveRight: he walks into the grass, then the battle begins
            tv.choreo.walk_into_grass();
            tv.walking = true;
        }
        Out::Battle(lesson) => {
            simulation.game.dialogue = None;
            let started = super::teachy_tv_battle::begin(session, lesson).and_then(|(saved, foe)| {
                let name = session.data.species_label(foe.species);
                let level = foe.level;
                tv.saved = Some(saved);
                battle.lesson = super::teachy_tv_battle::Playing::new(lesson);
                begin_wild_battle_as(&name, level, 0, Ghost::None, Some(foe), field, simulation, session, battle)
            });
            match started {
                Ok(()) => tv.battling = true,
                Err(e) => {
                    eprintln!("[teachy-tv] lesson not started: {e}");
                    battle.lesson = None;
                    if let Some(saved) = tv.saved.take() {
                        super::teachy_tv_battle::restore(session, saved);
                    }
                    tv.flow.battle_over();
                    field.tv = Some(tv);
                    tv_show(field, simulation);
                    return true;
                }
            }
        }
    }
    field.tv = Some(tv);
    !matches!(field.tv.as_ref().map(|t| t.battling), Some(true))
}

/// Shows what the item storage asks now: a list (the field's list part, with the line FireRed prints under it in the text box), a line
/// to read, or the quantity (the text box says the question and the amount).
fn item_pc_show(field: &mut Field, simulation: &mut Simulation, session: &Session) {
    use firered_native_prototype::item_pc::{Out, SHOWN};
    let Some(flow) = field.item_pc.as_ref() else { return };
    let name = field.name.clone();
    let out = flow.out(&session.data, &session.state);
    // Each new thing the PC says is a message; an arrow on the quantity question only changes the amount.
    let asking = matches!(out, Out::Ask { .. });
    if !(asking && field.item_pc_was_asking) {
        field.messages += 1;
    }
    field.item_pc_was_asking = asking;
    match out {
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
            simulation.game.dialogue = Some((name, vec![firered_native_prototype::item_pc::Flow::ask_text(&question, n)], 0));
        }
        Out::ReadMail(_) | Out::GiveMail(_) | Out::Done => {
            field.choice = None;
            simulation.game.dialogue = None;
        }
    }
}

/// One frame of the item storage while its script waits: an answered list goes on, a read line is acknowledged, the quantity takes the
/// arrows (a held key repeats: menu_repeat.rs), and a list with a line for each row shows the one under the cursor. True when the
/// storage has been left.
fn item_pc_step(field: &mut Field, simulation: &mut Simulation, session: &mut Session, keys: &ButtonInput<KeyCode>, printing: bool) -> Result<bool, String> {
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
        // READ (player_pc.c Task_PlayerPcReadMail): the card is shown by mail_card.rs until A or B, then the list is back.
        Out::ReadMail(slot) => {
            if field.mail_read_done {
                (field.mail_read_done, field.mail_read_open) = (false, false);
                flow.read_done();
            } else if !field.mail_read_open {
                field.mail_read_open = true;
                field.mail_read_request = Some(firered_native_prototype::mail::at(state, slot));
            }
        }
        // GIVE (Task_PlayerPcGiveMailToMon): the POKéMON screen chooses who gets it (team_screen.rs), then the list is back.
        Out::GiveMail(slot) => {
            if field.mail_give_done {
                (field.mail_give_done, field.mail_give_open) = (false, false);
                flow.give_done(state);
            } else if !field.mail_give_open {
                field.mail_give_open = true;
                field.mail_give_request = Some(slot);
            }
        }
        Out::Message(_) => {
            // The storage's message is printed at TEXT SPEED; a press while it prints only speeds it up (field_hud::BoxPrinter).
            if !printing && pressed(&[KeyCode::Space, KeyCode::Enter, KeyCode::Escape, KeyCode::ShiftLeft, KeyCode::Backspace]) {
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
    pub(super) fn new(slot: usize, species: u16, move_id: u16, target: firered_native_prototype::Cell) -> Self {
        Self { slot, species, move_id, target, frames: 0, released: false, flying: false, bird: None }
    }
    /// FLY's scene: the same coming out, then the Pokemon stays and takes RED away.
    pub(super) fn flying(slot: usize, species: u16, move_id: u16, target: firered_native_prototype::Cell) -> Self {
        Self { flying: true, ..Self::new(slot, species, move_id, target) }
    }
}
/// HallOfFamePCBeginFade's wait (hof_pc.c Task_WaitFadeAndSetCallback): while its fade to black runs the script waits; when it is over the
/// HALL OF FAME's PC screen is asked for (`hall_of_fame`), and the script waits on it as before.
pub(super) fn hof_pc_waits(field: &mut Field) -> bool {
    if !field.hof_fade {
        return false;
    }
    if !field.fade.active() {
        field.hof_fade = false;
        field.hall_of_fame = 1;
    }
    true
}

/// ReshowPCMenuAfterHallOfFamePC (hof_pc.c): back from the HALL OF FAME's screen the PC's list is asked again under FireRed's startup prompt
/// ("Which PC should be accessed?") as the screen fades in from black, and the player's pick is what the script's `waitstate` ends with.
fn reshow_pc_menu(field: &mut Field, simulation: &mut Simulation, session: &mut Session) -> Result<(), String> {
    session.state.events.var_set(firered_native_prototype::choice_list::VAR_RESULT, 255)?;
    let at = field.data.labels.get("Text_AccessWhichPC").copied().ok_or("the PC's startup prompt (Text_AccessWhichPC) is not in the script archive")?;
    let prompt = field.data.text(at)?.to_string();
    simulation.game.dialogue = Some((field.speaker.clone(), vec![prompt], 0));
    field.fade.start(super::script_music::FADE_FROM_BLACK, 0);
    field.choice = Some(firered_native_prototype::pc_menu::menu(&session.state));
    field.choice_answer = None;
    field.waiting = Some(Host::Choice(Request::PcMenu));
    Ok(())
}

/// A stand-in for something the game does not have yet: one plain line, read before the script goes on.
fn stand_in(field: &mut Field, simulation: &mut Simulation, line: &str) {
    simulation.game.dialogue = Some((field.name.clone(), vec![line.into()], 0));
    field.message_ack = false;
    field.waiting = Some(Host::WaitButton);
}

/// FLDEFF_POKECENTER_HEAL (include/constants/field_effects.h).
const FLDEFF_POKECENTER_HEAL: u16 = 25;
/// FLDEFF_HALL_OF_FAME_RECORD (include/constants/field_effects.h): the Hall of Fame's own copy of the heal machine's glowing balls.
const FLDEFF_HALL_OF_FAME_RECORD: u16 = 62;
/// FLDEFF_PHOTO_FLASH (include/constants/field_effects.h): the Game Corner's photo printer.
const FLDEFF_PHOTO_FLASH: u16 = 69;
/// FLDEFF_SMILEY_FACE_ICON (include/constants/field_effects.h): the smiley over RED's head before a slot machine plays (CeladonCity_GameCorner).
const FLDEFF_SMILEY_FACE_ICON: u16 = 64;
/// FLDEFF_DESTROY_DEOXYS_ROCK (include/constants/field_effects.h): the bursting of the rock of Birth Island.
const FLDEFF_DESTROY_DEOXYS_ROCK: u16 = 68;

/// The field takes the keys that act on it (field_control_avatar.c: input is not processed while a script's context is enabled): no script runs or waits
/// (a chooser, a naming screen, a shop, a message), no trainer has seen the player, no map is being entered, nothing holds the
/// player's body, and no line is up. Only then do the keys that act on the field act (quick save, the start menu, the team and
/// its shortcuts, the game speed, the practice battle); while it is not, they do nothing: no sound, no half-open menu. A player's
/// own step is not a hold (a key pressed mid-step is taken). OPTION (Tab) is the one way that stays: it only changes settings and
/// holds I'M STUCK, the way out of a script that never ends (BL-2932). Not main.rs's `field_free` (the HUD's: no script and nothing in the box): a hint or a save's notice in the box must not
/// stop the next key.
pub(super) fn field_takes_keys(field: &Field, game: &firered_native_prototype::Game) -> bool {
    !field.active() && !field.sighting() && !field.entering() && !game.script_locked && game.dialogue.is_none()
}

/// MAY THE LIVE GAME BE SAVED NOW: the one answer every writer of it asks (quick save, the SAVE menu, RETURN TO TITLE's and QUIT's
/// YES, the autosave, the save on exit). FireRed saves from the start menu or a script's own `special` only, never in the middle of
/// another script; a save written while a script waits (a chooser, a pause, a line) or right after a script changed the map would
/// bring the player back into the middle of it. No battle, no fade back from one, no script, no trainer's sighting, no map being
/// entered, no step under way, no line up. What each writer does when the answer is no: quick save and the SAVE menu do nothing;
/// the autosave waits for the field to be free; RETURN TO TITLE and QUIT go on without saving (the last good save stays) and their
/// question says so.
pub(super) fn may_save(field: &Field, game: &firered_native_prototype::Game, in_battle: bool, returning: bool) -> bool {
    !returning && field_takes_keys(field, game) && super::persistence::quiet(in_battle, game)
}

/// TELEPORT after the Pokemon's scene (fldeff_teleport.c FldEff_UseTeleport, field_effect.c Task_DoTeleportFieldEffect): once the Pokemon is
/// released he spins (a quarter turn every 8 frames, faster as he rises) up out of sight (warp_fx.rs `Effect::out`, the same as the script's
/// `warpteleport`); then the warp to the last heal spot (SetWarpDestinationToLastHealLocation), where he spins down (`Effect::into`,
/// FieldCallback_TeleportIn) facing as he did.
fn teleport_drive(field: &mut Field, simulation: &mut Simulation, session: &mut Session, battle: &super::battle_screen::Screen) {
    let Some((dest, facing, started)) = field.teleport_use.clone() else { return };
    if battle.active {
        field.teleport_use = None;
        simulation.game.script_locked = false;
        return;
    }
    if !started {
        if field.fx.as_ref().is_some_and(|f| !f.released) {
            return;
        }
        field.warp_fx = Some(firered_native_prototype::warp_fx::Effect::out(facing));
        field.teleport_use = Some((dest, facing, true));
        return;
    }
    if field.warp_fx.is_some() {
        simulation.game.script_locked = true;
        return;
    }
    field.teleport_use = None;
    if let Err(e) = warp_to(field, session, simulation, &dest.map, dest.cell) {
        session.error = format!("Teleport unavailable: {e}");
        eprintln!("{}", session.error);
        return;
    }
    simulation.game.facing = facing;
    field.begin_warp_fx(firered_native_prototype::warp_fx::Effect::into(facing));
}

/// SWEET SCENT after the Pokemon's scene (fldeff_sweetscent.c StartSweetScentFieldEffect, TrySweetScentEncounter): the scent's sound, the
/// screen fading toward red (`field_move::Scent::y`, drawn by `sweet_tint`), 64 frames of the scent, then SweetScentWildEncounter
/// (`field_move::sweet_scent`): the roamer on this map first (TryStartRoamerEncounter, a one in four draw, then its battle), else where he
/// stands on land or water and the map has that table, a wild battle begins at once (no rate test, no Repel). Where nothing answers the red
/// fades back and EventScript_FailSweetScent ("Looks like there's nothing here...") runs.
fn sweet_scent_drive(field: &mut Field, simulation: &mut Simulation, session: &mut Session, battle: &mut super::battle_screen::Screen, sound: &mut super::sound_device::SoundPlayer) {
    use firered_native_prototype::field_move::{self as fm, SweetScent};
    let Some(mut scent) = field.sweet_use else { return };
    if battle.active || field.fx.as_ref().is_some_and(|f| !f.released) {
        return;
    }
    // A battle the scent started is over: the field's palettes are made again on the way back (the success path, fldeff_sweetscent.c 72-75,
    // leaves the red on into the battle's transition and never restores it itself).
    if scent.answered {
        field.sweet_use = None;
        return;
    }
    // One frame of fldeff_sweetscent.c and palette.c (`field_move::Scent::frame`).
    match scent.frame() {
        fm::ScentFrame::Started => {
            sound.sounds.effect("SE_M_SWEET_SCENT");
            field.sweet_use = Some(scent);
            return;
        }
        fm::ScentFrame::Holding => {
            field.sweet_use = Some(scent);
            return;
        }
        fm::ScentFrame::FailScript => {
            field.sweet_use = None;
            simulation.game.pending_script = Some(("EventScript_FailSweetScent".into(), String::new()));
            simulation.game.script_locked = true;
            return;
        }
        fm::ScentFrame::Try => {}
    }
    let party_slot = session.state.party.iter().position(|p| p.hp > 0);
    let outcome = {
        let Field { encounter_data, encounters, .. } = &mut *field;
        fm::sweet_scent(&simulation.world, &simulation.game, &mut session.state, encounter_data, encounters)
    };
    match (outcome, party_slot) {
        (SweetScent::Roamer, Some(slot)) => {
            // The red stays on into the battle (see above).
            scent.answered = true;
            field.sweet_use = Some(scent);
            simulation.game.script_locked = false;
            if let Err(e) = begin_roamer_battle(slot, field, simulation, session, battle) {
                session.error = format!("Sweet scent roamer unavailable: {e}");
                eprintln!("{}", session.error);
            }
        }
        (SweetScent::Wild { species, level, water }, Some(slot)) => {
            // The red stays on into the battle (see above).
            scent.answered = true;
            field.sweet_use = Some(scent);
            simulation.game.script_locked = false;
            field.wild_on_water = water;
            if let Err(e) = begin_wild_battle_as(&species, level, slot, Ghost::None, None, field, simulation, session, battle) {
                session.error = format!("Sweet scent encounter unavailable: {e}");
                eprintln!("{}", session.error);
            }
        }
        _ => {
            scent.fail();
            field.sweet_use = Some(scent);
        }
    }
}

/// The red of SWEET SCENT (BeginNormalPaletteFade toward RGB(31, 0, 0), y of 16): FireRed fades every palette but the player's own, so the
/// materials read two shared values (`FadeParams::e`) and no layer is drawn over the picture: the world's (the background palettes) and the
/// people's and Pokemon's (the object palettes, blended on the pass after, so each step reaches them one frame later). The player's own
/// materials are marked and the shader leaves them out (`sweet_keep_player`).
pub(super) fn sweet_tint(field: Res<Field>, mut line: ResMut<super::letsgo_material::FadeLine>) {
    let (world, people) = field.sweet_use.map_or((0., 0.), |s| (s.red(), s.people_red()));
    if line.0.e.x != world || line.0.e.y != people {
        line.0.e = Vec4::new(world, people, 0., 0.);
    }
}

/// A material of the player's own model that has been marked as his (SWEET SCENT leaves it out).
#[derive(Component)]
pub(super) struct ScentKept;

/// FireRed leaves out exactly the player's own sprite palette. While the scent is on, each piece of the player's model gets its own copy of
/// its material with the shader's "player's own" flag set (a copy, so no other person who wears the same material is spared), once.
pub(super) fn sweet_keep_player(
    mut c: Commands,
    field: Res<Field>,
    mut materials: ResMut<Assets<super::letsgo_material::FieldMaterial>>,
    people: Query<(Entity, &super::models::Character)>,
    children: Query<&Children>,
    pieces: Query<&MeshMaterial3d<super::letsgo_material::FieldMaterial>, Without<ScentKept>>,
) {
    if field.sweet_use.is_none() {
        return;
    }
    for (root, who) in &people {
        if !who.is_player() {
            continue;
        }
        for e in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok(m) = pieces.get(e) else { continue };
            let Some(mut own) = materials.get(&m.0).cloned() else { continue };
            own.extension.keep_from_scent();
            c.entity(e).try_insert((MeshMaterial3d(materials.add(own)), ScentKept));
        }
    }
}

/// A piece drawn with a plain material while SWEET SCENT's red is on: what it wore is kept to put back.
#[derive(Component)]
pub(super) struct ScentPlain(pub(super) Handle<StandardMaterial>);

/// The same red for the pieces drawn with a plain material (the ground, Let's Go scenery off): while the scent is on each wears its material
/// in the field shader (`letsgo_material::plain`, the same PBR lighting), which mixes the lit colour toward red by the shared value, the
/// world's or, for a piece of another person or a Pokemon, the people's (`sweet_tint`), as it does every other material; after the scent the
/// plain material is put back. The player's own block parts are left as they are.
#[allow(clippy::too_many_arguments)]
pub(super) fn sweet_tint_plain(
    mut c: Commands,
    field: Res<Field>,
    fade: Option<Res<super::letsgo_material::FadeBuffer>>,
    standard: Res<Assets<StandardMaterial>>,
    mut wrapped: ResMut<Assets<super::letsgo_material::FieldMaterial>>,
    pieces: Query<(Entity, &MeshMaterial3d<StandardMaterial>), (Without<ScentPlain>, Without<super::PlayerPart>)>,
    worn: Query<(Entity, &ScentPlain)>,
    (parents, people): (Query<&ChildOf>, Query<&super::models::Character>),
    mut cache: Local<std::collections::HashMap<(AssetId<StandardMaterial>, bool), Handle<super::letsgo_material::FieldMaterial>>>,
) {
    if field.sweet_use.is_some() {
        let Some(fade) = fade else { return };
        for (e, m) in &pieces {
            let Some(base) = standard.get(&m.0) else { continue };
            let object = std::iter::once(e).chain(parents.iter_ancestors(e)).any(|a| people.get(a).is_ok_and(|who| !who.is_player()));
            let handle = cache.entry((m.0.id(), object)).or_insert_with(|| wrapped.add(super::letsgo_material::plain(base, &fade, object))).clone();
            c.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(handle), ScentPlain(m.0.clone())));
        }
    } else if !worn.is_empty() {
        for (e, w) in &worn {
            c.entity(e).remove::<(MeshMaterial3d<super::letsgo_material::FieldMaterial>, ScentPlain)>().try_insert(MeshMaterial3d(w.0.clone()));
        }
        cache.clear();
    }
}

/// The step-event block of `update` (FireRed field_control_avatar.c: what runs when a step ends, on the cell he stands on).
/// The resources come as `&mut ResMut` so that only a real write marks one changed, as in the block before it moved.
/// Returns whether it started something that ends the frame: a script, a dialogue, a battle, or an error (the block's early returns).
/// `step_events` as the tick loop asks it: true, too, where the step ended on a cell the field's own frame has something to look at (a coordinate
/// trigger, a trainer's sight), so the frame's ticks stop there: a held key would walk on before the look (C19: the Cycling Road's gates).
#[allow(clippy::too_many_arguments)]
pub(super) fn tick_step_events(
    field: &mut ResMut<Field>,
    simulation: &mut ResMut<Simulation>,
    session: &mut ResMut<Session>,
    prefs: &Preferences,
    replay: &Replay,
    battle: &mut ResMut<super::battle_screen::Screen>,
    roamers: &super::roaming::Roamers,
    sound: &mut ResMut<super::sound_device::SoundPlayer>,
    started: bool,
) -> bool {
    let waits = field.waits_here(simulation, session);
    step_events(field, simulation, session, prefs, replay, battle, roamers, sound, started) || waits
}

#[allow(clippy::too_many_arguments)]
pub(super) fn step_events(
    mut field: &mut ResMut<Field>,
    mut simulation: &mut ResMut<Simulation>,
    mut session: &mut ResMut<Session>,
    prefs: &Preferences,
    replay: &Replay,
    mut battle: &mut ResMut<super::battle_screen::Screen>,
    roamers: &super::roaming::Roamers,
    sound: &mut ResMut<super::sound_device::SoundPlayer>,
    started: bool,
) -> bool {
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
                let Session { data, state, .. } = &mut **session;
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
        // Owner D-1056 (Modern): the player who delivered OAK's PARCEL and leaves Route 1 without the Town Map is given it then, as DAISY's gift
        // (FireRed's own script: one message), once: the map in the bag ends the debt (`State::daisy_gift_due`).
        if previous.as_ref().is_some_and(|(map, _)| session.state.daisy_gift_on_leaving(&session.data, map, &cur_cell.0)) {
            simulation.game.pending_script = Some((firered_native_prototype::core::DAISY_GIFT_SCRIPT.into(), String::new()));
            simulation.game.script_locked = true;
        }
        if map_changed {
            field.encounters.reset_modifiers();
            field.pc.clear();
            field.teleporter.clear();
            field.departure.clear();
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
            // IcefallCaveIcePerStepCallback (field_tasks.c 183): thin ice cracks under a step and cracked ice breaks, and the player falls through.
            {
                let here = simulation.game.map.clone();
                match firered_native_prototype::specials_rest::ice_step_in(&simulation.world, &here, simulation.game.position, &mut session.state) {
                    Ok(step) => {
                        use firered_native_prototype::specials_rest::{CRACKED_ICE, ICE_HOLE, IceStep};
                        if let Some(hook) = ice_hook(step) {
                            super::sound_device::ask(hook);
                        }
                        let (cell, metatile) = match step {
                            IceStep::Cracks(c) => (Some(c), CRACKED_ICE),
                            IceStep::Breaks(c) => (Some(c), ICE_HOLE),
                            IceStep::Nothing => (None, 0),
                        };
                        if let (Some(cell), Some(m)) = (cell, simulation.world.maps.iter_mut().find(|m| m.id == here)) {
                            m.set_metatile(cell, metatile, false);
                            simulation.dirty = true;
                        }
                    }
                    Err(e) => {
                        session.error = format!("Original ice step unavailable: {e}");
                        return true;
                    }
                }
            }
            let map = simulation.world.map(&simulation.game.map);
            let behavior = map.behavior(simulation.game.position);
            let secret_base = map.source.contains("SecretBase_");
            let birth_island = map.source == "BirthIsland_Exterior";
            if prefs.field_scripts {
                if let Err(e) = session.state.massage_step() {
                    session.error = format!("Original step counter unavailable: {e}");
                    return true;
                }
                // IncrementBirthIslandRockStepCount: the steps on Birth Island's outside since the triangle was touched (legend.rs).
                if birth_island {
                    use firered_native_prototype::legend as lg;
                    let events = &mut session.state.events;
                    if let Err(e) = events.var_get(lg::VAR_STEP_COUNTER).and_then(|n| events.var_set(lg::VAR_STEP_COUNTER, lg::count_step(n))) {
                        session.error = format!("Original step counter unavailable: {e}");
                        return true;
                    }
                }
                // The happiness steps (UpdateHappinessStepCounter): every 128 steps, a chance of FRIENDSHIP_EVENT_WALKING for each Pokemon.
                let Session { data, state, .. } = &mut **session;
                if let Err(e) = state.happiness_step(data) {
                    session.error = format!("Original step counter unavailable: {e}");
                    return true;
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
                    return true;
                }
            }
            // POISON IN THE FIELD (BL-3217): off, walking never hurts and nothing is shown or played.
            let forced = firered_native_prototype::encounter::forced_movement(behavior);
            let mut poison_script = false;
            if session.state.field_poison_on(forced) {
                let poison = match {
                    let Session { data, state, .. } = &mut **session;
                    state.field_poison_step(data, secret_base)
                } {
                    Ok(result) => result,
                    Err(e) => {
                        session.error = format!("Original field poison unavailable: {e}");
                        return true;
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
                            let Session { data, state, .. } = &mut **session;
                            white_out(&mut simulation, state, data, &mut field, Lost::Poison)
                        };
                        pages.extend(more);
                        if let Some(e) = problem {
                            session.error = e;
                        }
                    }
                    simulation.game.dialogue = Some(("Poison".into(), pages, 0));
                    // EventScript_FieldPoison preempts Repel and encounter checks.
                    return true;
                }
            }
            // TryStartStepCountScript (field_control_avatar.c 649-675): a step on a forced-movement tile, and a step that started the
            // poison script, never reach ShouldEggHatch, whose first line (daycare.c 1187) counts the step for the Route 5 Day Care.
            // IncrementResortGorgeousStepCounter (field_control_avatar.c 221, field_specials.c 661): every step counts toward Selphy's wish.
            if let Err(e) = firered_native_prototype::sevii_story::resort_step(&mut session.state) {
                session.error = e;
                return true;
            }
            if !forced && !poison_script {
                firered_native_prototype::day_care::walk_step(&mut session.state);
                // Four Island's Day Care (breeding.rs; daycare.c ShouldEggHatch -> TryProduceOrHatchEgg): the egg roll and the egg cycles. An egg that
                // hatches starts FireRed's script (field_control_avatar.c 664-675) in place of any encounter.
                let hatching = {
                    let Session { data, state, .. } = &mut **session;
                    firered_native_prototype::breeding::walk_step(data, state)
                };
                if let Some(slot) = hatching {
                    if let Err(e) = session.state.events.var_set(0x8004, slot as u16) {
                        session.error = e;
                        return true;
                    }
                    simulation.game.pending_script = Some(("EventScript_EggHatch".into(), String::new()));
                    simulation.game.script_locked = true;
                    return true;
                }
            }
            // SafariZoneTakeStep (safari_zone.c 42-53; field_control_avatar.c 676, after the poison and the egg): in the Safari Zone
            // game each step counts down, and at 0 SafariZone_EventScript_TimesUp runs (the PA, then the way back to the gate).
            let counted = simulation.world.laid.as_ref().is_none_or(|laid| laid.counts_steps(&simulation.game.map));
            if counted && session.state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG) {
                let (left, up) = firered_native_prototype::safari::take_step(session.state.safari_steps);
                session.state.safari_steps = left;
                if up {
                    simulation.game.pending_script = Some((firered_native_prototype::safari::TIMES_UP_SCRIPT.into(), "Safari".into()));
                    simulation.game.script_locked = true;
                    return true;
                }
            }
        }
        // Wild encounters are their own setting (on by default), not part of the partial original
        // field scripts or the rival-battle shortcut (BL-2864). A trigger or a sight on this cell comes first (ProcessPlayerFieldInput): the
        // step then counts no Repel step and rolls no wild Pokemon.
        if walked
            && !field.waits_here(simulation, session)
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
                } = &mut **field;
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
                        let Session { data, state, .. } = &mut **session;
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
                return true;
            }
        }
    }
    false
}

pub(super) fn update(
    mut field: ResMut<Field>,
    mut simulation: ResMut<Simulation>,
    mut session: ResMut<Session>,
    prefs: Res<Preferences>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    replay: Res<Replay>,
    mut battle: ResMut<super::battle_screen::Screen>,
    roamers: Res<super::roaming::Roamers>,
    mut team: ResMut<super::team_screen::Team>,
    mut evolution: ResMut<super::evolution_screen::Evolution>,
    mut shop: ResMut<super::shop_screen::ShopScreen>,
    mut sound: ResMut<super::sound_device::SoundPlayer>,
    mut script_music: ResMut<super::script_music::ScriptMusic>,
    mut boxes: ResMut<super::boxes_screen::BoxesScreen>,
    (scenery, up, mut start_menu, printer, director): (Option<Res<super::models::Scenery>>, Option<Res<super::screens_up::ScreensUp>>, Option<ResMut<super::start_menu::StartMenu>>, Res<super::field_hud::BoxPrinter>, Option<Res<super::battle_director::Director>>),
) {
    // The field still fades in from a battle's black: a script the battle stood in goes on when the fade is over (field_fadetransition.c
    // FieldCB_ContinueScript), so none of its words is typed in the dark.
    let returning = director.is_some_and(|d| d.returning());
    // The quest log's recap is on: the field's own events wait for it (recap.rs).
    if session.recap.active() {
        return;
    }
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
    // The script's own save prompt (`special Field_AskSaveTheGame`) is the start menu's dialog: the script waits while it is open (a screen with
    // no start menu has no prompt to wait for).
    if prefs.menu || team.open || start_menu.as_deref().is_some_and(|m| m.script_save || m.just_changed) || evolution.run.as_ref().is_some_and(|r| r.trade.is_some()) || evolution.hatch.is_some() {
        return;
    }
    // The gates no script opens (a holder's own) stand by the save's flags and variables now.
    let here = simulation.game.map.clone();
    if let Some(map) = simulation.world.maps.iter_mut().find(|m| m.id == here && !m.held.is_empty()) {
        map.open_held(&session.state.events);
    }
    teleport_drive(&mut field, &mut simulation, &mut session, &battle);
    // The chooser is closed: the room fades in from the black the script faded to (the script goes on when the fade is over).
    if std::mem::take(&mut field.fade_in_after_choice) && field.fade.is_held() && field.waiting.is_none() {
        field.fade.start(super::script_music::FADE_FROM_BLACK, 0);
        field.waiting = Some(Host::WaitScreenFade);
    }
    // Who waves for a rematch is who the save has a mark for (the people's own movement reads it).
    field.actors.set_waving(&session.state.vs_seeker.ready);
    // battle_setup.c resets immunity when entering any battle.
    if battle.active && !replay.active {
        // A pulse of the field poison asked for on the battle's own step is not dropped (BUG-e4ce410a): it plays, and the
        // battle's opening waits for it as FireRed's Task_BattleStart does (mosaic.rs, battle_director::opening_may_begin).
        field.encounters.reset_modifiers();
        return;
    }
    field.title_up = prefs.title;
    if let Err(e) = field.scene(
        &mut simulation,
        &mut session,
        prefs.actor_scenes && prefs.field_scripts,
    ) {
        session.error = format!("Original map scene unavailable: {e}");
        return;
    }
    if session.loaded_standing.is_none() && prefs.actor_scenes && prefs.field_scripts {
        session.standing = (field.actors.map.clone(), field.actors.where_they_stand());
    }
    whiteout_arrives(&mut field, &mut simulation);
    // Who healed him looks at him from the first of the whiteout's lines (white_out.inc turns her as the room is shown).
    if field.after_whiteout.is_some() && field.whiteout_to.is_none() {
        field.actors.face_talker(&simulation.game, true);
    }
    after_whiteout_scene(&mut field, &mut simulation);
    note_text_song(&mut field, &simulation, &mut script_music);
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
            super::field_move_use::begin(&mut field, &mut simulation, &session, firered_native_prototype::field_move::FLASH, who, super::field_move_use::Then::Flash);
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
                if super::field_move_use::begin(&mut field, &mut simulation, &session, k, who, super::field_move_use::Then::Script { effect, object }) {
                    simulation.game.pending_script = None;
                }
            }
        } else if label.as_deref() == Some("EventScript_StrengthBoulder") && fm::is_on(&session.data, &session.state, fm::STRENGTH) && simulation.game.surf.is_none() {
            if let Some(who) = fm::doer(&session.data, &session.state, fm::STRENGTH, None) {
                // FH-6: the flag FireRed's boulder script and its push read stays set for good.
                session.state.events.flag_set(fm::FLAG_SYS_USE_STRENGTH);
                if super::field_move_use::begin(&mut field, &mut simulation, &session, fm::STRENGTH, who, super::field_move_use::Then::Strength) {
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
        field.moved = 0;
        field.came = 0;
        field.meet = None;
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
        // A trainer whose own battle names him wears that name, talked to or coming up to the player, and keeps it through his script.
        if let Some(tag) = field.trainer_of(&script).and_then(|t| session.data.trainer(t)).and_then(trainer_tag) {
            (field.name, field.name_auto) = (tag, false);
        }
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
    // The help system stops every clock under it (FireRed's field task does not run while the help's task owns the screen): a script that
    // waits on a delay, a fade, a walk or a line of words resumes exactly where it stood when the help closes.
    let delta = if start_menu.as_ref().is_some_and(|m| m.help_showing) { 0. } else { delta };
    // C26: a menu or screen holds the people (no one walks under the BAG or the start menu); the script's own clocks go on.
    if !up.is_some_and(|u| u.0) {
        field.actor_time += delta;
    }
    // The frames that went by, for the music's fades and the screen's (a script waits for them as FireRed's does).
    let frames = (delta * firered_native_prototype::TICK_HZ) as f32;
    script_music.tick(frames, sound.sounds.fanfare_waiting());
    field.fade.tick(frames);
    // The ship's second horn (Task_SSAnneRun) is asked for inside the frames' loop and sounded after it.
    let mut ship_horn = false;
    let mut lift_bell = false;
    let mut warp_sounds: Vec<&'static str> = Vec::new();
    let tick_result = (|| -> Result<(), String> {
        while field.actor_time >= 1. / firered_native_prototype::TICK_HZ {
            field.actor_time -= 1. / firered_native_prototype::TICK_HZ;
            field.game_frames += 1;
            // The player's own effect at a warp: a frame a tick, his hands held until it is over.
            if field.warp_fx.is_some() {
                let mut facing = simulation.game.facing;
                warp_sounds.extend(field.warp_step(&mut facing));
                simulation.game.facing = facing;
                if field.warp_fx.is_some() && field.vm.is_none() && field.entry.is_empty() {
                    simulation.game.script_locked = true;
                } else if field.warp_fx.is_none() && field.vm.is_none() && field.entry.is_empty() && !field.entering {
                    simulation.game.script_locked = false;
                }
            }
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
                // The picture is in its place: the Pokemon cries (SpriteCB_FieldMoveMonSlideOnscreen, field_effect.c 2938-2942).
                if fx.frames == firered_native_prototype::field_move::OUT {
                    sound.sounds.cry(fx.species, firered_native_prototype::sound::CryMode::Normal, 0);
                }
            } else if let Some(fx) = field.fx.as_mut() {
                fx.frames += 1;
                if fx.frames == firered_native_prototype::field_move::OUT {
                    sound.sounds.cry(fx.species, firered_native_prototype::sound::CryMode::Normal, 0);
                }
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
            // SWEET SCENT: one frame of its task and the palette fade per game frame (OverworldBasic runs once a frame, overworld.c 1460-1471).
            sweet_scent_drive(&mut field, &mut simulation, &mut session, &mut battle, &mut sound);
            // FLASH: once the Pokemon has done its move, FldEff_UseFlash: PlaySE(SE_M_REFLECT), FlagSet(FLAG_SYS_FLASH_ACTIVE) and
            // the script EventScript_FldEffFlash (animateflash 0, setflashlevel 0), which opens the circle.
            if flash_scene && field.fx.as_ref().map_or(true, |f| f.released) {
                field.flash_use = false;
                sound.sounds.effect("SE_M_REFLECT");
                firered_native_prototype::flash::light(&mut session.state);
                simulation.game.pending_script = Some(("EventScript_FldEffFlash".into(), String::new()));
            }
            // CUT at the Dotted Hole's door: once the Pokemon's scene is over, CutMoveOpenDottedHoleDoor (field_specials.c 2309-2316): the door
            // opens (the map drawn again), SE_BANG, the flag, and the player's controls back (UnlockPlayerFieldControls).
            if field.dotted_door && field.fx.is_none() {
                field.dotted_door = false;
                let here = simulation.game.map.clone();
                let map = simulation.world.maps.iter_mut().find(|m| m.id == here).ok_or_else(|| format!("CUT at the Dotted Hole's door: no map {here}"))?;
                firered_native_prototype::field_move::open_dotted_hole_door(map, &mut session.state)?;
                simulation.dirty = true;
                sound.sounds.effect("SE_BANG");
                simulation.game.script_locked = false;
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
            // BUG-c7b2fd22: the people keep off wild roaming Pokemon as the Pokemon keep off them (roaming.rs `blocked`)
            actors.wild = roamers.state.roamers.iter().flat_map(|r| [r.cell, r.from]).collect();
            let around = hold.around(&sim.world, frozen, selected);
            actors.tick(data, &mut sim.game, &around)?;
        }
        Ok(())
    })();
    for hook in warp_sounds {
        sound.sounds.hook(hook);
    }
    if ship_horn {
        sound.sounds.effect_number(firered_native_prototype::ss_anne_scene::SE_SS_ANNE_HORN);
    }
    if lift_bell {
        sound.sounds.effect("SE_DING_DONG");
    }
    // PlaySE of the door sequences (field_door.c GetDoorSoundEffect): the door's own sound as it opens.
    for door in std::mem::take(&mut simulation.game.door_sounds) {
        sound.sounds.effect(match door {
            firered_native_prototype::door_anim::DoorSound::Normal => "SE_DOOR",
            firered_native_prototype::door_anim::DoorSound::Sliding => "SE_SLIDING_DOOR",
        });
    }
    escalator_sound(&mut simulation.game.escalator, &mut sound.sounds);
    // BUG-11adf03a: the map's wild Pokemon call now and then (overworld.c UpdateAmbientCry).
    if !battle.active {
        let map = simulation.game.map.clone();
        let surfing = firered_native_prototype::surfable_behavior(simulation.world.map(&map).behavior(simulation.game.position));
        let field = &mut *field;
        let tables = field.encounter_data.encounters.get(&map).map(|m| m.chosen(0));
        if let Some(call) = field.cries.tick(&map, tables, surfing, time.delta_secs() * 60.) {
            if let Some(kind) = session.data.ids.get(&format!("SPECIES_{}", call.species.to_ascii_uppercase())) {
                sound.sounds.cry_ambient(*kind, call.pan, call.volume);
            }
        }
    }
    // PlayerJumpLedge's SE_LEDGE and PlayCollisionSoundIfNotFacingWarp's SE_WALL_HIT, asked for by the walk (Game::step_sounds).
    for hook in std::mem::take(&mut simulation.game.step_sounds) {
        sound.sounds.hook(hook);
    }
    // SE_PUDDLE: one step over water underfoot, however he walks (grid or free movement).
    let now = (&simulation.game.map, simulation.game.position);
    if field.splash_from.as_ref().is_none_or(|(map, at)| (map, *at) != now) {
        if let Some((map, at)) = field.splash_from.replace((now.0.clone(), now.1)) {
            let step = (at.0 - now.1.0).abs().max((at.1 - now.1.1).abs()) == 1 && &map == now.0 && simulation.game.sky.is_none();
            let under = |cell| simulation.world.map(&map).behavior(cell);
            if step && firered_native_prototype::sound_hooks::splashes(under(at), under(now.1)) {
                sound.sounds.hook("puddle");
            }
        }
    }
    // PlaySpinSound: each step the spinner floor carries him.
    if std::mem::take(&mut simulation.game.spun) {
        sound.sounds.effect("SE_M_RAZOR_WIND2");
    }
    // The quest log (6c): the item uses the screens queued are told where the player stands.
    if !session.state.quest_events.is_empty() {
        let observed = super::quest_observed(&simulation);
        let section = super::quest_tell::map_sec(&simulation);
        super::quest_tell::told_items(&mut session, &observed, section);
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
                                let name = super::team_screen::species_name(core_data, caught_species);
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
                let (pages, problem) = white_out(&mut simulation, state, core_data, &mut field, Lost::Wild);
                simulation.game.dialogue = Some(whiteout_box(pages));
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
        // The quest log (6c): a wild Pokemon defeated or caught is told where the player stands.
        if battle.battle.winner == Some(0) {
            let kind = session.data.ids.get(&format!("SPECIES_{}", battle.battle.mons[1].species.to_ascii_uppercase())).copied();
            if let Some(foe) = kind {
                let (observed, sec) = (super::quest_observed(&simulation), super::quest_tell::map_sec(&simulation));
                super::quest_tell::wild_over(&mut session, &observed, sec, foe, battle.battle.caught);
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
            // The map's OnResume script: with FLAG_SYS_SPECIAL_WILD_BATTLE set it takes the object the player talked to out of the map
            // (`removeobject VAR_LAST_TALKED`), which also sets that object's own hide flag: the SNORLAX's maps at any end, a
            // legendary's only when it was caught (`static_gone`). A whiteout leaves the map instead.
            if static_gone(field.battle_outcome, &simulation.world.map(&simulation.game.map).source) && session.state.events.flag_get(FLAG_SYS_SPECIAL_WILD_BATTLE) {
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
    let tv_held = tv_step(&mut field, &mut simulation, &mut session, &mut battle, &keys, printer.printing());
    for hook in std::mem::take(&mut field.tv_hooks) {
        sound.sounds.hook(hook);
    }
    if let Some(song) = field.tv_song.take() {
        let default = simulation.world.map(&simulation.game.map).music;
        script_music.command(firered_native_prototype::field::MusicCmd::Play { song, save: false }, default);
    }
    if tv_held {
        return;
    }
    if step_events(&mut field, &mut simulation, &mut session, &prefs, &replay, &mut battle, &roamers, &mut sound, started) {
        return;
    }
    people_came_to_rest(&mut field, &mut simulation, &mut session.state);
    if !field.active() {
        // A person who walked is where the world's data says only once this puts them there: the cell the player talks to is
        // the one the person stands on. That holds for the fixture's people too (MAP SCENES off): their sync further down in
        // this system is never reached while no script runs, so a walker was talked to on the cell they had left.
        if !field.actors.map.is_empty() {
            field.actors.sync_fixture(&mut simulation.world);
        }
        if let Err(e) = tick_result {
            session.error = format!("Actor update failed: {e}");
        }
        return;
    }
    // text.c: a press while the box prints its page only speeds the printer up (field_hud::BoxPrinter); the page turns on a press once it
    // is printed (TextPrinterWaitWithDownArrow / WaitForAorBPress after IsTextPrinterActive is false).
    let advance =
        !started && !printer.printing() && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter));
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
            let message_wait = matches!(wait, Host::WaitMessage);
            match wait {
                Host::WaitMovement { id, map } => {
                    field.target(map)?;
                    if !field.actors.finished(id) || field.meet.is_some() && !field.actors.finished(0xff) {
                        return Ok(());
                    }
                    if let Some((who, (red, theirs, fresh))) = field.meet {
                        let held = held_turn(red, theirs, simulation.game.facing, fresh);
                        if let Some(way) = held {
                            simulation.game.facing = way;
                        }
                        field.meet = held.map(|_| (who, (red, theirs, false)));
                    }
                }
                Host::WaitMessage | Host::WaitButton => {
                    if !advance {
                        return Ok(());
                    }
                    // text.c TextPrinterWaitWithDownArrow / TextPrinterWait: the press that turns a page (or closes the box) plays SE_SELECT.
                    if message_wait {
                        sound.sounds.hook("menu.confirm");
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
                            // The quest log (6c): the trainer defeated, told by its class with the foe's last Pokemon and the player's.
                            if mode != TOWER_MODE {
                                let class = session.data.trainer(trainer).map(|t| t.cls.clone()).unwrap_or_default();
                                let foe = session.data.ids.get(&format!("SPECIES_{}", battle.battle.mons[1].species.to_ascii_uppercase())).copied().unwrap_or(0);
                                let (mine, hp) = session.state.party.get(field.trainer_party_slot).map_or((0, 0), |p| (p.species, super::quest_tell::hp_fraction(p.hp, p.stats[0])));
                                let (observed, sec) = (super::quest_observed(&simulation), super::quest_tell::map_sec(&simulation));
                                super::quest_tell::trainer_won(&mut session, &observed, sec, &class, foe, mine, trainer, hp);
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
                                    white_out(&mut simulation, state, data, &mut field, Lost::Trainer)
                                };
                                if let Some(e) = problem {
                                    session.error = e;
                                }
                                simulation.game.dialogue = Some(whiteout_box(pages));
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
                Host::WaitSound(fanfare) => {
                    if (fanfare && sound.sounds.fanfare_waiting()) || (!fanfare && sound.sounds.effect_waiting()) {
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
                // The smiley is over RED's head for the emote's 60 frames (trainer_see.c): the slot machine plays when it is gone.
                Host::WaitFieldEffect(FLDEFF_SMILEY_FACE_ICON) => {
                    if field.actors.player_emote > 0 {
                        return Ok(());
                    }
                }
                Host::WaitState | Host::WaitFieldEffect(FLDEFF_USE_CUT_ON_TREE | FLDEFF_USE_ROCK_SMASH) => {
                    if hof_pc_waits(&mut field) || field.town_map != 0 || field.hall_of_fame != 0 || field.legend.busy() || field.fx.as_ref().is_some_and(|f| !firered_native_prototype::field_move::released(f.frames)) {
                        return Ok(());
                    }
                    if std::mem::take(&mut field.hof_reshow) {
                        return reshow_pc_menu(&mut field, &mut simulation, &mut session);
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
                // `warpteleport`: until he is out of sight; then the warp, with the spin in waiting at the other end.
                Host::WaitWarpFx => {
                    if field.warp_fx.is_some() {
                        return Ok(());
                    }
                    if let Some((number, x, y, goal)) = field.warp_then.take() {
                        field.waiting = None;
                        warp_by_script(&mut field, &mut simulation, &mut session, number, x, y)?;
                        if let Some(goal) = goal {
                            field.begin_warp_fx(firered_native_prototype::warp_fx::Effect::into(goal));
                        }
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
                    if !item_pc_step(&mut field, &mut simulation, &mut session, &keys, printer.printing())? {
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
                // The Easy Chat screen (easy_chat_flow.rs): its lists are asked one after another until OK or CANCEL is answered YES.
                Host::Special { ref name, .. } if name == "ShowEasyChatScreen" => {
                    if !easy_chat_step(&mut field, &mut session, &keys, &mut sound, delta)? {
                        return Ok(());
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
                    // The quest log (6c): what the visit bought and sold is told as the door closes.
                    super::quest_tell::shop_closed(&mut session, &simulation, &shop.shop);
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
        if let Some(id) = field.leaving.take() {
            field.actors.command(&mut session.state, "removeobject", id, &[])?;
            simulation.dirty = true;
        }
        for _ in 0..if returning { 0 } else { 128 } {
            // A person whose hide flag the script just cleared is made again at its template.
            if field.actors.spawn_cleared(&session.state) {
                simulation.dirty = true;
            }
            if let Some(vm) = field.vm.as_mut() {
                vm.switch_flag = simulation.world.laid.as_ref().and_then(|laid| laid.switch_flag(&simulation.game.map));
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
                    // D-582: FireRed's Day Care script is over; what it did to the kept Pokemon starts the walk around it.
                    let hand_over = day_care_hand_over(&field, &session, &simulation, prefs.actor_scenes && prefs.field_scripts);
                    field.stop();
                    if let Some((script, walk)) = hand_over {
                        simulation.game.pending_script = Some((script, SPEAKER_FROM_SCRIPT.into()));
                        field.day_care_walk = Some(walk);
                    }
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
                        let steps = firered_native_prototype::actors::takes_a_step(&field.data.bytes, address);
                        if steps {
                            field.meet = met(field.meet, u16::from(id as u8));
                        }
                        field.actors.sets_off(u16::from(id as u8), steps);
                        field.moves(id);
                        field.came = walked(field.came, id);
                        field.walked.push(u16::from(id as u8));
                        if !field.actors.scripted() {
                            // With the story scripts off only service scripts run (a nurse, Mom:
                            // BL-2861 T6, D-41) and the original actors are not loaded: their turns
                            // and bows are left out. With the scripts on, movement is the story.
                            if prefs.field_scripts {
                                return Err("Turn on MAP SCENES in OPTION (ADVANCED)".into());
                            }
                        } else {
                            // On a laid zone a walk that leaves FireRed's cells goes to its end on the zone instead (world_layer.rs).
                            // RED, walked away by the script's next command, is in nobody's way (BUG-5e1a7b8a: BLUE comes out of the
                            // LEAGUE's door onto the cell RED is leaving, and was stopped short in the door).
                            let leaving = id != 0xff && player_walks_next(&field.data.handlers, &field.data.bytes, field.vm.as_ref().and_then(|vm| vm.pc));
                            let way = simulation.world.laid.as_ref().zip(field.actors.stands(id, &simulation.game)).and_then(|(laid, from)| {
                                let others = field.actors.others_standing(u16::from(id as u8));
                                let to = |him| laid.walk_to(&simulation.world, &simulation.game.map, u16::from(id as u8), address, from, simulation.game.elevation, him, &others);
                                // (his list's own steps, when only RED was in them)
                                to(simulation.game.position).filter(|_| !(leaving && to(firered_native_prototype::Cell(-99, -99)).is_none()))
                            });
                            #[cfg(test)]
                            println!("{}", scene_proof::walk_line(u16::from(id as u8), address, field.actors.stands(id, &simulation.game), way.as_deref()));
                            #[cfg(test)]
                            scene_proof::hide_due(u16::from(id as u8), firered_native_prototype::actors::ends_hidden(&field.data.bytes, address));
                            match way {
                                Some(way) => {
                                    use firered_native_prototype::actors::{keep_delays, list_faces, meet, turned, way_end};
                                    let mut way = keep_delays(way, &field.data.bytes, address);
                                    let comes = id != 0xff && simulation.world.laid.as_ref().is_some_and(|l| l.approaches(&simulation.game.map, u16::from(id as u8), address));
                                    let end = comes.then(|| field.actors.stands(id, &simulation.game)).flatten().map(|from| way_end(from, &way));
                                    let faces = list_faces(&field.data.bytes, address);
                                    if let Some((action, red)) = end.and_then(|end| meet(end, simulation.game.position, faces)) {
                                        way.push(turned(action));
                                        // (RED's own lists turn him to where FireRed has the walker: opposite the way that one looks there)
                                        field.meet = red.zip(faces).map(|(red, f)| (u16::from(id as u8), (red, firered_native_prototype::Cell(-f.0, -f.1), true)));
                                    }
                                    field.actors.apply_way(id, way, &simulation.game)
                                }
                                None => field.actors.apply(id, address, &simulation.game),
                            }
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
                        let answer = session.state.gender_answer();
                        session.state.events.var_set(0x800d, answer)?;
                    }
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
                        if command == "turnobject" {
                            field.moves(id);
                        }
                        // FireRed takes a person away only off its screen: one its script walked and who is still in view walks on first.
                        let gone = u16::from(id as u8);
                        if command == "removeobject" && field.walked.contains(&gone) && !field.door_open && !field.fade.is_held() {
                            let from = field.actors.object(gone).filter(|a| a.present && a.visible).map(|a| a.at);
                            let way = simulation.world.laid.as_ref().zip(from).and_then(|(laid, from)| {
                                laid.leaving(&simulation.world, &simulation.game.map, from, simulation.game.position, &field.actors.others_standing(gone))
                            });
                            if let Some(way) = way {
                                field.walked.retain(|&w| w != gone);
                                field.actors.apply_way(gone, way, &simulation.game);
                                field.leaving = Some(gone);
                                field.waiting = Some(Host::WaitMovement { id: gone, map });
                                return Ok(());
                            }
                        }
                        if id == 0xff && command == "turnobject" {
                            simulation.game.facing =
                                firered_native_prototype::actors::direction(values[0] as u8)?;
                        } else {
                            // The object commands, each as FireRed does it (Actors::command): a person's template
                            // and its place on screen are two things.
                            // A cell a script names is FireRed's: on a laid zone it is the zone's (world_layer.rs).
                            let mut values = values;
                            if let (true, Some(laid)) = (command.starts_with("setobjectxy"), &simulation.world.laid) {
                                let walker = field.actors.object(id as u8 as u16).is_none_or(|a| firered_native_prototype::actors::Data::is_walker(&a.object.graphics));
                                let to = laid.object_cell(simulation.world.map(&simulation.game.map), firered_native_prototype::Cell(values[0] as i16 as i32, values[1] as i16 as i32), walker);
                                (values[0], values[1]) = (to.0 as u16, to.1 as u16);
                            }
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
                    // the music and is waited for by `waitfanfare`; `waitse` waits for the effect to end (ScrCmd_waitse: IsSEPlaying).
                    Host::Sound(song, fanfare) => {
                        if fanfare {
                            sound.sounds.fanfare(song);
                        } else {
                            sound.sounds.effect_number(song);
                        }
                    }
                    Host::WaitSound(fanfare) => {
                        if (fanfare && sound.sounds.fanfare_waiting()) || (!fanfare && sound.sounds.effect_waiting()) {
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
                        // As Let's Go: no box while the machine works (FireRed leaves her last line in it).
                        simulation.game.dialogue = None;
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
                    // The slot machine's smiley (trainer_see.c FldEff_SmileyFaceIcon): over RED (the script's argument 0 is LOCALID_PLAYER).
                    Host::DoFieldEffect(FLDEFF_SMILEY_FACE_ICON) => field.actors.player_mark(firered_native_prototype::actors::EMOTE_SMILEY),
                    Host::WaitFieldEffect(FLDEFF_SMILEY_FACE_ICON) => {
                        if field.actors.player_emote > 0 {
                            field.waiting = Some(Host::WaitFieldEffect(FLDEFF_SMILEY_FACE_ICON));
                            return Ok(());
                        }
                    }
                    Host::DoFieldEffect(_) | Host::WaitFieldEffect(_) => {}
                    Host::Message(address) => {
                        let pages = field.text(address)?;
                        field.text_song = field.song_of_text(address);
                        // A system text ("It was placed in BOX ...") is the game's, not the person's whose script shows it: no name tag.
                        field.speaker = if field.data.is_system_text(address) { String::new() } else { line_speaker(pages.first().map_or("", String::as_str), simulation.world.map(&simulation.game.map), &field.names, &field.name) };
                        simulation.game.dialogue = Some((field.speaker.clone(), pages, 0));
                        field.message_ack = false;
                        field.messages += 1;
                    }
                    // ScrCmd_braillemessage (scrcmd.c 1558-1568): the dialogue frame with the text in the braille font (the cells as
                    // braille patterns); the script waits for its button by itself.
                    Host::BrailleMessage(address) => {
                        let raw = field.data.text(address)?;
                        let lines = firered_native_prototype::braille::encode(raw)?;
                        let page = firered_native_prototype::braille::page(&lines);
                        field.braille_reading = session.state.rules().braille_reading().then(|| (page.clone(), firered_native_prototype::braille::reading(raw)));
                        field.speaker = String::new();
                        simulation.game.dialogue = Some((String::new(), vec![page], 0));
                        field.message_ack = false;
                    }
                    // ScrCmd_getbraillestringwidth (scrcmd.c 1570-1578): 16 pixels a cell of the widest line, in VAR_0x8004.
                    Host::BrailleWidth(address) => {
                        let lines = firered_native_prototype::braille::encode(field.data.text(address)?)?;
                        session.state.events.var_set(0x8004, firered_native_prototype::braille::width(&lines))?;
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
                        field.door_open = open;
                        let cell = on_zone(&simulation.world, &simulation.game.map, x, y);
                        let here = simulation.world.map(&simulation.game.map);
                        if let Some(frames) = field.teleporter.door(open, cell, here) {
                            if open {
                                sound.sounds.effect("SE_SLIDING_DOOR");
                            }
                            field.remaining = f64::from(frames) / firered_native_prototype::TICK_HZ;
                            field.waiting = Some(Host::Delay(frames as u16));
                            return Ok(());
                        }
                        // Any other door of a made place: its leaf moves, with the door's sound, and the script waits its frames.
                        let sim = &mut *simulation;
                        if sim.world.laid.is_some() && sim.game.script_door(&sim.world, open, cell) {
                            if open {
                                sound.sounds.effect("SE_DOOR");
                            }
                            let frames = firered_native_prototype::door_anim::ANIMATION_FRAMES;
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
                        // On a laid zone the cell is the zone's; only whether it blocks tells there (it has no metatiles).
                        let cell = simulation.world.script_cell(&here, firered_native_prototype::Cell(i32::from(x), i32::from(y)));
                        if cell.is_none() && field.unnamed.insert(here.clone()) {
                            warn!("{here}: a script sets the cell ({x}, {y}), which its layer does not name: not set");
                        }
                        if let (Some(cell), Some(m)) = (cell, simulation.world.maps.iter_mut().find(|m| m.id == here)) {
                            m.set_metatile(cell, metatile, impassable);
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
                    // The clerk's shop (S-6, BL-2964 E3, E-3, E-4): FireRed's shop on the list the command names, whichever mart it is, and the
                    // script goes on when the shop closes.
                    Host::Pokemart(address) => {
                        let label = shop
                            .shops
                            .mart_at(&field.data, address)
                            .map(str::to_string)
                            .ok_or_else(|| format!("No mart's list at script address {address}"))?;
                        shop.open(&session, &label)?;
                        field.waiting = Some(Host::Pokemart(address));
                        return Ok(());
                    }
                    Host::WaitState => {
                        if hof_pc_waits(&mut field) || field.town_map != 0 || field.hall_of_fame != 0 || field.legend.busy() || field.fx.as_ref().is_some_and(|f| !firered_native_prototype::field_move::released(f.frames)) {
                            field.waiting = Some(Host::WaitState);
                            return Ok(());
                        }
                        if std::mem::take(&mut field.hof_reshow) {
                            return reshow_pc_menu(&mut field, &mut simulation, &mut session);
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
                        // The script compares with FireRed's cells.
                        let at = simulation.game.position;
                        let at = simulation.world.laid.as_ref().map_or(at, |laid| laid.firered_cell(&simulation.game.map, at));
                        session.state.events.var_set(x, at.0 as u16)?;
                        session.state.events.var_set(y, at.1 as u16)?;
                    }
                    // Waits the field makes itself after the two below; the script never asks for them.
                    Host::WaitMusicPause | Host::WaitScreenFade | Host::WaitWarpFx => {}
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
                        how,
                    } => {
                        use firered_native_prototype::{field::WarpHow, warp_fx::Effect};
                        let facing = simulation.game.facing;
                        if how == WarpHow::Teleport {
                            // Task_TeleportWarp: he spins up out of sight first; the warp follows (WaitWarpFx).
                            field.warp_fx = Some(Effect::out(facing));
                            field.warp_then = Some((number, x, y, Some(facing)));
                            field.waiting = Some(Host::WaitWarpFx);
                            return Ok(());
                        }
                        // ScrCmd_warp is DoWarp, which plays SE_EXIT as the screen fades; warpsilent is DoDiveWarp, which does not.
                        if how.plays_exit() {
                            sound.sounds.hook("exit");
                        }
                        warp_by_script(&mut field, &mut simulation, &mut session, number, x, y)?;
                        if how == WarpHow::SpinEnter {
                            // SavePlayerFacingDirectionForTeleport: he comes down facing as he did.
                            field.begin_warp_fx(Effect::into(facing));
                        }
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
                        let cell = on_zone(&simulation.world, &target_map, x, y);
                        simulation.game.dynamic_warp = Some((target_map, cell));
                    }
                    // setescapewarp: where the ESCAPE ROPE and DIG lead from here on (the map by FireRed's group and number, as `warp` has it).
                    Host::EscapeWarp { map: number, x, y } => {
                        let target_map = field.actor_data.map_id(number)?.to_string();
                        let cell = on_zone(&simulation.world, &target_map, x, y);
                        simulation.game.escape_warp = Some((target_map, cell));
                    }
                    Host::FixedWarp { hole, map } => {
                        if hole {
                            field.fixed_hole = Some(map);
                        } else {
                            field.fixed_dive = Some(map);
                        }
                    }
                    // warphole: the fall takes the player's own tile on the map it leads to (SetWarpDestination with x, y = the player's).
                    Host::HoleWarp { map } => {
                        let number = map.or(field.fixed_hole).ok_or("warphole to MAP_UNDEFINED with no setholewarp before it")?;
                        let at = simulation.world.falls_from(&simulation.game.map, simulation.game.position);
                        let facing = simulation.game.facing;
                        warp_by_script(&mut field, &mut simulation, &mut session, number, at.0 as u16, at.1 as u16)?;
                        // FieldCB_FallWarpExit: he falls out of the ceiling into the map below.
                        field.begin_warp_fx(firered_native_prototype::warp_fx::Effect::fall(facing));
                        return Ok(());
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
                        // ShowEasyChatScreen (easy_chat_2.c 256-283): FireRed opens a screen for the profile, the three battle phrases, the
                        // questionnaire and a mail (EASY_CHAT_TYPE_PROFILE 0, BATTLE_START/WON/LOST 1-3, MAIL 4, QUESTIONNAIRE 14) and the script
                        // waits for it; any other type returns with nothing opened (`default: return`). Built here: the profile and the
                        // questionnaire; a battle phrase or a mail stops the script by name (no script of FireRed's asks for one).
                        "ShowEasyChatScreen" => {
                            let kind = session.state.events.var_get(0x8004)?;
                            match kind {
                                firered_native_prototype::easy_chat_flow::TYPE_PROFILE | firered_native_prototype::easy_chat_flow::TYPE_QUESTIONNAIRE => {
                                    let flow = firered_native_prototype::easy_chat_flow::Flow::new(kind, &session.data, &session.state)
                                        .ok_or_else(|| format!("ShowEasyChatScreen: the Easy Chat screen of type {kind} did not open"))?;
                                    field.easy_chat = Some(flow);
                                    // The keys held as the screen opens are not new to it (the A that answered the script's last line).
                                    field.easy_chat_pad = firered_native_prototype::joypad::Joypad::holding(easy_chat_input(&keys, |k, c| k.pressed(c)));
                                    (field.easy_chat_time, field.easy_chat_taps) = (0., 0);
                                    field.waiting = Some(Host::Special { name, destination });
                                    return Ok(());
                                }
                                1..=4 => return Err(format!("ShowEasyChatScreen: Easy Chat type {kind} (a battle phrase or a mail, easy_chat_2.c 264-272 and 276-278) is not built")),
                                _ => {}
                            }
                        }
                        // BrailleCursorToggle (field_specials.c 2478-2492): VAR_0x8006 0 puts the cursor at x = VAR_0x8004 + 27, y = VAR_0x8005; 1 takes it away.
                        "BrailleCursorToggle" => {
                            let events = &session.state.events;
                            field.braille_cursor = if events.var_get(0x8006)? == 0 { Some((events.var_get(0x8004)? + 27, events.var_get(0x8005)?)) } else { None };
                        }
                        // ShowEasyChatMessage (easy_chat.c 276-317): the saved words of the type VAR_0x8004 as a message the script's
                        // `waitmessage` waits for: the profile (0, two columns, two rows) and the three battle phrases (1-3); any other type shows
                        // nothing (`default: return`). Built here: the profile (the one the game keeps, else FireRed's default); a battle phrase
                        // stops the script by name (the game keeps no battle phrases yet).
                        "ShowEasyChatMessage" => match session.state.events.var_get(0x8004)? {
                            firered_native_prototype::easy_chat_flow::TYPE_PROFILE => {
                                let table = firered_native_prototype::easy_chat::EasyChat::source();
                                let words = firered_native_prototype::easy_chat_flow::saved_profile(&session.state, &table);
                                simulation.game.dialogue = Some((String::new(), vec![table.phrase(&words, 2, 2)], 0));
                                field.message_ack = false;
                            }
                            kind @ 1..=3 => return Err(format!("ShowEasyChatMessage: the battle phrase of Easy Chat type {kind} (easy_chat.c 287-309) is not built")),
                            _ => {}
                        },
                        // The player's PC: the bedroom's and the Center's open the item storage and the script waits for it.
                        "BedroomPC" | "PlayerPC" => {
                            field.item_pc = Some(firered_native_prototype::item_pc::Flow::new(name == "BedroomPC"));
                            field.waiting = Some(Host::Special { name, destination });
                            item_pc_show(&mut field, &mut simulation, &session);
                            return Ok(());
                        }
                        // The PC's HALL OF FAME row (hof_pc.c, hall_of_fame.c Task_HofPC_CopySaveData): the teams recorded, newest first
                        // (hall_of_fame_screen.rs); with no record the screen's own line (gText_HOFCorrupted) is read and A leaves. Either way the
                        // PC's list is asked again when it is done (`hof_reshow`, ReshowPCMenuAfterHallOfFamePC), not answered for the player.
                        "HallOfFamePCBeginFade" => {
                            // hof_pc.c HallOfFamePCBeginFade: the screen fades to black, then the HALL OF FAME's PC screen opens
                            // (hall_of_fame_screen.rs: the records, or with none FireRed's corrupted-data line until A); the script's
                            // waitstate holds through all of it (`hof_pc_waits`).
                            field.hof_reshow = true;
                            field.hof_pc = true;
                            field.hof_fade = true;
                            field.fade.start(super::script_music::FADE_TO_BLACK, 0);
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
                            // S9: the harbour's own ship is taken away from the scenery at once (scenes are only rebuilt on `dirty`), so the
                            // sailing one is never drawn beside it.
                            simulation.dirty = true;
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
                        // Every place FireRed's ferry sails to has its arrival here (seagallop::arrival_script), so none is turned back.
                        "DoSeagallopFerryScene" => {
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
                        // holds until the player closes it. The cable club's records (VAR_0x8004 0) are the board of a game that never linked (link_answers::battle_records).
                        "ShowBattleRecords" => {
                            if session.state.events.var_get(0x8004)? == 0 {
                                // PrintBattleRecords (battle_records.c 541): the board of a game with no link battles (link play is not in the game).
                                let text = firered_native_prototype::link_answers::battle_records(session.state.player_name());
                                simulation.game.dialogue = Some(("BATTLE RECORDS".into(), vec![text], 0));
                                field.waiting = Some(Host::WaitButton);
                                return Ok(());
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
                                // A picture with no number in people-models.json fails and says which (tower_sets::FALLBACK_OBJ_GFX is FireRed's own choice of
                                // picture for a class with none, made before this; a picture the table cannot number is our data gap, never a stand-in).
                                let number = table.number(picture).ok_or_else(|| format!("The Tower's picture {picture} has no number in people-models.json (its row has no \"id\")"))?;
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
                        // ChooseMonForWirelessMinigame (party_menu.c 6240, behind the Wireless Adapter) answers the same way: the slot, or a cancel (7,
                        // which the script reads as "not chosen": PARTY_SIZE or more) in VAR_0x8004.
                        "ChoosePartyMon" | "ChooseSendDaycareMon" | "ChooseMonForWirelessMinigame" => {
                            // D-566: a trade's chooser also offers the boxes where the rules have them (X / Y on the chooser).
                            let trade = std::mem::take(&mut field.trade_pending);
                            field.trade_from = None;
                            if session.state.party.is_empty() {
                                session.state.events.var_set(0x8004, super::team_screen::CHOOSE_CANCEL)?;
                            } else {
                                team.open_for_choice();
                                field.fade_in_after_choice = field.fade.is_held();
                                team.trade_boxes = trade && session.state.rules().boxes_from_menu;
                                return Ok(());
                            }
                        }
                        // ChooseMonForMoveRelearner (party_menu.c, move_relearner.c): the party chooser of the Move Maniac on Two Island; VAR_0x8004 is
                        // the slot (SLOT_CANCEL on B) and VAR_0x8005 how many level-up moves it can remember (team_screen: Relearn::Choose).
                        "ChooseMonForMoveRelearner" => {
                            if session.state.party.is_empty() {
                                session.state.events.var_set(0x8004, super::team_screen::CHOOSE_CANCEL)?;
                            } else {
                                team.open_for_relearn_choice();
                                field.fade_in_after_choice = field.fade.is_held();
                                return Ok(());
                            }
                        }
                        // TeachMoveRelearnerMove (move_relearner.c): the Pokemon VAR_0x8004's moves it can remember are listed; VAR_0x8004 is 1 once one
                        // is learned, 0 when the list is left. The script goes on when the screen closes.
                        "TeachMoveRelearnerMove" => {
                            let slot = usize::from(session.state.events.var_get(0x8004)?);
                            if session.state.party.get(slot).is_none() {
                                return Err(format!("The Move Reminder has no Pokemon in slot {slot}"));
                            }
                            session.state.events.var_set(0x8004, 0)?;
                            team.open_for_relearn(slot);
                            return Ok(());
                        }
                        // TakePokemonFromRoute5Daycare (daycare.c 1588, day_care::take): the Pokemon left at Route 5 comes back, grown by the steps
                        // walked since and taught what it passed; its kind is the answer and its nickname goes in the first string.
                        "TakePokemonFromRoute5Daycare" => {
                            let runnable = super::battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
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
                            let runnable = super::battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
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
                            evolution.run = Some(super::evolution_screen::Run {
                                slot,
                                name,
                                into: mon.species,
                                phase: super::evolution_screen::Phase::Hold(0.),
                                trade: Some(super::evolution_screen::Trade { ot_name: row.ot_name.clone(), new_name: row.nickname.clone(), balls: [sent.poke_ball, ball_poke], into_form: mon.form, boxed: field.trade_from.map(|(b, i)| (b, i, sent.clone())), mode: super::trade_scene::mode(), mail: firered_native_prototype::mail::in_game_trade_mail(&session.data, row) }),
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
                            super::hatch_screen::start(&mut evolution, &mut session, slot)?;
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
                            match super::scripted_battle::start(&mut battle, &session, field.lesson_row.unwrap_or(&super::scripted_battle::OLD_MAN)) {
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
                            battle.battle.legendary_song = super::music::legendary_song_of(&|n: &str| session.data.ids.get(n).copied(), species);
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
                            field.town_map_item = false;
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
                        // notes.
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
                        | "QuestLog_StartRecordingInputsAfterDeferredEvent" => {}
                        // The naming screen of a boxed Pokemon (field_specials.c ChangeBoxPokemonNickname): the box and place the last
                        // Pokemon sent to the PC took (VAR_0x8010 and VAR_0x8011, core.rs give_mon) take the party's place for the
                        // screen, and the name given is kept on the boxed one when it closes (team_screen::end_box_naming).
                        "ChangeBoxPokemonNickname" => {
                            let (b, p) = (usize::from(session.state.events.var_get(0x8010)?), usize::from(session.state.events.var_get(0x8011)?));
                            let Session { data, state, box_naming, party_lent, .. } = &mut *session;
                            if super::team_screen::begin_box_naming(data, state, box_naming, b, p) {
                                *party_lent = true;
                                team.open_for_nickname(0);
                                return Ok(());
                            }
                        }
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
                        // The Cable Club's questions to the game, answered as FireRed answers them with nothing to link to: no bad egg is in the team
                        // (IsBadEggInParty, a party with no egg that cannot hatch: this game makes none), no Enigma Berry is held (the bag has none),
                        // and no Wireless Adapter is plugged in (IsWirelessAdapterConnected), so the Union Room attendant says FireRed's
                        // "adapter not connected" line and the Direct Corner attendant offers the cable rooms (cable_club.inc). CloseLink ends a
                        // link that was never opened.
                        "IsBadEggInParty" | "DoesPartyHaveEnigmaBerry" | "IsWirelessAdapterConnected" => {
                            session.state.events.var_set(destination.unwrap_or(0x800d), 0)?;
                        }
                        "CloseLink" => {}
                        // The search for a link partner (cable_club.c, union_room.c: TryBattleLinkup, TryTradeLinkup, and the wireless TryBecomeLinkLeader
                        // and TryJoinLinkGroup): with no cable and no adapter no partner ever answers, so the search ends as the player's B ends it,
                        // LINKUP_FAILED, and each attendant's own script says its own "Please do visit again." (or asks again, for the wireless ones).
                        "TryBattleLinkup" | "TryTradeLinkup" | "TryBecomeLinkLeader" | "TryJoinLinkGroup" => {
                            session.state.events.var_set(destination.unwrap_or(0x800d), firered_native_prototype::link_answers::LINKUP_FAILED)?;
                        }
                        // What follows a link that was made (SetCableClubWarp, DoCableClubWarp, the Union Room's own task and the trade's reset), and
                        // the copies of the team and the bag a link keeps (SavePlayerParty, LoadPlayerParty, LoadPlayerBag copy between FireRed's live party and bag
                        // and the save block's: this game keeps one of each, saved as a whole): no link is made, so nothing is left to do. The wireless
                        // monitor's screen (ShowWirelessCommunicationScreen, cable_club.inc 1076-1089) comes only after IsWirelessAdapterConnected
                        // says TRUE, which it never does here.
                        "SetCableClubWarp" | "DoCableClubWarp" | "RunUnionRoom" | "Script_ResetUnionRoomTrade" | "SavePlayerParty" | "LoadPlayerParty" | "LoadPlayerBag"
                        | "ShowWirelessCommunicationScreen" => {}
                        // The minigames of the Joyful Game Corner ask only about the team and the bag (behind the Wireless Adapter, which is never there).
                        "IsPokemonJumpSpeciesInParty" => {
                            let yes = firered_native_prototype::link_answers::pokemon_jump_species_in_party(&session.data, &session.state.party);
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(yes))?;
                        }
                        "IsDodrioInParty" => {
                            let yes = firered_native_prototype::link_answers::dodrio_in_party(&session.data, &session.state.party);
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(yes))?;
                        }
                        "HasAtLeastOneBerry" => {
                            let yes = firered_native_prototype::link_answers::has_at_least_one_berry(&session.data, &session.state.bag);
                            session.state.events.var_set(destination.unwrap_or(0x800d), u16::from(yes))?;
                        }
                        // The record boards (one window, A or B closes it) of a game never played: every record 0.
                        "ShowPokemonJumpRecords" | "ShowDodrioBerryPickingRecords" | "ShowBerryCrushRankings" => {
                            let text = match name.as_str() {
                                "ShowPokemonJumpRecords" => firered_native_prototype::link_answers::pokemon_jump_records(),
                                "ShowDodrioBerryPickingRecords" => firered_native_prototype::link_answers::dodrio_records(),
                                _ => firered_native_prototype::link_answers::berry_crush_rankings(),
                            };
                            simulation.game.dialogue = Some((field.name.clone(), vec![text], 0));
                            field.message_ack = false;
                            field.waiting = Some(Host::WaitButton);
                            return Ok(());
                        }
                        // The Seven Island house's e-Reader trainer, with none stored (battle_tower.c): ValidateEReaderTrainer finds the saved trainer
                        // empty (checksum 0) and answers 1, so the old woman says her own line and no trainer visits. The rest are reached only
                        // for a stored trainer: with an empty one the name and the greeting are empty, the party chooser is declined (0: her
                        // "Oh, you won't battle?"), and the battle and the party cut to three never start.
                        "ValidateEReaderTrainer" => {
                            session.state.events.var_set(destination.unwrap_or(0x800d), 1)?;
                        }
                        "ChooseHalfPartyForBattle" => {
                            session.state.events.var_set(destination.unwrap_or(0x800d), 0)?;
                        }
                        "BufferEReaderTrainerName" => {
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = String::new();
                            }
                        }
                        "BufferEReaderTrainerGreeting" | "SetEReaderTrainerGfxId" | "StartSpecialBattle" | "ReducePlayerPartyToThree" => {}
                        // The save prompt before a link (start_menu.c Field_AskSaveTheGame, task50_save_game): FireRed's own SAVE dialog opens over the
                        // field, the script waits (`waitstate`), and VAR_RESULT says TRUE when a game was saved, FALSE when the player said no.
                        "Field_AskSaveTheGame" => {
                            // A screen with no start menu (a test rig, a headless run) has no dialog to save in: the answer is NO.
                            if let Some(menu) = start_menu.as_mut() {
                                menu.open_save_for_script(&mut session);
                                return Ok(());
                            }
                            session.state.events.var_set(destination.unwrap_or(0x800d), 0)?;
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
                        // ShowDiploma (field_specials.c 90, diploma.c): the certificate's picture with its words over it (diploma_screen.rs), or the words in the box when the
                        // player's file has no picture. Reached only with the Kanto POKEDEX complete (the Condominiums' designer).
                        "ShowDiploma" => {
                            // diploma.c tests HasAllMons for the dex it names, never the National Dex flag.
                            let all = firered_native_prototype::field::has_all_mons(|n| session.state.pokedex.caught_national(n));
                            if super::diploma_screen::has_pictures() {
                                // diploma.c: the certificate's picture, its fanfare (FANFARE_OBTAIN_BADGE), the words over it; A closes it.
                                field.diploma = Some(all);
                                sound.sounds.fanfare(firered_native_prototype::sound::obtain_badge_song());
                            } else {
                                // The player's file has no picture of it (made before the pictures were): the words in the box.
                                let pages = firered_native_prototype::diploma::pages(session.state.player_name(), all);
                                simulation.game.dialogue = Some((field.name.clone(), pages, 0));
                            }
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
                        // EnterHallOfFame (hall_of_fame.c): the game is cleared (FLAG_SYS_GAME_CLEAR), the team's six are shown in the HALL OF FAME, one
                        // page each, and then SetWarpsToRollCredits: the Plateau's scene is 1 and the player is warped to its door (the own script
                        // OwnScene_HallOfFame_Warp), where the credits' scene runs. The record in the PC is the HALL OF FAME row (HallOfFamePCBeginFade).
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
                            let Field { name, name_auto, .. } = &mut *field;
                            simulation.game.dialogue = Some(credits_lines(name, name_auto, &player));
                            field.message_ack = false;
                            field.card_armed = true;
                            field.waiting = Some(Host::WaitButton);
                            if let Field { vm: Some(vm), data, .. } = &mut *field {
                                vm.call_label(data, "OwnScene_Credits_End")?;
                            }
                            return Ok(());
                        }
                        // OverworldWhiteOutGetMoneyLoss (overworld.c 271): STR_VAR_1 is the money the whiteout takes, for Text_WhitedOutLostMoney.
                        "OverworldWhiteOutGetMoneyLoss" => {
                            let loss = firered_native_prototype::specials_rest::whiteout_money_text(&session.state);
                            if let Some(vm) = field.vm.as_mut() {
                                vm.strings[0] = loss;
                            }
                        }
                        // GetMartClerkObjectId (field_specials.c 1794): the local id of the clerk of this Mart.
                        "GetMartClerkObjectId" => {
                            let source = simulation.world.map(&simulation.game.map).source.clone();
                            session.state.events.var_set(destination.unwrap_or(0x800d), firered_native_prototype::specials_rest::mart_clerk_object(&source))?;
                        }
                        // StickerManGetBragFlags (field_specials.c 1733): VAR_0x8004 to 0x8006 the three counts, and the result's three bits.
                        "StickerManGetBragFlags" => {
                            let (result, [clears, eggs, wins]) = firered_native_prototype::specials_rest::sticker_man_brags(&session.state);
                            for (var, value) in [(0x8004, clears), (0x8005, eggs), (0x8006, wins)] {
                                session.state.events.var_set(var, value)?;
                            }
                            session.state.events.var_set(destination.unwrap_or(0x800d), result)?;
                        }
                        // UpdateLoreleiDollCollection (field_specials.c 2512): her dolls appear as the HALL OF FAME is entered again and again.
                        "UpdateLoreleiDollCollection" => {
                            for flag in firered_native_prototype::specials_rest::lorelei_dolls_shown(session.state.hall_of_fame_entries()) {
                                session.state.events.flag_clear(flag);
                            }
                        }
                        // SetIcefallCaveCrackedIceMetatiles (field_tasks.c 152): the ice walked on before is cracked when the cave loads.
                        "SetIcefallCaveCrackedIceMetatiles" => {
                            let here = simulation.game.map.clone();
                            let cells = firered_native_prototype::specials_rest::cracked_ice_in(&simulation.world, &here, &session.state);
                            if let Some(m) = simulation.world.maps.iter_mut().find(|m| m.id == here) {
                                for cell in cells {
                                    m.set_metatile(cell, firered_native_prototype::specials_rest::CRACKED_ICE, false);
                                }
                                simulation.dirty = true;
                            }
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
    if field.vm.is_none() && field.waiting.is_none() && field.after_whiteout.is_none() {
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
            // On the ground the map draws there and over a jump's arc, as when he walks himself (super::drawn_y).
            let (x, z) = (position[0] + field.slide[0], position[1] + field.slide[1]);
            simulation.displayed = Vec3::new(x, super::drawn_y(scenery.as_deref(), prefs.letsgo_scenery, simulation.world.map(&simulation.game.map), x, z, field.actors.player_rise(), None), z);
        } else if simulation.game.script_locked && !(simulation.free_active && field.stands_where_he_stood(&simulation.game)) {
            let (x, z) = (simulation.game.position.0 as f32 + field.slide[0], simulation.game.position.1 as f32 + field.slide[1]);
            simulation.displayed = Vec3::new(x, super::drawn_y(scenery.as_deref(), prefs.letsgo_scenery, simulation.world.map(&simulation.game.map), x, z, 0., None), z);
        }
        if !field.active() {
            free_after_script(&field, &mut simulation);
        }
    }
}

/// E-1d (D-370), packaged --check: the game plays a battle on the engine. The Oak-lab rival battle (trainer 326) starts
/// as the field starts it, as FireRed's first battle, and one turn of SCRATCH plays on the engine with OAK's own line.
/// Without the engine's data (battle_all.json) it fails, so an install that cannot battle fails Setup's update test.
pub(super) fn check_first_battle(world: &firered_native_prototype::World) -> Result<(), String> {
    use firered_native_prototype::core::{OtId, Pokemon};
    if firered_native_prototype::engine::active().is_none() {
        return Err("the battle engine's data (battle_all.json) is not loaded".into());
    }
    let mut game = firered_native_prototype::Game::new(world, "route1");
    let mut session = Session::open(Default::default(), false, &mut game, world);
    let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, session.state.trainer_id)?;
    session.state.party.push(mon);
    let mut field = Field::new(0);
    let mut screen = super::battle_screen::Screen::new(false);
    start_trainer_battle(&mut field, &mut screen, &mut session, 326)?;
    let b = &mut screen.battle;
    if !(b.first_battle && b.flags == 0 && firered_native_prototype::engine::abilities_whole(b)) {
        return Err(format!("the Oak-lab battle is not FireRed's first battle on the engine (flags {})", b.flags));
    }
    let slot = b.mons[0].moves.iter().position(|m| m == "MOVE_SCRATCH").ok_or("CHARMANDER does not know SCRATCH")?;
    b.play(&screen.data, slot)?;
    if !screen.battle.log.iter().any(|l| Some(l) == firered_native_prototype::engine::string_pages("gText_InflictingDamageIsKey", "").first()) {
        return Err(format!("no OAK lesson after the first hit: {:?}", screen.battle.log));
    }
    Ok(())
}

/// BL-2926, packaged --check: white out on Route 1 in free movement (the default), then the
/// player must be able to walk. Before the fix the whiteout set the tile but left free movement on
/// Route 1's coordinates, which inside the small Pokemon Center are wall: every step was blocked.
pub(super) fn check_whiteout(world: &firered_native_prototype::World) -> Result<(), String> {
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};
    // Free movement (the default) and grid movement, each for a Pokemon Center, home, a place this
    // game does not have yet (Cinnabar: the named error, no move) and an unknown index (the same).
    for (respawn, free_active) in [2u16, 1, 9, 99].into_iter().flat_map(|r| [(r, true), (r, false)]) {
        let mut game = Game::new(world, "route1");
        game.map = "route1".into();
        game.position = Cell(12, 30);
        let mut session = Session::open(Default::default(), false, &mut game, world);
        let mut mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, session.state.trainer_id)?;
        mon.hp = 0;
        session.state.party.push(mon);
        session.state.respawn = respawn;
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        let (pages, problem) = {
            let Session { data, state, .. } = &mut session;
            white_out(&mut simulation, state, data, &mut field, Lost::Wild)
        };
        let (map, cell) = match world.respawn(respawn) {
            Ok(place) => place,
            Err(e) => {
                // A place the game does not have: the named error, and the player stays on Route 1, unhealed.
                let g = &simulation.game;
                if problem.as_deref() != Some(e.as_str()) || pages != vec![e.clone()] || g.map != "route1" || g.position != Cell(12, 30) {
                    return Err(format!("whiteout {respawn}: expected the error {e:?} and no move, got {problem:?} at {} {:?}", g.map, g.position));
                }
                if session.state.party.iter().all(|m| m.hp != 0) {
                    return Err(format!("whiteout {respawn}: the team was healed although the whiteout stopped"));
                }
                continue;
            }
        };
        let g = &simulation.game;
        if g.facing != Cell(0, -1) {
            return Err(format!("whiteout {respawn}: FireRed turns him north, not {:?}", g.facing));
        }
        // FireRed's pages of a wild loss that took money (the sum, the dots, whited out), then where he ran to.
        if g.map != map || g.position != cell || pages.len() != 4 || problem.is_some() {
            return Err(format!("whiteout {respawn}: at {} {:?}, {} lines, {problem:?}", g.map, g.position, pages.len()));
        }
        if session.state.party.iter().any(|m| m.hp == 0) {
            return Err(format!("whiteout {respawn}: the team was not healed"));
        }
        let p = simulation.free.position;
        if (p[0] - cell.0 as f32).abs() > 0.5 || (p[1] - cell.1 as f32).abs() > 0.5 {
            return Err(format!("whiteout {respawn}: free movement at {p:?}, tile {cell:?}"));
        }
        if !free_active {
            continue; // grid movement steps from game.position, checked above
        }
        // Walk: at least one direction must move the player (the counter blocks the nurse's side).
        let moved = [[0., 1.], [1., 0.], [-1., 0.], [0., -1.]].into_iter().any(|v| {
            let (mut free, mut game) = (simulation.free.clone(), simulation.game.clone());
            for _ in 0..30 {
                free.tick(&mut game, world, v, false, false);
            }
            (free.position[0] - p[0]).hypot(free.position[1] - p[1]) > 0.5
        });
        if !moved {
            return Err(format!("whiteout {respawn}: the player cannot take a step at {map} {cell:?}"));
        }
    }
    Ok(())
}

/// Headless host integration exercised by packaged --check; never opens user saves.
pub(super) fn check_walking(world: &firered_native_prototype::World) -> Result<(), String> {
    use firered_native_prototype::{
        core::{OtId, Pokemon},
        Cell, Game, Input,
    };
    let map = world.map("route1");
    let index = map
        .encounter_types
        .iter()
        .enumerate()
        .find(|(i, kind)| **kind == 1 && i % map.width() > 0)
        .map(|(i, _)| i)
        .ok_or("Route 1 has no land encounter cell")?;
    let target = Cell((index % map.width()) as i32, (index / map.width()) as i32);
    let before = Cell(target.0 - 1, target.1);
    let mut game = Game::new(world, "route1");
    game.map = "route1".into();
    game.position = before;
    let mut session = Session::open(Default::default(), false, &mut game, world);
    let mon = Pokemon::create(
        &session.data,
        &mut session.state.rng,
        4,
        5,
        31,
        Some(0),
        OtId::Player,
        session.state.trainer_id,
    )?;
    session.state.party.push(mon);
    session.state.events.var_set(0x4020, 1)?;
    let mut prefs = Preferences::load(Default::default());
    prefs.field_scripts = true;
    prefs.battle_slice = true;
    prefs.actor_scenes = false;
    prefs.music = false;
    let mut app = App::new();
    app.insert_resource(Simulation {
        went_through: false,
        free: firered_native_prototype::free::Controller::new(&game),
        free_vector: [0.; 2],
        free_active: false,
        free_prev: None,
        world: world.clone(),
        game,
        displayed: Vec3::ZERO,
        blend: true,
        ticks: 0,
        accumulator: 0.,
        controls: Input::default(),
        moving: false,
        dirty: false,
    })
    .insert_resource(session)
    .insert_resource(prefs)
    .insert_resource(Field::new(0))
    .insert_resource(Replay::new(false, Default::default(), false))
    .insert_resource(super::battle_screen::Screen::new(false))
    .insert_resource(super::roaming::Roamers::new(1))
    // The sound player the update asks for (a test run's: it plays nothing and opens nothing).
    .insert_resource(super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
    .init_resource::<super::team_screen::Team>()
    .init_resource::<super::evolution_screen::Evolution>()
    .init_resource::<super::script_music::ScriptMusic>()
    .insert_resource(super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
    .init_resource::<super::boxes_screen::BoxesScreen>()
    .init_resource::<super::screens_up::ScreensUp>()
    .init_resource::<super::field_hud::BoxPrinter>()
    .insert_resource(ButtonInput::<KeyCode>::default())
    .insert_resource(Time::<()>::default())
    .add_systems(Update, update);
    app.update();
    assert_eq!(
        app.world()
            .resource::<Session>()
            .state
            .events
            .var_get(0x4020)?,
        1
    );
    app.world_mut().resource_mut::<Simulation>().game.position = target;
    app.update();
    assert_eq!(
        app.world()
            .resource::<Session>()
            .state
            .events
            .var_get(0x4020)?,
        0
    );
    assert_eq!(
        app.world()
            .resource::<Simulation>()
            .game
            .pending_script
            .as_ref()
            .map(|s| s.0.as_str()),
        Some("EventScript_RepelWoreOff")
    );
    assert!(
        !app.world()
            .resource::<super::battle_screen::Screen>()
            .active
    );
    app.update();
    assert!(app.world().resource::<Simulation>().game.dialogue.is_some());

    // BL-3217 (read): a finished ledge jump is ONE step for every step counter (the same detection): two cells straight
    // over a ledge tile raise the step counter by one.
    {
        let width = map.width() as i32;
        let height = (map.encounter_types.len() as i32) / width;
        let over = (1..height - 1)
            .flat_map(|y| (0..width).map(move |x| Cell(x, y)))
            .find(|c| map.behavior(*c) == 0x3b)
            .ok_or("Route 1 has no south ledge")?;
        let (from, to) = (Cell(over.0, over.1 - 1), Cell(over.0, over.1 + 1));
        let steps = |app: &App| app.world().resource::<Session>().state.events.var_get(0x4025);
        let mut field = Field::new(0);
        field.last_step_cell = Some(("route1".into(), from));
        app.insert_resource(field);
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
            simulation.game.position = to;
        }
        let before_steps = steps(&app)?;
        app.update();
        assert_eq!(steps(&app)?, before_steps + 1, "a ledge jump is one step");
        app.world_mut().resource_mut::<super::battle_screen::Screen>().active = false;
    }
    // BUG-e4ce410a (BL-3217): a wild battle that starts on the step of a poison pulse is begun at once, and the pulse asked for
    // on that step is kept for the mosaic to play: FireRed's Task_BattleStart waits for it before the transition (battle_setup.c 192).
    {
        let mut field = Field::new(0);
        field.last_step_cell = Some(("route1".into(), before));
        field.encounters.previous_behavior = map.behavior(target);
        field.encounters.steps_since_encounter = 8;
        for slot in &mut field.encounter_data.encounters.get_mut("route1").unwrap().land.as_mut().unwrap().slots {
            slot.species = "Charmander".into();
        }
        field.poison_fx = true;
        app.insert_resource(field);
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.map = "route1".into();
            simulation.game.position = target;
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
        }
        app.world_mut().resource_mut::<super::battle_screen::Screen>().active = false;
        app.update();
        assert!(app.world().resource::<super::battle_screen::Screen>().active, "the battle is begun on the step");
        app.update();
        assert!(app.world().resource::<Field>().poison_fx, "the pulse asked for on the battle's step is not dropped: it plays, and the battle's opening waits for it");
        app.world_mut().resource_mut::<Field>().poison_fx = false;
        app.world_mut().resource_mut::<super::battle_screen::Screen>().active = false;
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.script_locked = false;
        simulation.game.dialogue = None;
    }
    // Force a successful rate roll to test the real battle bridge, not the UI replay bypass.
    for supported in [true, false] {
        let mut field = Field::new(0);
        field.last_step_cell = Some(("route1".into(), before));
        field.encounters.previous_behavior = map.behavior(target);
        field.encounters.steps_since_encounter = 8;
        for slot in &mut field
            .encounter_data
            .encounters
            .get_mut("route1")
            .unwrap()
            .land
            .as_mut()
            .unwrap()
            .slots
        {
            slot.species = if supported { "Charmander" } else { "MISSING" }.into();
        }
        app.insert_resource(field);
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.dialogue = None;
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
        }
        app.world_mut()
            .resource_mut::<super::battle_screen::Screen>()
            .active = false;
        app.update();
        assert_eq!(
            app.world()
                .resource::<super::battle_screen::Screen>()
                .active,
            supported
        );
        if supported {
            assert!(app.world().resource::<Simulation>().game.script_locked);
            assert!(app.world().resource::<Field>().wild_mon.is_some());
            let context = app
                .world()
                .resource::<super::battle_screen::Screen>()
                .battle
                .catch_context;
            assert!(!context.target_is_water_or_bug);
            assert!(!context.underwater);
            assert!(!context.target_previously_caught);
            let (world_rng_state, world_rng_calls) = {
                let session = app.world().resource::<Session>();
                assert!(session.state.pokedex.seen(4));
                assert!(!session.state.pokedex.caught(4));
                (session.state.rng.state, session.state.rng.calls)
            };
            // The battle continues the world's stream (seeded with its state), then its start draws as FireRed's
            // TryDoEventsBeforeFirstTurn does on the engine (E-1d): gRandomTurnNumber, and the speed tie's draw first
            // when there is one; nothing else.
            let start = app.world().resource::<super::battle_screen::Screen>().battle.rng;
            let draws = start.calls; // seeded with the world's state, its own count from 0
            let mut replay = firered_native_prototype::battle::Rng { state: world_rng_state, calls: 0 };
            for _ in 0..draws.min(8) {
                replay.next();
            }
            if !(1..=2).contains(&draws) || replay.state != start.state {
                return Err(format!(
                    "the wild battle's random stream does not continue the world's: {draws} draws at its start, state {} not {}",
                    start.state, replay.state
                ));
            }
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                let template = session.state.party[0].clone();
                while session.state.party.len() < 6 {
                    session.state.party.push(template.clone());
                }
            }
            let (resolved_rng_state, resolved_rng_calls) = {
                let mut battle = app
                    .world_mut()
                    .resource_mut::<super::battle_screen::Screen>();
                if !battle.battle.catch(1)? {
                    return Err("Master Ball capture check failed".into());
                }
                battle.active = false;
                (battle.battle.rng.state, battle.battle.rng.calls)
            };
            // The world's stream goes on from where the battle left it, then the draws the return to the world makes
            // (ReturnFromBattleToOverworld, battle_main.c 3915-3921: Modern's POKeRUS, one roll of infection and one of
            // spread, more when it infects), on the party as it stands.
            let mut after = firered_native_prototype::core::Rng { state: resolved_rng_state, calls: 0 };
            {
                let session = app.world().resource::<Session>();
                if session.state.rules().modern_extras() {
                    let mut party = session.state.party.clone();
                    firered_native_prototype::pokerus::after_battle(&mut party, &mut after);
                }
            }
            app.update();
            let session = app.world().resource::<Session>();
            assert_eq!(
                (session.state.rng.state, session.state.rng.calls),
                (after.state, world_rng_calls + u64::from(resolved_rng_calls) + after.calls),
                "the world's random stream continues the battle's after a capture, then the return's POKeRUS draws"
            );
            assert!(session.state.pokedex.caught(4));
            assert!(session.state.storage.boxes[0][0].is_some());
            assert_eq!(
                session.state.storage.boxes[0][0]
                    .as_ref()
                    .map(|mon| mon.poke_ball),
                Some(1)
            );
            assert!(!app.world().resource::<Simulation>().game.script_locked);
        } else {
            assert!(app.world().resource::<Session>().error.contains("MISSING"));
            assert!(app.world().resource::<Field>().wild_mon.is_none());
        }
    }

    // Resolve another walking battle as a loss to cover the source whiteout bridge.
    let mut field = Field::new(0);
    field.last_step_cell = Some(("route1".into(), before));
    field.encounters.previous_behavior = map.behavior(target);
    field.encounters.steps_since_encounter = 8;
    for slot in &mut field
        .encounter_data
        .encounters
        .get_mut("route1")
        .unwrap()
        .land
        .as_mut()
        .unwrap()
        .slots
    {
        slot.species = "Charmander".into();
    }
    app.insert_resource(field);
    {
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.dialogue = None;
        simulation.game.script_locked = false;
        simulation.game.pending_script = None;
        simulation.game.map = "route1".into();
        simulation.game.position = target;
    }
    let expected_loss = {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.error.clear();
        session.state.respawn = 2;
        session.state.money = 3000;
        session.state.whiteout_money_loss()
    };
    app.world_mut()
        .resource_mut::<super::battle_screen::Screen>()
        .active = false;
    app.update();
    assert!(
        app.world()
            .resource::<super::battle_screen::Screen>()
            .active
    );
    assert!(
        app.world()
            .resource::<super::battle_screen::Screen>()
            .battle
            .catch_context
            .target_previously_caught
    );
    {
        let mut battle = app
            .world_mut()
            .resource_mut::<super::battle_screen::Screen>();
        battle.battle.winner = Some(1);
        battle.active = false;
    }
    app.update();
    let session = app.world().resource::<Session>();
    assert_eq!(session.state.money, 3000 - expected_loss);
    assert!(session.state.party.iter().all(|mon| mon.hp == mon.stats[0]));
    let simulation = app.world().resource::<Simulation>();
    assert_eq!(simulation.game.map, "viridian_center");
    assert_eq!(simulation.game.position, Cell(7, 4));
    assert!(!simulation.game.script_locked);

    // Sammy's one-Pokémon source party is safe for the current trainer slice.
    // Starting the battle registers Weedle as seen, and winning pays the exact
    // Bug Catcher reward with the participating Amulet Coin multiplier.
    let weedle = {
        let mut session = app.world_mut().resource_mut::<Session>();
        let amulet_coin = session.data.id("ITEM_AMULET_COIN")?;
        let weedle = session.data.id("SPECIES_WEEDLE")?;
        session.state.money = 1000;
        session.state.party[0].held_item = amulet_coin;
        weedle
    };
    let mut trainer_field = Field::new(0);
    trainer_field.vm = Some(Vm::start(&trainer_field.data, "EventScript_Return")?);
    trainer_field.waiting = Some(Host::TrainerBattle {
        mode: 0,
        trainer: 104,
        flags: 0,
    });
    app.insert_resource(trainer_field);
    app.world_mut()
        .resource_mut::<Simulation>()
        .game
        .script_locked = true;
    let started: Result<(), String> =
        app.world_mut()
            .resource_scope(|world, mut field: Mut<Field>| {
                world.resource_scope(|world, mut battle: Mut<super::battle_screen::Screen>| {
                    let mut session = world.resource_mut::<Session>();
                    start_trainer_battle(&mut field, &mut battle, &mut session, 104)
                })
            });
    started?;
    {
        let session = app.world().resource::<Session>();
        assert!(session.state.pokedex.seen(weedle));
    }
    {
        let mut battle = app
            .world_mut()
            .resource_mut::<super::battle_screen::Screen>();
        assert!(battle.battle.mons[0].double_prize && battle.battle.prize_doubled);
        battle.battle.winner = Some(0);
        battle.active = false;
    }
    app.update();
    {
        let session = app.world().resource::<Session>();
        assert_eq!(session.state.money, 1216);
        assert_eq!(session.state.events.var_get(0x800d)?, 1);
        assert!(session.state.events.flag_get(0x500 + 104));
    }
    assert!(!app.world().resource::<Simulation>().game.script_locked);

    // The lab rival is an early-rival battle with HEAL_AFTER. A loss resumes
    // its script, heals the selected party mon, sets the trainer flag and
    // returns the battle's exact RNG tail to the field stream.
    let battle_data = firered_native_prototype::battle::Data::source();
    let (player, seed, calls) = {
        let session = app.world().resource::<Session>();
        (
            firered_native_prototype::battle::Mon::from_pokemon(
                &battle_data,
                &session.data,
                &session.state.party[0],
            )?,
            session.state.rng.state,
            session.state.rng.calls,
        )
    };
    let rival = firered_native_prototype::battle::Mon::create_at_level(
        &battle_data,
        1,
        5,
        [0; 6],
        [0; 6],
        battle_data.rival_personality,
    )?;
    let mut resolved =
        firered_native_prototype::battle::Battle::from_matchup(&battle_data, player, rival, seed);
    resolved.mons[0].hp = 0;
    resolved.rng.next();
    resolved.winner = Some(1);
    let resolved_state = resolved.rng.state;
    let resolved_calls = resolved.rng.calls;
    {
        let mut screen = app
            .world_mut()
            .resource_mut::<super::battle_screen::Screen>();
        screen.battle = resolved;
        screen.active = false;
    }
    let (current_map, current_cell) = {
        let simulation = app.world().resource::<Simulation>();
        (simulation.game.map.clone(), simulation.game.position)
    };
    let mut trainer_field = Field::new(0);
    trainer_field.vm = Some(Vm::start(&trainer_field.data, "EventScript_Return")?);
    trainer_field.waiting = Some(Host::TrainerBattle {
        mode: 9,
        trainer: 326,
        flags: 3,
    });
    trainer_field.trainer_party_slot = 0;
    trainer_field.last_step_cell = Some((current_map.clone(), current_cell));
    app.insert_resource(trainer_field);
    app.world_mut()
        .resource_mut::<Simulation>()
        .game
        .script_locked = true;
    // The return to the world draws POKeRUS's rolls (Modern) after the battle's own draws.
    let mut after = firered_native_prototype::core::Rng { state: resolved_state, calls: 0 };
    {
        let session = app.world().resource::<Session>();
        if session.state.rules().modern_extras() {
            let mut party = session.state.party.clone();
            firered_native_prototype::pokerus::after_battle(&mut party, &mut after);
        }
    }
    app.update();
    let session = app.world().resource::<Session>();
    assert_eq!(
        (session.state.rng.state, session.state.rng.calls),
        (after.state, calls + u64::from(resolved_calls) + after.calls),
        "the world's random stream after the lab battle"
    );
    assert_eq!(session.state.events.var_get(0x800d)?, 1);
    assert!(session.state.events.flag_get(0x500 + 326));
    assert!(session.state.party.iter().all(|mon| mon.hp == mon.stats[0]));
    let simulation = app.world().resource::<Simulation>();
    assert_eq!(simulation.game.map, current_map);
    assert_eq!(simulation.game.position, current_cell);
    assert!(!simulation.game.script_locked);

    // field_control_avatar.c runs the five-step poison counter before Repel and
    // encounter checks. A final poisoned party member follows FieldPoison into
    // the same source whiteout state/warp already used by battle losses.
    let poison_from = Cell(7, 4);
    let poison_to = Cell(8, 4);
    let poison_loss = {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.party.truncate(1);
        session.state.party[0].hp = 1;
        session.state.party[0].status = 1 << 3;
        session.state.party[0].friendship = 200; // a check's starting value, not a change
        session.state.money = 3000;
        session.state.respawn = 2;
        session.state.events.var_set(0x4022, 4)?;
        session.state.whiteout_money_loss()
    };
    app.world_mut().resource_mut::<Preferences>().battle_slice = false;
    // BL-3217, field_control_avatar.c UpdatePoisonStepCounter (every fifth step) and field_poison.c DoPoisonFieldEffect (1 HP
    // each, then FldEffPoison_Start: SE_FIELD_POISON and the mosaic). POISON IN THE FIELD OFF (Modern): the same five steps
    // change nothing and play nothing; ON (FireRed original): the fifth takes the 1 HP, asks for the sound by its name and
    // starts the effect. Every step is a real walk through the field's update.
    for (scripts, rules, hurts) in [
        (true, firered_native_prototype::core::Rules::modern(), false),
        (true, firered_native_prototype::core::Rules::firered(), true),
        (false, firered_native_prototype::core::Rules::modern(), false),
        (false, firered_native_prototype::core::Rules::firered(), true),
    ] {
        // Story (scripts on) and Free Play (scripts off) alike: the row decides.
        app.world_mut().resource_mut::<Preferences>().field_scripts = scripts;
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.state.rules = Some(rules);
            session.state.party[0].hp = 3;
            session.state.events.var_set(0x4022, 0)?;
        }
        let mut walking = Field::new(0);
        walking.last_step_cell = Some(("viridian_center".into(), poison_from));
        app.insert_resource(walking);
        app.world_mut().resource_mut::<super::sound_device::SoundPlayer>().sounds.take_requests();
        for step in 1..=5 {
            {
                let mut simulation = app.world_mut().resource_mut::<Simulation>();
                simulation.game.map = "viridian_center".into();
                simulation.game.position = if step % 2 == 1 { poison_to } else { poison_from };
                simulation.game.dialogue = None;
                simulation.game.script_locked = false;
            }
            app.update();
            let hp = app.world().resource::<Session>().state.party[0].hp;
            let fifth = hurts && step == 5;
            assert_eq!(hp, if fifth { 2 } else { 3 }, "step {step}, poison in the field {hurts}");
            assert_eq!(app.world().resource::<Field>().poison_fx, fifth, "step {step}: the mosaic starts on the fifth step only");
        }
        let asked = app.world_mut().resource_mut::<super::sound_device::SoundPlayer>().sounds.take_requests();
        let poison_sound = firered_native_prototype::sound::song_number("SE_FIELD_POISON").ok_or("no SE_FIELD_POISON")?;
        assert_eq!(asked, if hurts { vec![firered_native_prototype::sound::Request::Effect(poison_sound)] } else { vec![] });
        assert_eq!(app.world().resource::<Session>().state.party[0].status, 1 << 3, "a poison that did not faint stays");
    }
    app.world_mut().resource_mut::<Preferences>().field_scripts = true;
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.party[0].hp = 1;
        session.state.events.var_set(0x4022, 4)?;
    }
    let mut poison_field = Field::new(0);
    poison_field.last_step_cell = Some(("viridian_center".into(), poison_from));
    app.insert_resource(poison_field);
    {
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.map = "viridian_center".into();
        simulation.game.position = poison_to;
        simulation.game.dialogue = None;
        simulation.game.script_locked = false;
    }
    app.update();
    {
        let session = app.world().resource::<Session>();
        assert_eq!(session.state.events.var_get(0x4022)?, 0);
        assert_eq!(session.state.money, 3000 - poison_loss);
        assert_eq!(session.state.party[0].friendship, 190);
        assert_eq!(session.state.party[0].status, 0);
        assert_eq!(session.state.party[0].hp, session.state.party[0].stats[0]);
    }
    let simulation = app.world().resource::<Simulation>();
    assert_eq!(simulation.game.map, "viridian_center");
    // Poisoned out, he reads where he fell first; he is moved once no line but where he scurried to is left.
    assert_eq!(simulation.game.position, poison_to);
    assert_eq!(
        simulation
            .game
            .dialogue
            .as_ref()
            .map(|dialogue| dialogue.1.len()),
        // The faint, then FireRed's Text_WhitedOutLostMoney (out of usable POKeMON, the sum, the dots, whited out) and where he ran to.
        Some(6)
    );
    // Task_TryFieldPoisonWhiteOut: the faint's line is FireRed's gText_PkmnFainted3 with the nickname or the kind's name.
    let line = &simulation.game.dialogue.as_ref().ok_or("no dialogue")?.1[0];
    assert!(line.ends_with(" fainted…") && !line.starts_with(' '), "{line}");
    if let Some(dialogue) = app.world_mut().resource_mut::<Simulation>().game.dialogue.as_mut() {
        dialogue.2 = dialogue.1.len() - 1;
    }
    app.update();
    assert_eq!(app.world().resource::<Simulation>().game.position, poison_from);
    Ok(())
}

#[derive(Resource)]
pub(super) struct Replay {
    active: bool,
    frame: u32,
    phase: u8,
    started: bool,
    path: std::path::PathBuf,
    scene: bool,
    /// The frames in which nothing was loading: `frame` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
}
impl Replay {
    pub fn new(active: bool, path: std::path::PathBuf, scene: bool) -> Self {
        Self {
            active,
            frame: 0,
            phase: 0,
            started: false,
            path,
            scene,
            clock: Default::default(),
        }
    }
}
pub(super) fn replay(
    mut replay: ResMut<Replay>,
    field: Res<Field>,
    mut simulation: ResMut<Simulation>,
    session: Res<Session>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
    server: Option<Res<AssetServer>>,
    residency: Option<Res<super::models::SceneResidency>>,
    roots: Query<&SceneRoot>,
    people: Query<&super::models::Character>,
) {
    if !replay.active {
        return;
    }
    keys.reset_all();
    // The bounds below count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    let loading = super::smoke_clock::pending(server.as_deref(), residency.as_deref(), &roots, &people);
    if !replay.clock.counts(loading, "scene files and people") {
        return;
    }
    replay.frame = replay.clock.counted;
    if replay.frame > 600 {
        let _ = crate::smoke_report::write(&replay.path, "{\"passed\":false,\"reason\":\"timeout\"}");
        replay.active = false;
        exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
        return;
    }
    if replay.frame < 30 {
        return;
    }
    if replay.scene {
        let mut fail = None;
        match replay.phase {
            0 if !field.active() && simulation.game.dialogue.is_none() => {
                if field.actors.actors.iter().any(|a| {
                    a.object.local_id == 1 && a.at == firered_native_prototype::Cell(5, 15)
                }) {
                    keys.press(KeyCode::Space);
                    replay.phase = 1;
                }
            }
            1 => {
                if field.active() {
                    if replay.frame % 4 == 0 {
                        keys.press(KeyCode::Space);
                    }
                } else if simulation.game.dialogue.is_some() {
                    fail = Some("Original sign-lady event failed");
                } else if session.state.events.flag_get(2) {
                    let moved = field.actors.actors.iter().any(|a| {
                        a.object.local_id == 1 && a.at == firered_native_prototype::Cell(6, 15)
                    });
                    let saved = session.actors.get("pallet").is_some_and(|v| {
                        v.iter().any(|a| {
                            a.local_id == 1 && a.at == firered_native_prototype::Cell(6, 15)
                        })
                    });
                    if !moved || !saved {
                        fail = Some("Actor movement/template save failed");
                    } else {
                        simulation.game.position = firered_native_prototype::Cell(5, 15);
                        simulation.game.facing = firered_native_prototype::Cell(1, 0);
                        simulation.free =
                            firered_native_prototype::free::Controller::new(&simulation.game);
                        keys.press(KeyCode::Space);
                        replay.phase = 2;
                    }
                }
            }
            2 => {
                if field.active() {
                    if replay.frame % 4 == 0 {
                        keys.press(KeyCode::Space);
                    }
                } else if simulation.game.dialogue.is_some() {
                    fail = Some("Repeat sign-lady event failed");
                } else {
                    // Exercise automatic original coordinate dispatch: Oak's trigger starts by itself (the safe end of a
                    // script that cannot finish (Y-11) has its own test, a_script_that_cannot_finish_ends_safely_keeping_what_it_did).
                    simulation.game.position = firered_native_prototype::Cell(13, 1);
                    simulation.game.facing = firered_native_prototype::Cell(0, -1);
                    simulation.free =
                        firered_native_prototype::free::Controller::new(&simulation.game);
                    replay.phase = 3;
                }
            }
            3 if field.active() && field.script_label.starts_with("PalletTown_EventScript_OakTrigger") => {
                if !session.state.events.flag_get(2) {
                    fail = Some("Coordinate script's dispatch failed");
                } else {
                    let _=crate::smoke_report::write(&replay.path,serde_json::json!({"passed":true,"sign_lady_first_and_repeat":true,"actor_step_and_template":true,"map_transition":true,"coordinate_dispatch":true,"frames":replay.frame}).to_string());
                    replay.active = false;
                    exit.write(AppExit::Success);
                }
            }
            _ => {}
        }
        if let Some(reason) = fail {
            let _ = crate::smoke_report::write(
                &replay.path,
                serde_json::json!({"passed":false,"reason":reason,"phase":replay.phase})
                    .to_string(),
            );
            replay.active = false;
            exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
        }
        return;
    }
    let game = &simulation.game;
    if replay.phase == 0 {
        keys.press(KeyCode::Space);
        replay.phase = 1;
        return;
    }
    if field.active() {
        replay.started = true;
        if replay.frame % 4 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    if !replay.started {
        if replay.frame % 4 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    let id = session.data.ids["ITEM_POTION"];
    let quantity = session.state.bag.pockets[0]
        .iter()
        .find(|s| s.item == id)
        .map_or(0, |s| s.quantity);
    let passed = game.dialogue.is_none()
        && quantity == 1
        && session.state.events.flag_get(0x230)
        && game.inventory.get("ITEM_POTION") == Some(&1)
        && !game.script_locked;
    if !passed || replay.frame > 600 {
        let _ = crate::smoke_report::write(&replay.path, "{\"passed\":false}");
        replay.active = false;
        exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
        return;
    }
    if replay.phase == 1 {
        keys.press(KeyCode::Space);
        replay.phase = 2;
        replay.started = false;
        return;
    }
    let report = serde_json::json!({"passed":true,"frames":replay.frame,"original_script":"Route1_EventScript_MartClerk",
        "branches":2,"potions":quantity,"behaviour":"unverified against original C"});
    crate::smoke_report::write(&replay.path, serde_json::to_vec_pretty(&report).unwrap())
        .expect("Field integration report");
    replay.active = false;
    exit.write(AppExit::Success);
}

/// The checks the game runs at its start with `--check` (and Setup's installed-game test runs on CI) build their own small
/// app around `update`; a resource `update` asks for that they do not insert panics there, not in a test of `update`
/// itself. This runs them in the whole test set, so such a miss is found before CI.
/// ScrCmd_showmonpic shows the picture and plays that kind's cry (scrcmd.c: PlayCry_Script(species, CRY_MODE_NORMAL)):
/// each of OAK's three balls, shown with its own kind in PLAYER_STARTER_SPECIES, sounds its own cry (BL-3278).
fn mon_pic_cry(sound: &mut super::sound_device::SoundPlayer, species: u16) {
    sound.sounds.cry(species, firered_native_prototype::sound::CryMode::Normal, 0);
}

#[cfg(test)]
mod mon_pic_cry_tests {
    use super::*;
    use firered_native_prototype::sound::{CryMode, Request};

    #[test]
    fn each_starter_shown_in_the_lab_plays_its_own_cry() {
        let mut sound = super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true);
        let data = firered_native_prototype::core::Data::source();
        let starters = ["SPECIES_BULBASAUR", "SPECIES_SQUIRTLE", "SPECIES_CHARMANDER"].map(|k| data.ids[k]);
        for species in starters {
            mon_pic_cry(&mut sound, species);
        }
        let want: Vec<Request> = starters.iter().map(|&species| Request::Cry { species, mode: CryMode::Normal, pan: 0 }).collect();
        assert_eq!(sound.sounds.requests(), &want[..], "one cry per ball, each its own kind, never the same one three times");
        assert!(want.windows(2).all(|w| w[0] != w[1]));
    }
}

#[cfg(test)]
mod startup_check_tests {
    #[test]
    fn the_checks_the_game_starts_with_check_run() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        super::check_walking(&world).expect("walking encounters");
        super::check_whiteout(&world).expect("whiteout");
        if firered_native_prototype::engine::active().is_some() {
            super::check_first_battle(&world).expect("the first battle");
        }
    }
}

#[cfg(test)]
mod text_tests {
    /// Script text reaches the screen as the decompilation has it: POKéMON keeps its accent, and the
    /// ellipsis and the male and female signs stay as they are (the font has them all).
    /// The owner's 0.17.4 find ("it says player ... in a lot of places"): every text of the field's scripts, signs, mail, the PC and the
    /// rest that holds {PLAYER} says the save's own name (ASH) when it is shown, never "PLAYER", "Player" or the placeholder.
    #[test]
    fn every_field_text_with_the_player_in_it_says_the_saves_name() {
        let field = firered_native_prototype::field::Data::source();
        let names = ["ASH".to_string(), "GARY".to_string()];
        let (mut held, mut shown) = (0, 0);
        for (address, raw) in &field.texts {
            if !raw.contains("{PLAYER}") {
                continue;
            }
            held += 1;
            // A text with a control code the field does not port is not shown at all (decode_pages says so); the rest say the name.
            if let Ok(pages) = super::decode_pages(raw, &[], &names) {
                shown += 1;
                let said = pages.join(" ");
                assert!(said.contains("ASH"), "text {address}: {said}");
                assert!(!said.contains("PLAYER") && !said.contains("Player") && !said.contains("{PLAYER}"), "text {address}: {said}");
            }
        }
        assert!(held >= 10 && shown * 2 >= held, "the census saw {held} texts, {shown} shown");
    }

    /// The census (tools/script_arguments_census.py): the Joyful Game Corner man's DODRIO BERRY-PICKING card says {PLUS} Control Pad, and a text
    /// with a control the field does not port is not shown at all (his script ended early with "not in the game yet").
    #[test]
    fn the_control_pad_glyph_in_the_dodrio_berry_picking_card_is_a_plus() {
        let names = ["RED".to_string(), "BLUE".to_string()];
        let pages = super::decode_pages("Press right, up, or left on the\\n{PLUS} Control Pad to move the heads.$", &[], &names).unwrap();
        assert!(pages.join(" ").contains("+ Control Pad"), "{pages:?}");
    }

    #[test]
    fn script_text_keeps_the_accent_the_ellipsis_and_the_gender_signs() {
        let field = firered_native_prototype::field::Data::source();
        for mark in ["POK\u{e9}MON", "\u{2026}", "\u{2642}", "\u{2640}"] {
            let (address, raw) = field.texts.iter().find(|(_, raw)| raw.contains(mark) && super::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]).is_ok()).expect(mark);
            let pages = super::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]).unwrap();
            assert!(pages.iter().any(|p| p.contains(mark)), "text {address}: {mark} lost in {pages:?}");
        }
    }

    /// The fat man's two pages in Pallet Town (PalletTown_Text_CanStoreItemsAndMonsInPC), as the field decodes them for the box.
    fn pallet_pages() -> Vec<String> {
        let field = firered_native_prototype::field::Data::source();
        let address = field.label("PalletTown_Text_CanStoreItemsAndMonsInPC").unwrap();
        let (raw, _) = super::split_text_song(field.text(address).unwrap());
        let pages = super::decode_pages(&raw, &[], &["RED".to_string(), "BLUE".to_string()]).unwrap();
        assert_eq!(pages, ["Technology is incredible!", "You can now store and recall items\nand POK\u{e9}MON as data via PC."]);
        pages
    }

    /// The box after each game frame of one printer through the message's pages at a TEXT SPEED, no button touched: each page until its end
    /// is read, then the next page of the same message.
    fn print(pages: &[String], speed: u8) -> Vec<Vec<String>> {
        let mut t = firered_native_prototype::talk::Typed::default();
        pages
            .iter()
            .enumerate()
            .map(|(n, page)| {
                let mut boxes = vec![t.run(1, n, page, 1, speed, false, false)];
                while !t.done() {
                    boxes.push(t.run(1, n, page, 1, speed, false, false));
                }
                boxes
            })
            .collect()
    }

    /// TEXT SPEED on a real message: text.c RENDER_STATE_HANDLE_CHAR with AddTextPrinter's textSpeed less one (text_printer.c 91-94). A letter
    /// takes 8, 4 and 1 frames at SLOW, MID and FAST (sTextSpeedFrameDelays); the line break takes 7, 3 and 0 (RENDER_REPEAT starts its delay in
    /// its own frame); a page's end ("\p") is read after the last letter's delay and sets the delay again, so the next page's first letter
    /// waits textSpeed frames (RENDER_STATE_CLEAR keeps the counter). INSTANT puts each page on the box at once.
    #[test]
    fn the_printer_prints_a_real_message_at_firereds_frames_for_each_text_speed() {
        use firered_native_prototype::talk::{FAST, MID, SLOW};
        let pages = pallet_pages();
        let (first, second) = ("Technology is incredible!", "You can now store and recall items");
        let letters = pages[1].chars().filter(|c| *c != '\n').count();
        assert_eq!((first.len(), second.len(), letters), (25, 34, 61));
        for (speed, delay) in [(0u8, SLOW as usize), (1, MID as usize), (2, FAST as usize)] {
            let boxes = print(&pages, speed);
            let ts = delay - 1;
            // Page 1: letter n on frame (n - 1) * delay + 1, and the end read after the last letter's delay.
            assert_eq!(boxes[0].len(), first.len() * delay + 1, "speed {speed}: frames for page 1");
            for n in 1..=first.len() {
                assert_eq!(boxes[0][(n - 1) * delay].as_str(), &first[..n], "speed {speed}: page 1 letter {n}");
                if delay > 1 && n > 1 {
                    assert_eq!(boxes[0][(n - 1) * delay - 1].as_str(), &first[..n - 1], "speed {speed}: the frame before page 1 letter {n}");
                }
            }
            // Page 2: the delay the "\p" set first, then the same pace; the break takes ts frames; the end read after the last delay.
            let p2 = &boxes[1];
            assert_eq!(p2.len(), ts + letters * delay + ts + 1, "speed {speed}: frames for page 2");
            if ts > 0 {
                assert_eq!(p2[ts - 1], "", "speed {speed}: page 2 waits the delay first");
            }
            for n in 1..=second.len() {
                assert_eq!(p2[ts + (n - 1) * delay].as_str(), &second[..n], "speed {speed}: page 2 letter {n}");
            }
            let broke = ts + second.len() * delay;
            if ts > 0 {
                assert_eq!(p2[broke], format!("{second}\n"), "speed {speed}: the break on its own frame");
                assert_eq!(p2[broke + ts - 1], format!("{second}\n"));
            }
            assert_eq!(p2[broke + ts], format!("{second}\na"), "speed {speed}: the second line's first letter");
            let whole = p2.iter().position(|b| *b == pages[1]).expect("page 2 is printed");
            assert_eq!(p2.len() - whole, ts + 2, "speed {speed}: the last letter's frame, its delay, the end read");
        }
        let boxes = print(&pages, 3);
        assert_eq!((boxes[0].as_slice(), boxes[1].as_slice()), (&[pages[0].clone()][..], &[pages[1].clone()][..]), "INSTANT");
    }

    /// text.c 639-650 on a real message: only a fresh press (JOY_NEW) while a letter's delay runs sets hasPrintBeenSpedUp; from then on a held A
    /// clears the delay every frame (a letter a frame), on this page and the message's next (RENDER_STATE_CLEAR keeps it). A held A with no
    /// fresh press speeds nothing; a new message (a new printer) forgets the press.
    #[test]
    fn a_fresh_press_speeds_a_real_message_and_a_held_one_alone_does_not() {
        let pages = pallet_pages();
        let run = |t: &mut firered_native_prototype::talk::Typed, message: u64, n: usize, new_press: bool, held: bool| t.run(message, n, &pages[n], 1, 0, new_press, held);
        // SLOW, held from the first frame with no fresh press: still 8 frames a letter.
        let mut t = firered_native_prototype::talk::Typed::default();
        let held: Vec<String> = (0..9).map(|_| run(&mut t, 1, 0, false, true)).collect();
        assert_eq!((held[7].as_str(), held[8].as_str()), ("T", "Te"));
        // A fresh press on frame 2 (the first letter's delay): that frame prints nothing; then a letter a frame while A is held.
        let mut t = firered_native_prototype::talk::Typed::default();
        assert_eq!(run(&mut t, 1, 0, false, false), "T");
        assert_eq!(run(&mut t, 1, 0, true, true), "T");
        assert_eq!(run(&mut t, 1, 0, false, true), "Te");
        assert_eq!(run(&mut t, 1, 0, false, true), "Tec");
        // Let go: the setting's pace again (the next letter 8 frames on).
        let paced: Vec<String> = (0..8).map(|_| run(&mut t, 1, 0, false, false)).collect();
        assert_eq!((paced[6].as_str(), paced[7].as_str()), ("Tec", "Tech"));
        // Held to the page's end, then the message's next page: still sped up, its first letter on its first frame.
        while !t.done() {
            run(&mut t, 1, 0, false, true);
        }
        assert_eq!(run(&mut t, 1, 1, false, true), "Y");
        assert_eq!(run(&mut t, 1, 1, false, true), "Yo");
        // A new message forgets the press.
        assert_eq!(run(&mut t, 2, 0, false, true), "T");
        assert_eq!(run(&mut t, 2, 0, false, true), "T");
        // A press in a stretch with no whole game frame counts on the next frame.
        let mut t = firered_native_prototype::talk::Typed::default();
        assert_eq!(run(&mut t, 1, 0, false, false), "T");
        assert_eq!(t.run(1, 0, &pages[0], 0, 0, true, true), "T");
        assert_eq!(run(&mut t, 1, 0, false, true), "T");
        assert_eq!(run(&mut t, 1, 0, false, true), "Te");
    }
}

/// The first thing of every map load, however the map is entered (a door, a stair, a crossing between areas, a script's warp,
/// a whiteout, a loaded save): FireRed's LoadMapFromWarp and LoadMapFromCameraTransition (overworld.c 760-807) clear the
/// temporary flags and variables (ClearTempFieldEventData) and load the entered map's object templates fresh from its header
/// (LoadObjEventTemplatesFromHeader) BEFORE the map's ON_TRANSITION script runs and before its people are made. So the
/// people are made from clean temporaries, what the map's own entry script sets stays set, and what a script set on this
/// map's people on an earlier visit (or what a save from before 0.10.1 kept for ever) is gone before the entry script
/// places them again.
/// A warp the player's own effect makes (the ESCAPE ROPE, DIG): to `cell` on `map`, counted as any warp the player takes (`Simulation::place`
/// raises `Game::warps` for a placement on the map he is on; a different map is a load by its change), so the field loads the map as it does for every warp (LoadMapFromWarp: the people are made, the map's
/// scripts run on entering, the player is held until they are over) and lets him go afterwards.
pub(super) fn warp_to(_field: &mut Field, _session: &mut Session, simulation: &mut Simulation, map: &str, cell: firered_native_prototype::Cell) -> Result<(), String> {
    simulation.place(map, cell, Some(firered_native_prototype::Cell(0, 1)));
    simulation.went_through = true;
    simulation.game.script_locked = false;
    simulation.game.dialogue = None;
    Ok(())
}

fn begin_map_load(session: &mut Session, world: &firered_native_prototype::World, map: &str) {
    session.state.map_loaded();
    // LoadMapFromWarp: a warp into an outdoor map puts FLASH's light out (flash.rs).
    if let Some(m) = world.maps.iter().find(|m| m.id == map) {
        firered_native_prototype::flash::arrived(m, &mut session.state);
    }
    firered_native_prototype::actors::forget_templates(&mut session.actors, map);
}

#[cfg(test)]
mod map_load_tests {
    use super::*;
    /// A still is taken with MAP SCENES off, and Victory Road 2F still stands as a player finds it: its ON_LOAD script shuts the barrier by
    /// its switch (scripts.inc VictoryRoad_2F_SetRockBarrier1). Nobody is locked and no scene starts.
    #[test]
    fn with_map_scenes_off_a_maps_load_script_still_sets_its_tiles() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let place = world.maps.iter().find(|m| m.source == "VictoryRoad_2F").expect("Victory Road 2F").id.clone();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Default::default(),
            blend: false,
            ticks: 0,
            accumulator: 0.,
            controls: Default::default(),
            moving: false,
            dirty: false,
        };
        simulation.game.map = place.clone();
        let barrier = world.script_cell(&place, firered_native_prototype::Cell(13, 10)).expect("the barrier's cell");
        let open = |s: &Simulation| s.world.maps.iter().find(|m| m.id == place).unwrap().terrain_walkable(barrier);
        assert!(open(&simulation), "the layout draws the barrier's cell open");
        Field::new(0).scene(&mut simulation, &mut session, false).unwrap();
        assert!(!open(&simulation), "the barrier stands");
        assert!(!simulation.game.script_locked && simulation.game.pending_script.is_none());
    }
    /// A script that walks him onto a trigger's cell does not run it: FireRed runs a step's script only after his own step. (On the game
    /// before this rule OAK's trigger fires here at once.)
    #[test]
    fn a_trigger_does_not_fire_where_a_script_set_him_down() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        // The map is taken in, with its entry scripts behind him.
        field.scene(&mut simulation, &mut session, true).unwrap();
        field.entry.clear();
        field.entering = false;
        simulation.game.pending_script = None;
        // A script runs and walks him onto the cell of OAK's trigger (Pallet's north way).
        let trigger = firered_native_prototype::Cell(12, 1);
        field.vm = Some(Vm::start(&field.data, "PalletTown_EventScript_OakTriggerLeft").unwrap());
        simulation.game.position = trigger;
        field.scene(&mut simulation, &mut session, true).unwrap();
        field.vm = None;
        field.scene(&mut simulation, &mut session, true).unwrap();
        assert_eq!(simulation.game.pending_script, None, "a script set him there: nothing fires");
        // His own step off it and back: it fires.
        simulation.game.position = firered_native_prototype::Cell(12, 2);
        field.scene(&mut simulation, &mut session, true).unwrap();
        simulation.game.position = trigger;
        field.scene(&mut simulation, &mut session, true).unwrap();
        assert!(simulation.game.pending_script.is_some(), "his own step onto it");
    }


    /// BL-3200 (the owner: "red teleports if talking to someone / something while being a little off center from a cell"):
    /// in free movement a script that does not move the player leaves him exactly where he stood, facing what it left him
    /// facing; a script that walked him, or that put him on another cell, leaves him on the cell it left him on.
    #[test]
    fn a_script_that_does_not_move_the_player_leaves_him_where_he_stood() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "pallet");
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: true,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let cell = simulation.game.position;
        let between = [cell.0 as f32 + 0.31, cell.1 as f32 - 0.27];
        let mut field = Field::new(0);
        // He stands between cells and reads a sign: the script takes him, turns him, and ends.
        simulation.free.position = between;
        field.stood = Some((simulation.game.map.clone(), cell));
        field.player_walked = false;
        assert!(field.stands_where_he_stood(&simulation.game));
        simulation.game.facing = firered_native_prototype::Cell(1, 0);
        free_after_script(&field, &mut simulation);
        assert_eq!(simulation.free.position, between, "pressing A moved nobody");
        assert!((simulation.free.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5, "he faces what the script left him facing");
        // (A movement that only turns him or makes him wait never sets `player_walked`: the field's update sets it when
        // his own movement first takes him off the cell the script found him on.)
        // A script that gave him a walk of his own leaves him on the cell that walk ended on.
        field.player_walked = true;
        free_after_script(&field, &mut simulation);
        assert_eq!(simulation.free.position, [cell.0 as f32, cell.1 as f32]);
        // A walk that ended before the gap was walked off: he stands where he is drawn, not a jump away; asked twice
        // (the script's end asks twice in one frame) it is the same place.
        field.slide = [0.2, -0.1];
        free_after_script(&field, &mut simulation);
        free_after_script(&field, &mut simulation);
        assert_eq!(simulation.free.position, [cell.0 as f32 + 0.2, cell.1 as f32 - 0.1]);
        field.slide = [0.; 2];
        // A script that put him on another cell (a warp, a new place) does too.
        simulation.free.position = between;
        field.player_walked = false;
        simulation.game.position = firered_native_prototype::Cell(cell.0 + 2, cell.1);
        free_after_script(&field, &mut simulation);
        assert_eq!(simulation.free.position, [cell.0 as f32 + 2., cell.1 as f32]);
        // On the grid nothing changes: he is on his cell.
        simulation.free_active = false;
        simulation.free.position = between;
        field.stood = Some((simulation.game.map.clone(), simulation.game.position));
        free_after_script(&field, &mut simulation);
        assert_eq!(simulation.free.position, [cell.0 as f32 + 2., cell.1 as f32]);
    }

    /// FallWarpEffect_7 (field_effect.c 1283-1287, run by FieldCB_FallWarpExit, 1155): a player who falls onto the water of the Seafoam Islands' B3F or B4F lands surfing. His
    /// carrier is chosen (surf_field::land_from_fall) as surf::keep chooses it (FH-17 with `fit`): the party's knower of SURF when its model can carry him, else the lent one.
    #[test]
    fn a_fall_onto_the_seafoam_water_is_carried_by_a_kind_whose_model_fits() {
        use firered_native_prototype::core::{OtId, Pokemon};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for map_id in ["seafoam_islands_b3f", "seafoam_islands_b4f"] {
            for (carries, who) in [(false, "the lent one"), (true, "the party's knower")] {
                let mut game = firered_native_prototype::Game::new(&world, "pallet");
                let mut session = Session::new_game(Default::default(), &mut game, &world);
                let squirtle = session.data.ids["SPECIES_SQUIRTLE"];
                let lapras = session.data.ids["SPECIES_LAPRAS"];
                let mut mon = Pokemon::create(&session.data, &mut session.state.rng, squirtle, 20, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                mon.moves[0] = firered_native_prototype::field_move::move_id(&session.data, firered_native_prototype::field_move::SURF);
                session.state.party.push(mon);
                let mut simulation = Simulation {
                    went_through: false,
                    free: firered_native_prototype::free::Controller::new(&game),
                    free_vector: [0.; 2],
                    free_active: false,
                    free_prev: None,
                    world: world.clone(),
                    game,
                    displayed: Vec3::ZERO,
                    blend: true,
                    ticks: 0,
                    accumulator: 0.,
                    controls: firered_native_prototype::Input::default(),
                    moving: false,
                    dirty: false,
                };
                let mut field = Field::new(0);
                let fit = |species: u16| carries || species != squirtle;
                field.scene(&mut simulation, &mut session, true).unwrap();
                let m = world.map(map_id);
                let water = (0..m.tiles.len() as i32)
                    .flat_map(|z| (0..m.tiles[0].len() as i32).map(move |x| firered_native_prototype::Cell(x, z)))
                    .find(|c| firered_native_prototype::surfable_behavior(m.behavior(*c)))
                    .expect("the floor has water");
                simulation.place(map_id, water, None);
                simulation.game.fell = true;
                field.scene(&mut simulation, &mut session, true).unwrap();
                assert_eq!(session.state.events.var_get(0x4001).unwrap(), 1, "{map_id}: the current carries him");
                super::super::surf_field::land_from_fall(&mut field, &mut simulation, &session, &fit);
                let carrier = simulation.game.surf.unwrap_or_else(|| panic!("{map_id} ({who}): he lands surfing"));
                if carries {
                    assert_eq!((carrier.species, carrier.is_lent()), (squirtle, false), "{map_id}: the party's knower carries him");
                } else {
                    assert_eq!((carrier.species, carrier.is_lent()), (lapras, true), "{map_id}: a knower whose model cannot carry him is passed over");
                }
            }
        }
    }

    /// The Mew truck pushed with STRENGTH, the field's own steps and no key: in the frame it comes to rest the moved truck and the
    /// statue with the switch stand, and their cells are shut.
    #[test]
    fn the_mew_truck_s_switch_stands_in_the_frame_the_truck_comes_to_rest() {
        use firered_native_prototype::{core::Rules, mew_truck, Cell, Input, EAST};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        session.state.rules = Some(Rules::modern());
        session.state.events.flag_set(0x840);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        field.scene(&mut simulation, &mut session, true).unwrap();
        simulation.place(mew_truck::DOCK, Cell(54, 3), None);
        // (The dock is taken in, its people made. This test runs no script, so its entry script is set aside and holds nothing.)
        field.scene(&mut simulation, &mut session, true).unwrap();
        field.entry.clear();
        field.entering = false;
        simulation.game.pending_script = None;
        simulation.game.script_locked = false;
        simulation.game.strength = true;
        simulation.game.facing = EAST;
        simulation.game.tick(&simulation.world, Input { direction: Some(EAST), run: false, interact: false });
        let (from, way) = simulation.game.pending_push.take().expect("the push begins");
        assert!(field.actors.push_boulder(from, way));
        let stands = |field: &Field, script: &str| field.actors.actors.iter().find(|a| a.present && a.object.script == script).map(|a| a.at);
        for _ in 0..firered_native_prototype::strength::TRUCK_PUSH_FRAMES + 8 {
            simulation.game.tick(&simulation.world, Input::default());
            field.scene(&mut simulation, &mut session, true).unwrap();
            // (the field moves its people once a frame, then surf_field asks after the truck)
            let around = firered_native_prototype::actors::Around { world: &simulation.world, frozen: false, selected: 0 };
            let Field { data, actors, .. } = &mut field;
            actors.tick(data, &mut simulation.game, &around).unwrap();
            super::super::surf_field::truck_comes_to_rest(&mut field, &mut simulation, &mut session.state);
            if session.state.events.flag_get(mew_truck::MOVED_FLAG) {
                break;
            }
        }
        assert!(session.state.events.flag_get(mew_truck::MOVED_FLAG), "the truck came to rest");
        assert!(!field.active(), "with no script running");
        assert_eq!(stands(&field, "OwnScene_MewSwitch"), Some(Cell(55, 3)), "the statue, at once");
        assert_eq!(stands(&field, "OwnScene_MewTruck_Moved"), Some(Cell(56, 3)), "the moved truck, at once");
        let npcs = &simulation.world.map(mew_truck::DOCK).npcs;
        assert!([Cell(55, 3), Cell(56, 3)].iter().all(|c| npcs.iter().any(|n| n.at == *c)), "and their cells are shut");
    }

    /// BUG-5e1a7bcb: the key held while the truck moves. On a made dock its old cell is open floor, and RED walked onto the cell the
    /// statue was stood on a frame later. The frames here take `surf_field::drive` ahead of the field's update, as the schedule may.
    #[test]
    fn the_key_held_behind_the_truck_leaves_red_before_the_statue() {
        use firered_native_prototype::{core::Rules, mew_truck, Cell, Input, EAST};
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = world.maps.iter_mut().find(|m| m.id == mew_truck::DOCK).unwrap();
        let width = map.width();
        for x in 54..=58 {
            map.cells[3 * width + x] = 3 << 12;
        }
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        session.state.rules = Some(Rules::modern());
        session.state.events.flag_set(0x840);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        field.scene(&mut simulation, &mut session, true).unwrap();
        simulation.place(mew_truck::DOCK, Cell(54, 3), None);
        field.scene(&mut simulation, &mut session, true).unwrap();
        field.entry.clear();
        field.entering = false;
        simulation.game.pending_script = None;
        simulation.game.script_locked = false;
        simulation.game.strength = true;
        simulation.game.facing = EAST;
        let held = Input { direction: Some(EAST), run: false, interact: false };
        let mut pushed = false;
        for _ in 0..u32::from(firered_native_prototype::strength::TRUCK_PUSH_FRAMES) * 2 {
            simulation.game.tick(&simulation.world, held);
            if let Some((from, way)) = simulation.game.pending_push.take() {
                assert!(field.actors.push_boulder(from, way));
                pushed = true;
            }
            super::super::surf_field::truck_comes_to_rest(&mut field, &mut simulation, &mut session.state);
            field.scene(&mut simulation, &mut session, true).unwrap();
            let around = firered_native_prototype::actors::Around { world: &simulation.world, frozen: false, selected: 0 };
            let Field { data, actors, .. } = &mut field;
            actors.tick(data, &mut simulation.game, &around).unwrap();
            people_came_to_rest(&mut field, &mut simulation, &mut session.state);
            field.actors.sync_fixture(&mut simulation.world);
            assert_eq!(simulation.game.position, Cell(54, 3), "RED does not walk after the truck");
        }
        assert!(pushed && session.state.events.flag_get(mew_truck::MOVED_FLAG), "pushed and at rest");
        let npcs = &simulation.world.map(mew_truck::DOCK).npcs;
        assert!(npcs.iter().any(|n| n.at == Cell(55, 3) && n.script == "OwnScene_MewSwitch"), "the statue is before him");
    }

    /// BL-3199: the field's map load clears the temporary flags and variables FIRST, before the map's people are made and its entry
    /// scripts queued: a temporary value left behind on the map before is gone after the scene's load, in both modes.
    #[test]
    fn the_field_clears_the_temporaries_as_the_first_thing_of_a_map_load() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for scripts in [true, false] {
            let mut game = firered_native_prototype::Game::new(&world, "pallet");
            let mut session = Session::new_game(Default::default(), &mut game, &world);
            let mut simulation = Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            };
            let mut field = Field::new(0);
            field.scene(&mut simulation, &mut session, scripts).unwrap();
            // A temporary flag and variable left on the map behind; the player walks into the next.
            session.state.events.flag_set(2);
            session.state.events.var_set(0x4002, 7).unwrap();
            // ... and templates a script set on the next map's people on an earlier visit, or that an old save kept.
            session.actors.insert("route1".into(), Vec::new());
            let at = simulation.world.map("route1").spawn;
            simulation.place("route1", at, None);
            // (This test runs no script: the entry script Pallet Town's load asked for is dropped, so it holds nothing here.)
            simulation.game.pending_script = None;
            // A line is up as the map loads (the whiteout's, after a lost battle).
            simulation.game.dialogue = Some(("Whiteout".into(), vec!["a line".into()], 0));
            field.scene(&mut simulation, &mut session, scripts).unwrap();
            assert!(!session.actors.contains_key("route1"), "scripts {scripts}: the entered map's templates are fresh from its header");
            // The hold waits behind that line without locking the player, or A could never close it; once it is closed the
            // entry scripts are looked at and the hold ends (Route 1 has none).
            assert!(!simulation.game.script_locked, "scripts {scripts}: a line up at a map load can be answered");
            simulation.game.dialogue = None;
            field.scene(&mut simulation, &mut session, scripts).unwrap();
            assert!(!field.entering() && !simulation.game.script_locked, "scripts {scripts}: the hold ends after the line");
            assert!(!session.state.events.flag_get(2) && session.state.events.var_get(0x4002).unwrap() == 0, "scripts {scripts}: cleared by the load");
            // A warp that lands on the SAME map is a map load too (FireRed's LoadMapFromWarp runs at every warp).
            session.state.events.flag_set(2);
            simulation.game.warps += 1;
            field.scene(&mut simulation, &mut session, scripts).unwrap();
            assert!(!session.state.events.flag_get(2), "scripts {scripts}: a warp onto the same map clears the temporaries");
            // Standing on the map is not a map load: a value a script sets now lives on.
            session.state.events.flag_set(2);
            field.scene(&mut simulation, &mut session, scripts).unwrap();
            assert!(session.state.events.flag_get(2), "scripts {scripts}: only a load clears");
        }
    }
}

#[cfg(test)]
mod sighting_turn_tests {
    use super::*;

    /// TEXT SPEED message identity, through the field's own `item_pc_show`: each new thing the item PC says is one more message (the box's
    /// printer starts again), the quantity question is one message however often an arrow changes the amount (item_pc.c 973 redraws the amount
    /// alone), and the line after it is another.
    #[test]
    fn the_item_pc_counts_each_thing_it_says_as_a_message_and_an_arrow_as_none() {
        use firered_native_prototype::core::{Play, Slot, PC_ITEMS_COUNT};
        use firered_native_prototype::item_pc::{Flow, Phase, Press};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0);
        let potion = session.data.ids["ITEM_POTION"];
        session.state.pc_items = vec![Slot::default(); PC_ITEMS_COUNT];
        {
            let firered_native_prototype::core::State { bag, events, .. } = &mut session.state;
            assert!(bag.add(&session.data, events, potion, 5));
        }
        field.item_pc = Some(Flow::new(true));
        let count = |field: &Field| field.messages;
        let start = count(&field);
        item_pc_show(&mut field, &mut simulation, &session);
        assert_eq!(count(&field), start + 1, "the top menu is a message");
        // ITEM STORAGE, DEPOSIT ITEM, the POTION: the quantity is asked.
        for row in [0, 1, 0] {
            let flow = field.item_pc.as_mut().unwrap();
            flow.answer(row, &session.data, &mut session.state);
            item_pc_show(&mut field, &mut simulation, &session);
        }
        assert!(matches!(field.item_pc.as_ref().unwrap().phase, Phase::Ask { n: 1, .. }), "{:?}", field.item_pc.as_ref().unwrap().phase);
        let asked = count(&field);
        assert_eq!(asked, start + 4, "each of the four things said so far is one message, the question the fourth");
        for press in [Press::Up, Press::Up] {
            field.item_pc.as_mut().unwrap().ask_press(press, &session.data, &mut session.state);
            item_pc_show(&mut field, &mut simulation, &session);
        }
        assert_eq!(field.item_pc.as_ref().unwrap().phase.amount(), Some(3), "the arrows changed the amount");
        assert_eq!(count(&field), asked, "an arrow is no new message");
    }

    /// TS-5, through the field's own scene: a trainer who sees the player turns him to face it under every preset, FireRed original's
    /// rules included (the owner: Modern's turn is the one to keep everywhere).
    #[test]
    fn a_trainer_who_sees_him_turns_him_under_every_preset() {
        use firered_native_prototype::core::{Play, Rules};
        use firered_native_prototype::Cell;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (name, rules) in [("FireRed", Rules::firered()), ("Modern", Rules::modern())] {
            let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
            let mut session = Session::new_game(Default::default(), &mut game, &world);
            session.state.rules = Some(rules);
            let mut simulation = Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            };
            let mut field = Field::new(0);
            field.scene(&mut simulation, &mut session, true).unwrap();
            let (at, facing, sight) = field
                .actors
                .actors
                .iter()
                .filter(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
                .map(|a| (a.at, a.facing, a.object.trainer_sight as i32))
                .next()
                .expect("a trainer with sight 2 or more in the forest");
            let player = Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
            // He stands in the trainer's line, looking the way the trainer looks (so the turn is a real one).
            simulation.place("viridian_forest", player, Some(facing));
            simulation.game.script_locked = false;
            simulation.game.pending_script = None;
            for _ in 0..40 {
                field.scene(&mut simulation, &mut session, true).unwrap();
                if field.sighting.is_some() {
                    break;
                }
            }
            assert!(field.sighting.is_some(), "{name}: the trainer sees him");
            assert_eq!(simulation.game.facing, Cell(-facing.0, -facing.1), "{name}: he turns to face the trainer");
        }
    }
}

#[cfg(test)]
pub(crate) mod trainer_battle_tests {
    use super::*;

    /// R-11, the Saffron gates: a build without Saffron City gives a trigger of each of the four gates the guard's own refusal and
    /// any other script is left as it is (the table names FireRed's scripts, and the own script each gives); this build has the city.
    #[test]
    fn a_saffron_gate_gives_its_refusal_until_saffron_is_built() {
        let scripts = firered_native_prototype::field::Data::source();
        for (triggers, closed) in &SAFFRON_GATES {
            assert!(scripts.labels.contains_key(*closed), "{closed} is an own script");
            for t in triggers {
                assert!(scripts.labels.contains_key(*t), "{t} is one of FireRed's");
                assert_eq!(saffron_gate_in((*t).to_string(), false), *closed, "{t}");
                assert_eq!(saffron_gate_in((*t).to_string(), true), *t, "{t}: Saffron built, FireRed's own");
            }
        }
        assert_eq!(saffron_gate_in("Route5_SouthEntrance_EventScript_Guard".to_string(), false), "Route5_SouthEntrance_EventScript_Guard", "the guard's talk is FireRed's");
        assert!(SAFFRON_BUILT, "0.19.0 built Saffron City: the gates run FireRed's own scripts");
    }

    /// R-2 D-2 (C-1 to C-6): the Twins of Route 8 are double trainers (trainerbattle mode 4). With one usable Pokemon,
    /// standing in a twin's sight starts nothing (trainer_see.c CheckTrainer) and talking shows her own "not enough"
    /// line, no battle (EventScript_NotEnoughMonsForDoubleBattle); with two usable the script reaches the battle command
    /// in mode 4.
    #[test]
    fn twins_refuse_with_one_able_pokemon() {
        use firered_native_prototype::core::{OtId, Pokemon};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route8");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "route8", &session.state, &[]).unwrap();
        let core = firered_native_prototype::core::Data::source();
        let mut mon = |hp: u16| {
            let mut m = Pokemon::create(&core, &mut session.state.rng, 4, 40, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            m.hp = hp;
            m
        };
        let (able, fainted) = (mon(30), mon(0));
        for (script, intro, not_enough, trainer) in [
            ("Route8_EventScript_Anne", "Route8_Text_AnneIntro", "Route8_Text_AnneNotEnoughMons", 484u16),
            ("Route8_EventScript_Eli", "Route8_Text_EliIntro", "Route8_Text_EliNotEnoughMons", 484u16),
        ] {
            let (i, at, facing) = field
                .actors
                .actors
                .iter()
                .enumerate()
                .find(|(_, a)| a.object.script == script)
                .map(|(i, a)| (i, a.at, a.facing))
                .expect("the twin stands on Route 8");
            let player = firered_native_prototype::Cell(at.0 + facing.0, at.1 + facing.1);
            // (party, whether the twin sees the player, the lines shown when talked to, the battle started)
            let cases: [(Vec<Pokemon>, bool); 3] = [(vec![able.clone()], false), (vec![able.clone(), fainted.clone()], false), (vec![able.clone(), able.clone()], true)];
            for (party, sees) in cases {
                session.state.party = party.clone();
                let seen = first_seeing(&field.actors, &field.data, &world, "route8", player, &session.state).map(|x| x.0);
                assert_eq!(seen, sees.then_some(i), "{script} with {} Pokemon, {} usable", party.len(), party.iter().filter(|p| p.hp != 0).count());
                let mut vm = Vm::start(&field.data, script).unwrap();
                let (mut shown, mut battle) = (vec![], None);
                for _ in 0..96 {
                    match vm.run(&field.data, &core, &mut session.state, 32).unwrap() {
                        Step::Host(Host::Message(a)) => shown.push(a),
                        Step::Host(Host::TrainerBattle { mode, trainer, .. }) => {
                            battle = Some((mode, trainer));
                            break;
                        }
                        Step::End => break,
                        _ => {}
                    }
                }
                if sees {
                    assert_eq!(battle, Some((4, trainer)), "{script}: two usable Pokemon reach the double battle");
                    assert_eq!(shown, [field.data.label(intro).unwrap()], "{script}: her intro");
                } else {
                    assert_eq!(battle, None, "{script}: no battle");
                    assert_eq!(shown, [field.data.label(not_enough).unwrap()], "{script}: her own refusal line, nothing else");
                }
            }
        }
    }

    /// 0.24.0 (Trainer Tower HOOK(battle start), HOOK(board)): the first floor's own script (TrainerTower_EventScript_DoBattle) runs to its
    /// battle through `CallTrainerTowerFunc`, the battle waits as a trainer battle of the Tower's mode, a win ends it with no money, no
    /// experience and no trainer flag, the script goes on to `ttower_clearedfloor` (the floor is cleared), and the results board reads
    /// the four best times from the save.
    #[test]
    fn a_trainer_tower_floor_runs_to_its_battle_and_a_win_clears_it() -> Result<(), String> {
        use firered_native_prototype::core::{OtId, Pokemon};
        use firered_native_prototype::trainer_tower as tower;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "trainer_tower_1f");
        game.map = "trainer_tower_1f".into();
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for _ in 0..2 {
            let id = session.state.trainer_id;
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 30, 31, Some(0), OtId::Player, id)?;
            session.state.party.push(mon);
        }
        // The lobby's script starts a SINGLE run (ttower_startchallenge: VAR_0x8005 the mode).
        let (sets, words) = (tower::sets(), tower::easy_chat());
        tower::call(&tower::Env { data: &session.data, sets, ec: words }, &mut session.state, tower::Call { func: tower::func::START_CHALLENGE, arg5: 0, ..tower::Call::default() })?;
        assert_eq!(session.state.tower.record().floors_cleared, 0);
        session.state.money = 1000;
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.battle_slice = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "trainer_tower_1f", &session.state, &[]).unwrap();
        field.vm = Some(Vm::start(&field.data, "TrainerTower_EventScript_DoBattle")?);
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(field)
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(crate::battle_screen::Screen::new(false))
        .insert_resource(crate::roaming::Roamers::new(1))
        .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .init_resource::<crate::script_music::ScriptMusic>()
        .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<crate::boxes_screen::BoxesScreen>()
        .init_resource::<crate::screens_up::ScreensUp>()
        .init_resource::<crate::field_hud::BoxPrinter>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        app.world_mut().resource_mut::<Simulation>().game.script_locked = true;
        app.update();
        assert!(app.world().resource::<Session>().error.is_empty(), "{}", app.world().resource::<Session>().error);
        assert!(app.world().resource::<crate::battle_screen::Screen>().active, "the floor's script began the battle");
        assert!(matches!(app.world().resource::<Field>().waiting, Some(Host::TrainerBattle { mode: TOWER_MODE, trainer: TOWER_TRAINER, .. })));
        {
            let battle = app.world().resource::<crate::battle_screen::Screen>();
            assert!(battle.battle.no_exp, "BATTLE_TYPE_TRAINER_TOWER gives no experience");
            assert!(!battle.battle.double && battle.battle.mons[1].level > 0);
        }
        // The player wins.
        let experience = app.world().resource::<Session>().state.party[0].experience;
        {
            let mut battle = app.world_mut().resource_mut::<crate::battle_screen::Screen>();
            battle.battle.winner = Some(0);
            battle.active = false;
        }
        app.update();
        {
            let session = app.world().resource::<Session>();
            assert!(session.error.is_empty(), "{}", session.error);
            assert_eq!(session.state.money, 1000, "the Tower pays no prize money");
            assert_eq!(session.state.party[0].experience, experience, "and gives no experience");
            assert!(!session.state.events.flag_get(0x500 + TOWER_TRAINER), "the Tower sets no trainer flag");
            assert_eq!(session.state.tower.record().floors_cleared, 1, "the script went on to ttower_clearedfloor: the floor is cleared");
        }
        assert!(!matches!(app.world().resource::<Field>().waiting, Some(Host::TrainerBattle { .. })), "the battle's wait is over");
        // The board reads each mode's best time from the save (a run's time is kept in its mode's record).
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.tower.records[2].best_time = 4000;
        let Session { data, state, .. } = &mut *session;
        let board = tower::call(&tower::Env { data: &*data, sets, ec: words }, state, tower::Call { func: tower::func::SHOW_RESULTS, ..tower::Call::default() })?.board.ok_or("no board")?;
        let text = tower::board_text(&board);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "a line for each of the four modes");
        assert!(lines[2].ends_with(&tower::time_text(4000)), "{}", lines[2]);
        assert!(lines[0].ends_with(&tower::time_text(tower::MAX_TIME)), "{}", lines[0]);
        Ok(())
    }
    /// MAP SCENES off (the fixture's people), no script running: a person who walked is in the world's data on the cell they
    /// walked to, the one the player talks to, after the field's own update. Pallet Town's fat man is put two tiles from his home.
    #[test]
    fn a_walker_of_the_fixture_is_talked_to_where_he_stands_while_no_script_runs() {
        use firered_native_prototype::Cell;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        game.map = "pallet".into();
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = false;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(crate::battle_screen::Screen::new(false))
        .insert_resource(crate::roaming::Roamers::new(1))
        .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .init_resource::<crate::script_music::ScriptMusic>()
        .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<crate::boxes_screen::BoxesScreen>()
        .init_resource::<crate::screens_up::ScreensUp>()
        .init_resource::<crate::field_hud::BoxPrinter>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        app.update();
        let (who, home) = {
            let field = app.world().resource::<Field>();
            assert!(field.actors.fixture && field.actors.map == "pallet", "the fixture's people of Pallet Town");
            let fat = field.actors.actors.iter().find(|a| a.object.script.contains("FatMan")).expect("the fat man");
            (fat.object.local_id, fat.home)
        };
        let to = {
            let sim = app.world().resource::<Simulation>();
            let map = sim.world.map("pallet");
            [Cell(0, 2), Cell(0, -2), Cell(2, 0), Cell(-2, 0)]
                .into_iter()
                .map(|d| Cell(home.0 + d.0, home.1 + d.1))
                .find(|c| map.walkable(*c) && !map.npcs.iter().any(|n| n.at == *c) && *c != sim.game.position)
                .expect("a free cell two tiles from his home")
        };
        {
            let mut field = app.world_mut().resource_mut::<Field>();
            let a = field.actors.object(who).expect("the fat man");
            a.at = to;
            a.walk = Default::default();
        }
        app.update();
        assert!(app.world().resource::<Field>().vm.is_none(), "no script runs");
        let stands = app.world_mut().resource_mut::<Field>().actors.object(who).map(|a| a.at).expect("the fat man");
        let data: Vec<Cell> = app.world().resource::<Simulation>().world.map("pallet").npcs.iter().filter(|n| n.local_id == who).map(|n| n.at).collect();
        assert_ne!(stands, home, "he stands away from his home");
        assert_eq!(data, vec![stands], "the world's data has him where he stands");
    }
    /// TEXT SPEED (text.c RENDER_STATE_HANDLE_CHAR, then TextPrinterWaitWithDownArrow): Pallet Town's fat man's own script, through the field's
    /// own update, shows his two pages; while the box's printer (field_hud::BoxPrinter, the one the hud prints with) is printing his first
    /// page at MID, a press does not turn it; once the printer is done with it, a press turns it to his second page.
    #[test]
    fn a_press_while_the_page_prints_does_not_turn_it() {
        use firered_native_prototype::talk::{FRAME_SECS, MID_SETTING};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        game.map = "pallet".into();
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(crate::battle_screen::Screen::new(false))
        .insert_resource(crate::roaming::Roamers::new(1))
        .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .init_resource::<crate::script_music::ScriptMusic>()
        .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<crate::boxes_screen::BoxesScreen>()
        .init_resource::<crate::screens_up::ScreensUp>()
        .init_resource::<crate::field_hud::BoxPrinter>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        app.update();
        // His script, as a talk to him starts it (the actor's own script name from the map's data).
        {
            let mut field = app.world_mut().resource_mut::<Field>();
            let script = field.actors.actors.iter().find(|a| a.object.script.contains("FatMan")).expect("the fat man").object.script.clone();
            let vm = Vm::start(&field.data, &script).expect("his script");
            field.vm = Some(vm);
        }
        app.world_mut().resource_mut::<Simulation>().game.script_locked = true;
        // The script runs to its message and waits on it (Host::WaitMessage).
        while !matches!(app.world().resource::<Field>().waiting, Some(Host::WaitMessage)) {
            assert!(app.world().resource::<Field>().vm.is_some(), "his script ended without waiting on a message: {}", app.world().resource::<Session>().error);
            app.update();
        }
        let pages = app.world().resource::<Simulation>().game.dialogue.as_ref().map(|(_, pages, i)| (pages.clone(), *i)).expect("his message is on the box");
        assert_eq!(pages, (vec!["Technology is incredible!".to_string(), "You can now store and recall items\nand POK\u{e9}MON as data via PC.".to_string()], 0));
        let (pages, _) = pages;
        let press = |app: &mut App| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
            keys.press(KeyCode::Space);
        };
        // One game frame of his first page: the printer is printing it.
        assert_eq!(app.world_mut().resource_mut::<crate::field_hud::BoxPrinter>().print(&pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false), "T");
        assert!(app.world().resource::<crate::field_hud::BoxPrinter>().printing());
        press(&mut app);
        app.update();
        let index = app.world().resource::<Simulation>().game.dialogue.as_ref().map(|(_, _, i)| *i);
        assert_eq!(index, Some(0), "a press while the page prints does not turn it");
        assert!(matches!(app.world().resource::<Field>().waiting, Some(Host::WaitMessage)), "the script still waits on his message");
        // The printer prints the rest of the page, a frame at a time, until it is done with it.
        let mut printer = app.world_mut().resource_mut::<crate::field_hud::BoxPrinter>();
        while printer.printing() {
            printer.print(&pages, 0, &pages[0], FRAME_SECS, MID_SETTING, false, false);
        }
        assert_eq!(printer.progress(), (25, 25), "his whole first page is on the box");
        press(&mut app);
        app.update();
        let index = app.world().resource::<Simulation>().game.dialogue.as_ref().map(|(_, _, i)| *i);
        assert_eq!(index, Some(1), "a press once the page is printed turns it");
        // The hud prints his second page in the same frame, the press still JOY_NEW there and held after: that press was the first page's
        // answer, so it speeds nothing up (text.c RENDER_STATE_CLEAR's TextPrinterWaitWithDownArrow took it). Held alone, his second page's
        // letters come at MID's 4 frames each.
        let mut printer = app.world_mut().resource_mut::<crate::field_hud::BoxPrinter>();
        printer.print(&pages, 1, &pages[1], FRAME_SECS, MID_SETTING, true, true);
        while printer.progress().0 < 1 {
            printer.print(&pages, 1, &pages[1], FRAME_SECS, MID_SETTING, false, true);
        }
        let mut frames = 0;
        while printer.progress().0 < 2 {
            printer.print(&pages, 1, &pages[1], FRAME_SECS, MID_SETTING, false, true);
            frames += 1;
        }
        assert_eq!(frames, 4, "held alone after the page-turning press: MID's 4 frames a letter");
    }
    /// S-5 (TRAINERS-who-see-you.md T-b, trainer_see.c): a trainer in Viridian Forest that sees the player shows the
    /// "!" for 60 frames, then walks the tiles between at walking pace (16 frames a tile) to the one beside the
    /// player, facing it, and only then its own script starts. A player out of its line, or past its sight, is not seen.
    /// A trainer's line is cut at the first shut cell, on a made zone's cells as on FireRed's: seen before it, not on it or past it.
    #[test]
    fn a_shut_cell_cuts_a_trainers_line() {
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (i, sight) = field.actors.actors.iter().enumerate()
            .filter(|(_, a)| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 3)
            .map(|(i, a)| (i, a.object.trainer_sight as i32))
            .next()
            .expect("a trainer with sight 3 or more in the forest");
        let (at, facing) = (field.actors.actors[i].at, field.actors.actors[i].facing);
        let ahead = |d: i32| firered_native_prototype::Cell(at.0 + facing.0 * d, at.1 + facing.1 * d);
        let shut = ahead(2);
        let map = world.maps.iter_mut().find(|m| m.id == "viridian_forest").unwrap();
        let k = shut.1 as usize * map.width() + shut.0 as usize;
        map.cells[k] |= 0x0400; // the grid's blocked bits
        let seen = |d: i32| first_seeing(&field.actors, &field.data, &world, "viridian_forest", ahead(d), &session.state).map(|x| x.0) == Some(i);
        assert_eq!((seen(1), seen(3), seen(sight)), (true, false, false));
    }

    #[test]
    fn a_trainer_who_sees_the_player_shows_the_mark_and_walks_up() {
        sees_and_walks_up(firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap());
    }

    #[test]
    fn a_trainer_of_a_made_zone_sees_the_player_and_walks_up() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        sees_and_walks_up(firered_native_prototype::made_grids::laid(&world, &["viridian_forest"], firered_native_prototype::Cell(1, 1)));
    }

    /// A game that starts with the player already in a trainer's sight has a sighting under way before the camera has
    /// drawn a frame: the camera's system itself, run from its first frame, then frames on until it shows the trainer.
    #[test]
    fn a_game_that_starts_in_a_trainer_s_sight_draws_its_first_frames() {
        use super::super::{exhibit, models, presentation, world_shots};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0).on(&world);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (at, facing, sight, id, script) = field.actors.actors.iter()
            .find(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|a| (a.at, a.facing, a.object.trainer_sight as i32, a.object.local_id, a.object.script.clone()))
            .expect("a trainer with sight 2 or more in the forest");
        game.position = firered_native_prototype::Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        field.sighting = Some(Sighting::new(id, (sight - 1) as u8, script));
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(super::super::Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            displayed: Vec3::new(game.position.0 as f32, 0., game.position.1 as f32),
            game,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(super::super::Preferences::load(Default::default()))
        .insert_resource(field)
        .insert_resource(models::Catalog::empty(server))
        .init_resource::<models::Scenery>()
        .init_resource::<presentation::WorldShift>()
        .init_resource::<presentation::CameraClose>()
        .init_resource::<world_shots::ViewOverride>()
        .init_resource::<exhibit::View>()
        .add_systems(Update, presentation::animate);
        let camera = app.world_mut().spawn((Transform::default(), Projection::default(), super::super::SceneCamera)).id();
        for _ in 0..3 {
            app.update();
        }
        let view = *app.world().get::<Transform>(camera).unwrap();
        assert!(view.translation.is_finite() && view.translation != Vec3::ZERO, "the camera was never placed: {view:?}");
    }

    /// OWNER 12-30: the camera cuts abruptly in cutscenes. A thing shown close, and the way back from it, is moved over to by the
    /// camera's own system, picture by picture: no picture's step is more than a small part of the whole way.
    #[test]
    fn a_thing_shown_close_is_moved_to_and_back_from_in_small_steps() {
        use super::super::{exhibit, models, presentation, world_shots};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0).on(&world);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_micros(16_667)));
        let server = app.world().resource::<AssetServer>().clone();
        let at = Vec3::new(game.position.0 as f32, 0., game.position.1 as f32);
        app.insert_resource(super::super::Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            displayed: at,
            game,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(super::super::Preferences::load(Default::default()))
        .insert_resource(field)
        .insert_resource(models::Catalog::empty(server))
        .init_resource::<models::Scenery>()
        .init_resource::<presentation::WorldShift>()
        .init_resource::<presentation::CameraClose>()
        .init_resource::<world_shots::ViewOverride>()
        .init_resource::<exhibit::View>()
        .add_systems(Update, presentation::animate);
        app.world_mut().resource_mut::<super::super::Preferences>().third_person = true;
        let camera = app.world_mut().spawn((Transform::default(), Projection::default(), super::super::SceneCamera)).id();
        for _ in 0..60 {
            app.update();
        }
        let near = exhibit::Closeup { eye: at + Vec3::new(3., 1.5, 1.), target: at + Vec3::new(3., 0.5, -1.) };
        for shown in [Some(near), None] {
            let start = app.world().get::<Transform>(camera).unwrap().translation;
            app.world_mut().resource_mut::<exhibit::View>().closeup = shown;
            let (mut last, mut most) = (start, 0_f32);
            for _ in 0..45 {
                app.update();
                let now = app.world().get::<Transform>(camera).unwrap().translation;
                most = most.max(now.distance(last));
                last = now;
            }
            let way = start.distance(last);
            assert!(way > 2., "the case: the two views stand apart ({way})");
            assert!(most < way / 10., "one picture moved {most} of {way}");
        }
    }

    /// The launcher's title stands over the newest save's game: a trainer there does not start on him behind it (his walk, his
    /// words and his battle would run under the menu). Once the title is gone, the same field sees him.
    #[test]
    fn no_trainer_sees_the_game_behind_the_title() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut actors = Field::new(0).on(&world);
        actors.actors.load(&actors.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (at, facing, sight) = actors.actors.actors.iter()
            .find(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|a| (a.at, a.facing, a.object.trainer_sight as i32))
            .expect("a trainer with sight 2 or more in the forest");
        game.position = firered_native_prototype::Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        let mut simulation = Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let mut field = Field::new(0).on(&world);
        let mut frames = |field: &mut Field| {
            for _ in 0..10 {
                field.scene(&mut simulation, &mut session, true).unwrap();
                if field.sighting() {
                    break;
                }
            }
            field.sighting()
        };
        field.title_up = true;
        assert!(!frames(&mut field), "a trainer saw him behind the title");
        field.title_up = false;
        assert!(frames(&mut field), "he is never seen at all: the check above says nothing");
    }

    /// FireRed saves each person's facing: a trainer who had looked away at the save still looks away on load, and does not see him.
    #[test]
    fn a_trainer_who_looked_away_at_the_save_does_not_see_him_on_load() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut probe = Field::new(0).on(&world);
        probe.actors.load(&probe.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (at, facing, sight, id) = probe.actors.actors.iter()
            .find(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|a| (a.at, a.facing, a.object.trainer_sight as i32, a.object.local_id))
            .expect("a trainer with sight 2 or more in the forest");
        game.position = firered_native_prototype::Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        let mut seen = |looked_away: bool| {
            let mut simulation = Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game: game.clone(),
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            };
            let away = firered_native_prototype::Cell(-facing.0, -facing.1);
            session.loaded_standing = looked_away.then(|| ("viridian_forest".into(), vec![firered_native_prototype::actors::Standing { local_id: id, at, facing: away, home: at }]));
            let mut field = Field::new(0).on(&world);
            for _ in 0..10 {
                field.scene(&mut simulation, &mut session, true).unwrap();
                if field.sighting() {
                    break;
                }
            }
            field.sighting()
        };
        assert!(seen(false), "he faces the cell as the map makes him: without this the check below says nothing");
        assert!(!seen(true), "he had looked away when the game was saved");
    }

    fn sees_and_walks_up(world: firered_native_prototype::World) {
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0).on(&world);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (i, sight) = field
            .actors
            .actors
            .iter()
            .enumerate()
            .filter(|(_, a)| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|(i, a)| (i, a.object.trainer_sight as i32))
            .next()
            .expect("a trainer with sight 2 or more in the forest");
        let (at, facing, id, script) = {
            let a = &field.actors.actors[i];
            (a.at, a.facing, a.object.local_id, a.object.script.clone())
        };
        let player = firered_native_prototype::Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        assert_eq!(first_seeing(&field.actors, &field.data, &world, "viridian_forest", player, &session.state), Some((i, sight)));
        let beyond = firered_native_prototype::Cell(at.0 + facing.0 * (sight + 1), at.1 + facing.1 * (sight + 1));
        assert_ne!(first_seeing(&field.actors, &field.data, &world, "viridian_forest", beyond, &session.state).map(|x| x.0), Some(i));
        // The scene, frame by frame as the field runs it (its step, then the actors' tick).
        game.position = player;
        field.actors.exclaim(id);
        let mut sighting = Sighting::new(id, (sight - 1) as u8, script.clone());
        let around = firered_native_prototype::actors::Around { world: &world, frozen: true, selected: 0 };
        let mut frames = 0;
        let started = loop {
            if let Some(label) = sighting.advance(&mut field.actors) {
                break label;
            }
            field.actors.tick(&field.data, &mut game, &around).unwrap();
            frames += 1;
            assert!(frames < 1000, "the scene never ended");
        };
        assert_eq!(started, script);
        let a = &field.actors.actors[i];
        assert_eq!((a.at, a.facing), (firered_native_prototype::Cell(player.0 - facing.0, player.1 - facing.1), facing), "beside the player, facing it");
        let walk = 16 * (sight - 1);
        assert!((60 + walk..=63 + walk).contains(&frames), "{frames} frames: 60 for the mark, {walk} for the walk (16 a tile), and the hand-overs");
    }
    /// The owner's photo: a Rocket grunt's sighting line tagged "Original map scene". A scene that starts by itself (a sighting, a story
    /// tile, an entry script) names no label of the game's own: a sighting's speaker is the seeing trainer, by its local id, and no map
    /// has a person with an internal label for a name.
    #[test]
    fn a_scene_that_starts_by_itself_never_tags_a_line_with_an_internal_label() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let map = world.map("viridian_forest");
        let trainers: Vec<u16> = field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0).map(|a| a.object.local_id).collect();
        assert!(!trainers.is_empty());
        for id in trainers {
            let npc = map.npcs.iter().find(|n| n.local_id == id).expect("the trainer is a person of the map");
            assert_eq!(person_name(map, id), Some(npc.name.clone()).filter(|n| !n.is_empty()), "a sighting names the trainer who saw the player");
        }
        assert_eq!(person_name(map, 0), None, "no one is no name");
        // Nowhere is a person named by a label of the game's own, and no scene starts with one.
        let internal = ["Original map scene", "Safari", "Repel"];
        for m in &world.maps {
            for n in &m.npcs {
                assert!(!internal.contains(&n.name.as_str()), "{}: {}", m.id, n.name);
            }
        }
        let source = include_str!("field_screen.rs").replace("\r\n", "\n");
        let code = source.split("\n#[cfg(test)]\nmod tests").next().unwrap();
        for line in code.lines().filter(|l| l.contains("pending_script = Some((") && !l.trim_start().starts_with("//")) {
            assert!(!line.contains("Original map scene"), "{line}");
        }
    }
    /// BUG-5e1a7b93: over every person of world.json whose script battles a trainer.
    #[test]
    fn an_ordinary_trainer_s_box_names_his_class_and_name() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let field = firered_native_prototype::field::Data::source();
        let core = firered_native_prototype::core::Data::source();
        let tags: Vec<String> = world.maps.iter().flat_map(|m| &m.npcs)
            .filter_map(|n| Vm::start(&field, &n.script).ok().and_then(|vm| vm.peek_trainer(&field)))
            .filter_map(|t| core.trainer(t)).filter_map(trainer_tag).collect();
        assert!(tags.len() > 200, "{}", tags.len());
        for tag in &tags {
            let last = tag.rsplit(' ').next().unwrap_or("");
            assert!(tag.contains(' ') && last.len() > 1 && !last.chars().any(|c| c.is_ascii_digit()), "{tag:?}");
        }
        assert!(tags.iter().any(|t| t == "YOUNGSTER BEN") && !tags.iter().any(|t| t.starts_with("LEADER ")), "{:?}", &tags[..8]);
    }

    /// D-569 (the owner: "that original map scene as the speaker in a LOT of places"): a scene that starts by itself names who speaks from its own
    /// script, as the game plays it: the Vermilion pier's ticket check gives the SAILOR it turns, a trainer's sighting gives the trainer's class, a
    /// sign (no person in it) gives no tag.
    #[test]
    fn a_scene_s_speaker_is_taken_from_its_own_script() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let field = firered_native_prototype::field::Data::source();
        let core = firered_native_prototype::core::Data::source();
        // The speaker as the field's update names it: the first person a command names before the first message.
        let speaker = |map: &str, label: &str| {
            let mut state = firered_native_prototype::core::State::new(&core, 42, 1234);
            let mut vm = Vm::start(&field, label).unwrap();
            let mut said = None;
            for _ in 0..64 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => break,
                    Step::Host(Host::Message(_)) => break,
                    Step::Host(host) => {
                        said = said.or_else(|| host_speaker(world.map(map), &host));
                    }
                    _ => {}
                }
            }
            said
        };
        assert_eq!(speaker("vermilion", "VermilionCity_EventScript_CheckTicket").as_deref(), Some("Sailor"), "the pier's ticket check");
        let sign = world.maps.iter().find_map(|m| m.signs.iter().find(|s| !s.script.is_empty() && Vm::start(&field, &s.script).is_ok()).map(|s| (m.id.clone(), s.script.clone()))).expect("a sign of some map");
        assert_eq!(speaker(&sign.0, &sign.1), None, "a sign has no one to name");
        // A sighting's speaker is the trainer, by its local id: its class name, as its talk names it.
        let map = world.map("viridian_forest");
        let objects = &ActorData::source().maps["viridian_forest"].objects;
        let seen = objects.iter().find(|o| o.trainer_type != 0).expect("a trainer of Viridian Forest");
        assert!(person_name(map, seen.local_id).is_some_and(|n| !n.is_empty()), "the trainer who sees him is named");
    }
    /// look-oak-lab-speaker-tag-item-ball-on-oa: a thing (FireRed's graphics info says `.inanimate`: an item ball, a boulder, a cut tree) is no
    /// speaker. Talking to one starts its script with the script-follows-speaker marker, not the thing's name; the chip is then the person the
    /// script's own commands name: Oak, in the lab's starter-ball scripts (he turns to the player), and none for an ordinary item ball.
    #[test]
    fn a_thing_is_no_speaker_and_the_person_its_script_names_is() {
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let field_data = firered_native_prototype::field::Data::source();
        let core = firered_native_prototype::core::Data::source();
        // Every thing FireRed's graphics info marks inanimate that has a script, over all maps (the world holds only the always-there ones; the
        // actors' own data holds every object).
        let things = ActorData::source().maps.values().flat_map(|m| m.objects.iter()).filter(|o| o.script != "0x0" && ActorData::is_inanimate(&o.graphics)).count();
        // FireRed's own number (its objects in actors.json, read as the file has them, before the game's own scenes' people are merged in) and
        // the own scenes' built people that are things with a script: the two make the actors' data.
        let firered = ActorData::file_source().maps.values().flat_map(|m| m.objects.iter()).filter(|o| o.script != "0x0" && ActorData::is_inanimate(&o.graphics)).count();
        let own = firered_native_prototype::own_scenes::file().people.iter().filter(|p| p.built && p.script != "0x0" && ActorData::is_inanimate(&p.kind)).count();
        assert_eq!(firered, 389, "FireRed's things with a script, over all maps");
        assert_eq!(things, firered + own, "the actors' data: FireRed's things and the own scenes' built ones ({own})");
        // The 16 graphics FireRed's graphics info marks `.inanimate = TRUE` (object_event_graphics_info.h through the pointers table), by name: a person's graphic (Oak) is not one.
        let mut graphics = ActorData::file_source().inanimate;
        graphics.sort();
        let want = ["CLIPBOARD", "CUT_TREE", "FOSSIL", "GYM_SIGN", "ITEM_BALL", "LAPRAS_DOLL", "METEORITE", "OLD_AMBER", "POKEDEX", "PUSHABLE_BOULDER", "ROCK_SMASH_ROCK", "RUBY", "SAPPHIRE", "SIGN", "TOWN_MAP", "TRAINER_TIPS"].map(|g| format!("OBJ_EVENT_GFX_{g}"));
        assert_eq!(graphics, want, "the graphics FireRed marks inanimate");
        assert!(!ActorData::is_inanimate("OBJ_EVENT_GFX_PROF_OAK"));
        // The own scenes' built things with a script, by name: the Vermilion pier plaque, the two Ruin Valley fossils and the Power Plant's Meltan.
        let mut own_ids: Vec<&str> = firered_native_prototype::own_scenes::file().people.iter().filter(|p| p.built && p.script != "0x0" && ActorData::is_inanimate(&p.kind)).map(|p| p.id.as_str()).collect();
        own_ids.sort_unstable();
        assert_eq!(own_ids, ["MEW_PLAQUE", "POWER_PLANT_MELTAN", "RUIN_VALLEY_CLAW_FOSSIL", "RUIN_VALLEY_ROOT_FOSSIL"], "the own scenes' things");
        let (route, found) = {
            let data = ActorData::source();
            let mut ids: Vec<&String> = data.maps.keys().filter(|k| k.starts_with("route")).collect();
            ids.sort();
            ids.into_iter().find_map(|k| data.maps[k].objects.iter().find(|o| o.graphics == "OBJ_EVENT_GFX_ITEM_BALL" && o.script != "0x0").map(|o| (k.clone(), o.clone()))).expect("an item ball on a route")
        };
        let state = firered_native_prototype::core::State::new(&core, 42, 1234);
        let mut field = Field::new(0);
        // Talking to a thing starts its script with the script-follows-speaker marker, not the thing's own name (here as the field has the map's
        // people: Oak's lab starter ball, and an item ball on a route).
        for (map, local, script) in [("lab", 5u16, "PalletTown_ProfessorOaksLab_EventScript_BulbasaurBall".to_owned()), (route.as_str(), found.local_id, found.script.clone())] {
            field.actors.load(&field.actor_data, map, &state, &[]).unwrap();
            field.actors.sync(&mut world, &state);
            let n = world.map(map).npcs.iter().find(|n| n.local_id == local).unwrap_or_else(|| panic!("{map}: object {local} is there")).clone();
            assert_eq!((n.script.as_str(), n.graphics.as_str()), (script.as_str(), "OBJ_EVENT_GFX_ITEM_BALL"), "{map}");
            let mut game = firered_native_prototype::Game::new(&world, map);
            game.field_scripts = true;
            game.interact_at(&world, n.at);
            assert_eq!(game.pending_script, Some((script, SPEAKER_FROM_SCRIPT.to_owned())), "{map}: a thing names no speaker of its own");
            assert_eq!(person_name(world.map(map), local), None, "{map}: the ball is no one to name");
        }
        // The chip: the person the last command before the first message names, as the field's update takes it (it sets the name at every
        // command that names a person while the speaker follows the script). A script that reaches neither its end nor a message stops the
        // test by name: nothing is dropped.
        let chip = |world: &firered_native_prototype::World, map: &str, label: &str, scene: Option<u16>| {
            let mut state = firered_native_prototype::core::State::new(&core, 42, 1234);
            if let Some(scene) = scene {
                state.events.var_set(0x4055, scene).unwrap(); // VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB
            }
            let mut vm = Vm::start(&field_data, label).unwrap();
            let mut said = None;
            for _ in 0..64 {
                match vm.run(&field_data, &core, &mut state, 64).unwrap() {
                    Step::End => return said,
                    Step::Host(Host::Message(_)) => return said,
                    Step::Host(host) => {
                        said = host_speaker(world.map(map), &host).or(said);
                    }
                    Step::Budget => {}
                }
            }
            panic!("{label}: the script reached neither its end nor a message in 64 rounds of 64 steps");
        };
        // Oak's lab: the starter ball's confirmation turns Oak (local id 4) before he speaks; his name is the chip, never ITEM BALL.
        field.actors.load(&field.actor_data, "lab", &state, &[]).unwrap();
        field.actors.sync(&mut world, &state);
        let oak = world.map("lab").npcs.iter().find(|n| n.local_id == 4).expect("Oak").clone();
        assert!(!oak.name.is_empty() && oak.graphics == "OBJ_EVENT_GFX_PROF_OAK", "{oak:?}");
        // The ball's own script, as the player reaches it: BulbasaurBall jumps to ConfirmStarterChoice when the lab's scene variable is 2 (scripts.inc:1077).
        assert_eq!(chip(&world, "lab", "PalletTown_ProfessorOaksLab_EventScript_BulbasaurBall", Some(2)), Some(oak.name.clone()), "the chip is Oak's own name");
        // An ordinary item ball on a route: no one speaks, no chip.
        field.actors.load(&field.actor_data, &route, &state, &[]).unwrap();
        field.actors.sync(&mut world, &state);
        assert_eq!(chip(&world, &route, &found.script, None), None, "{route}: picking up an item ball shows no speaker chip");
    }
    /// R-2 D-6 (B-11): the Route 8 Twins' own two (trainer 484, built as the field builds them) decide in a double battle
    /// as the decomp draws. For each foe battler, from the generator's state as it stands: the four `simulatedRNG` draws,
    /// then ONE target draw `Random() & BIT_FLANK` (flipped when that place is absent; battle_ai_script_commands.c 302-324),
    /// the four moves scored against that target by the same scripts a single battle runs, then the one tie-break draw
    /// `Random() % numOfBestMoves` (408, with the duplicate a better later move leaves in the list), and the aim
    /// (battle_controller_opponent.c 1376-1384). One draw more than a single battle's decision makes, and none in a single.
    #[test]
    fn twins_ai_picks_a_target_then_a_move() {
        use firered_native_prototype::battle::{choose_in, Battle, DoubleAction, Mon};
        let core = firered_native_prototype::core::Data::source();
        let rules = firered_native_prototype::battle::Data::source();
        let (_, twins) = trainer_foes(&rules, &core, 484).unwrap();
        let twins: Vec<Mon> = twins.into_iter().collect();
        assert_eq!(twins.len(), 2, "ELI and ANNE share one party of two");
        let player = |name: &str| {
            let index = rules.species.iter().position(|s| s.name.eq_ignore_ascii_case(name)).unwrap();
            let mut m = Mon::create_at_level(&rules, index, 22, [31; 6], [0; 6], 0).unwrap();
            m.moves = vec!["MOVE_TACKLE".into()];
            m.pp = vec![35];
            m
        };
        let mut aims = std::collections::BTreeSet::new();
        let mut targets = [0usize; 4];
        for left_gone in [false, true] {
            let mut b = Battle::from_double(&rules, vec![player("Pidgey"), player("Pikachu")], twins.clone(), 0x0D6).unwrap();
            if left_gone {
                // The player's left place is empty (gAbsentBattlerFlags): the target draw is still made and flips to the right.
                b.mons[0].hp = 0;
                b.absent[0] = true;
            }
            for round in 0..40 {
                for foe in [1usize, 3] {
                    let start = b.rng;
                    // The decomp's draws, read off the generator.
                    let mut walk = start;
                    let simulated: [u16; 4] = std::array::from_fn(|_| 100 - walk.next() % 16);
                    let mut target = usize::from(walk.next() & 2);
                    if b.absent[target] {
                        target ^= 2;
                    }
                    // The same scripts against that target in a single battle's call: its first four draws are the same.
                    let mut single = start;
                    let want = choose_in(&rules, &b.mons[foe], &b.mons[target], &mut single, b.split, b.ai_view_for(foe, target)).unwrap();
                    let single_draws = single.calls - start.calls;
                    assert_eq!(want.simulated, simulated);
                    // Now the battle's own: one draw more than the single call made (the target's).
                    let action = b.foe_double_choice(&rules, foe).unwrap();
                    assert_eq!(b.rng.calls - start.calls, single_draws + 1, "one draw more than a single battle's decision (round {round}, battler {foe})");
                    let got = b.last_ai.clone().unwrap();
                    assert_eq!(got.simulated, simulated, "round {round}, battler {foe}");
                    // A script that draws (the same stream, one place later) may score differently; with none beyond the
                    // tie-break, the scores are the single call's.
                    if single_draws == 5 {
                        assert_eq!(got.scores, want.scores, "round {round}, battler {foe}: scored against battler {target}");
                    }
                    // numOfBestMoves as C builds it (with the duplicate a better later move leaves), and the last draw of the
                    // decision, read off the generator, picks the slot.
                    let (mut n, mut best, mut list) = (1usize, got.scores[0], [0usize; 8]);
                    for i in 1..4 {
                        if best < got.scores[i] {
                            (n, best, list[0]) = (1, got.scores[i], i);
                        }
                        if best == got.scores[i] {
                            list[n] = i;
                            n += 1;
                        }
                    }
                    let mut tail = start;
                    for _ in 0..single_draws {
                        tail.next();
                    }
                    let slot = list[usize::from(tail.next()) % n];
                    assert_eq!(b.rng.state, tail.state, "the last draw is the tie-break");
                    assert_eq!(got.slot, slot);
                    let id = b.mons[foe].moves[slot].clone();
                    let kind = firered_native_prototype::engine::active().unwrap().moves[&id].target.clone();
                    let aim = match kind.as_str() {
                        "MOVE_TARGET_USER" | "MOVE_TARGET_USER_OR_SELECTED" => foe,
                        "MOVE_TARGET_BOTH" => if left_gone { 2 } else { 0 },
                        _ => target,
                    };
                    assert_eq!(action, DoubleAction::Move { slot, target: Some(aim) }, "round {round}, battler {foe}: {id}");
                    if !left_gone {
                        targets[target] += 1;
                    } else {
                        assert_eq!(target, 2, "the empty left place flips the draw");
                    }
                    aims.insert((id, aim));
                }
            }
        }
        // Both players' places are drawn as targets, and a USER move aims at its user: the draw and the aim both show.
        assert!(targets[0] > 10 && targets[2] > 10 && targets[1] + targets[3] == 0, "{targets:?}");
        assert!(aims.iter().any(|(_, aim)| matches!(aim, 1 | 3)), "a move at its user: {aims:?}");
        assert!(aims.iter().any(|(_, aim)| matches!(aim, 0 | 2)), "a move at a player: {aims:?}");

        // A single battle's decision draws no target: `foe_decides` makes exactly the draws of `choose_in` and chooses its slot.
        let mut single = Battle::new(&rules, 0x0D6);
        single.is_wild = false;
        single.mons[1] = twins[0].clone();
        let mut same = single.rng;
        let direct = choose_in(&rules, &single.mons[1], &single.mons[0], &mut same, single.split, single.ai_view()).unwrap();
        single.foe_decides(&rules).unwrap();
        assert!(!single.double);
        assert_eq!((single.rng.calls, single.foe_decided), (same.calls, Some(direct.slot)));
    }

    use firered_native_prototype::core::{OtId, Pokemon};

    /// 0.9.1 (Brock's ONIX, SCREECH), 0.17.2 (every kind can battle): every trainer in the game's data has its party made, under
    /// both rule sets, with no panic and no error: the battle data holds every kind of FireRed's table (the Sevii Islands' and the
    /// League's kinds past the 151 among them), so no party is "not battle-ready".
    #[test]
    fn every_trainer_s_party_is_made_under_both_rules() {
        let data = firered_native_prototype::core::Data::source();
        let fire = firered_native_prototype::battle::Data::source();
        for rules in [fire.clone(), fire.with_modern_numbers().unwrap()] {
            let (mut trainers, mut made, mut failures) = (0, 0, Vec::new());
            let mut numbers: Vec<u16> = data.trainers.keys().filter_map(|k| k.parse().ok()).collect();
            numbers.sort_unstable();
            for number in numbers {
                let party = &data.trainer(number).unwrap().party;
                trainers += 1;
                match trainer_foes(&rules, &data, number) {
                    Ok((_, foes)) => {
                        assert_eq!(foes.len(), party.len(), "trainer {number}");
                        assert!(foes.iter().all(|m| !m.moves.is_empty() && m.moves.len() == m.pp.len()), "trainer {number}");
                        // The name a "sent out" line says: every Pokemon of every party has its kind's own name (never blank).
                        for (m, (kind, ..)) in foes.iter().zip(party.iter()) {
                            assert!(!m.name.trim().is_empty() && m.name == data.species_label(*kind), "trainer {number}: {:?} for kind {kind}", m.name);
                        }
                        made += foes.len();
                    }
                    Err(e) => failures.push(format!("trainer {number}: {e}")),
                }
            }
            println!(
                "{} rules: {trainers} trainers, {made} Pokemon made; {} failures",
                if rules.modern_numbers { "Modern" } else { "FireRed" },
                failures.len()
            );
            assert!(failures.is_empty(), "{failures:?}");
            assert_eq!(trainers, data.trainers.len());
        }
    }

    /// 0.17.2 (every kind can battle): the Trainer Tower floors #464 found hold FERALIGATR (Single_1, trainer 0) and MAGCARGO
    /// (Single_4, trainer 0), kinds past the 151 that the battle data did not hold. A floor party of the two, made from the Tower's own
    /// rows as `CreateBattleTowerMon` makes them, starts its battle through the Tower's own start (`start_tower_battle`: the foes become a
    /// trainer's party, the first in the field, the second on the bench), under both rule sets.
    #[test]
    fn a_tower_floor_party_of_feraligatr_and_magcargo_starts_its_battle() -> Result<(), String> {
        use firered_native_prototype::core::{OtId, Pokemon};
        use firered_native_prototype::trainer_tower as tower;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "trainer_tower_1f");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let id = session.state.trainer_id;
        let player = Pokemon::create(&session.data, &mut session.state.rng, 4, 30, 31, Some(0), OtId::Player, id)?;
        session.state.party.push(player);
        let sets = tower::sets();
        let row = |species: &str| {
            sets.floors.values().flat_map(|f| f.trainers.iter().flatten()).flat_map(|t| &t.mons).find(|m| m.species == species).cloned().ok_or(format!("the Tower has no {species}"))
        };
        let foes = vec![
            tower::tower_mon(&session.data, &row("SPECIES_FERALIGATR")?, 30, id)?,
            tower::tower_mon(&session.data, &row("SPECIES_MAGCARGO")?, 30, id)?,
        ];
        let encounter = tower::Encounter {
            foes,
            double: false,
            no_exp: true,
            no_money: true,
            name: "MARK".into(),
            class_name: "HIKER".into(),
            pic: None,
            speeches: vec![],
        };
        for modern in [false, true] {
            let mut field = Field::new(0);
            let mut screen = crate::battle_screen::Screen::new(false);
            if modern {
                screen.data = screen.data.with_modern_numbers()?;
            }
            start_tower_battle(&mut field, &mut screen, &mut session, &encounter)?;
            assert!(screen.active && screen.battle.no_exp, "the Tower's battle began with no experience");
            assert_eq!((screen.battle.mons[1].species.as_str(), screen.battle.mons[1].level), ("Feraligatr", 30), "modern {modern}");
            assert_eq!(field.trainer_bench.iter().map(|m| m.species.as_str()).collect::<Vec<_>>(), ["Magcargo"], "modern {modern}");
        }
        Ok(())
    }

    /// The person a trainer's battle is with is the running script's object. After a script that selected a person has
    /// ended (the whiteout's Mom), a battle started with no script draws the trainer's own picture, never the leftover
    /// person; a battle started by a script of an object on the map draws that object.
    #[test]
    fn a_battle_with_no_person_draws_the_trainer_s_picture_never_a_leftover_person() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        field.actors.load(&firered_native_prototype::actors::Data::source(), "route1", &session.state, &[]).unwrap();
        let boy = field.actors.actors.iter().find(|a| a.object.graphics == "OBJ_EVENT_GFX_BOY" && a.present).map(|a| a.object.local_id).expect("the boy of Route 1");
        // A script selected the boy and is running: a battle it starts is with him.
        field.selected = boy;
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.trainer_graphics.as_deref(), Some("OBJ_EVENT_GFX_BOY"));
        // The script has ended: nobody is selected, and a battle with no person is the trainer's own picture.
        field.stop();
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_pic.as_deref()), (None, Some("TRAINER_PIC_BUG_CATCHER")));
        // The rival of OAK's lab starts from a coordinate trigger (no one selected): his own picture too.
        start_trainer_battle(&mut field, &mut screen, &mut session, 326).unwrap();
        assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_pic.as_deref()), (None, Some("TRAINER_PIC_RIVAL_EARLY")));
    }

    /// The object whose script starts a battle is the foe's figure, whatever its model (LADY SELPHY walks as a woman and is drawn in
    /// battle as a LADY; her scene talks to nobody): the one VAR_LAST_TALKED names, else the one the script last moved.
    #[test]
    fn the_object_whose_script_starts_a_battle_is_one_of_the_foe_s_figures() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        field.actors.load(&firered_native_prototype::actors::Data::source(), "route1", &session.state, &[]).unwrap();
        // moved by the script (RED and the camera moved after him do not count)
        field.moves(1);
        field.moves(0xff);
        field.moves(0x7f);
        start_trainer_battle(&mut field, &mut screen, &mut session, 326).unwrap();
        assert_eq!(screen.foe_people, [1]);
        // a number left from an earlier talk does not stand for a scene nobody was talked to in
        session.state.events.var_set(0x800f, 2).unwrap();
        start_trainer_battle(&mut field, &mut screen, &mut session, 326).unwrap();
        assert_eq!(screen.foe_people, [1]);
        // in a script a talk began, VAR_LAST_TALKED goes before whom it moved
        field.selected = 2;
        start_trainer_battle(&mut field, &mut screen, &mut session, 326).unwrap();
        assert_eq!(screen.foe_people, [2]);
        // the script ended: nobody
        field.stop();
        session.state.events.var_set(0x800f, 0).unwrap();
        start_trainer_battle(&mut field, &mut screen, &mut session, 326).unwrap();
        assert!(screen.foe_people.is_empty());
    }

    /// A BIRD KEEPER's battle is drawn by the bird keeper's model, not the Rocker's picture the person walks as; a BUG CATCHER's (a class with no model
    /// of its own) is still the person's.
    #[test]
    fn a_trainer_of_a_class_with_a_model_of_its_own_is_drawn_as_that_class_in_battle() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route13");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        field.actors.load(&firered_native_prototype::actors::Data::source(), "route13", &session.state, &[]).unwrap();
        let rocker = field.actors.actors.iter().find(|a| a.object.script == "Route13_EventScript_Sebastian" && a.present).map(|a| a.object.local_id).expect("Sebastian");
        field.selected = rocker;
        let number = session.data.trainers.iter().find(|(_, t)| t.key == "TRAINER_BIRD_KEEPER_SEBASTIAN").map(|(n, _)| n.parse::<u16>().unwrap()).unwrap();
        start_trainer_battle(&mut field, &mut screen, &mut session, number).unwrap();
        assert_eq!(screen.trainer_graphics.as_deref(), Some("OBJ_EVENT_GFX_ROCKER"));
        assert_eq!(screen.foe_specs(), ["TRAINER_PIC_BIRD_KEEPER", "OBJ_EVENT_GFX_ROCKER"]);
        assert_eq!(firered_native_prototype::people_models::pic_key(screen.foe_specs()[0]), Some("tr0043_00_birdkeeper"));
        // A BUG CATCHER of Route 1: the person's picture first, as before.
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        field.actors.load(&firered_native_prototype::actors::Data::source(), "route1", &session.state, &[]).unwrap();
        let boy = field.actors.actors.iter().find(|a| a.object.graphics == "OBJ_EVENT_GFX_BOY" && a.present).map(|a| a.object.local_id).expect("the boy of Route 1");
        field.selected = boy;
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.foe_specs(), ["OBJ_EVENT_GFX_BOY", "TRAINER_PIC_BUG_CATCHER"]);
    }

    /// 0.17.0 (D-521, D-533, MG-13b, MG-13f) through the real path of a trainer's battle: ERIKA's fight under MODERN with the KEY STONE
    /// in the bag has VILEPLUME (the last of her two Pokemon that share both of VENUSAUR's types) replaced by a level 29 VENUSAUR
    /// holding VENUSAURITE, the other side with a Key Stone, her team still three; with no KEY STONE, or under FireRed's own rules, her
    /// team is FireRed's (VICTREEBEL 29, TANGELA 24, VILEPLUME 29) and the other side has no Key Stone. GIOVANNI in the Hideout needs no
    /// Key Stone (MG-13a: the first Mega the player sees).
    #[test]
    pub(crate) fn a_leader_s_team_holds_its_stone_only_under_modern_and_with_the_key_stone() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let team = |screen: &super::super::battle_screen::Screen, field: &Field| -> Vec<(String, u16, Option<String>)> {
            std::iter::once(&screen.battle.mons[1]).chain(field.trainer_bench.iter()).map(|m| (m.kind_key(), m.level, m.held_item.clone())).collect()
        };
        let kinds = |t: &[(String, u16, Option<String>)]| t.iter().map(|m| (m.0.clone(), m.1)).collect::<Vec<_>>();
        for (trainer, modern, key, mega) in [(417u16, true, true, true), (417, true, false, false), (417, false, true, false), (348, true, false, true), (348, false, false, false)] {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            session.state.rules = Some(if modern { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() });
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
            if key {
                let item = firered_native_prototype::mega::KEY_STONE_ITEM;
                let firered_native_prototype::core::State { bag, events, .. } = &mut session.state;
                assert!(bag.add(&session.data, events, item, 1));
            }
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            let made = team(&screen, &field);
            let own = session.data.trainer(trainer).unwrap();
            assert_eq!(made.len(), own.party.len(), "trainer {trainer}: the team is never larger");
            assert_eq!(screen.battle.mega_opponent_has_key_stone(), mega, "trainer {trainer} modern {modern} key {key}");
            let stones: Vec<_> = made.iter().filter(|m| m.2.as_deref().is_some_and(firered_native_prototype::mega::is_stone)).collect();
            if mega && trainer == 417 {
                assert_eq!(kinds(&made), [("victreebel".to_string(), 29), ("tangela".to_string(), 24), ("venusaur".to_string(), 29)]);
                assert_eq!(stones, [&("venusaur".to_string(), 29, Some("ITEM_VENUSAURITE".to_string()))]);
            } else if trainer == 417 {
                assert_eq!(kinds(&made), [("victreebel".to_string(), 29), ("tangela".to_string(), 24), ("vileplume".to_string(), 29)]);
                assert!(stones.is_empty(), "FireRed's own team holds no stone");
            } else if mega {
                assert_eq!(kinds(&made), [("onix".to_string(), 25), ("rhyhorn".to_string(), 24), ("kangaskhan".to_string(), 29)]);
                assert_eq!(stones.len(), 1);
                assert_eq!(made[2].2.as_deref(), Some("ITEM_KANGASKHANITE"), "GIOVANNI's own KANGASKHAN holds it, with no Key Stone in the player's bag");
            } else {
                assert!(stones.is_empty());
            }
        }
    }

    /// BUG-5e1a7bd4 (battle_scripts_1.s 2930-2937, field_screen_effect.c states 4-6): the money and "whited out!" are said IN the battle,
    /// the field then says only where he scurried to, on black; after a poison faint they are said where he fell and only the last
    /// page moves him.
    #[test]
    fn a_lost_battle_says_its_money_in_the_battle_and_the_way_home_on_black() {
        use firered_native_prototype::{Cell, Input};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        session.state.player_name = Some("ASH".to_string());
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        field.waiting = Some(Host::TrainerBattle { mode: 0, trainer: 102, flags: 0 });
        field.trainer_bench.clear();
        screen.battle.winner = Some(1);
        let sum = firered_native_prototype::money(session.state.whiteout_money_loss());
        say_battle_end(&mut field, &mut screen, &session);
        let at = |p: &str| screen.battle.log.iter().position(|l| l.starts_with(p));
        let (paid, out) = (at(&format!("ASH paid {sum} as the prize")), at("ASH whited out!"));
        assert!(at("ASH lost against") < paid && paid < out && paid.is_some(), "{:?}", screen.battle.log);
        let start = |world: &firered_native_prototype::World| {
            let mut game = firered_native_prototype::Game::new(world, "route1");
            game.position = Cell(12, 30);
            Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: Input::default(),
                moving: false,
                dirty: false,
            }
        };
        let mut simulation = start(&world);
        let Session { data, state, .. } = &mut session;
        let (pages, problem) = white_out(&mut simulation, state, data, &mut field, Lost::Trainer);
        assert_eq!(problem, None);
        assert!(pages.len() == 1 && pages[0].starts_with("ASH scurried") && pages[0].contains("POKéMON from further harm") && !pages[0].contains("Pok"), "{pages:?}");
        assert!(field.fade.is_held() && field.fade.overlay() == (false, 1.), "black from the first");
        assert!(simulation.went_through, "the way-through's dark waits for the room that is moved to");
        assert!(field.fade.cover_z() < 100, "the line on black is over the black");
        assert_ne!(simulation.game.map, "route1", "moved behind the black");
        // The line read: the room fades in, and no word of the healer's scene is begun until it has (BUG-5e1a7c2d): MOM's at home
        // and the NURSE's at a POKéMON CENTER alike.
        for (home, script) in [(true, "EventScript_AfterWhiteOutMomHeal"), (false, "EventScript_AfterWhiteOutHeal")] {
            let wakes = |r: &firered_native_prototype::Respawn| r.map.as_deref().is_some_and(|m| (m == "home") == home && world.maps.iter().any(|x| x.id == m));
            state.respawn = 1 + world.respawns.iter().position(wakes).expect("a place to wake at") as u16;
            let (mut field, mut simulation) = (Field::new(0), start(&world));
            let (_, problem) = white_out(&mut simulation, state, data, &mut field, Lost::Trainer);
            assert_eq!((problem, field.after_whiteout.as_deref()), (None, Some(script)));
            for _ in 0..3 {
                after_whiteout_scene(&mut field, &mut simulation);
                assert!(field.fade.active() && simulation.game.pending_script.is_none() && field.after_whiteout.is_some(), "{script} waits for the fade");
            }
            field.fade.tick(600.);
            // (and for the dark of the way through, while the room is not drawn)
            simulation.game.fade_done = false;
            after_whiteout_scene(&mut field, &mut simulation);
            assert!(simulation.game.pending_script.is_none(), "{script} waits for the room");
            simulation.game.fade_done = true;
            after_whiteout_scene(&mut field, &mut simulation);
            assert!(simulation.game.pending_script.is_some() && field.after_whiteout.is_none() && !field.fade.active(), "then {script} runs");
        }
        // Poisoned to the last: said where he fell, and only the last page takes him home.
        let (mut field, mut simulation) = (Field::new(0), start(&world));
        let (pages, _) = white_out(&mut simulation, state, data, &mut field, Lost::Poison);
        assert!(pages.len() > 2 && !field.fade.is_held() && simulation.game.map == "route1", "{pages:?}");
        let last = pages.len() - 1;
        simulation.game.dialogue = Some(("Poison".into(), pages, 0));
        whiteout_arrives(&mut field, &mut simulation);
        assert_eq!(simulation.game.map, "route1");
        simulation.game.dialogue.as_mut().unwrap().2 = last;
        whiteout_arrives(&mut field, &mut simulation);
        assert!(simulation.game.map != "route1" && field.fade.is_held());
    }

    /// The battle's end in FireRed's words (say_battle_end): a trainer beaten says "Player defeated\n{class} {name}!" and
    /// the prize line, once; in the first battle OAK's lesson follows; a loss says the player is out of usable POKéMON
    /// and whom they lost against; an early rival's loss in the first battle has OAK pay.
    #[test]
    fn the_battle_end_is_said_in_firered_s_words() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let start = |trainer: u16, mode: u8| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
            // A save whose player chose a name of his own: every line says it, never "RED" or "Player".
            session.state.player_name = Some("ASH".to_string());
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            field.waiting = Some(Host::TrainerBattle { mode, trainer, flags: 0 });
            field.trainer_bench.clear();
            (field, screen, session)
        };
        let said = |screen: &super::super::battle_screen::Screen, line: &str| screen.battle.log.iter().any(|l| l == line);
        // Won against BUG CATCHER RICK: the defeat line and the prize, once.
        let (mut field, mut screen, session) = start(102, 0);
        screen.battle.winner = Some(0);
        say_battle_end(&mut field, &mut screen, &session);
        say_battle_end(&mut field, &mut screen, &session);
        let prize = session.data.trainer(102).unwrap().prize();
        assert!(said(&screen, "ASH defeated\nBUG CATCHER RICK!"), "{:?}", screen.battle.log);
        let got = format!("ASH got {}\nfor winning!", firered_native_prototype::money(prize));
        assert_eq!(screen.battle.log.iter().filter(|l| **l == got).count(), 1, "{:?}", screen.battle.log);
        assert!(!said(&screen, "OAK: Hm! Excellent!"));
        // The first battle (the Oak-lab rival) won: OAK's lesson after the prize.
        let (mut field, mut screen, session) = start(326, 9);
        screen.battle.winner = Some(0);
        say_battle_end(&mut field, &mut screen, &session);
        let at = |screen: &super::super::battle_screen::Screen, p: &str| screen.battle.log.iter().position(|l| l.starts_with(p));
        assert!(at(&screen, "ASH got ").is_some() && at(&screen, "ASH got ") < at(&screen, "OAK: Hm! Excellent!"), "{:?}", screen.battle.log);
        // Lost against RICK: out of usable POKéMON, then whom to.
        let (mut field, mut screen, session) = start(102, 0);
        screen.battle.winner = Some(1);
        say_battle_end(&mut field, &mut screen, &session);
        assert!(said(&screen, "ASH is out of\nusable POKéMON!") && said(&screen, "ASH lost against\nBUG CATCHER RICK!"), "{:?}", screen.battle.log);
        // The first battle lost: OAK pays (his last page), no whiteout line.
        let (mut field, mut screen, session) = start(326, 9);
        screen.battle.winner = Some(1);
        say_battle_end(&mut field, &mut screen, &session);
        assert!(said(&screen, "However, since you had no warning\nthis time, I'll pay for you."), "{:?}", screen.battle.log);
        assert!(!said(&screen, "ASH is out of\nusable POKéMON!"));
    }

    /// The victory scene from the player's win (#408's rest): the won trainer battle's own end lines (say_battle_end), turned into
    /// beats and played with presses: the camera cuts to the beaten trainer at "Player defeated ...", and the prize counts up from
    /// 0 to FireRed's prize (Trainer::prize) on the way, a press during the count not passing it.
    #[test]
    fn a_won_trainer_battle_shows_the_beaten_trainer_and_counts_the_prize_up() {
        use super::super::battle_director::{Beat, Player, View, turn_beats};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        field.waiting = Some(Host::TrainerBattle { mode: 0, trainer: 102, flags: 0 });
        field.trainer_bench.clear();
        screen.battle.events.clear();
        screen.battle.winner = Some(0);
        say_battle_end(&mut field, &mut screen, &session);
        let prize = session.data.trainer(102).unwrap().prize();
        let mut beats = vec![Beat::View(View::Versus)];
        beats.extend(turn_beats(&screen.battle.events, true, "", false));
        let mut p = Player::default();
        p.begin(beats);
        let dt = 1. / 60.;
        let (mut viewed, mut counted) = (false, Vec::<String>::new());
        for frame in 0..4000 {
            // A press every half second, one frame long.
            p.step(dt, frame % 30 == 29, false);
            viewed |= p.view == Some(View::Beaten);
            // What the message box shows (a picture of the run found it still on "Player defeated ...").
            let boxed = p.box_line();
            if let Some(l) = Some(boxed.as_str()).filter(|l| l.contains("for winning!")) {
                if counted.last().map(String::as_str) != Some(l) {
                    counted.push(l.to_string());
                }
            } else if !counted.is_empty() {
                break;
            }
        }
        assert!(viewed, "the camera cut to the beaten trainer");
        let money = firered_native_prototype::money;
        assert!(counted.first() != counted.last() && counted[0].len() <= counted[1].len(), "it starts below the prize: {counted:?}");
        assert_eq!(counted.last(), Some(&format!("RED got {}\nfor winning!", money(prize))), "{counted:?}");
        assert!(counted.len() > 3, "it counts, not jumps: {counted:?}");
    }

    /// E-1d part 1: the Oak-lab rival battle (trainers 326-328) starts as FireRed's first battle and plays on the
    /// engine: the player's first damaging move is followed by OAK's own line, not today's rules' words.
    #[test]
    fn the_oak_lab_rival_battle_is_the_first_battle_on_the_engine() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        check_first_battle(&world).unwrap();
    }

    /// E-1b HEAL BELL and AROMATHERAPY (#97's read): the slots the engine cured lose their status in the team, the one
    /// in battle goes back with the battle's own state; the record is cleared, so the battle's end may run it again.
    #[test]
    fn a_party_cure_reaches_the_team() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for _ in 0..2 {
            let mut mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            mon.status = 1 << 3;
            session.state.party.push(mon);
        }
        let mut field = Field::new(0);
        field.wild_party_slot = 0;
        let mut screen = super::super::battle_screen::Screen::new(false);
        screen.battle.party_healed = [0b11, 0];
        party_heal_back(&mut field, &mut screen.battle, &mut session.state);
        assert_eq!((session.state.party[0].status, session.state.party[1].status, screen.battle.party_healed), (1 << 3, 0, [0, 0]));
    }

    /// A two-Pokémon trainer (Bug Catcher Rick: Weedle, Caterpie; BL-2951) sends in the second when the
    /// first faints, and only the last one fainting wins the battle.
    #[test]
    fn a_trainer_sends_in_the_next_pokemon_and_only_the_last_faint_wins() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.battle.mons[1].species.to_uppercase(), "WEEDLE");
        assert_eq!(field.trainer_bench.len(), 1);
        screen.battle.mons[1].hp = 0;
        screen.battle.winner = Some(0);
        // The rules' own faint line (resolve_faint: FireRed's sText_TargetFainted).
        let line = screen.battle.fainted_line(1);
        screen.battle.say(line, Some("STRINGID_TARGETFAINTED"));
        next_foe(&mut field, &mut screen, &mut session, false);
        assert_eq!(screen.battle.winner, None);
        assert!(screen.battle.log.iter().any(|l| l == "Foe WEEDLE\nfainted!"), "{:?}", screen.battle.log);
        assert!(screen.battle.log.iter().any(|l| l == "BUG CATCHER RICK sent out CATERPIE!"), "{:?}", screen.battle.log);
        assert!(session.state.pokedex.seen(session.data.ids["SPECIES_CATERPIE"]));
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, false);
        assert_eq!(screen.battle.winner, Some(0), "the last one fainting wins");
    }

    #[test]
    fn a_trainer_s_whole_team_is_known_from_the_battle_s_start() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.active = true;
        let mut team: Vec<String> = field.trainer_bench.iter().chain([&screen.battle.mons[1]]).map(|m| m.kind_key()).collect();
        assert!(team.len() > 1, "a trainer with more than one");
        team.sort();
        team.dedup();
        let mut known = field.foe_kinds(&screen);
        known.sort();
        known.dedup();
        assert_eq!(known, team);
        screen.active = false;
        assert!(field.foe_kinds(&screen).is_empty(), "none outside a battle");
    }

    /// E-1b SPIKES (#98's read): the trainer's next Pokemon fainting on SPIKES as it comes in takes the faint path: with
    /// no one left on the bench the battle is won.
    #[test]
    fn a_pokemon_fainting_on_spikes_as_it_comes_in_is_a_faint() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.spikes[1] = 3;
        screen.battle.hazard_order[1].push("spikes".into());
        field.trainer_bench[0].hp = 1;
        let first = screen.battle.mons[1].name.clone();
        screen.battle.mons[1].hp = 0;
        screen.battle.winner = Some(0);
        screen.battle.say(format!("{first} fainted. You won!"), None);
        next_foe(&mut field, &mut screen, &mut session, false);
        assert_eq!(screen.battle.mons[1].species.to_uppercase(), "CATERPIE");
        assert_eq!((screen.battle.mons[1].hp, screen.battle.winner), (0, Some(0)), "{:?}", screen.battle.log);
        assert!(screen.battle.log.iter().any(|l| l.contains("hurt by SPIKES")), "{:?}", screen.battle.log);
    }

    /// D-275 held items: a trainer's Pokemon comes into battle holding the item its party gives it
    /// (CreateNPCTrainerParty, trainer_parties.h heldItem). RICK's WEEDLE is given a BLACK BELT here for the test.
    #[test]
    fn a_trainer_s_pokemon_holds_its_item() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let belt = session.data.ids["ITEM_BLACK_BELT"];
        session.data.trainers.get_mut("102").unwrap().party[0].3 = belt;
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        assert_eq!(screen.battle.mons[1].held_item.as_deref(), Some("ITEM_BLACK_BELT"));
        assert_eq!(field.trainer_bench[0].held_item, None, "CATERPIE holds nothing");
    }

    /// ROAR and WHIRLWIND (the planning ruling of 2026-11-30, point 2): a forced switch writes the one that left back
    /// to its party slot exactly as a switch made in the battle's own flow does (one write-back, Mon::sync_to_pokemon):
    /// the same party record either way, and the one dragged in is the one in battle. On the trainer's side the one
    /// that left goes back on the bench in its party place and the dragged-in one leaves the bench.
    /// S-2: GetLeadMonFriendship's seven bands and Daisy's massage (FireRed's numbers).
    #[test]
    fn the_lead_s_friendship_bands_and_daisy_s_massage() {
        let bands: Vec<u16> = [0, 1, 49, 50, 99, 100, 149, 150, 199, 200, 254, 255].map(friendship_band).to_vec();
        assert_eq!(bands, [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6]);
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        let start = mon.friendship;
        massage(&session.data, &mut mon);
        assert_eq!(mon.friendship, start + 3);
        mon.held_item = session.data.ids["ITEM_SOOTHE_BELL"];
        mon.poke_ball = session.data.ids["ITEM_LUXURY_BALL"];
        massage(&session.data, &mut mon);
        assert_eq!(mon.friendship, start + 3 + 4 + 1);
        mon.friendship = 254;
        massage(&session.data, &mut mon);
        assert_eq!(mon.friendship, 255);
    }
    /// What a script lit ends with it, in the one place every end goes through (`Field::stop`: the script's end, an early end, "I'm stuck"):
    /// the PC's screen is dark again.
    #[test]
    fn what_a_script_lit_goes_dark_with_it_in_one_place() {
        let mut field = Field::new(0);
        field.pc.turn_on(firered_native_prototype::Cell(11, 2), firered_native_prototype::NORTH);
        for _ in 0..60 {
            field.pc.tick();
        }
        assert!(field.pc.lit());
        field.stop();
        assert!(!field.pc.lit() && field.pc.cell.is_none());
    }
    /// Y-11: a script the runner cannot finish ends safely: what it did stays done, the player is free, one plain
    /// line is shown and the script is not started again on this map.
    #[test]
    fn a_script_that_cannot_finish_ends_safely_keeping_what_it_did() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut field = Field::new(0);
        field.script_label = "PalletTown_EventScript_Test".into();
        field.before = Some(session.state.clone());
        // What the script did before it stopped: a flag set and money paid.
        session.state.events.flag_set(0x2a0);
        let money = session.state.money;
        session.state.add_money(50);
        game.script_locked = true;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-end-early-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        firered_native_prototype::crash_log::set_dir(&dir);
        end_early(&mut field, &session, &mut game, "Unported original command signmsg");
        let log = std::fs::read_to_string(dir.join(firered_native_prototype::crash_log::FILE)).unwrap_or_default();
        assert!(log.contains("script ended early") && log.contains("PalletTown_EventScript_Test") && log.contains("Unported original command signmsg") && log.contains("pallet"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(session.state.events.flag_get(0x2a0) && session.state.money == money + 50, "kept");
        assert!(!game.script_locked && !field.active() && field.before.is_none());
        assert_eq!(game.dialogue.as_ref().map(|d| d.1.clone()), Some(vec![ENDS_EARLY.to_string()]));
        assert!(field.blocked.contains("PalletTown_EventScript_Test"));
    }
    /// Review row 10: when the player's Pokemon faints in a WILD battle and another can go on, FireRed asks "Use next POKéMON?"
    /// (BattleScript_HandleFaintedMon; a trainer's battle goes straight to the party screen). YES opens the party screen
    /// (one Pokemon left too), NO tries to run: away when it can, else "Can't escape!" and the party screen.
    #[test]
    fn a_wild_faint_asks_use_next_pokemon() {
        use super::super::battle_screen::{Action, UseNext, USE_NEXT_LINE};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // `others`: how many Pokemon can still go on; `speeds`: the fainted one's speed and the foe's.
        let setup = |others: usize, speeds: (u16, u16), wild: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for _ in 0..=others {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            session.state.party[0].hp = 0;
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            screen.integrated = true;
            screen.battle = firered_native_prototype::battle::Battle::new(&screen.data, 5);
            screen.battle.begin().unwrap();
            screen.battle.is_wild = wild;
            screen.battle.mons[0].hp = 0;
            screen.battle.mons[0].stats[3] = speeds.0;
            screen.battle.mons[1].stats[3] = speeds.1;
            screen.battle.winner = Some(1);
            (field.wild_party_slot, field.participants) = (0, 1);
            team_in_battle(&mut field, &mut screen, &mut session);
            (field, screen, session)
        };
        // Wild, two others: the question first, the line said, the party screen not yet open.
        let (mut field, mut screen, mut session) = setup(2, (50, 50), true);
        assert!(matches!(screen.use_next, Some(UseNext { answer: None, cursor: 0, .. })), "{:?}", screen.use_next);
        assert!(screen.team.is_none() && screen.battle.winner.is_none());
        assert_eq!(screen.battle.log.last().map(String::as_str), Some(USE_NEXT_LINE));
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.use_next.is_some() && screen.team.is_none(), "it waits for the answer");
        // YES: the party screen, no way back.
        screen.act(Action::UseNext(true), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| t.forced), "YES opens the party screen");
        // The one Pokemon left asks too, and YES opens the party screen: nothing is sent until one is picked.
        let (mut field, mut screen, mut session) = setup(1, (50, 50), true);
        assert!(screen.use_next.is_some());
        screen.act(Action::UseNext(true), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.team.as_ref().is_some_and(|t| t.forced), "YES opens the party screen for the only one too");
        assert_eq!((field.wild_party_slot, screen.switch_to), (0, None), "nothing is sent yet");
        screen.act(Action::Slot(1), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((field.wild_party_slot, screen.team.is_none()), (1, true), "the picked one goes in");
        // With one left and no way to run, NO ends in the same party screen.
        let (mut field, mut screen, mut session) = setup(1, (1, 255), true);
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.team.as_ref().is_some_and(|t| t.forced) && field.wild_party_slot == 0);
        // NO, and it can run (as fast as the foe): the battle ends as RAN.
        let (mut field, mut screen, mut session) = setup(2, (60, 50), true);
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((screen.battle.winner, screen.battle.fled, screen.team.is_none()), (Some(2), true, true));
        assert_eq!(screen.battle.log.last().map(String::as_str), Some("Got away safely!"));
        // NO, and it cannot (far slower, no tries yet): FireRed's line, then the party screen.
        let (mut field, mut screen, mut session) = setup(2, (1, 255), true);
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.battle.log.iter().any(|l| l == "Can't escape!"), "{:?}", screen.battle.log);
        assert!(screen.battle.winner.is_none() && screen.team.as_ref().is_some_and(|t| t.forced), "the party screen follows");
        // A trainer's battle never asks (running is not FireRed's option there): straight to the party screen.
        let (_, screen, _) = setup(2, (50, 50), false);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| t.forced));
        // With one left too: the party screen, nothing sent until it is picked.
        let (mut field, mut screen, mut session) = setup(1, (50, 50), false);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| t.forced), "a trainer's battle, one left");
        assert_eq!((field.wild_party_slot, screen.switch_to), (0, None), "nothing is sent yet");
        screen.act(Action::Slot(1), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((field.wild_party_slot, screen.team.is_none()), (1, true), "the picked one goes in");
    }
    /// The YES/NO question has one scheme (FireRed's yes/no box): the cursor starts on YES, left/right (D-pad) moves it, A (Space)
    /// answers the lit one, B (Shift) is always NO; no A/B glyph sits on the buttons and the message holds no controls. Through the
    /// real `controls` system: with the cursor on NO, A answers NO; on YES, A answers YES; B answers NO from YES.
    #[test]
    fn a_on_the_lit_answer_gives_that_answer_and_b_is_always_no() {
        use super::super::battle_screen::{controls, Screen, UseNext};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let ask = |cursor: usize, key: KeyCode| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let session = Session::open(Default::default(), false, &mut game, &world);
            let mut screen = Screen::new(false);
            screen.active = true;
            screen.use_next = Some(UseNext { cursor, answer: None, first: 1, shift: true });
            let mut app = App::new();
            app.insert_resource(screen)
                .insert_resource(Preferences::load(Default::default()))
                .insert_resource(super::super::battle_director::Director::default())
                .insert_resource(session)
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, controls);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            app.update();
            app.world().resource::<Screen>().use_next.as_ref().and_then(|u| u.answer)
        };
        assert_eq!(ask(1, KeyCode::Space), Some(false), "A with the cursor on NO answers NO");
        assert_eq!(ask(0, KeyCode::Space), Some(true), "A with the cursor on YES answers YES");
        assert_eq!(ask(0, KeyCode::ShiftLeft), Some(false), "B is always NO");
    }
    #[test]
    fn a_forced_switch_writes_back_as_a_chosen_one() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let run = |dragged: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for _ in 0..2 {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
            team_in_battle(&mut field, &mut screen, &mut session);
            assert_eq!((screen.battle.party_order[0].len(), screen.battle.party_order[1].len()), (2, 2), "both parties in order");
            // The one in battle took a hit and spent PP.
            screen.battle.mons[0].hp -= 3;
            screen.battle.mons[0].pp[0] -= 1;
            if dragged {
                // As the engine's switchindataupdate leaves it: the one that left in its party place, the other in.
                let incoming = screen.battle.party_order[0][1].clone();
                screen.battle.party_order[0][0] = screen.battle.mons[0].clone();
                screen.battle.enter(0, incoming);
                screen.battle.party_active[0] = 1;
                screen.battle.forced_switch[0] = Some(1);
            } else {
                screen.switch_to = Some((1, true));
            }
            team_in_battle(&mut field, &mut screen, &mut session);
            // Each run opens its own save with its own trainer id: that number is set aside, the rest compared.
            let mut out = session.state.party[0].clone();
            out.ot_id = 0;
            (format!("{out:?}"), field.wild_party_slot, screen.party_slot, screen.battle.forced_switch)
        };
        let (forced, chosen) = (run(true), run(false));
        assert_eq!(forced.0, chosen.0, "one write-back: the same party record");
        assert_eq!((forced.1, forced.2, forced.3), (1, 1, [None, None, None, None]));
        assert_eq!((chosen.1, chosen.2), (1, 1));
        // The trainer's side: RICK's CATERPIE dragged in (party index 1), WEEDLE back on the bench in its place.
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        team_in_battle(&mut field, &mut screen, &mut session);
        let first = screen.battle.mons[1].species.clone();
        let incoming = screen.battle.party_order[1][1].clone();
        screen.battle.party_order[1][0] = screen.battle.mons[1].clone();
        screen.battle.enter(1, incoming);
        screen.battle.party_active[1] = 1;
        screen.battle.forced_switch[1] = Some(1);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!((field.trainer_active_index, field.trainer_bench_index.iter().copied().collect::<Vec<_>>()), (1, vec![0]));
        assert_eq!(field.trainer_bench[0].species, first);
        assert_eq!(screen.battle.party_order[1][1].species, screen.battle.mons[1].species, "the order is rebuilt with it in battle");
    }

    /// Held items part 5 (D-275), Cmd_getexp case 2 on the field's side: a team member on the bench that holds an EXP.
    /// SHARE gets the holders' share (gExpShareExp) without having fought, x1.5 in a trainer battle, with its line; one
    /// that neither fought nor holds one gets nothing. The bench's holders are counted for the battle (keep_parties).
    /// Outside the engine's battles (exp_items false) the item gives nothing.
    #[test]
    fn an_exp_share_on_the_bench_gets_the_holders_share() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let run = |items: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for _ in 0..3 {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            session.state.party[1].held_item = session.data.ids["ITEM_EXP_SHARE"];
            // The EXP. SHARE row OFF (FireRed original): the held item, FireRed's way (D-297 ES-3).
            session.state.rules = Some(firered_native_prototype::core::Rules::firered());
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
            team_in_battle(&mut field, &mut screen, &mut session);
            assert_eq!((screen.battle.benched_standing, screen.battle.bench_exp_shares), (0, 1), "one holder on the bench");
            let before: Vec<u32> = session.state.party.iter().map(|m| m.experience).collect();
            (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items) = (10, 6, items);
            screen.battle.winner = Some(0);
            team_in_battle(&mut field, &mut screen, &mut session);
            let gained: Vec<u32> = session.state.party.iter().zip(before).map(|(m, b)| m.experience - b).collect();
            (gained[1], gained[2], screen.battle.log.clone())
        };
        let (holder, other, log) = run(true);
        assert_eq!((holder, other), (9, 0), "6 x1.5 for the holder; nothing for the one that neither fought nor holds");
        assert!(log.iter().any(|l| l.ends_with("gained\n9 EXP. Points!")), "{log:?}");
        assert_eq!(run(false).0, 0, "not the engine's battle: no item");
    }

    /// D-297 ES-2, ES-3, ES-4: with the EXP. SHARE row ON, a team of five with one battling gives the two others standing
    /// below level 100 half of a battler's EXP. and the EVs, with one line; a fainted one and a level 100 one get
    /// nothing; a held EXP. SHARE does nothing. OFF and no item held: only the one that battled gains.
    #[test]
    pub(crate) fn the_exp_share_row_shares_with_the_whole_team() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let run = |on: bool| {
            let mut game = firered_native_prototype::Game::new(&world, "route1");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            for level in [8, 8, 8, 8, 100] {
                let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, level, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                session.state.party.push(mon);
            }
            session.state.party[2].held_item = session.data.ids["ITEM_EXP_SHARE"];
            session.state.party[3].hp = 0;
            let rules = if on { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() };
            session.state.rules = Some(rules);
            let mut field = Field::new(0);
            let mut screen = super::super::battle_screen::Screen::new(false);
            start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
            team_in_battle(&mut field, &mut screen, &mut session);
            assert_eq!(screen.battle.team_share, on);
            assert_eq!(screen.battle.bench_exp_shares, u32::from(!on), "the held one counts only under OFF");
            let before: Vec<(u32, [u8; 6])> = session.state.party.iter().map(|m| (m.experience, m.evs)).collect();
            (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items) = (10, 0, true);
            screen.battle.winner = Some(0);
            team_in_battle(&mut field, &mut screen, &mut session);
            let gained: Vec<u32> = session.state.party.iter().zip(&before).map(|(m, b)| m.experience - b.0).collect();
            let evs: Vec<u8> = session.state.party.iter().zip(&before).map(|(m, b)| m.evs.iter().sum::<u8>() - b.1.iter().sum::<u8>()).collect();
            (gained, evs, screen.battle.log.clone())
        };
        let (gained, evs, log) = run(true);
        // Slot 0 battled (credited by the battle itself); 1 and 2 share: (10 x1.5) / 2 = 7; 3 fainted, 4 is level 100.
        assert_eq!(gained[1..], [7, 7, 0, 0], "{log:?}");
        assert!(evs[1] > 0 && evs[2] > 0 && evs[3] == 0 && evs[4] == 0, "{evs:?}");
        assert_eq!(log.iter().filter(|l| *l == TEAM_SHARE_LINE).count(), 1, "{log:?}");
        assert!(!log.iter().any(|l| l.contains("gained 7 experience")), "one line for the rest, not one each");
        let (gained, _, log) = run(false);
        assert_eq!(gained[1..], [0, 0, 0, 0], "OFF, the holder's share 0 here: nobody else gains");
        assert!(!log.iter().any(|l| l == TEAM_SHARE_LINE));
    }

    /// The Modern EXP. SHARE line waits for A (the owner, 12-05): its id is a page id, so the battle director makes it a page that holds for
    /// the button, not a line that passes by itself.
    #[test]
    fn the_exp_share_line_waits_for_a() {
        assert!(firered_native_prototype::engine::waits_for_button(TEAM_SHARE_ID));
        assert!(TEAM_SHARE_ID.starts_with("MODERN_"), "not one of FireRed's ids");
    }

    /// BL-3234: a team member that did not battle and grows a level from the team's share is told of, in FireRed's own
    /// line, after the one line for the rest of the team.
    #[test]
    fn a_level_gained_from_the_teams_share_has_its_line() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for level in [8, 8] {
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, level, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
        }
        // One point short of level 9.
        let growth = session.data.species[&4].growth;
        session.state.party[1].experience = session.data.experience[growth][9] - 1;
        session.state.rules = Some(firered_native_prototype::core::Rules::modern());
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        team_in_battle(&mut field, &mut screen, &mut session);
        (screen.battle.exp_share, screen.battle.exp_share_holder, screen.battle.exp_items) = (10, 0, true);
        screen.battle.winner = Some(0);
        team_in_battle(&mut field, &mut screen, &mut session);
        let log = screen.battle.log.clone();
        assert_eq!(session.state.party[1].level, 9, "{log:?}");
        let shared = log.iter().position(|l| l == TEAM_SHARE_LINE).expect("the one line for the rest of the team");
        let grew = log.iter().position(|l| l == "CHARMANDER grew to\nLV. 9!").unwrap_or_else(|| panic!("no line for the level: {log:?}"));
        assert!(shared < grew, "{log:?}");
    }

    /// BATTLE STYLE SHIFT (N-7): with another healthy Pokémon, FireRed's order (BattleScript_FaintedMonTryChoose): the foe's fainted
    /// line, then "X is about to use Y." and "Will RED change POKéMON?", then a YES/NO box (Cmd_yesnobox); the party screen opens only
    /// on YES (and may be left again), NO lets the trainer's next one in with the battler kept. With one Pokémon, no question; under
    /// BATTLE STYLE SET (`shift` false) none either. The question is the player's option, the same under every preset.
    #[test]
    fn shift_asks_before_the_trainer_s_next_pokemon() {
        use super::super::battle_screen::Action;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for _ in 0..2 {
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
        }
        let mut field = Field::new(0);
        let mut screen = super::super::battle_screen::Screen::new(false);
        screen.integrated = true;
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        screen.battle.say("Foe WEEDLE
fainted!", None);
        next_foe(&mut field, &mut screen, &mut session, true);
        // The lines come after the fainted line, in FireRed's order, and nothing is open yet: the party screen waits for YES.
        let log = screen.battle.log.clone();
        let fainted = log.iter().position(|l| l.contains("fainted!")).expect("the fainted line");
        let about = log.iter().position(|l| l == "BUG CATCHER RICK is about to use CATERPIE.").unwrap_or_else(|| panic!("{log:?}"));
        let will = log.iter().position(|l| l.starts_with("Will ") && l.ends_with("change POKéMON?")).unwrap_or_else(|| panic!("{log:?}"));
        assert!(fainted < about && about < will, "{log:?}");
        assert!(screen.team.is_none() && field.trainer_bench.len() == 1, "no party screen before the answer");
        assert!(screen.use_next.as_ref().is_some_and(|u| u.shift && u.answer.is_none()), "{:?}", screen.use_next);
        // Unanswered, the foe's next one does not come in.
        team_in_battle(&mut field, &mut screen, &mut session);
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(field.trainer_bench.len() == 1 && screen.team.is_none(), "it waits for the answer");
        // NO: the battler stays, the trainer's next one is sent in.
        let slot = field.wild_party_slot;
        screen.act(Action::UseNext(false), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(screen.team.is_none() && screen.use_next.is_none() && field.trainer_bench.is_empty());
        assert_eq!(field.wild_party_slot, slot, "NO keeps the battler");
        assert!(screen.battle.log.iter().any(|l| l == "BUG CATCHER RICK sent out CATERPIE!"));
        // YES: the party screen opens, not forced; leaving it with no pick lets the next one in too.
        let mut field = Field::new(0);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, true);
        screen.act(Action::UseNext(true), &mut session);
        team_in_battle(&mut field, &mut screen, &mut session);
        assert!(screen.use_next.is_none() && screen.team.as_ref().is_some_and(|t| !t.forced) && field.trainer_bench.len() == 1);
        screen.team = None;
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(field.trainer_bench.is_empty());
        // BATTLE STYLE SET: no question; the next one comes in at once.
        let mut field = Field::new(0);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, false);
        assert!(screen.use_next.is_none() && screen.team.is_none() && field.trainer_bench.is_empty());
        // With only one Pokémon there is nothing to change to: no question.
        session.state.party.truncate(1);
        let mut field = Field::new(0);
        start_trainer_battle(&mut field, &mut screen, &mut session, 102).unwrap();
        screen.battle.winner = Some(0);
        next_foe(&mut field, &mut screen, &mut session, true);
        assert!(screen.use_next.is_none() && screen.team.is_none() && field.trainer_bench.is_empty());
    }

    /// CT-6a, CH-9, CH-11 (f): the CATCH FORMULA row sets the battle's formula (MODERN in the Modern preset, FIRERED in
    /// FireRed original); the kinds caught come from the POKeDEX; and a throw under each row uses its own formula: a
    /// critical capture (Modern's) is met with 300 kinds caught or more under MODERN and never under FIRERED, over the same
    /// seeds and the same foe.
    #[test]
    pub(crate) fn the_catch_formula_row_picks_the_formula_a_throw_uses() {
        use firered_native_prototype::battle::{Battle, Mon};
        use firered_native_prototype::core::Rules;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let data = firered_native_prototype::battle::Data::source();
        let pidgey = session.data.ids["SPECIES_PIDGEY"];
        assert_eq!(wild_catch_context(&session.data, &session.state, pidgey).unwrap().kinds_caught, 0, "none caught yet");
        for species in 1..=session.data.ids.values().copied().max().unwrap_or(0) {
            let _ = session.state.pokedex.set_caught(species, 0);
        }
        let kinds = session.state.pokedex.count(true, true);
        assert!(kinds > 300, "{kinds} kinds caught");
        let context = wild_catch_context(&session.data, &session.state, pidgey).unwrap();
        assert_eq!((context.kinds_caught, context.on_water), (kinds, false));
        let me = Mon::create_at_level(&data, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let mut near = Mon::create_at_level(&data, 3, 20, [31; 6], [0; 6], 0).unwrap();
        (near.hp, near.status) = (1, 2);
        // A thrown POKe BALL (4) at this foe, by Modern's catch formula (research catch-formula-modern.md CT-6b, CT-6d; battle.rs modern_shakes): the value
        // a = (3 most HP - 2 HP) * catch rate * the ball (4096 for a POKe BALL) / (3 most HP), times 10 / 10 for a level over 13 and 25 / 10 asleep;
        // the critical chance is floor(min(255, a / 4096) * P / 6) with P by the kinds caught (301 to 450: 1.5, 451 to 600: 2, over 600: 2.5), and the
        // capture is critical when the throw's first draw, taken modulo 256, is under it.
        let (max_hp, hp, catch_rate) = (u64::from(near.stats[0]), u64::from(near.hp), 80u64);
        let a = (3 * max_hp - 2 * hp) * catch_rate * 4096 / (3 * max_hp) * 10 * 25 / 100;
        assert!(a < 255 * 4096, "below the certain catch, so the critical draw is made: a = {a}");
        let p = match kinds {
            301..=450 => 1.5,
            451..=600 => 2.0,
            _ => 2.5,
        };
        let chance = ((a as f64 / 4096.0).min(255.0) * p / 6.0).floor() as u16;
        assert!(chance > 0, "MODERN has a chance at {kinds} kinds: {chance}");
        let criticals = |session: &mut Session, rules: Rules| -> Vec<(bool, bool)> {
            session.state.rules = Some(rules);
            (0..200u32)
                .map(|seed| {
                    let mut b = Battle::wild(&data, me.clone(), near.clone(), 80, seed);
                    set_catch_rules(&mut b, context, &session.state);
                    assert_eq!(b.modern_catch, rules.catch_formula());
                    let draw = b.rng.clone().next() % 256;
                    let _ = b.catch(4).unwrap();
                    (b.log.iter().any(|l| l == "A critical capture!"), draw < chance)
                })
                .collect()
        };
        // MODERN: each of the 200 throws is a critical capture exactly when its draw is under the chance.
        for (seed, (critical, expected)) in criticals(&mut session, Rules::modern()).into_iter().enumerate() {
            assert_eq!(critical, expected, "MODERN, seed {seed}: chance {chance} of 256");
        }
        assert!(criticals(&mut session, Rules::firered()).into_iter().all(|(critical, _)| !critical), "FIRERED: none");
        // The row alone: a Modern preset with FIRERED's catch is Custom.
        let custom = Rules { catch_formula: Some(false), ..Rules::modern() };
        assert_eq!(custom.preset(), firered_native_prototype::core::Preset::Custom);
        assert!(criticals(&mut session, custom).into_iter().all(|(critical, _)| !critical), "the row alone: FireRed's catch, no critical capture");
    }
}

#[cfg(test)]
mod button_wait_tests {
    use super::*;

    /// FireRed's waitmessage is not a button wait: only a script's wait for the button (or no wait) puts the wait mark and
    /// Continue on a line; a line held up by an effect, a sound or a cry shows neither.
    #[test]
    fn a_line_waits_for_a_button_only_where_the_script_does() {
        assert!(button_wait(None) && button_wait(Some(&Host::WaitMessage)) && button_wait(Some(&Host::WaitButton)));
        assert!(!button_wait(Some(&Host::WaitFieldEffect(FLDEFF_POKECENTER_HEAL))));
        assert!(!button_wait(Some(&Host::WaitCry)));
    }
}

/// Scripts that ask for a Pokemon, through the real path a player takes: A pressed facing the person (`Game::interact`, the one
/// function the A key calls), the field's own update system running FireRed's script, its specials opening the team screen as the
/// chooser (`special ChoosePartyMon`) and the trade's scene (`special DoInGameTradeScene`), and the keys of the screens being the
/// ones the player's presses reach (`Team::press`, `Evolution::advance_trade`). No window: the game's parts without the part that
/// draws them.
#[cfg(test)]
pub(crate) mod chooser_tests {
    use super::*;
    use super::super::evolution_screen::{self, Evolution};
    use super::super::team_screen::{self, Effect, Mode, Press, Team};
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

    /// FLAG_DID_MIMIEN_TRADE (include/constants/flags.h 609): REYLEY's trade has been done. FLAG_SYS_GAME_CLEAR (1378: SYS_FLAGS 0x800 + 0x2C):
    /// the game is cleared, which is when Daisy grooms (her script's first branch).
    const FLAG_DID_MIMIEN_TRADE: u16 = 0x248;
    const FLAG_SYS_GAME_CLEAR: u16 = 0x82c;

    /// What the player does at the chooser.
    #[derive(Clone, Copy)]
    pub(super) enum Pick {
        /// Down this many cards, then A.
        Slot(usize),
        /// B.
        Cancel,
        /// The Move Deleter: down `slot` cards and A at the chooser, then at the move chooser down `move_at` moves and A (B when None).
        Forget { slot: usize, move_at: Option<usize> },
    }

    /// Route 24 in the owner's state: the five trainers of NUGGET BRIDGE are beaten, nothing else (the camper SHANE is not). The player steps onto
    /// the bridge's last cells with his own key, from the west and from the south, and the Rocket's scene (Route24_EventScript_RocketTrigger,
    /// BattleRocket) runs: the Nugget and its line, the offer, the ROCKET song (MUS_ENCOUNTER_ROCKET, 283) from the offer to the battle with the
    /// Rocket (trainer 356, the script's last step the field takes; the lines after it are run by the script trace in field.rs). The sound clock
    /// runs, as in the game. Returns what the player saw and heard, and whether the battle began.
    fn rocket_scene_from(start: Cell, key: Cell, free: bool, run: bool) -> (bool, Vec<String>, Vec<&'static str>, String, u16, bool) {
        // A PIKACHU leads the team and follows him, as the owner plays (follow_field.rs: drawn from the trail, it is no object on the map).
        let mut app = app_in("Route24", &[("PIKACHU", 12)], &[], &[]);
        let world = app.world().resource::<Simulation>().world.clone();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-route24-rocket-{}-{}-{}", firered_native_prototype::test_run_id(), start.0, start.1));
        std::fs::create_dir_all(dir.join("music")).unwrap();
        let rocket_song = super::super::music::encounter_file(283).unwrap();
        for f in [rocket_song, "battle_trainer"] {
            std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
        }
        app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
        app.insert_resource(super::super::music::Music::new(dir.clone(), true))
            .init_resource::<super::super::battle_director::Director>()
            .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
            .init_resource::<super::super::follow_field::Follow>()
            .init_resource::<super::super::follow_field::DayCareScene>()
            .add_systems(Update, super::super::follow_field::observe)
            .add_systems(Update, super::super::music::update.after(update));
        app.add_systems(Update, super::super::sound_device::advance);
        app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
        // The bridge's five trainers have been fought (none of them stops him), nobody else.
        {
            let probe = Field::new(0);
            let map = app.world().resource::<Simulation>().game.map.clone();
            for npc in &world.map(&map).npcs {
                if ["Ethan", "Reli", "Timmy", "Ali", "Cale"].iter().any(|n| npc.script == format!("Route24_EventScript_{n}")) {
                    let id = Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)).expect("a trainer");
                    app.world_mut().resource_mut::<Session>().state.events.flag_set(0x500 + id);
                }
            }
        }
        for _ in 0..30 {
            app.update();
        }
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.game.position = start;
            sim.game.facing = key;
            sim.game.motion = None;
            // Free movement is the way the game is played (main.rs `tick` calls the free controller every tick), the keys a vector.
            sim.free = firered_native_prototype::free::Controller::new(&sim.game);
            sim.free_active = free;
        }
        let mut lines: Vec<String> = Vec::new();
        let mut heard: Vec<&'static str> = Vec::new();
        let mut began = false;
        let mut sighted = String::new();
        for n in 0..3000u32 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.reset_all();
                if n % 4 == 0 {
                    keys.press(KeyCode::Space);
                }
            }
            {
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                let sim = &mut *sim;
                if free {
                    let Simulation { game, world, free, .. } = sim;
                    free.tick(game, world, [key.0 as f32, key.1 as f32], run, false);
                } else if !sim.game.script_locked && sim.game.pending_script.is_none() && sim.game.dialogue.is_none() {
                    sim.game.tick(&sim.world, Input { direction: Some(key), ..Default::default() });
                }
            }
            app.update();
            if sighted.is_empty() && app.world().resource::<Field>().sighting.is_some() {
                sighted = format!("a trainer's sighting began at frame {n} with the player at {:?}", app.world().resource::<Simulation>().game.position);
            }
            let line = app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at).cloned());
            if let Some(line) = line {
                if lines.last() != Some(&line) {
                    lines.push(line);
                }
            }
            let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
            if heard.last() != Some(&wanted) {
                heard.push(wanted);
            }
            if let Some(battle) = Some(app.world().resource::<super::super::battle_screen::Screen>()).filter(|b| b.active) {
                let _ = battle;
                began = true;
                break;
            }
        }
        // The player wins; the script goes on to its end (the defeat line, the Rocket's last words, the scene's variable), the player free.
        if began {
            {
                let mut battle = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
                battle.battle.winner = Some(0);
                battle.active = false;
            }
            for n in 0..3000u32 {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
                {
                    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                    keys.reset_all();
                    if n % 4 == 0 {
                        keys.press(KeyCode::Space);
                    }
                }
                app.update();
                let line = app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at).cloned());
                if let Some(line) = line {
                    if lines.last() != Some(&line) {
                        lines.push(line);
                    }
                }
                let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
                if heard.last() != Some(&wanted) {
                    heard.push(wanted);
                }
                let sim = app.world().resource::<Simulation>();
                if app.world().resource::<Field>().vm.is_none() && sim.game.pending_script.is_none() && !sim.game.script_locked && sim.game.dialogue.is_none() {
                    break;
                }
            }
            // The battle's song fades out for FadeOutMapMusic(5)'s eighty frames, then the map's (or the saved) song starts (script_music.rs).
            for _ in 0..300 {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
                app.update();
                let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
                if heard.last() != Some(&wanted) {
                    heard.push(wanted);
                }
            }
        }
        let sim = app.world().resource::<Simulation>();
        let free_again = app.world().resource::<Field>().vm.is_none() && sim.game.pending_script.is_none() && !sim.game.script_locked && sim.game.dialogue.is_none();
        let scene = app.world().resource::<Session>().state.events.var_get(0x406b).unwrap_or(0xffff);
        let because = format!("{sighted} | {}", app.world().resource::<Field>().ended_because);
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
        (began, lines, heard, because, scene, free_again)
    }

    #[test]
    fn route24_rocket_scene_from_the_bridge_to_the_battle_with_its_song() {
        let rocket_song = super::super::music::encounter_file(283).unwrap();
        for (what, start, key, free) in [("from the west", Cell(9, 15), Cell(1, 0), false), ("from the south", Cell(11, 16), Cell(0, -1), false), ("from the west, free", Cell(9, 15), Cell(1, 0), true), ("from the south, free", Cell(11, 16), Cell(0, -1), true), ("from the west, free, running", Cell(6, 15), Cell(1, 0), true), ("from the far south, along the bridge", Cell(11, 33), Cell(0, -1), false), ("from the far south, along the bridge, free", Cell(11, 33), Cell(0, -1), true)] {
            let (began, lines, heard, because, scene, free_again) = rocket_scene_from(start, key, free, what.ends_with("running"));
            assert!(began, "{what}: the Rocket's battle never began: {lines:?} {heard:?} {because}");
            assert!(lines.iter().any(|l| l.contains("RED received a NUGGET")), "{what}: {lines:?}");
            assert!(lines.iter().any(|l| l.contains("join TEAM ROCKET")), "{what}: {lines:?}");
            // The Rocket song is asked for after the offer and is what is wanted when the battle begins.
            assert!(heard.contains(&rocket_song), "{what}: MUS_ENCOUNTER_ROCKET was never asked for: {heard:?}");
            // After the battle: the Rocket's last words, the scene marked done (VAR_MAP_SCENE_ROUTE24 1), the player free; the map's own song is back.
            assert!(lines.iter().any(|l| l.contains("top leader in TEAM ROCKET")), "{what}: {lines:?}");
            assert_eq!((scene, free_again), (1, true), "{what}: the scene did not end: {lines:?} {heard:?}");
            assert_ne!(heard.last(), Some(&rocket_song), "{what}: the Rocket song stays after the scene: {heard:?}");
        }
    }

    /// A game standing on the map whose decomp name is `source` (a house, a town) with `team` (kind, level) and variables set.
    pub(super) fn app_in(source: &str, team: &[(&str, u8)], flags: &[u16], vars: &[(u16, u16)]) -> App {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let id = world.maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("{source} is not in the world")).id.clone();
        let mut game = Game::new(&world, &id);
        game.field_scripts = true;
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        for (kind, level) in team {
            let id = session.data.ids[&format!("SPECIES_{kind}")];
            let mon = Pokemon::create(&session.data, &mut session.state.rng, id, *level, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
        }
        for flag in flags {
            session.state.events.flag_set(*flag);
        }
        for (var, value) in vars {
            session.state.events.var_set(*var, *value).unwrap();
        }
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .init_resource::<super::super::script_music::ScriptMusic>()
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<Team>()
        .init_resource::<Evolution>()
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::screens_up::ScreensUp>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .init_resource::<super::super::start_menu::StartMenu>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        // The map's entry scripts and the person are in place before the player speaks.
        for _ in 0..30 {
            app.update();
        }
        app
    }

    /// run-placement-onto-a-stepping-person: a placement onto the map the player is already on (a run's `Simulation::place`) loads the map's people
    /// afresh, as a warp onto the same map does (FireRed's LoadMapFromWarp), so a person who has begun a step into the cell cannot be inside him.
    /// Pallet Town: wait until a person has begun a step, place the player on the cell it steps into, and over the frames after, no person stands on
    /// the player's cell or is stepping into it.
    #[test]
    fn a_player_placed_on_the_map_he_is_on_has_its_people_loaded_afresh_and_none_inside_him() {
        let mut app = app_in("PalletTown", &[("CHARMANDER", 8)], &[], &[]);
        // The game as played: the people's own movements are on, and each update is one frame of time.
        app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
        let mut into = None;
        for _ in 0..20_000 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
            app.update();
            let field = app.world().resource::<Field>();
            if let Some(a) = field.actors.actors.iter().find(|a| a.also().is_some() && a.at != a.also().unwrap()) {
                into = Some(a.at);
                break;
            }
        }
        let into = into.expect("a person begins a step");
        let map = app.world().resource::<Simulation>().game.map.clone();
        app.world_mut().resource_mut::<Simulation>().place(&map, into, None);
        for _ in 0..60 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
            app.update();
            let field = app.world().resource::<Field>();
            let at = app.world().resource::<Simulation>().game.position;
            assert_eq!(at, into, "the player stays where he was placed");
            for a in &field.actors.actors {
                assert!(a.at != at && a.also() != Some(at), "a person ({:?}, stepping from {:?}) is inside the player's cell {at:?}", a.at, a.also());
            }
        }
    }

    /// The two sides of one rule: a run's `place` onto the map he is on is a warp (the people are loaded afresh: `Game::warps` goes up), and a landing
    /// from the sky (`land`: the map is already drawn under him, he comes down on it) is movement: no warp is counted and the people keep their cells
    /// (each is still where it was, or one step on, a frame later).
    #[test]
    fn a_run_placing_the_player_is_a_warp_and_a_landing_from_the_sky_is_not() {
        let mut app = app_in("PalletTown", &[("CHARMANDER", 8)], &[], &[]);
        for _ in 0..200 {
            app.update();
        }
        let map = app.world().resource::<Simulation>().game.map.clone();
        let cell = app.world().resource::<Simulation>().game.position;
        let people = |app: &App| app.world().resource::<Field>().actors.actors.iter().map(|a| a.at).collect::<Vec<_>>();
        let before = people(&app);
        assert!(!before.is_empty(), "Pallet Town has people");
        let warps = app.world().resource::<Simulation>().game.warps;
        app.world_mut().resource_mut::<Simulation>().land(&map, cell);
        assert_eq!(app.world().resource::<Simulation>().game.warps, warps, "a landing is not a warp");
        app.update();
        let after = people(&app);
        assert_eq!(after.len(), before.len());
        for (b, a) in before.iter().zip(&after) {
            assert!((b.0 - a.0).abs() + (b.1 - a.1).abs() <= 1, "a person went from {b:?} to {a:?} at a landing: the people were loaded again");
        }
        app.world_mut().resource_mut::<Simulation>().place(&map, cell, None);
        assert_ne!(app.world().resource::<Simulation>().game.warps, warps, "a run's placement onto the map he is on is a warp");
    }

    /// A trainer spoken to from behind or from the side turns to the player (faceplayer, trainer_battle.inc: EventScript_TryDoNormalTrainerBattle),
    /// before the battle and after it, through the real keys: A on the trainer, and he faces the player when his first line is up and
    /// stays turned while it is open. Every trainer of a few maps, so the kinds of trainer (still, walking, looking around) are all met.
    #[test]
    fn a_trainer_talked_to_turns_to_the_player_before_and_after_the_battle() {
        let (mut bad, mut skipped, mut checked, mut caught) = (Vec::new(), Vec::new(), 0, 0);
        for source in ["Route3", "ViridianForest", "PewterCity_Gym", "Route24", "Route25"] {
            let probe = app_in(source, &[("CHARMANDER", 12)], &[], &[]);
            let scripts: Vec<(String, u16)> = probe
                .world()
                .resource::<Field>()
                .actors
                .actors
                .iter()
                .filter(|a| a.present && a.object.trainer_type != 0)
                .map(|a| (a.object.script.clone(), a.object.local_id))
                .collect();
            drop(probe);
            for (script, _id) in scripts {
                for fought in [false, true] {
                    for side in ["behind", "side"] {
                        let mut app = app_in(source, &[("CHARMANDER", 12)], &[], &[]);
                        // The game as played: the map's scenes and the people's own movements are on.
                        app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
                        for _ in 0..30 {
                            app.update();
                        }
                        if fought {
                            // Every trainer has been beaten.
                            for trainer in 1..1000 {
                                app.world_mut().resource_mut::<Session>().state.events.flag_set(0x500 + trainer);
                            }
                        }
                        let (at, away) = {
                            let field = app.world().resource::<Field>();
                            let a = field.actors.actors.iter().find(|a| a.object.script == script).unwrap();
                            (a.at, a.facing)
                        };
                        let towards = if side == "behind" { Cell(-away.0, -away.1) } else { Cell(-away.1, away.0) };
                        {
                            let mut sim = app.world_mut().resource_mut::<Simulation>();
                            sim.game.position = at.offset(towards);
                            sim.game.facing = Cell(-towards.0, -towards.1);
                            let world = sim.world.clone();
                            sim.game.interact(&world);
                            if sim.game.pending_script.as_ref().map(|s| s.0.as_str()) != Some(script.as_str()) {
                                skipped.push(format!("{source} {script} from {side}: A does not reach him"));
                                continue;
                            }
                        }
                        let mut said = false;
                        for frame in 0..900 {
                            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
                            {
                                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                                keys.reset_all();
                                if frame % 4 == 0 && said {
                                    keys.press(KeyCode::Space);
                                }
                            }
                            app.update();
                            if app.world().resource::<Simulation>().game.dialogue.is_some() {
                                said = true;
                                checked += 1;
                                let field = app.world().resource::<Field>();
                                let a = field.actors.actors.iter().find(|a| a.object.script == script).unwrap();
                                // The cell the player was put on can lie in another trainer's line of sight; that trainer's sighting has
                                // then started (FireRed's own: Red would have been caught stepping in, before he could press A). Counted, few.
                                if field.sighting.is_some() {
                                    caught += 1;
                                } else if a.facing != towards {
                                    bad.push(format!("{source} {script} (fought {fought}, from {side}): facing {:?}, player at {towards:?}", a.facing));
                                }
                                break;
                            }
                        }
                        if !said {
                            bad.push(format!("{source} {script} (fought {fought}, from {side}): no line"));
                        }
                    }
                }
            }
        }
        assert!(checked >= 20, "{checked} talks checked; skipped {skipped:#?}");
        assert!(caught <= 2, "{caught} talks were cut by another trainer's sighting");
        assert!(bad.is_empty(), "{bad:#?}");
    }

    thread_local! {
        /// The keys the Easy Chat screen is played with in a test, in order.
        pub(super) static EASY_CHAT_KEYS: std::cell::RefCell<std::collections::VecDeque<KeyCode>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
    }

    /// What the player and the game did in one talk.
    pub(super) struct Talk {
        /// Every line the box and the trade's scene said, in order.
        pub(super) said: Vec<String>,
        /// The lines said while a script's fade held the screen black (nobody sees them: FireRed's field fades in first).
        pub(super) dark: Vec<String>,
        /// The kind in the traded slot when the scene's last line waited for A: still the one sent (the C swaps when A ends it).
        at_a: Option<u16>,
        /// Where a braille sign's cursor was put, in order (BrailleCursorToggle).
        pub(super) cursors: Vec<(u16, u16)>,
        /// The last braille page kept with its reading (BRAILLE READING), as the field held it while the page was up.
        pub(super) reading: Option<(String, Vec<String>)>,
    }

    /// The player walks up to the person whose script is `script` and presses A (`Game::interact`), then plays the talk to its end:
    /// A through the lines, `answers` to the YES / NO questions in order (YES when they run out), `pick` at the chooser.
    pub(super) fn talk(app: &mut App, script: &str, answers: &[u16], pick: Pick) -> Talk {
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let map = sim.world.map(&sim.game.map);
            let at = map.npcs.iter().find(|n| n.script == script).unwrap_or_else(|| panic!("nobody here says {script}")).at;
            let towards = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
                .into_iter()
                .find(|d| map.terrain_walkable(at.offset(*d)) && !map.npcs.iter().any(|n| n.at == at.offset(*d)))
                .expect("a cell to stand on");
            sim.game.position = at.offset(towards);
            sim.game.facing = Cell(-towards.0, -towards.1);
            let world = sim.world.clone();
            sim.game.interact(&world);
            assert_eq!(sim.game.pending_script.as_ref().map(|s| s.0.as_str()), Some(script), "A on the person starts their script");
        }
        play(app, script, answers, pick)
    }

    /// A script by its label, started as an attendant's or a sign's would be (no person needed), played as `talk` plays one.
    pub(super) fn run_script(app: &mut App, label: &str, answers: &[u16], pick: Pick) -> Talk {
        app.world_mut().resource_mut::<Simulation>().game.pending_script = Some((label.to_string(), String::new()));
        play(app, label, answers, pick)
    }

    fn play(app: &mut App, script: &str, answers: &[u16], pick: Pick) -> Talk {
        let (mut said, mut started, mut answered, mut at_a) = (Vec::new(), false, 0, None);
        let mut dark = Vec::new();
        let (mut cursors, mut cursor) = (Vec::new(), None);
        let mut reading = None;
        for frame in 0..6000 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
            let on_easy_chat = app.world().resource::<Field>().easy_chat_screen_up();
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.reset_all();
                if frame % 4 == 0 {
                    // On the Easy Chat screen the keys are the test's own (`EASY_CHAT_KEYS`, one every fourth frame); anywhere else A.
                    let key = if on_easy_chat { EASY_CHAT_KEYS.with(|q| q.borrow_mut().pop_front()) } else { Some(KeyCode::Space) };
                    if let Some(key) = key {
                        keys.press(key);
                    }
                }
            }
            // The sound player's clock runs a fanfare out (`waitfanfare`), as its own system does in the game.
            app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
            app.update();
            if let Some(r) = app.world().resource::<Field>().braille_reading.clone() {
                reading = Some(r);
            }
            let now = app.world().resource::<Field>().braille_cursor;
            if now != cursor {
                cursors.extend(now);
                cursor = now;
            }
            if app.world().resource::<Field>().active() {
                started = true;
            }
            let black = app.world().resource::<Field>().fade.is_held();
            let mut note = |line: String| {
                if said.last() != Some(&line) {
                    if black {
                        dark.push(line.clone());
                    }
                    said.push(line);
                }
            };
            if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
                if let Some(line) = pages.get(*at) {
                    note(line.clone());
                }
            }
            if let Some(run) = &app.world().resource::<Evolution>().run {
                note(evolution_screen::line(run, ""));
            }
            // A YES / NO question (the list part, choice_screen.rs).
            if app.world().resource::<Field>().wants_choice() {
                app.world_mut().resource_mut::<Field>().answer_choice(answers.get(answered).copied().unwrap_or(1), true);
                answered += 1;
            }
            // The Move Deleter's second screen: the moves of the Pokemon chosen, A on one (Team's own keys, then the answer the script reads).
            if app.world().resource::<Team>().deleter {
                let world = app.world_mut();
                let mut team = std::mem::take(&mut *world.resource_mut::<Team>());
                let Pick::Forget { move_at, .. } = pick else { panic!("the Move Deleter's chooser opened for a pick that is not his") };
                {
                    let mut session = world.resource_mut::<Session>();
                    let session = &mut *session;
                    let slot = team.cursor;
                    let (data, mon) = (&session.data, &mut session.state.party[slot]);
                    let name = mon.nickname.clone().unwrap_or_default();
                    for _ in 0..move_at.unwrap_or(0) {
                        team_screen::menu_press(&mut team, Press::Down, mon, &name, data);
                    }
                    team_screen::menu_press(&mut team, if move_at.is_some() { Press::Confirm } else { Press::Back }, mon, &name, data);
                    assert!(!team.open, "A or B closes the move chooser");
                    team_screen::answer_deleter(&mut session.state, &mut team);
                }
                *world.resource_mut::<Team>() = team;
            }
            if app.world().resource::<Team>().open {
                // The script waits while the chooser is open: the field does not run (waitstate).
                assert!(app.world().resource::<Team>().mode == Mode::Choose && app.world().resource::<Field>().active());
                let world = app.world_mut();
                let mut team = std::mem::take(&mut *world.resource_mut::<Team>());
                assert_eq!(team.cursor, 0, "InitPartyMenu leaves the cursor on the first card");
                let len = world.resource::<Session>().state.party.len();
                let effect = match pick {
                    Pick::Slot(down) | Pick::Forget { slot: down, .. } => {
                        for _ in 0..down {
                            team.press(Press::Down, len, "");
                        }
                        team.press(Press::Confirm, len, "")
                    }
                    Pick::Cancel => team.press(Press::Back, len, ""),
                };
                assert!(!team.open, "A or B closes the chooser");
                team_screen::answer_choice(&mut world.resource_mut::<Session>().state, &effect);
                *world.resource_mut::<Team>() = team;
                assert!(matches!(effect, Effect::Chosen(_) | Effect::Cancelled));
            }
            // A trade's scene runs on the evolution stage; its last line waits for A.
            if let Some(run) = app.world().resource::<Evolution>().run.clone().filter(|r| r.trade.is_some()) {
                started = true;
                let waiting = run.phase == evolution_screen::Phase::Done;
                if waiting && at_a.is_none() {
                    at_a = app.world().resource::<Session>().state.party.get(run.slot).map(|m| m.species);
                }
                // A is pressed a few frames after the last line is up.
                let a = waiting && frame % 4 == 0 && at_a.is_some() && frame > 0;
                app.world_mut().resource_scope(|world, mut evo: Mut<Evolution>| {
                    world.resource_scope(|world, mut sound: Mut<super::super::sound_device::SoundPlayer>| {
                        let mut session = world.resource_mut::<Session>();
                        evo.advance_trade(&mut session, &mut sound, 1. / 60., a);
                    });
                });
            }
            let sim = app.world().resource::<Simulation>();
            if started && !app.world().resource::<Field>().active() && sim.game.dialogue.is_none() && app.world().resource::<Evolution>().run.is_none() {
                return Talk { said, dark, at_a, cursors, reading };
            }
        }
        panic!("{script} did not end: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
    }

    /// The Seven Island house's old woman with no e-Reader trainer stored (no e-Reader here): ValidateEReaderTrainer says so as FireRed's
    /// own function does (battle_tower.c, an empty trainer), and her script says her own line about watching battles, never the closed line
    /// and never a challenge from a visiting trainer.
    #[test]
    fn the_seven_island_old_woman_with_no_ereader_trainer_says_her_own_line() {
        let mut app = app_in("SevenIsland_House_Room1", &[("CHARMANDER", 8)], &[], &[]);
        let said = talk(&mut app, "SevenIsland_House_Room1_EventScript_OldWoman", &[], Pick::Cancel).said.join("
");
        assert!(said.contains("I may not look like much now"), "{said}");
        assert_eq!(app.world().resource::<Session>().state.events.var_get(0x800d).unwrap(), 1, "ValidateEReaderTrainer: 1, no trainer");
    }
    /// The three attendants upstairs in a Pokemon Center, by A on each, with no link partner and no Wireless Adapter: FireRed's own lines
    /// (cable_club.inc), never the "closed for now" line, and no script leads the player to the link rooms (whose doors are gone from the
    /// world). The Direct Corner attendant offers the cable rooms and, on CANCEL, says FireRed's "Please do visit again."
    #[test]
    fn the_center_attendants_answer_as_firered_does_with_no_partner_and_no_adapter() {
        const POKEDEX_GET: u16 = 0x829;
        let said = |script: &str, answers: &[u16]| {
            let mut app = app_in("ViridianCity_PokemonCenter_2F", &[("CHARMANDER", 8), ("SQUIRTLE", 8)], &[POKEDEX_GET], &[]);
            talk(&mut app, script, answers, Pick::Cancel).said.join("
")
        };
        let union = said("Common_EventScript_UnionRoomAttendant", &[]);
        assert!(union.contains("Wireless") && union.contains("not connected properly"), "{union}");
        let wireless = said("Common_EventScript_WirelessClubAttendant", &[0]);
        assert!(wireless.contains("TEALA"), "{wireless}");
        let direct = said("Common_EventScript_DirectCornerAttendant", &[2]);
        assert!(direct.contains("Welcome to the POKéMON CABLE") && direct.contains("Please do visit again"), "{direct}");
    }
    /// The wireless link tries, behind the adapter the game never has: with the search ended by no partner (LINKUP_FAILED), FireRed's own
    /// scripts ask for a leader again and, on the third choice, say "Please do visit again."; never the closed line.
    #[test]
    fn a_link_leader_search_that_finds_no_partner_asks_again_and_ends_with_the_attendants_goodbye() {
        // 0 joins, 1 leads, 2 leaves: lead (no partner), join (no partner), leave.
        for first in [1, 0] {
            let mut app = app_in("ViridianCity_PokemonCenter_2F", &[("CHARMANDER", 8), ("SQUIRTLE", 8)], &[], &[]);
            let said = run_script(&mut app, "CableClub_EventScript_ChooseLinkLeaderFrom2", &[first, 2], Pick::Cancel).said.join("\n");
            assert!(said.contains("LEADER") && said.contains("Please do visit again"), "{said}");
        }
    }

    /// The Joyful Game Corner's minigames (cable_club.inc, behind the adapter): the party's species decide whether the attendant lets the player
    /// choose one (POKéMON JUMP: the species of its list; DODRIO BERRY-PICKING: a DODRIO) or explains the rule; the chooser's cancel
    /// ends in "come again". The berry check of the BERRY CRUSH service: no berry, FireRed's "must have at least one BERRY".
    #[test]
    fn the_minigame_attendant_checks_the_team_and_the_bag_as_firered_does() {
        let go = |team: &[(&str, u8)], script: &str, answers: &[u16]| {
            let mut app = app_in("TwoIsland_JoyfulGameCorner", team, &[], &[]);
            let said = run_script(&mut app, script, answers, Pick::Cancel).said.join("\n");
            assert!(!said.contains(ENDS_EARLY), "{said}");
            (said, app.world().resource::<Session>().state.events.var_get(0x8004).unwrap())
        };
        // POKéMON JUMP: a CHARMANDER may enter (the chooser opens, B leaves it), a SNORLAX may not (the rule is explained when asked).
        let (said, slot) = go(&[("CHARMANDER", 8)], "CableClub_EventScript_PlayPokemonJump", &[]);
        assert!(said.contains("Which POK") && said.contains("come again") && slot >= 6, "{said} {slot}");
        let (said, _) = go(&[("SNORLAX", 8)], "CableClub_EventScript_PlayPokemonJump", &[1]);
        assert!(!said.contains("Which POK") && said.contains("can't jump") && said.contains("come again"), "{said}");
        // DODRIO BERRY-PICKING: only a DODRIO.
        let (said, slot) = go(&[("DODRIO", 20)], "CableClub_EventScript_PlayDodrioBerryPicking", &[]);
        assert!(said.contains("Which POK") && said.contains("come again") && slot >= 6, "{said} {slot}");
        let (said, _) = go(&[("CHARMANDER", 8)], "CableClub_EventScript_PlayDodrioBerryPicking", &[1]);
        assert!(!said.contains("Which POK") && said.contains("have to have a DODRIO"), "{said}");
        // BERRY CRUSH with nothing in the bag: FireRed's line, then the service list, left with its third choice.
        let (said, _) = go(&[("CHARMANDER", 8)], "CableClub_EventScript_WirelessBerryCrush", &[1, 2]);
        assert!(said.contains("at least one BERRY") && said.contains("Please do visit again"), "{said}");
        // The check itself: the POUCH and one berry make it true, one without the other does not (item.c 142).
        let mut app = app_in("TwoIsland_JoyfulGameCorner", &[], &[], &[]);
        let mut session = app.world_mut().resource_mut::<Session>();
        let session = &mut *session;
        let (pouch, cheri) = (session.data.ids["ITEM_BERRY_POUCH"], session.data.ids["ITEM_CHERI_BERRY"]);
        let has = |s: &Session| firered_native_prototype::link_answers::has_at_least_one_berry(&s.data, &s.state.bag);
        assert!(!has(session));
        session.state.bag.add(&session.data, &mut session.state.events, pouch, 1);
        assert!(!has(session), "the pouch alone");
        session.state.bag.add(&session.data, &mut session.state.events, cheri, 1);
        assert!(has(session), "the pouch and a berry");
    }

    /// A braille sign of the Dotted Hole (SixIsland_DottedHole_1F scripts): `braillemessage` puts the text in the dialogue frame in the braille
    /// font and the script waits for the button; the cells are the `.braille "UP$"` string's, never a line of the story's.
    #[test]
    fn a_braille_sign_shows_its_cells_and_waits_for_the_button() {
        let mut app = app_in("SixIsland_DottedHole_1F", &[("CHARMANDER", 8)], &[], &[]);
        let said = run_script(&mut app, "SixIsland_DottedHole_B1F_EventScript_BrailleUp", &[], Pick::Cancel).said;
        let page = |text: &str| firered_native_prototype::braille::page(&firered_native_prototype::braille::encode(text).unwrap());
        assert_eq!(said, vec![page("UP$")], "the cells of UP");
        let mut app = app_in("SixIsland_DottedHole_1F", &[("CHARMANDER", 8)], &[], &[]);
        let said = run_script(&mut app, "SixIsland_DottedHole_B4F_EventScript_BrailleDown", &[], Pick::Cancel).said;
        assert_eq!(said, vec![page("DOWN$")], "the cells of DOWN");
    }

    /// The Cable Club's records panel (MB_BATTLE_RECORDS, CableClub_EventScript_ShowBattleRecords, VAR_0x8004 0) shows FireRed's board of a game
    /// that never linked (battle_records.c PrintBattleRecords: the player's results, the total W / L / D of 0, five empty rows) and waits for a
    /// button; it used to end the script early with an error.
    #[test]
    pub(crate) fn the_cable_club_records_panel_shows_the_board_of_a_game_that_never_linked() {
        let mut app = app_in("PalletTown", &[("CHARMANDER", 8)], &[], &[]);
        let said = run_script(&mut app, "CableClub_EventScript_ShowBattleRecords", &[], Pick::Cancel).said;
        assert!(said.iter().any(|l| l.contains("BATTLE RESULTS") && l.contains("TOTAL RECORD W:0")), "{said:?}");
        assert!(!said.iter().any(|l| l.contains(ENDS_EARLY)), "{said:?}");
    }

    /// BRAILLE READING (core::Rules::braille_reading, follows the preset): the Dotted Hole's UP sign keeps the words it was written with
    /// ("UP") beside its page under Modern, for the window to show under the dots; under FireRed original only the dots.
    #[test]
    pub(crate) fn a_braille_sign_s_reading_is_kept_only_under_modern() {
        let page = |text: &str| firered_native_prototype::braille::page(&firered_native_prototype::braille::encode(text).unwrap());
        for (rules, want) in [(firered_native_prototype::core::Rules::modern(), Some((page("UP$"), vec!["UP".to_string()]))), (firered_native_prototype::core::Rules::firered(), None)] {
            let mut app = app_in("SixIsland_DottedHole_1F", &[("CHARMANDER", 8)], &[], &[]);
            app.world_mut().resource_mut::<Session>().state.rules = Some(rules);
            let talk = run_script(&mut app, "SixIsland_DottedHole_B1F_EventScript_BrailleUp", &[], Pick::Cancel);
            assert_eq!(talk.said, vec![page("UP$")]);
            assert_eq!(talk.reading, want);
        }
    }

    /// braille-signs (the row: the Dotted Hole's door script runs to its end and the door opens after CUT): Ruin Valley's door
    /// (SixIsland_RuinValley_EventScript_DottedHoleDoor) asks, says there are dots and shows Braille_Text_Cut's cells until the button; CUT
    /// from (24, 25) facing north (CutMoveRuinValleyCheck, field_specials.c 2296-2307; from no other cell or facing) opens it
    /// (CutMoveOpenDottedHoleDoor: the open metatile, one walks into the door's warp, the flag), and the door then says it is open.
    #[test]
    fn the_dotted_hole_door_shows_its_braille_and_opens_after_cut() {
        use firered_native_prototype::field_move as fm;
        let field = firered_native_prototype::field::Data::source();
        let cut = firered_native_prototype::braille::page(&firered_native_prototype::braille::encode(field.text(field.labels["Braille_Text_Cut"]).unwrap()).unwrap());
        let mut app = app_in("SixIsland_RuinValley", &[("CHARMANDER", 8)], &[], &[]);
        let said = run_script(&mut app, "SixIsland_RuinValley_EventScript_DottedHoleDoor", &[1], Pick::Cancel).said;
        assert_eq!(said.last(), Some(&cut), "the door's braille, last: {said:?}");
        assert!(!said.iter().any(|l| l.contains(ENDS_EARLY)), "{said:?}");
        {
            let world = app.world_mut();
            let state = world.resource::<Session>().state.clone();
            let north = firered_native_prototype::NORTH;
            assert!(fm::cuts_the_dotted_hole_door(&state, "SixIsland_RuinValley", firered_native_prototype::Cell(24, 25), north));
            assert!(!fm::cuts_the_dotted_hole_door(&state, "SixIsland_RuinValley", firered_native_prototype::Cell(24, 25), firered_native_prototype::SOUTH));
            assert!(!fm::cuts_the_dotted_hole_door(&state, "SixIsland_RuinValley", firered_native_prototype::Cell(23, 25), north));
            assert!(!fm::cuts_the_dotted_hole_door(&state, "SixIsland_DottedHole_1F", firered_native_prototype::Cell(24, 25), north));
            let here = world.resource::<Simulation>().game.map.clone();
            let mut sim = world.resource_mut::<Simulation>();
            let map = sim.world.maps.iter_mut().find(|m| m.id == here).unwrap();
            assert!(!map.walkable(fm::DOTTED_HOLE_DOOR), "the door is shut before CUT");
            let mut state = state;
            fm::open_dotted_hole_door(map, &mut state).unwrap();
            assert!(map.walkable(fm::DOTTED_HOLE_DOOR), "the door is open after CUT");
            assert_eq!(map.cells[(fm::DOTTED_HOLE_DOOR.1 as usize) * map.width() + fm::DOTTED_HOLE_DOOR.0 as usize] & 0x3ff, fm::DOTTED_HOLE_DOOR_OPEN);
            assert!(state.events.flag_get(fm::FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE));
            assert!(!fm::cuts_the_dotted_hole_door(&state, "SixIsland_RuinValley", firered_native_prototype::Cell(24, 25), north), "once only");
            world.resource_mut::<Session>().state = state;
        }
        let said = run_script(&mut app, "SixIsland_RuinValley_EventScript_DottedHoleDoor", &[], Pick::Cancel).said;
        assert_eq!(said, vec!["The door is open.".to_string()]);
    }

    /// braille-signs, the real path: CUT chosen in the party card (team_screen::use_field_move) at Ruin Valley's door, from (24, 25) facing
    /// north, under FireRed original (the scene at once) and Modern (the technique on: CASCADEBADGE and HM01 in the bag; its line, a press, then
    /// the scene, field_move_use::drive): the frames run until the scene is over and the door opens (field_screen `dotted_door`): the door's
    /// cell is walked into, the flag is set and the controls are back.
    #[test]
    fn cut_from_the_party_card_opens_the_dotted_hole_door() {
        use firered_native_prototype::field_move as fm;
        for modern in [false, true] {
            let mut app = app_in("SixIsland_RuinValley", &[("CHARMANDER", 30)], &[0x821], &[]);
            app.add_systems(Update, super::super::field_move_use::drive);
            {
                let w = app.world_mut();
                let mut session = w.resource_mut::<Session>();
                session.state.rules = Some(if modern { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() });
                let cut = session.data.ids["MOVE_CUT"];
                session.state.party[0].moves[0] = cut;
                if modern {
                    let session = &mut *session;
                    let hm = session.data.ids["ITEM_HM01"];
                    assert!(session.state.bag.add(&session.data, &mut session.state.events, hm, 1));
                }
                let mut sim = w.resource_mut::<Simulation>();
                sim.game.position = firered_native_prototype::Cell(24, 25);
                sim.game.facing = firered_native_prototype::NORTH;
            }
            {
                let w = app.world_mut();
                let (mut team, mut field, mut sim) = (w.remove_resource::<Team>().unwrap(), w.remove_resource::<Field>().unwrap(), w.remove_resource::<Simulation>().unwrap());
                let session = w.remove_resource::<Session>().unwrap();
                super::super::team_screen::use_field_move(&mut team, &mut field, &mut sim, &session, fm::CUT);
                assert_eq!(team.note, None, "CUT is used, no refusal (modern {modern})");
                w.insert_resource(team);
                w.insert_resource(field);
                w.insert_resource(sim);
                w.insert_resource(session);
            }
            // Until the use is over: the line (Modern), the Pokemon's scene, and the door's opening after it.
            let busy = |app: &App| {
                let f = app.world().resource::<Field>();
                f.hm_use.is_some() || f.fx.is_some() || f.dotted_door
            };
            assert!(busy(&app), "the use began (modern {modern})");
            // The use's own length: the Pokemon's scene ends at field_move::END frames (field_move::over) and the door opens in that frame's
            // update (field_screen `dotted_door`); Modern first takes two frames for its line (field_move_use::drive: armed, then the press).
            let steps = firered_native_prototype::field_move::END as usize + if modern { 2 } else { 0 };
            let mut frames = 0;
            while busy(&app) {
                assert!(frames < steps, "CUT at the Dotted Hole's door: the use was not over after {frames} frames, its own length {steps} (modern {modern})");
                frames += 1;
                if modern {
                    // the line waits for a press (field_move_use::drive), then the scene runs
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
                }
                // The game's clock as the rig's play() moves it: 17 ms an update, more than one game frame (1 / TICK_HZ), so each update
                // runs at least one frame of the scene and the bound above is never short.
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
                app.update();
                if modern {
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::Space);
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
                }
            }
            assert!(app.world().resource::<Session>().state.events.flag_get(fm::FLAG_USED_CUT_ON_RUIN_VALLEY_BRAILLE), "the flag (modern {modern})");
            let sim = app.world().resource::<Simulation>();
            let map = sim.world.map(&sim.game.map);
            assert!(map.walkable(fm::DOTTED_HOLE_DOOR), "the door is walked into (modern {modern})");
            assert!(!sim.game.script_locked, "the controls are back (modern {modern})");
        }
    }

    /// The Ruby Path's B5F sign (MtEmber_RubyPath_B5F scripts, `braillemessage_wait`): each of its seven lines is shown, its width asked
    /// (16 pixels a cell) and the blinking cursor put after it at x = width + 27, y = VAR_0x8005 (130) until the button; the last line only waits.
    #[test]
    fn the_ruby_paths_braille_sign_puts_its_cursor_after_each_line() {
        let mut app = app_in("MtEmber_RubyPath_B5F", &[("CHARMANDER", 8)], &[], &[]);
        let talk = run_script(&mut app, "MtEmber_RubyPath_B5F_EventScript_BrailleMessage", &[], Pick::Cancel);
        let lines = ["Braille_Text_Everything", "Braille_Text_HasMeaning1", "Braille_Text_Existence", "Braille_Text_HasMeaning2", "Braille_Text_BeingAlive", "Braille_Text_HasMeaning3", "Braille_Text_HaveDreams"];
        let field = firered_native_prototype::field::Data::source();
        let cells = |label: &str| firered_native_prototype::braille::encode(field.text(field.labels[label]).unwrap()).unwrap();
        // The pages shown, in the script's order: the seven lines, then Braille_Text_UsePower (`braillemessage`, then `waitbuttonpress`).
        let pages: Vec<String> = lines.iter().chain(["Braille_Text_UsePower"].iter()).map(|l| firered_native_prototype::braille::page(&cells(*l))).collect();
        assert_eq!(talk.said, pages);
        let widths: Vec<u16> = lines.iter().map(|l| firered_native_prototype::braille::width(&cells(*l))).collect();
        // The rig sees the cursor once a frame: a cursor put at the place the last one was (the same width) is one sighting.
        let mut want: Vec<(u16, u16)> = widths.iter().map(|w| (w + 27, 130)).collect();
        want.dedup();
        assert_eq!(talk.cursors, want);
        assert!(app.world().resource::<Field>().braille_cursor.is_none(), "the cursor is gone when the script ends");
    }

    /// The boards of the Joyful Game Corner and of Cerulean's House 5 as a game never played shows them: FireRed's own words with every record 0,
    /// up until A or B closes the window and the script ends (releaseall).
    #[test]
    fn the_record_boards_show_a_game_never_played_and_close_on_a_button() {
        for (map, script, words) in [
            ("TwoIsland_JoyfulGameCorner", "TwoIsland_JoyfulGameCorner_EventScript_ShowPokemonJumpRecords", "POKéMON JUMP RECORDS"),
            ("TwoIsland_JoyfulGameCorner", "TwoIsland_JoyfulGameCorner_EventScript_ShowDodrioBerryPickingRecords", "DODRIO BERRY-PICKING RECORDS"),
            ("CeruleanCity_House5", "CeruleanCity_House5_EventScript_BerryCrushRankings", "Pressing-Speed Rankings"),
        ] {
            let mut app = app_in(map, &[("CHARMANDER", 8)], &[], &[]);
            let said = run_script(&mut app, script, &[], Pick::Cancel).said.join("\n");
            assert!(said.contains(words) && !said.contains(ENDS_EARLY), "{said}");
            assert!(said.contains(": 0") || said.contains("0.00 Times/sec."), "{said}");
        }
    }

    /// The Mystery Gift man's script with no Wonder Card saved: `trywondercardscript` does nothing and the script runs on into FireRed's own
    /// thank-you line, never the closed line.
    #[test]
    fn the_mystery_gift_man_with_no_card_goes_on_to_his_thank_you() {
        let mut app = app_in("ViridianCity_PokemonCenter_2F", &[("CHARMANDER", 8)], &[], &[]);
        let said = run_script(&mut app, "CableClub_EventScript_MysteryGiftMan", &[], Pick::Cancel).said.join("\n");
        assert!(said.contains("MYSTERY GIFT"), "{said}");
    }

    /// The keys that fill the four places of an Easy Chat screen with `words` (names of plain words), from the first place with the cursor
    /// there: A on the place, to the word's group in the grid (two to a row, with nothing seen and the game not cleared TRAINER, group 1,
    /// is the first), A, to the word in its list (two to a row), A; then to the next place.
    fn easy_chat_keys(words: [&str; 4]) -> Vec<KeyCode> {
        let table = firered_native_prototype::easy_chat::EasyChat::source();
        let mut keys = Vec::new();
        let (mut row, mut col) = (0, 0);
        for (slot, name) in words.iter().enumerate() {
            let value = table.value(name);
            let group = (value >> 9) as usize;
            let word = table.groups[&group.to_string()].words.iter().position(|w| w.value == value).expect("the word is in its group");
            let (to_row, to_col) = (slot / 2, slot % 2);
            if to_col != col {
                keys.push(KeyCode::ArrowRight);
            }
            if to_row != row {
                keys.push(KeyCode::ArrowDown);
            }
            (row, col) = (to_row, to_col);
            keys.push(KeyCode::Space);
            let at = group - 1;
            keys.extend(std::iter::repeat(KeyCode::ArrowDown).take(at / 2));
            keys.extend(std::iter::repeat(KeyCode::ArrowRight).take(at % 2));
            keys.push(KeyCode::Space);
            keys.extend(std::iter::repeat(KeyCode::ArrowDown).take(word / 2));
            keys.extend(std::iter::repeat(KeyCode::ArrowRight).take(word % 2));
            keys.push(KeyCode::Space);
        }
        keys
    }

    fn play_easy_chat(keys: Vec<KeyCode>) {
        EASY_CHAT_KEYS.with(|q| *q.borrow_mut() = keys.into());
    }

    /// The Pewter Center's Mystery Event Club woman asks for the player's profile (FireRed's easy_chat_2.c screen, played with its keys): the
    /// four places are filled through their groups and words, START and YES keep it, and her script says it back; the words the player made are
    /// in the save and the screen's flag is set. B then YES keeps nothing and she says her own line for it.
    #[test]
    fn the_mystery_event_club_woman_takes_a_profile_made_on_the_easy_chat_screen() {
        let table = firered_native_prototype::easy_chat::EasyChat::source();
        let go = |keys: Vec<KeyCode>, answers: &[u16]| {
            let mut app = app_in("PewterCity_PokemonCenter_1F", &[("CHARMANDER", 8)], &[], &[]);
            play_easy_chat(keys);
            let said = talk(&mut app, "MysteryEventClub_EventScript_Woman", answers, Pick::Cancel).said.join("
");
            assert!(!said.contains(ENDS_EARLY), "{said}");
            (said, app)
        };
        // A on the first place, MISC. (the 15th group: seven rows down, the left column), its first word, START, and A on the YES its question
        // starts on (easy_chat_2.c: the confirm question's cursor is YES).
        let mut keys = vec![KeyCode::Space];
        keys.extend(std::iter::repeat(KeyCode::ArrowDown).take(7));
        keys.extend([KeyCode::Space, KeyCode::Space, KeyCode::Tab, KeyCode::Space]);
        let (said, app) = go(keys, &[0, 0]);
        let session = app.world().resource::<Session>();
        // The first place is MISC.'s first word, the other three FireRed's default (A POKeMON FRIEND); she says the profile as
        // ShowEasyChatMessage writes it (two words a line).
        let profile = vec![table.groups["15"].words[0].value, table.value("EC_WORD_A"), table.value("EC_WORD_POKEMON"), table.value("EC_WORD_FRIEND")];
        assert_eq!(session.state.easy_chat_profile, profile);
        assert!(said.contains(&table.phrase(&profile, 2, 2)), "{said}");
        assert!(session.state.events.flag_get(0x82d), "FLAG_SYS_SET_TRAINER_CARD_PROFILE");
        // B, then UP to YES (the quit question starts on NO) and A: nothing is kept.
        let (said, app) = go(vec![KeyCode::Escape, KeyCode::ArrowUp, KeyCode::Space], &[0, 0]);
        assert!(app.world().resource::<Session>().state.easy_chat_profile.is_empty());
        assert!(said.contains("you've decided not to"), "{said}");
        // The story's four words, however it is left: she says her passphrase line (VAR_0x8004 is 0).
        let mut keys = easy_chat_keys(["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"]);
        keys.extend([KeyCode::Tab, KeyCode::Space]);
        let (said, app) = go(keys, &[0, 0]);
        let passphrase: Vec<u16> = ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| table.value(n)).collect();
        assert_eq!(app.world().resource::<Session>().state.easy_chat_profile, passphrase);
        assert!(said.contains(&table.phrase(&passphrase, 2, 2)), "{said}");
        assert_eq!(app.world().resource::<Session>().state.events.var_get(0x8004).unwrap(), 0, "the passphrase");
    }

    /// The Viridian Mart's questionnaire (EventScript_Questionnaire): the screen opens on its first place with nothing in it, and the four words
    /// LINK TOGETHER WITH ALL are the story's passphrase: the clerk takes it as FireRed's script has it and Mystery Gift is switched on.
    #[test]
    fn the_questionnaire_with_the_passphrase_switches_mystery_gift_on() {
        let mut app = app_in("ViridianCity_Mart", &[("CHARMANDER", 8)], &[], &[]);
        // The clerk's turn and the "!" are movement of the original actors, which this rig does not load: with MAP SCENES' own switch off they are left out.
        app.world_mut().resource_mut::<Preferences>().field_scripts = false;
        let mut keys = easy_chat_keys(["EC_WORD_LINK", "EC_WORD_TOGETHER", "EC_WORD_WITH", "EC_WORD_ALL"]);
        keys.extend([KeyCode::Tab, KeyCode::Space]);
        play_easy_chat(keys);
        let said = run_script(&mut app, "EventScript_Questionnaire", &[1, 0], Pick::Cancel).said.join("
");
        assert!(!said.contains(ENDS_EARLY), "{said}");
        assert!(app.world().resource::<Session>().state.events.flag_get(0x839), "FLAG_SYS_MYSTERY_GIFT_ENABLED: {said}");
    }

    /// The SEAGALLOP (seagallop.c): the sailor's own EventScript_SetSail fades out, the crossing runs its frames and the player is set down
    /// at the harbour of the place the script named in VAR_0x8006, FireRed's group and number; every place of the ferry's list is one (Four
    /// Island on, Navel Rock and Birth Island among them), none is answered with the closed line.
    #[test]
    fn the_ferry_sails_to_every_harbour_of_its_list() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (to, harbour) in [(4, "FourIsland_Harbor"), (9, "NavelRock_Harbor"), (10, "BirthIsland_Harbor"), (8, "CinnabarIsland")] {
            let mut app = app_in("OneIsland_Harbor", &[("CHARMANDER", 8)], &[], &[(0x8004, 1), (0x8006, to)]);
            let said = run_script(&mut app, "EventScript_SetSail", &[], Pick::Cancel).said.join("\n");
            assert!(!said.contains(ENDS_EARLY), "{said}");
            let sim = app.world().resource::<Simulation>();
            assert_eq!(world.map(&sim.game.map).source, harbour, "sailed to place {to}");
        }
    }
    /// `special ChoosePartyMon` (FireRed's party_menu_specials.c:14 with the team screen as its chooser): Daisy's grooming in Pallet
    /// Town with two Pokemon, started by A on her. The script asks, the team screen opens as the chooser, the script waits; slot 2
    /// chosen, VAR_0x8004 is 1 and FireRed's own script goes on with slot 2 (the grooming raises ITS friendship and no other's); B
    /// gives FireRed's SLOT_CANCEL (7) and her line for it.
    #[test]
    fn daisy_grooms_the_pokemon_the_chooser_gave_and_a_cancel_gets_her_line() {
        let groom = |pick| {
            // The massage's step counter has run up to 500 (VAR_MASSAGE_COOLDOWN_STEP_COUNTER): she offers.
            let mut app = app_in("PalletTown_RivalsHouse", &[("CHARMANDER", 8), ("CHARMANDER", 8)], &[FLAG_SYS_GAME_CLEAR], &[(0x4025, 500)]);
            let before: Vec<u8> = app.world().resource::<Session>().state.party.iter().map(|m| m.friendship).collect();
            let said = talk(&mut app, "PalletTown_RivalsHouse_EventScript_Daisy", &[], pick).said;
            let session = app.world().resource::<Session>();
            (said, before, session.state.party.iter().map(|m| m.friendship).collect::<Vec<u8>>(), session.state.events.var_get(0x8004).unwrap())
        };
        let (said, before, after, slot) = groom(Pick::Slot(1));
        assert_eq!(slot, 1);
        assert!(said.iter().any(|l| l.contains("get it looking")) && said.iter().any(|l| l.contains("There you go! All done.")), "{said:?}");
        assert!(after[1] > before[1] && after[0] == before[0], "{before:?} {after:?}");
        let (said, before, after, slot) = groom(Pick::Cancel);
        assert_eq!(slot, team_screen::CHOOSE_CANCEL);
        assert!(said.iter().any(|l| l.contains("You don't need any grooming done?")), "{said:?}");
        assert!(!said.iter().any(|l| l.contains("get it looking")) && after == before, "{said:?}");
    }

    /// FireRed's in-game trades (trade_scene.c, ingame_trades.h) from the player's A on REYLEY in Route 2's house: declined once
    /// (his "Awww! Oh, well..."), then accepted: FireRed's lines of the scene in order; the Pokemon is still the one sent when the last
    /// line waits for A (the C swaps in STATE_TRY_EVOLUTION, after A); then the table's MIMIEN is in the ABRA's place (MR. MIME at the
    /// ABRA's level, OT REYLEY, ID 1985, personality, IVs, friendship 70, not the player's), the flag set, the POKeDEX has it; a second
    /// talk says "Isn't my old MR. MIME great?"; another kind chosen is refused in FireRed's words and changes nothing.
    #[test]
    fn route_2s_trade_gives_the_tables_pokemon_and_the_refusals_and_after_lines_are_firereds() {
        let mut app = app_in("Route2_House", &[("CHARMANDER", 12), ("ABRA", 8)], &[], &[]);
        let declined = talk(&mut app, "Route2_House_EventScript_Reyley", &[0], Pick::Cancel).said;
        assert!(declined.iter().any(|l| l.contains("Awww!")) && !declined.iter().any(|l| l.contains("sent to")), "{declined:?}");
        assert!(app.world().resource::<Session>().state.party.iter().all(|m| m.ot_name.is_none()), "nothing changed");
        let done = talk(&mut app, "Route2_House_EventScript_Reyley", &[1], Pick::Slot(1));
        let said = done.said;
        let at = |needle: &str| said.iter().position(|l| l.contains(needle)).unwrap_or_else(|| panic!("{needle:?} not said: {said:?}"));
        assert!(at("ABRA will be\nsent to REYLEY.") < at("Bye-bye, ABRA!") && at("Bye-bye, ABRA!") < at("REYLEY sent over MIMIEN.") && at("REYLEY sent over MIMIEN.") < at("Take good care of MIMIEN!") && at("Take good care of MIMIEN!") < at("Hey, thanks!"), "{said:?}");
        let session = app.world().resource::<Session>();
        let (mime, abra) = (session.data.ids["SPECIES_MR_MIME"], session.data.ids["SPECIES_ABRA"]);
        assert_eq!(done.at_a, Some(abra), "when the last line waits for A the party still holds the ABRA");
        let got = &session.state.party[1];
        assert_eq!((got.species, got.level, got.friendship, got.ot_id, got.personality), (mime, 8, 70, 1985, 0x9cae), "the table's MR. MIME at the ABRA's level");
        assert_eq!((got.nickname.as_deref(), got.ot_name.as_deref(), got.held_item, got.ivs), (Some("MIMIEN"), Some("REYLEY"), 0, [20, 15, 17, 24, 23, 22]));
        assert!(session.state.is_other_trainer(got) && !session.state.is_other_trainer(&session.state.party[0]) && session.state.party.len() == 2);
        assert!(session.state.events.flag_get(FLAG_DID_MIMIEN_TRADE) && session.state.pokedex.caught_national(122));
        assert_eq!(session.state.party[1].hp, session.state.party[1].stats[0]);
        let again = talk(&mut app, "Route2_House_EventScript_Reyley", &[], Pick::Slot(1)).said;
        assert!(again.iter().any(|l| l.contains("Isn't my old MR. MIME great?")), "{again:?}");
        // Another kind: FireRed's refusal, nothing changes.
        let mut app = app_in("Route2_House", &[("CHARMANDER", 12), ("ABRA", 8)], &[], &[]);
        let said = talk(&mut app, "Route2_House_EventScript_Reyley", &[], Pick::Slot(0)).said;
        assert!(said.iter().any(|l| l.contains("That's no ABRA!")), "{said:?}");
        let session = app.world().resource::<Session>();
        assert!(session.state.party.iter().all(|m| m.ot_name.is_none()) && !session.state.events.flag_get(FLAG_DID_MIMIEN_TRADE));
    }

    /// MAP SCENES off turns off FireRed's map scenes and nothing this game adds: its own people stand on the map as the
    /// world is loaded (the REMAKER at his desk, the two halves of the desk beside him that the egg rests on).
    #[test]
    fn with_map_scenes_off_the_games_own_people_stand_on_the_map() {
        let mut app = app_in("CeladonCity_Condominiums_3F", &[("CHARMANDER", 12)], &[], &[]);
        for _ in 0..2 {
            app.update();
        }
        let field = app.world().resource::<Field>();
        for id in [742, 743, 744] {
            assert!(field.actors.displayed(id).is_some(), "{id} is not loaded");
        }
        let people = &app.world().resource::<Simulation>().world.map("celadon_condo_3f").npcs;
        let remaker = people.iter().filter(|n| n.local_id == 742).collect::<Vec<_>>();
        assert_eq!(remaker.len(), 1, "{:?}", people.iter().map(|n| n.local_id).collect::<Vec<_>>());
        assert_eq!((remaker[0].at, remaker[0].invisible), (firered_native_prototype::Cell(6, 14), false));
    }

    /// Puts the game's own people of the map the player stands on among its people (what the field's actors do each frame with the
    /// scenes on), under the rules the session holds.
    fn own_people_in(app: &mut App) {
        app.world_mut().resource_scope(|world, session: Mut<Session>| {
            let mut sim = world.resource_mut::<Simulation>();
            let map = sim.game.map.clone();
            let mut actors = firered_native_prototype::actors::Actors::default();
            actors.load(&firered_native_prototype::actors::Data::source(), &map, &session.state, &[]).unwrap();
            actors.sync(&mut sim.world, &session.state);
        });
    }

    /// FV-3, FV-6, FV-8, FV-11 through the real path, from the player's A on the trader in Cerulean's badge house: with REGIONAL FORMS
    /// off nobody is there; on, FireRed's own trade flow runs (the question, the chooser, the scene, FireRed's lines). A Kanto RATTATA
    /// is taken and the Alolan RATTATA comes at its level (OT KALANI, the form's own types and abilities, friendship 70), the form is
    /// seen on the POKeDEX, and it is not the Kanto form the trader asks for any more (the second talk refuses it in FireRed's words); a
    /// kind that is not the one asked for is refused too, and nothing changes.
    #[test]
    pub(crate) fn an_alolan_trader_takes_a_kanto_rattata_and_gives_an_alolan_one() {
        use firered_native_prototype::{core::Rules, forms};
        const SCRIPT: &str = "OwnScene_AlolanTrade_Rattata";
        let mut app = app_in("CeruleanCity_House1", &[("CHARMANDER", 12), ("RATTATA", 9)], &[], &[]);
        // Off: no one is there to talk to.
        app.world_mut().resource_mut::<Session>().state.rules = Some(Rules::firered());
        own_people_in(&mut app);
        assert!(!app.world().resource::<Simulation>().world.map("cerulean_house1").npcs.iter().any(|n| n.script == SCRIPT), "REGIONAL FORMS off: no trader");
        // On.
        app.world_mut().resource_mut::<Session>().state.rules = Some(Rules::modern());
        own_people_in(&mut app);
        // A kind that is not the one asked for: FireRed's refusal, nothing changes.
        let refused = talk(&mut app, SCRIPT, &[1], Pick::Slot(0)).said;
        assert!(refused.iter().any(|l| l.contains("That's no RATTATA!")), "{refused:?}");
        assert!(app.world().resource::<Session>().state.party.iter().all(|m| m.ot_name.is_none() && m.form == forms::KANTO));
        // The trade.
        let done = talk(&mut app, SCRIPT, &[1], Pick::Slot(1));
        let session = app.world().resource::<Session>();
        let rattata = session.data.ids["SPECIES_RATTATA"];
        assert_eq!(done.at_a, Some(rattata), "while the scene waits for A the Kanto RATTATA is still in the slot");
        let got = &session.state.party[1];
        assert_eq!((got.species, got.form, got.level, got.friendship), (rattata, forms::ALOLAN, 9, 70));
        assert_eq!((got.ot_name.as_deref(), got.nickname.as_deref()), (Some("KALANI"), Some("RATTATA")));
        let row = session.data.kind_row(rattata, forms::ALOLAN).unwrap();
        let ability = row.abilities[usize::from(got.ability_num).min(1)];
        assert!(row.abilities.contains(&ability) && ability != session.data.species[&rattata].abilities[0], "the form's own ability, never the Kanto form's");
        assert_eq!(super::super::pokemon_screen::types_of(&session.data, rattata, forms::ALOLAN), vec![17, 0], "DARK and NORMAL (FireRed's numbers: no FAIRY to leave out)");
        assert!(session.state.pokedex.forms_seen(rattata) == vec![forms::ALOLAN] && session.state.pokedex.caught_national(19));
        assert!(session.state.is_other_trainer(got) && session.state.party.len() == 2);
        // Once, as each of FireRed's in-game trades is: the flag is set, a second Kanto RATTATA is not taken, nothing is asked.
        assert!(app.world().resource::<Session>().state.events.flag_get(firered_native_prototype::game_flags::id("FLAG_GAME_ALOLAN_TRADE_RATTATA")));
        app.world_mut().resource_scope(|_, mut session: Mut<Session>| {
            let second = firered_native_prototype::core::Pokemon::create(&session.data, &mut firered_native_prototype::core::Rng { state: 3, calls: 0 }, rattata, 5, 15, Some(7), firered_native_prototype::core::OtId::Player, 1).unwrap();
            session.state.party.push(second);
        });
        let again = talk(&mut app, SCRIPT, &[1], Pick::Slot(2)).said;
        assert!(again.iter().any(|l| l.contains("Thanks again")), "{again:?}");
        let session = app.world().resource::<Session>();
        assert_eq!((session.state.party[1].form, session.state.party[2].form, session.state.party[2].ot_name.is_none()), (forms::ALOLAN, forms::KANTO, true));
    }

    /// FV-3: one trader per kind, ten in all, each with a flag of its own (FireRed's unused 0x0B0 to 0x0BA but 0x0B6, listed in game-flags.json),
    /// and the places they stand in are Cerulean's badge house (two, moved there from its Center), and the Vermilion, Route 10, Lavender, Celadon and Fuchsia Centers.
    #[test]
    fn each_alolan_trader_has_a_flag_of_its_own_and_a_place_in_a_center() {
        let kinds = ["RATTATA", "GEODUDE", "DIGLETT", "SANDSHREW", "VULPIX", "RAICHU", "MAROWAK", "MEOWTH", "GRIMER", "EXEGGUTOR"];
        let ids: Vec<u16> = kinds.iter().map(|k| firered_native_prototype::game_flags::id(&format!("FLAG_GAME_ALOLAN_TRADE_{k}"))).collect();
        assert_eq!(ids, vec![0x0B0, 0x0B1, 0x0B2, 0x0B3, 0x0B4, 0x0B5, 0x0B7, 0x0B8, 0x0B9, 0x0BA]);
        let people = &firered_native_prototype::own_scenes::file().people;
        let mut centers = std::collections::BTreeMap::<String, usize>::new();
        for k in kinds {
            let p = people.iter().find(|p| p.id == format!("ALOLAN_TRADER_{k}")).expect(k);
            *centers.entry(p.map.clone()).or_default() += 1;
        }
        assert_eq!(centers.into_iter().collect::<Vec<_>>(), [("celadon_center".to_string(), 2), ("cerulean_house1".to_string(), 2), ("fuchsia_center".to_string(), 1), ("lavender_center".to_string(), 2), ("route10_center".to_string(), 1), ("vermilion_center".to_string(), 2)]);
    }

    /// SAIGE in the Underground Path's north house, the same way: a NIDORAN-male for MS. NIDO, FireRed's side of the table (never
    /// LeafGreen's MR. NIDO), holding her TINY MUSHROOM; the two NIDORAN's names are FireRed's, with their signs, in the one table.
    #[test]
    fn saige_trades_ms_nido_with_her_held_item_and_the_names_are_firereds() {
        let mut app = app_in("UndergroundPath_NorthEntrance", &[("NIDORAN_M", 15)], &[], &[]);
        let said = talk(&mut app, "UndergroundPath_NorthEntrance_EventScript_Saige", &[1], Pick::Slot(0)).said;
        let session = app.world().resource::<Session>();
        let got = &session.state.party[0];
        assert_eq!((session.data.ids["SPECIES_NIDORAN_F"], session.data.ids["ITEM_TINY_MUSHROOM"]), (got.species, got.held_item), "{said:?}");
        assert_eq!((got.nickname.as_deref(), got.ot_name.as_deref(), got.ot_id, got.level), (Some("MS. NIDO"), Some("SAIGE"), 63184, 15));
        assert!(said.iter().any(|l| l.contains("SAIGE sent over MS. NIDO.")), "{said:?}");
        let (f, m) = (session.data.ids["SPECIES_NIDORAN_F"], session.data.ids["SPECIES_NIDORAN_M"]);
        assert_eq!((session.data.species_label(f).as_str(), session.data.species_label(m).as_str()), ("NIDORAN\u{2640}", "NIDORAN\u{2642}"));
        assert_eq!(team_screen::species_name(&session.data, session.data.ids["SPECIES_MR_MIME"]), "MR. MIME", "the Summary reads the same table");
    }

    /// The fishing guru's brother in Route 12's house (data/maps/Route12_FishingHouse, pokemon_size_record.c): a MAGIKARP shown to him is
    /// measured by its personality and IVs; the first one sets the record and earns the NET BALL, the same again is "the same size", a
    /// smaller one "doesn't measure up" to the record's length, and backing out of the chooser changes nothing. Lengths worked out by hand
    /// from the table: personality 0x1234 and IVs 3, 5, 6, 2, 9, 4 make the hash 0x3D08 (15624), in the 800 band at 79 steps: 879,
    /// 9 dm x 879 / 10 = 791 tenths of a centimetre = 31.1 in; hash 0 is 261 = 10.2 in.
    #[test]
    fn the_fishing_guru_s_brother_measures_a_magikarp_against_the_record() {
        const GURU: &str = "Route12_FishingHouse_EventScript_FishingGuruBrother";
        let mut app = app_in("Route12_FishingHouse", &[("MAGIKARP", 10)], &[0x255], &[]);
        let net_ball = app.world().resource::<Session>().data.ids["ITEM_NET_BALL"];
        {
            let mon = &mut app.world_mut().resource_mut::<Session>().state.party[0];
            mon.personality = 0x1234;
            mon.ivs = [3, 5, 6, 2, 9, 4];
        }
        let count = |app: &App| {
            let s = app.world().resource::<Session>();
            s.data.pocket(net_ball).map_or(0, |p| s.state.bag.pockets[p].iter().filter(|x| x.item == net_ball).map(|x| u32::from(x.quantity)).sum::<u32>())
        };
        // Backing out of the chooser: no record, nothing given.
        talk(&mut app, GURU, &[], Pick::Cancel);
        assert_eq!((app.world().resource::<Session>().state.events.var_get(0x4040).unwrap(), count(&app)), (0, 0));
        // The first one: a record, "Whoa! 31.1 inches!", and the NET BALL.
        let said = talk(&mut app, GURU, &[], Pick::Slot(0)).said;
        assert!(said.iter().any(|l| l.contains("Whoa!") && l.contains("31.1 inches!")), "{said:?}");
        assert_eq!((app.world().resource::<Session>().state.events.var_get(0x4040).unwrap(), count(&app)), (15624, 1));
        // The same one again.
        let said = talk(&mut app, GURU, &[], Pick::Slot(0)).said;
        assert!(said.iter().any(|l| l.contains("31.1 inches?")) && said.iter().any(|l| l.contains("same size as the one")), "{said:?}");
        // A smaller one (hash 0, 10.2 in): it does not measure up to the 31.1-inch one; the record stays.
        {
            let mon = &mut app.world_mut().resource_mut::<Session>().state.party[0];
            mon.personality = 0;
            mon.ivs = [0; 6];
        }
        let said = talk(&mut app, GURU, &[], Pick::Slot(0)).said;
        assert!(said.iter().any(|l| l.contains("10.2 inches long")) && said.iter().any(|l| l.contains("31.1-inch one")), "{said:?}");
        assert_eq!((app.world().resource::<Session>().state.events.var_get(0x4040).unwrap(), count(&app)), (15624, 1));
    }
}

#[cfg(test)]
mod scripted_walk_tests {
    use super::*;

    /// BL-3243 (the owner's photo): in Pewter City the Gym guide's script walks the player. On a map whose ground is not 0
    /// the player is drawn on that ground at every step of the script's walk (the walk once kept him at 0, three below the
    /// street, with the camera on the ground), no box is up empty and the field is not free (so no controls bar) while
    /// the script runs. Through the field's own update, the script's own lines turned with the confirm key.
    #[test]
    fn a_scripts_walk_keeps_the_player_on_the_ground_with_no_empty_box_and_no_controls_bar() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pewter");
        game.map = "pewter".into();
        game.position = firered_native_prototype::Cell(41, 22);
        game.facing = firered_native_prototype::Cell(1, 0);
        let session = Session::new_game(Default::default(), &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.music = false;
        prefs.letsgo_scenery = true;
        prefs.quick_start = false;
        // Pewter's streets are 3.0 above the sea, as the installed import has them (the map's base height).
        let mut scenery = super::super::models::Scenery::default();
        scenery.bases.insert("pewter".into(), 3.0);
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(scenery)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(true, Default::default(), true))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::screens_up::ScreensUp>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        // The map loads; then the player steps onto the guide's trigger (42, 22).
        for _ in 0..600 {
            app.update();
            if !app.world().resource::<Field>().entering() {
                break;
            }
        }
        app.world_mut().resource_mut::<Simulation>().game.position = firered_native_prototype::Cell(42, 22);
        let (mut walked, mut ran, mut ended) = (0, false, false);
        for frame in 0..9000 {
            if app.world().resource::<Simulation>().game.dialogue.is_some() && frame % 8 == 0 {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
            }
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
            let world = app.world();
            let (field, simulation, session, prefs) = (world.resource::<Field>(), world.resource::<Simulation>(), world.resource::<Session>(), world.resource::<Preferences>());
            if field.active() {
                ran = true;
                if simulation.game.dialogue.is_none() {
                    assert!(!super::super::text_box_needed(prefs, simulation, session, field), "frame {frame}: a box is up with nothing in it");
                    assert!(!super::super::field_free(prefs, simulation, session, field), "frame {frame}: the controls bar would show during the script");
                }
                if field.player_walked {
                    walked += 1;
                    assert!((simulation.displayed.y - 3.0).abs() < 1e-4, "frame {frame}: drawn at {} on a street at 3", simulation.displayed.y);
                    // The camera the presentation builds from that drawn position (one frame of reference): its boom stays in
                    // the rig's range and its eye above his head's height, on every frame of the walk.
                    let target = simulation.displayed + Vec3::Y * 1.15;
                    let scenery = world.resource::<super::super::models::Scenery>();
                    let (pitch, boom) = super::super::presentation::clear_view(&simulation.world, &simulation.game.map, scenery, true, target, 0., 0.42, firered_native_prototype::riding::CAMERA_BOOM);
                    let direction = super::super::presentation::boom_direction(0., pitch);
                    assert!((super::super::presentation::MIN_BOOM..=4.6).contains(&boom), "frame {frame}: boom {boom}");
                    let eye = super::super::presentation::eye_of(target, direction, boom, |x, z| scenery.ground(true, &simulation.game.map, x, z));
                    assert!(eye.y - simulation.displayed.y >= 1.2, "frame {frame}: the eye is {} above his feet", eye.y - simulation.displayed.y);
                    assert!(eye.distance(target) < 5., "frame {frame}: the eye is {} from what it follows", eye.distance(target));
                }
            } else if ran {
                ended = true;
                break;
            }
        }
        { let w = app.world(); let (f, sim) = (w.resource::<Field>(), w.resource::<Simulation>()); assert!(ran && ended, "the guide's script did not run to its end: ran {ran} ended {ended} walked {walked} entering {} label {} map {} pos {:?} dialogue {:?} locked {} waiting {}", f.entering(), f.script_label, sim.game.map, sim.game.position, sim.game.dialogue, sim.game.script_locked, f.waiting.is_some()); }
        assert!(walked > 100, "the script walked the player only {walked} frames");
    }
}

/// BUG-62b49e98: Four Island's arrival scene at the game's own clock (a window's frames, not the replay's), each of the scene's last four commands.
#[cfg(test)]
mod four_island_scene_tests {
    use super::*;
    use firered_native_prototype::Cell;
    use std::time::Duration;

    /// The rig of the guide's walk, but with the field's clock as a window gives it (`Replay` not a scene, `Time` advancing by a frame of
    /// `frame_ms` milliseconds each update), the player on Four Island at the cell the check places him.
    fn rig(frame_ms: u64) -> App {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "four_island");
        game.map = "four_island".into();
        game.position = Cell(12, 13);
        game.facing = Cell(0, -1);
        let session = Session::new_game(Default::default(), &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.music = false;
        prefs.letsgo_scenery = true;
        prefs.quick_start = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(super::super::models::Scenery::default())
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::screens_up::ScreensUp>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(frame_ms));
        app
    }

    /// The Mash step as the check plays it: Space every 20th frame while anything holds the player; done when 60 frames pass free.
    fn mash(app: &mut App, frame_ms: u64, limit: u32) -> Result<u32, String> {
        let mut free_for = 0;
        for t in 0..limit {
            let busy = {
                let w = app.world();
                let (s, f) = (w.resource::<Simulation>(), w.resource::<Field>());
                s.game.dialogue.is_some() || s.game.script_locked || s.game.pending_script.is_some() || f.active()
            };
            if busy {
                free_for = 0;
                if t % 20 == 10 {
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
                }
            } else {
                free_for += 1;
            }
            if free_for > 60 && t > 40 {
                return Ok(t);
            }
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(frame_ms));
        }
        let w = app.world();
        let (s, f) = (w.resource::<Simulation>(), w.resource::<Field>());
        Err(format!("still busy: locked {} dialogue {} entering {} waiting {} {}", s.game.script_locked, s.game.dialogue.is_some(), f.entering(), f.waiting_on(), f.stall_report()))
    }

    /// The settings and the state the check's run has when it reaches Four Island: the story mode, no wild encounters or roaming, free movement
    /// with the third-person camera, the team of the egg walk (PIDGEY, PIDGEY, CHARMANDER), a Day Care that has taken two Pokemon.
    fn as_the_check_has_it(app: &mut App) {
        use firered_native_prototype::core::{OtId, Play, Pokemon};
        {
            let mut p = app.world_mut().resource_mut::<Preferences>();
            p.wild_encounters = false;
            p.roaming = false;
            p.music = true;
            p.free_move = true;
            p.third_person = true;
        }
        let mut session = app.world_mut().resource_mut::<Session>();
        session.state.play = Some(Play::Story);
        session.state.party.clear();
        for (species, personality, ot) in [("SPECIES_PIDGEY", 0xFF_u32, OtId::Preset(31337)), ("SPECIES_PIDGEY", 0x00, OtId::Player), ("SPECIES_CHARMANDER", 0x00, OtId::Player)] {
            let Session { data, state, .. } = &mut *session;
            let id = data.ids[species];
            let m = Pokemon::create(data, &mut state.rng, id, 5, 31, Some(personality), ot, state.trainer_id).expect("a Pokemon");
            state.party.push(m);
        }
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.free_active = true;
    }

    /// The same scene with the check's settings and state, and with RED walked to and fro in the Day Care's room (the egg walk's arrow keys)
    /// right up to the Place, as the check's step before it does.
    #[test]
    fn the_arrival_scene_ends_with_the_check_s_settings_after_the_egg_walk() {
        for frame_ms in [4_u64, 16] {
            let mut app = rig(frame_ms);
            as_the_check_has_it(&mut app);
            {
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                sim.game.map = "four_island_day_care".into();
                sim.game.position = Cell(6, 6);
            }
            for t in 0..300 {
                if t > 100 {
                    let key = if (t / 40) % 2 == 0 { KeyCode::ArrowRight } else { KeyCode::ArrowLeft };
                    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
                }
                app.update();
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.release(KeyCode::ArrowRight);
                keys.release(KeyCode::ArrowLeft);
                keys.clear();
                app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(frame_ms));
            }
            app.world_mut().resource_mut::<Simulation>().place("four_island", Cell(12, 13), Some(Cell(0, -1)));
            for _ in 0..120 {
                app.update();
                app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(frame_ms));
            }
            let r = mash(&mut app, frame_ms, 12000);
            assert!(r.is_ok(), "frame {frame_ms} ms: {r:?}");
            assert_eq!(app.world().resource::<Session>().state.events.var_get(0x4086).unwrap(), 1, "frame {frame_ms} ms: the scene was played to its end");
        }
    }

    /// Four Island's people as the scene has them: the field's actors for the map, the game on it, and the rival's (local id 10) own movement.
    fn island() -> (Field, firered_native_prototype::Game, Session, firered_native_prototype::World) {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "four_island");
        game.map = "four_island".into();
        game.position = Cell(12, 13);
        let session = Session::new_game(Default::default(), &mut game, &world);
        let mut field = Field::new(0);
        field.actors.load(&field.actor_data, "four_island", &session.state, &[]).unwrap();
        (field, game, session, world)
    }
    fn tick(field: &mut Field, game: &mut firered_native_prototype::Game, world: &firered_native_prototype::World, frames: u32) {
        let around = firered_native_prototype::actors::Around { world, frozen: true, selected: 0 };
        for _ in 0..frames {
            field.actors.tick(&field.data, game, &around).unwrap();
        }
    }

    /// FireRed: a removed object's movement ends with it (RemoveObjectAndFreeTempObjEventId frees the object; its movement script is
    /// no more). A person taken off the map while his walk is still under way holds no movement task, so the script's end is not held by him.
    #[test]
    fn a_person_taken_off_the_map_mid_walk_holds_no_movement_task() {
        let (mut field, mut game, mut session, world) = island();
        let exit = field.data.label("FourIsland_Movement_RivalExit").unwrap();
        field.actors.apply(10, exit, &game);
        tick(&mut field, &mut game, &world, 5);
        assert!(field.actors.busy(), "the walk is under way");
        field.actors.command(&mut session.state, "removeobject", 10, &[]).unwrap();
        assert!(!field.actors.busy(), "tasks held by [{}]", field.actors.task_holders());
    }

    /// A scripted walk is not stopped by who stands in its way (the walk of a script goes through the cell: `step` asks for no collision), so a
    /// person whose way is blocked by RED's cell still ends his task.
    #[test]
    fn a_scripted_walk_blocked_by_red_s_cell_still_ends() {
        let (mut field, mut game, _session, world) = island();
        let at = field.actors.actors.iter().find(|a| a.object.local_id == 10).unwrap().at;
        game.position = Cell(at.0, at.1 + 1);
        let exit = field.data.label("FourIsland_Movement_RivalExit").unwrap();
        field.actors.apply(10, exit, &game);
        tick(&mut field, &mut game, &world, 600);
        assert!(!field.actors.busy(), "tasks held by [{}]", field.actors.task_holders());
    }

    /// RED's own task (applymovement 255) ends by itself, at the cell the free movement had him on or not.
    #[test]
    fn red_s_own_scripted_walk_ends() {
        let (mut field, mut game, _session, world) = island();
        let watch = field.data.label("FourIsland_Movement_PlayerWatchRivalExit").unwrap();
        field.actors.apply(255, watch, &game);
        assert!(field.actors.busy());
        tick(&mut field, &mut game, &world, 600);
        assert!(!field.actors.busy(), "tasks held by [{}]", field.actors.task_holders());
    }

    /// The check's Place onto Four Island from the Day Care's room (a map the field had taken in before): the scene plays and the hold ends.
    #[test]
    fn a_place_onto_four_island_from_another_map_plays_the_scene_out() {
        let mut app = rig(8);
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.game.map = "four_island_day_care".into();
            sim.game.position = Cell(6, 6);
        }
        for _ in 0..120 {
            app.update();
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(8));
        }
        app.world_mut().resource_mut::<Simulation>().place("four_island", Cell(12, 13), Some(Cell(0, -1)));
        for _ in 0..120 {
            app.update();
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(8));
        }
        let r = mash(&mut app, 8, 12000);
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(app.world().resource::<Session>().state.events.var_get(0x4086).unwrap(), 1, "the scene was played to its end");
    }

    #[test]
    fn the_arrival_scene_ends_at_a_windows_frame_rate() {
        for frame_ms in [4_u64, 8, 16, 33] {
            let mut app = rig(frame_ms);
            // The check's Wait(120): the map is taken in and the scene begins.
            for _ in 0..120 {
                app.update();
                app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(frame_ms));
            }
            let r = mash(&mut app, frame_ms, 12000);
            assert!(r.is_ok(), "frame {frame_ms} ms: {r:?}");
            let scene = app.world().resource::<Session>().state.events.var_get(0x4086).unwrap();
            assert_eq!(scene, 1, "frame {frame_ms} ms: the scene was played to its end (VAR_MAP_SCENE_FOUR_ISLAND)");
        }
    }
}

/// 0.13.0 T-4: the S.S. ANNE leaves as the player sees the script play.
#[cfg(test)]
mod ss_anne_tests {
    use super::*;
    use firered_native_prototype::sound::Request;
    use firered_native_prototype::Cell;

    /// VAR_MAP_SCENE_VERMILION_CITY (include/constants/vars.h) and FLAG_HIDE_SS_ANNE (flags.h).
    const SCENE: u16 = 0x407E;
    const HIDE_SS_ANNE: u16 = 0x087;

    /// The player comes out of the ship onto the harbour with the CUT in his bag (the scene variable at 1), and the field's own
    /// update plays SSAnne_Exterior_ExitSSAnne: `getplayerxy` reads where he stands, the 50 frames' wait, the horn, the ship slides
    /// a fifth of a pixel a frame until its x is below -120 pixels (FireRed's `Task_SSAnneRun` on the screen's x the camera gives
    /// it), the horn again, 40 frames, the ship's object is taken off the map (FLAG_HIDE_SS_ANNE), RED walks up and is warped to
    /// Vermilion, where the scene variable goes on to 3 (the sailor says the ship set sail).
    #[test]
    fn the_ship_leaves_as_the_player_sees_firered_s_script_play() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "ssanne_exterior");
        game.map = "ssanne_exterior".into();
        // The cell he comes out on: the corridor's door (32, 14), south of FireRed's y 7, so the script has him turn in place.
        game.position = Cell(32, 14);
        game.facing = Cell(0, 1);
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        session.state.events.var_set(SCENE, 1).unwrap();
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.music = false;
        prefs.quick_start = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(true, Default::default(), true))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::screens_up::ScreensUp>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, update);
        let (mut began, mut slid, mut wake_seen, mut puffs_seen, mut waited) = (None, 0, false, 0usize, 0u32);
        let mut boat_cell = None;
        for frame in 0..30_000u32 {
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
            let world = app.world();
            let (field, simulation) = (world.resource::<Field>(), world.resource::<Simulation>());
            if boat_cell.is_none() {
                boat_cell = field.actors.actors.iter().find(|a| a.object.local_id == 1 && a.present).map(|a| a.at.0);
            }
            let d = &field.departure;
            if d.active() {
                began.get_or_insert(frame);
                slid = slid.min(d.boat_offset());
                wake_seen |= d.wake_offset().is_some();
                puffs_seen = puffs_seen.max(d.smoke_offsets().len());
                // The script holds (`waitstate`) while the task runs: the player has not been warped away.
                assert_eq!(simulation.game.map, "ssanne_exterior", "frame {frame}");
            } else if began.is_none() {
                waited += 1;
            }
            if simulation.game.map == "vermilion" && !field.active() && !field.entering() && world.resource::<Session>().state.events.var_get(SCENE).unwrap() == 3 {
                break;
            }
        }
        let world = app.world();
        let (field, simulation, session) = (world.resource::<Field>(), world.resource::<Simulation>(), world.resource::<Session>());
        let boat = boat_cell.expect("the ship's object stood on the harbour");
        // The ship began after the script's wait of 50 frames, and slid until its x on the screen was below -120 pixels: the camera on
        // the player (cell 32) puts the boat's cell at 120 + 16 * (boat - 32); the first x2 that takes it below is -(that + 121).
        assert!(began.is_some() && waited >= 50, "the departure began after {waited} frames of the script: {began:?}");
        let start = 120 + 16 * (boat - 32);
        assert_eq!(slid, -(start + 121), "the boat slid a pixel every five frames, to the frame its x was below -120");
        assert!(wake_seen && puffs_seen >= 1, "the wake and the smoke were there (wake {wake_seen}, puffs {puffs_seen})");
        // The horn at the special and again when the ship is gone: SE_SS_ANNE_HORN twice, none of its own at any other time.
        let horns = session_horns(app.world());
        assert_eq!(horns, 2, "the horn sounded {horns} times");
        // Afterwards: the object is off the map, the player stands in Vermilion where the scene walked him, the scene variable is 3.
        assert!(session.state.events.flag_get(HIDE_SS_ANNE), "the ship's object was removed");
        assert_eq!(session.state.events.var_get(SCENE).unwrap(), 3);
        assert_eq!(simulation.game.map, "vermilion");
        assert_eq!(simulation.game.position, Cell(23, 32), "warped to (23, 34) and walked up two");
        assert!(!field.departure.begun(), "the scene is over with the script");
    }

    /// How many times SE_SS_ANNE_HORN was asked for.
    fn session_horns(world: &bevy::prelude::World) -> usize {
        let sound = world.resource::<super::super::sound_device::SoundPlayer>();
        sound.sounds.requests().iter().filter(|r| **r == Request::Effect(firered_native_prototype::ss_anne_scene::SE_SS_ANNE_HORN)).count()
    }
}

/// B-14: the music a trainer plays when he spots the player.
#[cfg(test)]
mod trainer_music_tests {
    use super::*;
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

    /// Every trainer in the game's data has the song PlayTrainerEncounterMusic's switch gives his kind (battle_setup.c: FEMALE, GIRL
    /// and TWINS play 284; MALE, INTENSE, COOL, SWIMMER, ELITE_FOUR, HIKER, INTERVIEWER and RICH 285; every other kind 283), by one
    /// assertion over all of them: the imported table is FireRed's own, this is the C's switch written once as the oracle.
    #[test]
    fn every_trainer_has_the_song_the_switch_gives_his_kind() {
        let core = firered_native_prototype::core::Data::source();
        let switch = |kind: &str| match kind {
            "TRAINER_ENCOUNTER_MUSIC_FEMALE" | "TRAINER_ENCOUNTER_MUSIC_GIRL" | "TRAINER_ENCOUNTER_MUSIC_TWINS" => 284,
            "TRAINER_ENCOUNTER_MUSIC_MALE" | "TRAINER_ENCOUNTER_MUSIC_INTENSE" | "TRAINER_ENCOUNTER_MUSIC_COOL" | "TRAINER_ENCOUNTER_MUSIC_SWIMMER" | "TRAINER_ENCOUNTER_MUSIC_ELITE_FOUR"
            | "TRAINER_ENCOUNTER_MUSIC_HIKER" | "TRAINER_ENCOUNTER_MUSIC_INTERVIEWER" | "TRAINER_ENCOUNTER_MUSIC_RICH" => 285,
            _ => 283,
        };
        let wrong: Vec<String> = core
            .trainers
            .iter()
            .filter(|(id, t)| core.encounter_song(id.parse().unwrap()) != Some(switch(&t.encounter)))
            .map(|(id, t)| format!("{id} {} {}", t.key, t.encounter))
            .collect();
        assert!(!core.trainers.is_empty() && wrong.is_empty(), "{wrong:?}");
    }

    /// A spotting trainer whose own `trainerbattle` is a NO_MUSIC mode plays none (the mode is read from his command), and one in an
    /// ordinary mode plays his song: one decision for a spotted and a talked-to trainer.
    #[test]
    fn the_modes_that_play_no_song_play_none() {
        let core = firered_native_prototype::core::Data::source();
        let mut field = Field::new(0);
        for mode in [1, 8] {
            field.encounter = None;
            field.start_encounter_music(&core, 102, mode);
            assert_eq!(field.encounter, None, "mode {mode}");
        }
        field.start_encounter_music(&core, 102, 0);
        assert_eq!(field.encounter, core.encounter_song(102));
        // LT. SURGE's and the gym leaders' own commands (TRAINER_BATTLE_CONTINUE_SCRIPT_NO_MUSIC) are read from the script itself.
        let data = Data::source();
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut modes = std::collections::BTreeSet::new();
        for map in &world.maps {
            for npc in &map.npcs {
                if let Ok(vm) = Vm::start(&data, &npc.script) {
                    if let Some(mode) = vm.peek_battle_mode(&data) {
                        modes.insert(mode);
                    }
                }
            }
        }
        assert!(modes.contains(&0), "{modes:?}");
    }

    /// The real update path (the field's system and the music's, as the game runs them): a trainer in the Viridian Forest sees the
    /// player, and the encounter song is asked for at the "!", the battle's song when the battle begins, and the field's after it.
    #[test]
    fn a_trainer_who_spots_the_player_plays_his_song_then_the_battles_then_the_fields() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = Game::new(&world, "viridian_forest");
        game.map = "viridian_forest".into();
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 40, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        // A trainer of the forest who sees two or more cells and has not been fought, and the cell he sees the player from.
        let mut probe = Field::new(0);
        probe.actors.load(&probe.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (at, facing, sight, trainer) = probe
            .actors
            .actors
            .iter()
            .filter(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .find_map(|a| Vm::start(&probe.data, &a.object.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)).map(|t| (a.at, a.facing, a.object.trainer_sight as i32, t)))
            .expect("a trainer with sight 2 or more in the forest");
        let song = session.data.encounter_song(trainer).unwrap();
        let spotted = super::super::music::encounter_file(song).unwrap();
        game.position = Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight);
        game.facing = Cell(-facing.0, -facing.1);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.battle_slice = true;
        prefs.music = false;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-trainer-music-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("music")).unwrap();
        let forest = super::super::music::map_song(world.map("viridian_forest").music);
        for f in [spotted, "battle_trainer", forest] {
            std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
        }
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .insert_resource(super::super::music::Music::new(dir.clone(), true))
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .add_systems(Update, (update, super::super::music::update).chain());
        app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
        let mut heard: Vec<(u32, &'static str)> = Vec::new();
        let mut battle_at = None;
        for frame in 0..6000u32 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.release(KeyCode::Space);
                if frame % 12 == 0 {
                    keys.press(KeyCode::Space);
                }
            }
            app.update();
            let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
            if heard.last().map(|h| h.1) != Some(wanted) {
                heard.push((frame, wanted));
            }
            if app.world().resource::<super::super::battle_screen::Screen>().active {
                battle_at = Some(frame);
                break;
            }
        }
        assert!(battle_at.is_some(), "the trainer never began a battle: {heard:?}");
        // The battle runs a while (the battle's song), then the player wins: the script goes on and the field's own song is asked
        // for again.
        for _ in 0..30 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
            app.update();
        }
        {
            let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
            screen.battle.winner = Some(0);
            screen.active = false;
        }
        for frame in 0..600u32 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
            app.update();
            let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
            if heard.last().map(|h| h.1) != Some(wanted) {
                heard.push((10_000 + frame, wanted));
            }
        }
        let names: Vec<&str> = heard.iter().map(|h| h.1).collect();
        // The forest's song, the trainer's at the "!", the battle's at its start, the forest's again after it.
        assert_eq!(names, [forest, spotted, "battle_trainer", forest], "{heard:?}");
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }
}

#[cfg(test)]
mod no_save_tests {
    use super::*;
    use super::super::team_screen::{self, Mode, Press, Team};
    use firered_native_prototype::{core::{OtId, Pokemon}, Game, Input};
    use std::path::PathBuf;

    #[derive(Clone, Copy, Debug)]
    enum Case {
        /// A line is up and the script waits for a button.
        Message,
        /// The script's own pause (`delay 20`): time stands still, so it waits.
        Delay,
        /// Daisy's chooser: the team screen opened by the script, the script waiting on it.
        Chooser,
        /// No script at all: the player stands free in the field (the menu may open).
        Free,
        /// The Cable Club's save prompt (`special Field_AskSaveTheGame`): SAVE's question is up over the field, the script waiting on it.
        Save,
        /// The same question asked on the way into the Trade Center (CableClub_EventScript_TradeCenter).
        SaveTrade,
    }

    struct Rig {
        app: App,
        file: PathBuf,
        recovery: PathBuf,
        before: Vec<u8>,
        hp: u16,
        _dir: firered_native_prototype::TestPath,
    }

    fn press(app: &mut App, key: KeyCode) {
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
        }
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        app.update();
    }
    fn tick(app: &mut App, keys: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            if keys {
                input.press(KeyCode::Space);
            }
        }
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
        app.update();
    }

    /// A game with saving ON and a real save file in a temp folder, a script started and left waiting as `case` says.
    fn waiting(case: Case) -> Rig {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-nosave-{}-{case:?}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("test-save.json");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open(file.clone(), true, &mut game, &world);
        session.autosave = true;
        for _ in 0..2 {
            let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(mon);
        }
        let hp = session.state.party[0].hp;
        session.state.party[0].hp = 1;
        session.state.events.var_set(0x4025, 500).unwrap();
        session.save_now(&game).unwrap();
        let before = std::fs::read(&file).unwrap();
        // Anything that saved again would differ from these bytes (the money is part of the file).
        session.state.money += 1;
        let label = match case {
            Case::Chooser => ("PalletTown_RivalsHouse_EventScript_GroomMon", "DAISY"),
            Case::Save => ("CableClub_EventScript_TryEnterColosseum", ""),
            Case::SaveTrade => ("CableClub_EventScript_TradeCenter", ""),
            _ => ("PalletTown_EventScript_SignLadyShowSign", ""),
        };
        if !matches!(case, Case::Free) {
            game.pending_script = Some((label.0.into(), label.1.into()));
        }
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<Team>()
        // persistence::update counts the save line in the game's frames and reads main's replay resource, not this screen's `Replay`.
        .insert_resource(super::super::smoke::Replay::new(false, Default::default(), false, false))
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .insert_resource(Time::<Real>::default())
        .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<super::super::gamepad::Pad>()
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::start_menu::StartMenu>()
        .init_resource::<super::super::bag_screen::BagScreen>()
        .init_resource::<super::super::trainer_card::TrainerCard>()
        .init_resource::<super::super::fame_screen::FameScreen>()
        .init_resource::<super::super::ride_field::SelectPicker>()
        .init_resource::<super::super::town_map_screen::TownMapScreen>()
        .init_resource::<super::super::hall_of_fame_screen::HallOfFameScreen>()
        .init_resource::<super::super::pokedex_screen::PokedexScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::report::ReportScreen>()
        .init_resource::<super::super::launcher::Launcher>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::ride_field::RideAsk>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .add_message::<AppExit>()
        .add_message::<bevy::input::keyboard::KeyboardInput>()
        .add_systems(Update, (super::super::team_screen::controls, super::super::launcher::controls, super::super::start_menu::controls, update, super::super::input, super::super::persistence::update).chain())
        .add_systems(Last, super::super::persistence::on_exit);
        app.world_mut().spawn((Window::default(), bevy::window::CursorOptions::default(), bevy::window::PrimaryWindow));
        // The script is started and runs to its wait.
        let mut still = false;
        for n in 0..4000 {
            let waiting = match case {
                Case::Message => app.world().resource::<Simulation>().game.dialogue.is_some() && app.world().resource::<Field>().active(),
                Case::Delay => matches!(app.world().resource::<Field>().waiting, Some(Host::Delay(_))),
                Case::Free => n >= 4,
                Case::Save | Case::SaveTrade => app.world().resource::<super::super::start_menu::StartMenu>().script_save,
                Case::Chooser => {
                    if app.world().resource::<Field>().wants_choice() {
                        app.world_mut().resource_mut::<Field>().answer_choice(1, true);
                    }
                    app.world().resource::<Team>().open
                }
            };
            if waiting {
                still = true;
                break;
            }
            // The message case never presses a button; the others answer what comes before their wait.
            tick(&mut app, !matches!(case, Case::Message) && n % 4 == 0);
        }
        assert!(still, "{case:?}: the script never reached its wait");
        let recovery = file.with_extension("recovery.json");
        Rig { app, file, recovery, before, hp, _dir: dir }
    }

    /// What the player does on a screen: A, B, right, down, or the menu button.
    #[derive(Clone, Copy)]
    enum Act {
        A,
        B,
        Right,
        Down,
        Menu,
    }

    /// One act as the player makes it: on the keyboard, or on a controller (its button goes through the gamepad's own
    /// context and mapping, the keys it stands for on the screen that is up, gamepad.rs).
    fn act(app: &mut App, pad: bool, a: Act) {
        use bevy::input::gamepad::GamepadButton as B;
        if !pad {
            let key = match a {
                Act::A => KeyCode::Space,
                Act::B => KeyCode::Escape,
                Act::Right => KeyCode::ArrowRight,
                Act::Down => KeyCode::ArrowDown,
                Act::Menu => KeyCode::Enter,
            };
            return press(app, key);
        }
        let button = match a {
            Act::A => B::South,
            Act::B => B::East,
            Act::Right => B::DPadRight,
            Act::Down => B::DPadDown,
            Act::Menu => B::Start,
        };
        let ctx = {
            let w = app.world();
            super::super::gamepad::context(
                w.resource::<Preferences>(),
                w.resource::<Simulation>(),
                w.resource::<super::super::battle_screen::Screen>(),
                w.resource::<Field>(),
                w.resource::<Session>(),
                w.resource::<super::super::start_menu::StartMenu>(),
                w.resource::<super::super::launcher::Launcher>(),
                w.resource::<super::super::boxes_screen::BoxesScreen>(),
                w.resource::<super::super::team_screen::Team>(),
                false,
            )
        };
        for key in super::super::gamepad::button_keys(ctx, button) {
            press(app, key);
        }
    }

    /// The save prompt before a link (start_menu.c Field_AskSaveTheGame): the script's own SAVE question opens over the field and the script
    /// waits; NO ends it with FALSE, so the attendant's own script says FireRed's "Please do visit again." and nothing is written; YES (and
    /// the overwrite question that follows when a save is there) saves, and VAR_RESULT is TRUE; the search for a partner that follows finds
    /// none, so the attendant says the same goodbye (a battle in the Colosseum's script, and the Trade Center's).
    #[test]
    fn the_cable_club_save_prompt_asks_saves_on_yes_and_answers_false_on_no() {
        for (case, pad, yes) in [(Case::Save, false, false), (Case::Save, false, true), (Case::Save, true, false), (Case::Save, true, true), (Case::SaveTrade, false, true), (Case::SaveTrade, true, false)] {
            let mut rig = waiting(case);
            {
                let menu = rig.app.world().resource::<super::super::start_menu::StartMenu>();
                assert!(menu.open && menu.asking == Some(true) && menu.save_ask.as_ref().is_some_and(|a| a.question() == "Would you like to save the game?"), "FireRed's question is up");
            }
            assert!(rig.app.world().resource::<Field>().active(), "the script waits on it");
            if yes {
                act(&mut rig.app, pad, Act::A);
                act(&mut rig.app, pad, Act::A);
                assert_eq!(rig.app.world().resource::<Session>().state.events.var_get(0x800d).unwrap(), 1, "saved: TRUE");
                assert!(rig.app.world().resource::<Session>().notice.is_some(), "the game was saved");
            } else {
                act(&mut rig.app, pad, Act::Right);
                act(&mut rig.app, pad, Act::A);
                assert_eq!(rig.app.world().resource::<Session>().state.events.var_get(0x800d).unwrap(), 0, "not saved: FALSE");
                assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "NO writes nothing");
            }
            let menu = rig.app.world().resource::<super::super::start_menu::StartMenu>();
            assert!(!menu.open && !menu.script_save && menu.asking.is_none(), "the whole menu closes either way");
            {
                let mut said = Vec::new();
                for n in 0..3000 {
                    // The line is read before any key is pressed on it (the one that answered NO is gone), then as the script plays on.
                    if let Some((_, pages, at)) = &rig.app.world().resource::<Simulation>().game.dialogue {
                        said.extend(pages.get(*at).cloned());
                    }
                    tick(&mut rig.app, n % 4 == 0);
                    if !rig.app.world().resource::<Field>().active() && rig.app.world().resource::<Simulation>().game.dialogue.is_none() {
                        break;
                    }
                }
                // NO is FALSE and the script gives up; YES saved and the search that follows (TryBattleLinkup, TryTradeLinkup) finds no partner
                // (LINKUP_FAILED): the same goodbye, and never the closed line.
                assert!(said.iter().any(|l| l.contains("Please do visit again")), "{said:?}");
                assert!(!said.iter().any(|l| l.contains(ENDS_EARLY)), "{said:?}");
            }
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
        }
    }

    /// The owner's report (0.17.0): EXIT, TO THE TITLE SCREEN, then NO on the save question did nothing, and EXIT again
    /// closed the game. From the player's own input, on the keyboard and on a controller: the menu button, EXIT, TO THE TITLE
    /// SCREEN, and each answer. NO (A on it), YES and B (which is NO) reach the title screen, NO and B without a save; a
    /// second try after CANCEL does too; nothing closes the game, B in the field with nothing open included; QUIT THE GAME,
    /// its own entry, still closes it.
    #[test]
    fn exit_to_the_title_screen_works_for_every_answer_and_never_closes_the_game() {
        use super::super::{launcher::Launcher, start_menu::{Entry, StartMenu}};
        fn to_exit(app: &mut App, pad: bool) {
            let at = {
                let state = &app.world().resource::<Session>().state;
                super::super::start_menu::menu_list(state, &app.world().resource::<Session>().data).iter().position(|e| *e == Entry::Exit).expect("EXIT is in the menu")
            };
            // The menu opens where it was left (on EXIT after a first try): walk down until EXIT is highlighted.
            for _ in 0..30 {
                if app.world().resource::<StartMenu>().highlighted() == at {
                    break;
                }
                act(app, pad, Act::Down);
            }
            act(app, pad, Act::A);
            assert!(app.world().resource::<StartMenu>().leaving.is_some(), "{}: EXIT asks its question", if pad { "controller" } else { "keyboard" });
        }
        // The menu opened, EXIT chosen, TO THE TITLE SCREEN taken: the save question is up.
        fn to_the_question(app: &mut App, pad: bool) {
            act(app, pad, Act::Menu);
            assert!(app.world().resource::<StartMenu>().open, "the menu button opens the menu");
            to_exit(app, pad);
            act(app, pad, Act::A);
            assert!(app.world().resource::<Launcher>().asking(), "TO THE TITLE SCREEN asks the save question");
        }
        let exits = |app: &App| app.world().resource::<bevy::ecs::message::Messages<AppExit>>().len();
        for pad in [false, true] {
            let how = if pad { "controller" } else { "keyboard" };
            // YES (A, as it stands), NO (right, A) and B: each reaches the title; only YES writes the save.
            for (answer, saves) in [("YES", true), ("NO", false), ("B", false)] {
                let mut rig = waiting(Case::Free);
                to_the_question(&mut rig.app, pad);
                match answer {
                    "NO" => {
                        act(&mut rig.app, pad, Act::Right);
                        act(&mut rig.app, pad, Act::A);
                    }
                    "B" => act(&mut rig.app, pad, Act::B),
                    _ => act(&mut rig.app, pad, Act::A),
                }
                for _ in 0..3 {
                    rig.app.update();
                }
                let title = rig.app.world().resource::<Launcher>();
                assert!(title.open && !title.asking(), "{how} {answer}: the title screen is up");
                assert!(!rig.app.world().resource::<StartMenu>().open, "{how} {answer}: the menu is not left open behind it");
                assert_eq!(exits(&rig.app), 0, "{how} {answer}: the game was not closed");
                let written = std::fs::read(&rig.file).unwrap() != rig.before;
                assert_eq!(written, saves, "{how} {answer}: saved or not saved wrongly");
                let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
            }
            // The owner's second attempt: the first one is left through CANCEL, the menu opens again, and NO reaches the title.
            let mut rig = waiting(Case::Free);
            act(&mut rig.app, pad, Act::Menu);
            to_exit(&mut rig.app, pad);
            act(&mut rig.app, pad, Act::Down);
            act(&mut rig.app, pad, Act::Down);
            act(&mut rig.app, pad, Act::A);
            let title = rig.app.world().resource::<Launcher>();
            assert!(!title.open && !title.asking(), "{how} CANCEL: back in the game");
            assert_eq!(exits(&rig.app), 0, "{how} CANCEL: the game was not closed");
            assert!(rig.app.world().resource::<StartMenu>().open, "{how} CANCEL: back at the menu");
            act(&mut rig.app, pad, Act::B);
            assert!(!rig.app.world().resource::<StartMenu>().open, "{how}: B closes the menu");
            to_the_question(&mut rig.app, pad);
            act(&mut rig.app, pad, Act::Right);
            act(&mut rig.app, pad, Act::A);
            for _ in 0..3 {
                rig.app.update();
            }
            assert!(rig.app.world().resource::<Launcher>().open, "{how} second try: NO reaches the title screen");
            assert_eq!(exits(&rig.app), 0, "{how} second try: the game was not closed");
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
            // B in the field with nothing open never closes the game.
            let mut rig = waiting(Case::Free);
            act(&mut rig.app, pad, Act::B);
            rig.app.update();
            assert_eq!(exits(&rig.app), 0, "{how}: B with nothing open closed the game");
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
            // QUIT THE GAME is its own entry and closes the game when chosen (and B on its question stays in the game).
            let mut rig = waiting(Case::Free);
            act(&mut rig.app, pad, Act::Menu);
            to_exit(&mut rig.app, pad);
            act(&mut rig.app, pad, Act::Down);
            act(&mut rig.app, pad, Act::A);
            if rig.app.world().resource::<Launcher>().asking() {
                act(&mut rig.app, pad, Act::B);
                assert_eq!(exits(&rig.app), 0, "{how}: B on QUIT THE GAME's question closed the game");
                act(&mut rig.app, pad, Act::Menu);
                to_exit(&mut rig.app, pad);
                act(&mut rig.app, pad, Act::Down);
                act(&mut rig.app, pad, Act::A);
                act(&mut rig.app, pad, Act::Right);
                act(&mut rig.app, pad, Act::A);
            }
            assert!(exits(&rig.app) > 0, "{how}: QUIT THE GAME closes the game");
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
        }
    }

    /// Audio census must-fix 3: the press that turns a page of a script's message plays SE_SELECT (text.c:560-563); a press while the page still prints does not.
    #[test]
    fn the_press_that_turns_a_page_plays_the_select_sound() {
        let mut rig = waiting(Case::Message);
        let select = firered_native_prototype::sound::song_number("SE_SELECT").unwrap();
        let heard = |rig: &mut Rig| rig.app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.take_requests().contains(&firered_native_prototype::sound::Request::Effect(select));
        let _ = heard(&mut rig);
        let mut pressed_at = None;
        for n in 0..400 {
            let before = rig.app.world().resource::<Simulation>().game.dialogue.as_ref().map(|(_, p, i)| (p.len(), *i, p.get(*i).cloned()));
            tick(&mut rig.app, n % 4 == 1);          // the first frame is the page's own start: the first press comes after it
            if heard(&mut rig) {
                pressed_at = Some((n, before));
                break;
            }
        }
        let (n, before) = pressed_at.expect("a press at the arrow never played SE_SELECT");
        assert!(n > 0, "the first press is not on the first frame");
        let after = rig.app.world().resource::<Simulation>().game.dialogue.as_ref().map(|(_, p, i)| (p.len(), *i, p.get(*i).cloned()));
        assert_ne!(before, after, "the sound came with the page turning or the box closing");
    }

    /// Nothing the game writes is written while a script waits (field_control_avatar.c: input is not processed while a script's context
    /// is enabled; saving is the start menu's or a script's own): with saving ON and a real file, F5, the start menu's key and the
    /// team's key leave the file's bytes as they were; RETURN TO TITLE's save (YES) leaves them; the autosave and the save on exit
    /// write nothing until the script ends, and the autosave writes then.
    /// The help over a script's wait: the clocks stop while the help is up and the script resumes exactly where it stood.
    #[test]
    fn a_script_waiting_on_a_delay_resumes_exactly_where_it_was_after_the_help() {
        let mut rig = waiting(Case::Delay);
        let left = |rig: &Rig| rig.app.world().resource::<Field>().remaining;
        let before = left(&rig);
        assert!(before > 0., "the delay has time left");
        rig.app.world_mut().resource_mut::<super::super::start_menu::StartMenu>().help_showing = true;
        for _ in 0..20 {
            tick(&mut rig.app, false);
        }
        assert_eq!(left(&rig), before, "under the help the delay does not run down");
        assert!(matches!(rig.app.world().resource::<Field>().waiting, Some(Host::Delay(_))), "and the script still waits");
        rig.app.world_mut().resource_mut::<super::super::start_menu::StartMenu>().help_showing = false;
        tick(&mut rig.app, false);
        let after = left(&rig);
        assert!(after < before || !matches!(rig.app.world().resource::<Field>().waiting, Some(Host::Delay(_))), "after the help the delay runs on from where it was");
    }

    /// Under a warp's black F5 writes nothing, as no key does; a quit during the black still writes the save, at the place he arrives at
    /// (BUG-5e1a7c68).
    #[test]
    fn f5_waits_for_the_light_after_a_warp_and_a_quit_in_the_black_still_saves() {
        let mut rig = waiting(Case::Free);
        rig.app.world_mut().resource_mut::<Simulation>().game.screen_held = true;
        press(&mut rig.app, KeyCode::F5);
        assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "F5 in the black wrote the save");
        let arrived = {
            let mut sim = rig.app.world_mut().resource_mut::<Simulation>();
            sim.game.position = firered_native_prototype::Cell(sim.game.position.0, sim.game.position.1 + 1);
            sim.game.position
        };
        super::super::persistence::finish_writing(&rig.recovery).unwrap();
        let _ = std::fs::remove_file(&rig.recovery);
        rig.app.world_mut().write_message(AppExit::Success);
        rig.app.update();
        super::super::persistence::finish_writing(&rig.recovery).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&rig.recovery).expect("a quit in the black saved nothing")).unwrap();
        assert_eq!(saved["exploration_fixture"]["cell"], serde_json::to_value(arrived).unwrap(), "the save is at the place he arrives at");
        rig.app.world_mut().resource_mut::<Simulation>().game.screen_held = false;
        press(&mut rig.app, KeyCode::F5);
        assert_ne!(std::fs::read(&rig.file).unwrap(), rig.before, "as the light begins F5 saves");
        let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
    }

    #[test]
    fn nothing_saves_while_a_script_waits_and_the_autosave_writes_when_it_ends() {
        for case in [Case::Message, Case::Delay, Case::Chooser] {
            let mut rig = waiting(case);
            // Time stands still while the checks run: the script cannot end under them.
            let same = |rig: &Rig, what: &str| {
                assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "{case:?}: {what} wrote the save file");
                assert!(!rig.recovery.exists(), "{case:?}: {what} wrote the autosave");
                assert!(rig.app.world().resource::<Field>().active(), "{case:?}: the script stands after {what}");
            };
            press(&mut rig.app, KeyCode::F5);
            same(&rig, "F5");
            assert!(rig.app.world().resource::<Session>().notice.is_none(), "{case:?}: F5 showed a notice");
            assert!(!rig.app.world().resource::<super::super::start_menu::StartMenu>().open, "{case:?}: F5 opened SAVE's menu");
            if !matches!(case, Case::Chooser) {
                press(&mut rig.app, KeyCode::Enter);
                same(&rig, "the menu key");
                assert!(!rig.app.world().resource::<super::super::start_menu::StartMenu>().open, "{case:?}: the menu key opened the menu");
                press(&mut rig.app, KeyCode::KeyT);
                same(&rig, "the team key");
                assert!(!rig.app.world().resource::<Team>().open, "{case:?}: the team key opened the team screen");
            } else {
                assert!(rig.app.world().resource::<Team>().mode == Mode::Choose, "the chooser is as it was");
            }
            // The autosave's moment comes (a heal) and the game is asked to close: neither writes while the script waits.
            rig.app.world_mut().resource_mut::<Session>().state.party[0].hp = rig.hp;
            rig.app.update();
            rig.app.world_mut().write_message(AppExit::Success);
            rig.app.update();
            rig.app.update();
            same(&rig, "the autosave and the save on exit");
            // The script ends; the autosave is written once the field is free.
            for n in 0..4000 {
                if matches!(case, Case::Chooser) && rig.app.world().resource::<Team>().open {
                    let mut world = rig.app.world_mut();
                    let mut team = std::mem::take(&mut *world.resource_mut::<Team>());
                    let effect = team.press(Press::Back, 2, "");
                    team_screen::answer_choice(&mut world.resource_mut::<Session>().state, &effect);
                    *world.resource_mut::<Team>() = team;
                }
                if rig.app.world().resource::<Field>().wants_choice() {
                    rig.app.world_mut().resource_mut::<Field>().answer_choice(1, true);
                }
                // A line left up after the script (a sign's) is closed the way the player does: A through Game::tick.
                if !rig.app.world().resource::<Field>().active() && rig.app.world().resource::<Simulation>().game.dialogue.is_some() {
                    let mut sim = rig.app.world_mut().resource_mut::<Simulation>();
                    let sim = &mut *sim;
                    sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
                }
                tick(&mut rig.app, n % 4 == 0);
                // (the autosave is written on another thread: quick frames can all pass before it lands, so the write is joined)
                super::super::persistence::finish_writing(&rig.recovery).unwrap();
                if rig.recovery.exists() {
                    break;
                }
            }
            {
                let field = rig.app.world().resource::<Field>();
                let game = &rig.app.world().resource::<Simulation>().game;
                assert!(rig.recovery.exists(), "{case:?}: the autosave never came after the script (active {}, waiting on {}, sighting {}, entering {}, locked {}, line {}, busy {}, pending {}, motion {}, battle {}, returning {}, may_save {})", field.active(), field.waiting_on(), field.sighting(), field.entering(), game.script_locked, game.dialogue.is_some(), game.busy(), game.pending_script.is_some(), game.motion.is_some(), rig.app.world().resource::<super::super::battle_screen::Screen>().active, rig.app.world().resource::<super::super::battle_director::Director>().returning(), may_save(field, game, false, false));
            }
            assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "{case:?}: the autosave is not the manual save");
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());

            // RETURN TO TITLE with YES (the launcher's own answer) while a script waits: the live game is not saved.
            let mut rig = waiting(case);
            rig.app.world_mut().resource_mut::<super::super::launcher::Launcher>().pending = Some(super::super::launcher::Act::Title { save: true });
            rig.app.update();
            rig.app.update();
            assert_eq!(std::fs::read(&rig.file).unwrap(), rig.before, "{case:?}: RETURN TO TITLE saved the game in the middle of a script");
            let _ = std::fs::remove_dir_all(rig.file.parent().unwrap());
        }
    }
}

#[cfg(test)]
mod exhibit_tests {
    use super::*;
    use firered_native_prototype::{Cell, Input};

    const AERODACTYL: &str = "PewterCity_Museum_1F_EventScript_AerodactylFossil";

    /// A Story game in the Pewter Museum, the player standing where `label`'s sign is read from, facing it, with the field's own update
    /// and the close view's tracker as systems (no window).
    fn museum(world: &firered_native_prototype::World, label: &str) -> App {
        let sign = world.map("pewter_museum").signs.iter().find(|s| s.script == label).expect("the sign").at;
        let (standing, facing) = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
            .into_iter()
            .map(|d| (Cell(sign.0 + d.0, sign.1 + d.1), Cell(-d.0, -d.1)))
            .find(|(c, face)| {
                // The side FireRed lets it be read from: A there starts its script.
                let mut probe = firered_native_prototype::Game::new(world, "pewter_museum");
                (probe.position, probe.facing, probe.field_scripts) = (*c, *face, true);
                probe.interact(world);
                world.map("pewter_museum").walkable(*c) && probe.pending_script.as_ref().is_some_and(|s| s.0 == label)
            })
            .expect("a cell to read it from");
        let mut game = firered_native_prototype::Game::new(world, "pewter_museum");
        game.position = standing;
        game.facing = facing;
        let session = Session::new_game(Default::default(), &mut game, world);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .init_resource::<super::super::exhibit::View>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, (update, super::super::exhibit::track).chain());
        app.update();
        app
    }
    /// A on the sign: the game's own interaction starts FireRed's script.
    fn read(app: &mut App, world: &firered_native_prototype::World, label: &str) {
        let mut simulation = app.world_mut().resource_mut::<Simulation>();
        simulation.game.field_scripts = true;
        simulation.game.interact(world);
        assert_eq!(simulation.game.pending_script.as_ref().map(|s| s.0.as_str()), Some(label));
    }
    /// One frame, A pressed every `every` frames.
    fn frame(app: &mut App, n: u32, every: u32) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if n % every == 0 {
            keys.press(KeyCode::Space);
        }
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
        app.update();
    }

    /// The Pewter Museum's AERODACTYL exhibit through the real path, no window (A on its sign, the field's own update, its own script,
    /// the view's own tracker): the camera's close view (the real resource) opens at OpenMuseumFossilPic, stays while the text runs under
    /// it, closes at CloseMuseumFossilPic, and the world's camera is back.
    #[test]
    fn a_fossil_exhibit_is_shown_exactly_while_firered_s_script_shows_its_picture() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut app = museum(&world, AERODACTYL);
        read(&mut app, &world, AERODACTYL);
        let (mut opened, mut said, mut closed) = (None, None, None);
        let mut camera_with_text = false;
        for n in 0..4000u32 {
            frame(&mut app, n, 8);
            let field = app.world().resource::<Field>();
            let simulation = app.world().resource::<Simulation>();
            let view = app.world().resource::<super::super::exhibit::View>();
            let open = field.exhibit().map(str::to_string);
            // The tracker and the field agree frame by frame: the camera's close view is there exactly while a thing is shown.
            assert_eq!(view.closeup.is_some(), open.is_some(), "frame {n}");
            if open.is_some() && opened.is_none() {
                opened = Some(n);
                assert_eq!(open.as_deref(), Some("thing_museum_aerodactyl"), "the exhibit's model, by the species the script named");
            }
            if let Some((_, pages, i)) = &simulation.game.dialogue {
                if pages.get(*i).is_some_and(|p| p.contains("AERODACTYL Fossil")) && said.is_none() {
                    said = Some(n);
                    camera_with_text = view.closeup.is_some();
                }
            }
            if opened.is_some() && open.is_none() && closed.is_none() {
                closed = Some(n);
                assert!(view.closeup.is_none(), "the world's camera is back");
            }
            if closed.is_some() && !field.active() {
                break;
            }
        }
        let (opened, said, closed) = (opened.expect("the view opens"), said.expect("FireRed's text runs"), closed.expect("the view closes"));
        assert!(opened <= said && said < closed, "opened {opened}, text {said}, closed {closed}");
        assert!(camera_with_text, "the camera is framing the exhibit while its text is said");
        assert!(app.world().resource::<Field>().exhibit().is_none() && app.world().resource::<super::super::exhibit::View>().closeup.is_none());
    }

    /// What a script opened ends with it, however it ends: cut short while the view is up (I'm stuck), the next script that starts finds
    /// no view, and no camera of the old one.
    #[test]
    fn a_script_cut_short_leaves_no_view_for_the_next() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let other = world.map("pewter_museum").signs.iter().map(|s| s.script.clone()).find(|s| s != AERODACTYL && !s.contains("Fossil") && !s.contains("Amber")).expect("another sign");
        let mut app = museum(&world, AERODACTYL);
        read(&mut app, &world, AERODACTYL);
        let mut n = 0;
        while app.world().resource::<Field>().exhibit().is_none() {
            frame(&mut app, n, 8);
            n += 1;
            assert!(n < 2000, "the view opens");
        }
        assert!(app.world().resource::<super::super::exhibit::View>().closeup.is_some());
        // Cut short: the game's own "I'm stuck".
        app.world_mut().resource_scope(|world, mut field: Mut<Field>| {
            world.resource_scope(|world, mut simulation: Mut<Simulation>| {
                let mut session = world.resource_mut::<Session>();
                field.abandon(&mut simulation, &mut session.state);
            });
        });
        assert!(app.world().resource::<Field>().exhibit.is_none(), "the field no longer holds the exhibit");
        // The next script (another sign) runs with no view.
        {
            let mut simulation = app.world_mut().resource_mut::<Simulation>();
            simulation.game.field_scripts = true;
            simulation.game.pending_script = Some((other.clone(), String::new()));
            simulation.game.script_locked = true;
        }
        for k in 0..200 {
            frame(&mut app, k, 8);
            assert!(app.world().resource::<Field>().exhibit().is_none() && app.world().resource::<super::super::exhibit::View>().closeup.is_none(), "frame {k}");
        }
    }
}

#[cfg(test)]
mod script_music_tests {
    use super::*;
    use firered_native_prototype::{core::{OtId, Pokemon}, Game, Input};

    /// An app with the field's own update system for `map` (the stand-in for the whole game: the world, a saved game, the actors),
    /// whose clock the test moves one FireRed frame at a time.
    fn script_app(world: &firered_native_prototype::World, map: &str) -> App {
        let mut game = Game::new(world, map);
        game.map = map.into();
        let mut session = Session::open(Default::default(), false, &mut game, world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 5, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.battle_slice = true;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(crate::battle_screen::Screen::new(false))
        .insert_resource(crate::roaming::Roamers::new(1))
        .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::boxes_screen::BoxesScreen>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .init_resource::<crate::script_music::ScriptMusic>()
        .init_resource::<crate::field_hud::BoxPrinter>()
        .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        // The sound player's clock runs (a fanfare's wait ends), as in the game.
        .add_systems(Update, (crate::sound_device::advance, update).chain());
        app
    }

    /// One FireRed frame: the clock moves by it, A is pressed when a line waits for it (every fourth frame, as a player taps).
    fn frame(app: &mut App, press: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / firered_native_prototype::TICK_HZ));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
            if press {
                keys.press(KeyCode::Space);
            }
        }
        app.update();
    }

    /// BUG-cfdbb8ca: in the lab's starter scene the box stood under BLUE's name while Oak said "OAK: Be patient, BLUE.": he was only the
    /// last one the script moved. A line that names its speaker is that one's; the scene's other lines keep D-569's rule.
    #[test]
    fn a_line_that_names_its_speaker_stands_under_that_name() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut app = script_app(&world, "lab");
        app.world_mut().resource_mut::<Simulation>().game.pending_script = Some(("PalletTown_ProfessorOaksLab_ChooseStarterScene".into(), firered_native_prototype::SPEAKER_FROM_SCRIPT.into()));
        let mut said: Vec<(String, String)> = Vec::new();
        for n in 0..6000 {
            let line = app.world().resource::<Simulation>().game.dialogue.as_ref().and_then(|(who, pages, _)| Some((who.clone(), pages.first()?.clone())));
            let waiting = line.is_some();
            if let Some(line) = line.filter(|l| !said.contains(l)) {
                said.push(line);
            }
            frame(&mut app, waiting && n % 4 == 0);
            if n > 10 && !app.world().resource::<Field>().active() {
                break;
            }
        }
        let patient = said.iter().find(|(_, page)| page.contains("Be patient")).unwrap_or_else(|| panic!("Oak's answer was not said: {said:?} {}", app.world().resource::<Session>().error));
        // one person, one name (the checker: the box read OAK outside and PROF OAK in the lab): the line's own
        assert_eq!(patient.0, "OAK", "{said:?}");
        for (who, page) in &said {
            if page.starts_with("OAK: ") {
                assert_eq!(who, "OAK", "{page}");
            }
        }
    }

    /// The rule by itself, on the lab's people: a name in capitals, the rival's own name, a sign's heading, no name.
    #[test]
    fn the_lines_own_speaker_goes_before_the_scripts() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let lab = world.map("lab");
        let names = ["Red".to_string(), "Gary".to_string()];
        for map in [lab, world.map("pallet")] {
            assert_eq!(line_speaker("OAK: Be patient, Gary.", map, &names, "Blue"), "OAK", "outside and in the lab");
            assert_eq!(line_speaker("Well, well.", map, &names, "PROF OAK"), "OAK", "his other lines the same");
        }
        assert_eq!(line_speaker("Gary: Gramps!\nI'm fed up.", lab, &names, "Prof Oak"), "Gary");
        assert_eq!(line_speaker("BILL: Hi!", lab, &names, "Blue"), "BILL", "a name nobody there has, in another's place");
        assert_eq!(line_speaker("TRAINER TIPS: Press START.", lab, &names, ""), "", "a sign has no speaker");
        assert_eq!(line_speaker("Choose one.", lab, &names, "Blue"), "Blue", "a line naming nobody keeps the script's");
    }

    /// The scripts' music and fades through the real update (BL-3335 STUBS "the scripts' music and fades"): Pewter's singing
    /// JIGGLYPUFF (`fadeoutbgm 0`, `playbgm MUS_JIGGLYPUFF`, `delay 455`, `playbgm MUS_POKE_CENTER, 1`) asks its songs at its
    /// commands, waits the 64 frames of the pause fade, and leaves the Center's song saved; Cerulean's Rocket grunt fades the
    /// screen to black and back (`fadescreen FADE_TO_BLACK`, `FADE_FROM_BLACK`) in FireRed's 23 frames each, the script waiting.
    #[test]
    fn a_scripts_songs_and_fades_come_at_their_commands_and_last_firereds_frames() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // -- the song
        let mut app = script_app(&world, "pewter_center");
        app.world_mut().resource_mut::<Simulation>().game.pending_script = Some(("PewterCity_PokemonCenter_1F_EventScript_Jigglypuff".into(), String::new()));
        let (mut asked, mut at) = (Vec::new(), 0usize);
        for n in 0..1500 {
            let waiting = app.world().resource::<Simulation>().game.dialogue.is_some();
            frame(&mut app, waiting && n % 4 == 0);
            let log = &app.world().resource::<crate::script_music::ScriptMusic>().log;
            while at < log.len() {
                asked.push((n, log[at].clone()));
                at += 1;
            }
            if asked.iter().any(|(_, l)| l.contains("Save") || l.contains("save: true")) && !app.world().resource::<Field>().active() {
                break;
            }
        }
        let lines: Vec<&str> = asked.iter().map(|(_, l)| l.as_str()).collect();
        assert!(lines[0].contains("FadeOut(0)") && lines[1].contains("Play { song: 276, save: false }") && lines[2].contains("Play { song: 303, save: true }"), "{asked:?}");
        let fade_wait = asked[1].0 - asked[0].0;
        assert!((64..=66).contains(&fade_wait), "the pause fade is 64 frames, the script waits for it: {fade_wait}");
        let sung = asked[2].0 - asked[1].0;
        assert!(sung >= 455, "`delay 455` after the song starts: {sung}");
        let music = app.world().resource::<crate::script_music::ScriptMusic>();
        assert_eq!((music.saved(), music.field_song(0)), (303, (303, true)), "the Center's song is the saved one");
        // -- the fade
        let mut app = script_app(&world, "cerulean");
        app.world_mut().resource_mut::<Simulation>().game.pending_script = Some(("CeruleanCity_EventScript_GruntDefeated".into(), String::new()));
        let (mut started, mut ended, mut frames_seen) = (Vec::new(), Vec::new(), 0u32);
        let mut was_active = false;
        for n in 0..3000 {
            let waiting = app.world().resource::<Simulation>().game.dialogue.is_some();
            frame(&mut app, waiting && n % 4 == 0);
            let fade = &app.world().resource::<Field>().fade;
            if fade.count as usize > started.len() {
                started.push(n);
            }
            if was_active && !fade.active() {
                ended.push(n);
            }
            was_active = fade.active();
            frames_seen = n;
            if started.len() == 2 && ended.len() == 1 {
                break;
            }
        }
        let (field, game) = (app.world().resource::<Field>(), &app.world().resource::<Simulation>().game);
        assert_eq!((started.len(), ended.len()), (2, 1), "two fades in {frames_seen} frames; the script {:?} waits on {}; line {:?}; error {:?}", field.script_label, field.waiting_on(), game.dialogue.as_ref().map(|d| d.1.clone()), app.world().resource::<Session>().error);
        // The first fade ends in the very update the script goes on with the second (nothing takes a frame between them: removeobject).
        assert_eq!(started[1] - started[0], 23, "to black: BeginNormalPaletteFade 0 to 16 at delay 0 is 23 frames");
        assert_eq!(ended[0] - started[1], 23, "and back from black: 23 frames");
    }
}

/// The scripts' songs reach the music itself (BL-3335): the real field update, then the real music system, from the player's A (or
/// from the map's own entry); what is asserted is the song the game WANTS (`Music::wanted`) and the volume, not the script music's own
/// state. No window, no sound: the music is silent, its choice is kept for the tests.
#[cfg(test)]
mod songs_reach_the_music_tests {
    use super::*;
    use crate::music::{Music, MAP_SONGS};
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

    /// D-1507: no step of the Safari game is counted where the layer says `steps: false` (the meadow); every other map counts down from 600.
    #[test]
    fn no_safari_step_is_counted_where_the_layer_says_so() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = songs("safari-steps", &[]);
        let layer = serde_json::from_str(r#"{"zone": "mm", "firered": "safari_zone_center", "steps": false}"#).unwrap();
        let mut laid = world.clone();
        laid.laid = Some(std::sync::Arc::new(firered_native_prototype::world_layer::Laid::of(vec![layer])));
        let left_after_a_step = |world: &firered_native_prototype::World, place: &str| {
            let map = world.map(place);
            let at = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y)))
                .find(|c| map.terrain_walkable(*c) && map.terrain_walkable(Cell(c.0 + 1, c.1)) && map.encounter_type(*c) == 0 && map.encounter_type(Cell(c.0 + 1, c.1)) == 0)
                .expect("two plain cells side by side");
            let mut app = app(world, place, at, firered_native_prototype::EAST, &dir, &[], false);
            app.world_mut().resource_mut::<Preferences>().wild_encounters = false;
            app.update();
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.state.events.flag_set(firered_native_prototype::safari::SAFARI_MODE_FLAG);
                session.state.safari_steps = firered_native_prototype::safari::START_STEPS;
            }
            app.world_mut().resource_mut::<Simulation>().game.position = Cell(at.0 + 1, at.1);
            app.update();
            app.world().resource::<Session>().state.safari_steps
        };
        let start = firered_native_prototype::safari::START_STEPS;
        assert_eq!(left_after_a_step(&laid, "safari_zone_center"), start, "the layer says no step here");
        assert_eq!(left_after_a_step(&laid, "safari_zone_east"), start - 1, "counted on a map the layer says nothing of");
        assert_eq!(left_after_a_step(&world, "safari_zone_center"), start - 1, "and counted with no layer");
        let made = firered_native_prototype::made_grids::laid(&world, &["safari_zone_center"], Cell(0, 0));
        assert_eq!(left_after_a_step(&made, "safari_zone_center"), start - 1, "and counted on a made zone");
    }

    /// A folder of the songs Setup made (every one of MAP_SONGS but `skip`).
    fn songs(tag: &str, skip: &[&str]) -> firered_native_prototype::TestPath {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-songs-{tag}-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("music")).unwrap();
        for f in MAP_SONGS.iter().map(|(_, f)| *f).chain(["battle_trainer", "battle_wild", "victory_trainer", "victory_wild", "caught"]) {
            if !skip.contains(&f) {
                std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
            }
        }
        dir
    }

    fn app(world: &firered_native_prototype::World, map: &str, at: Cell, facing: Cell, dir: &std::path::Path, vars: &[(u16, u16)], battles: bool) -> App {
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = Game::new(world, map);
        game.position = at;
        game.facing = facing;
        let mut session = Session::new_game(Default::default(), &mut game, world);
        // A fight the script's battle must be won (a loss whites the player out to Pallet Town, FireRed's own rule for this rival), whatever
        // the random numbers are: a strong lead for the tests that fight.
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, if battles { 50 } else { 5 }, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        for (var, value) in vars {
            session.state.events.var_set(*var, *value).unwrap();
        }
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.battle_slice = true;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(battles, Default::default(), false))
        .insert_resource(crate::battle_screen::Screen::new(false))
        .init_resource::<crate::battle_director::Director>()
        .init_resource::<crate::evolution_screen::Evolution>()
        .insert_resource(crate::welcome_screen::WelcomeScreen::new(intro))
        .insert_resource(Music::new(dir.to_path_buf(), true))
        .insert_resource(crate::roaming::Roamers::new(1))
        .insert_resource(crate::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<crate::team_screen::Team>()
        .init_resource::<crate::boxes_screen::BoxesScreen>()
        .init_resource::<crate::script_music::ScriptMusic>()
        .init_resource::<crate::field_hud::BoxPrinter>()
        .insert_resource(crate::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .add_systems(Update, (crate::sound_device::advance, update, crate::music::update).chain());
        app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
        app
    }

    /// One FireRed frame; A pressed when asked.
    fn frame(app: &mut App, press: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f64(1. / firered_native_prototype::TICK_HZ));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::Space);
            keys.clear();
            if press {
                keys.press(KeyCode::Space);
            }
        }
        app.update();
    }

    fn wanted(app: &App) -> &'static str {
        app.world().resource::<Music>().wanted.unwrap_or("(none)")
    }

    fn volume(app: &App) -> f32 {
        app.world().resource::<crate::script_music::ScriptMusic>().volume()
    }

    /// Plays frames, A on the first and on every fourth frame a line waits; the songs wanted in their order (a repeat is one), each with
    /// the frame it began and the lowest volume it had; ends when `done` says so or after `limit` frames.
    fn play(app: &mut App, limit: u32, done: impl Fn(&App) -> bool) -> Vec<(&'static str, u32, f32)> {
        let mut seen: Vec<(&'static str, u32, f32)> = Vec::new();
        let mut ended: Option<u32> = None;
        // The script is over only once it has run, and not while a battle holds the field: the field is not active during one, and
        // the entry of a map can take longer than the first frames (the player's A is not taken before it).
        let mut ran = false;
        for n in 0..limit {
            // A every fourth frame, as a player taps: it starts the talk (once the map's entry is over) and reads the lines on.
            frame(app, n % 4 == 0 && ended.is_none());
            let (song, vol) = (wanted(app), volume(app));
            match seen.last_mut() {
                Some(last) if last.0 == song => last.2 = last.2.min(vol),
                _ => seen.push((song, n, vol)),
            }
            ran |= app.world().resource::<Field>().active();
            if ended.is_none() && ran && n > 20 && !app.world().resource::<crate::battle_screen::Screen>().active && done(app) {
                ended = Some(n);
            }
            // After the script, long enough for a fade it started to finish (fadedefaultbgm: 128 frames).
            if ended.is_some_and(|e| n >= e + 200) {
                break;
            }
        }
        seen
    }

    fn jigglypuff(world: &firered_native_prototype::World, dir: &std::path::Path) -> App {
        // Where A reaches it: the cell below it, facing up (the singer stands at (2, 2)).
        let mut a = app(world, "pewter_center", Cell(2, 3), Cell(0, -1), dir, &[], false);
        // A on it, through the game's own interaction (the update does not make one): its script is the one waiting to start.
        {
            let mut simulation = a.world_mut().resource_mut::<Simulation>();
            simulation.game.field_scripts = true;
            simulation.game.interact(world);
            assert!(simulation.game.pending_script.is_some(), "A below (2, 3) facing up reaches a script: {:?}", simulation.game.pending_script);
        }
        a
    }

    /// Pewter's singing JIGGLYPUFF, from A on it: the Center's song falls to nothing in the 64 frames the script waits (`fadeoutbgm 0`),
    /// its own song then sounds at full volume for the 455 frames of `delay`, and the Center's song comes back (and is the one the
    /// save keeps). The song the game wants is what is asserted.
    #[test]
    fn jigglypuffs_song_reaches_the_music_and_the_centers_song_is_kept_in_the_save() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = songs("jiggly", &[]);
        let mut a = jigglypuff(&world, &dir);
        let seen = play(&mut a, 2500, |a| a.world().resource::<Session>().state.saved_music == 303 && !a.world().resource::<Field>().active());
        let order: Vec<&str> = seen.iter().map(|s| s.0).collect();
        assert_eq!(order, ["song-303", "song-276", "song-303"], "the Center's, JIGGLYPUFF's, the Center's again: {seen:?}");
        // The song falls a sixteenth every four frames; the script goes on in the frame the last step is taken, and its song starts at
        // full volume before the music system looks again, so the last step the music sees is the sixteenth before silence.
        assert!(seen[0].2 <= 1. / 16., "the Center's song fell to the last step of the fade before the next began (fadeoutbgm): {seen:?}");
        assert_eq!(seen[1].2, 1., "JIGGLYPUFF's song at full volume");
        let sung = seen[2].1 - seen[1].1;
        assert!(sung >= 455, "`delay 455` after the song starts: {sung}");
        assert_eq!(a.world().resource::<Session>().state.saved_music, 303, "the save keeps the Center's song");
        let _ = std::fs::remove_dir_all(dir);
        // The same without the song's file: silence for its whole stretch, one line and one number.
        let dir = songs("jiggly-missing", &["song-276"]);
        let mut a = jigglypuff(&world, &dir);
        let seen = play(&mut a, 2500, |a| a.world().resource::<Session>().state.saved_music == 303 && !a.world().resource::<Field>().active());
        let order: Vec<&str> = seen.iter().map(|s| s.0).collect();
        assert_eq!(order, ["song-303", "", "song-303"], "silence where JIGGLYPUFF's song is missing: {seen:?}");
        assert_eq!(a.world().resource::<crate::script_music::ScriptMusic>().unrendered, [276], "named once");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// OAK's lab as the story enters it (the scene variable at 1): the map's OnTransition script saves OAK's song, and the lab plays it
    /// from the first frame of the entry, not the lab's own; it is the save's.
    #[test]
    fn oaks_lab_plays_oaks_song_as_the_story_enters_it() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = songs("lab", &[]);
        // VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB = 1: OAK walked his player in.
        let mut a = app(&world, "lab", Cell(6, 12), Cell(0, -1), &dir, &[(0x4055, 1)], false);
        let seen = play(&mut a, 60, |_| false);
        assert_eq!(seen.first().map(|s| s.0), Some("song-302"), "OAK's song from the entry: {seen:?}");
        assert_eq!(a.world().resource::<Session>().state.saved_music, 302);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The early rival on Route 22 (`playbgm MUS_ENCOUNTER_RIVAL`, the battle, `playbgm MUS_RIVAL_EXIT`, `fadedefaultbgm`): the songs
    /// the game wants, in FireRed's order, the battle's song fading out for 80 frames after the battle before the map's starts.
    #[test]
    fn the_rivals_entrance_asks_the_songs_in_firereds_order() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = songs("rival", &[]);
        // VAR_MAP_SCENE_ROUTE22 = 1; the player arrives on the rival's trigger (33, 5).
        let mut a = app(&world, "route22", Cell(33, 5), Cell(1, 0), &dir, &[(0x4054, 1)], true);
        let seen = play(&mut a, 6000, |a| a.world().resource::<Session>().state.events.var_get(0x4054) == Ok(2) && !a.world().resource::<Field>().active());
        // (The map's own song may not have been heard before the entry's trigger began the rival's.)
        let order: Vec<&str> = seen.iter().map(|s| s.0).filter(|s| !s.starts_with("victory")).skip_while(|s| *s == "song-293").collect();
        // The player wins the fight (a strong lead), so the script goes on to its post-battle lines at once and `playbgm MUS_RIVAL_EXIT`
        // takes over from the battle's fading song as soon as they are read (the lines are passed by the A taps of this test);
        // `fadedefaultbgm` then brings the map's song back.
        assert_eq!(order, ["song-315", "battle_trainer", "song-316", "song-293"], "{seen:?}");
        // The battle's song began to fall when the battle ended (FadeOutMapMusic), and the exit song is the one that falls under
        // `fadedefaultbgm` before the map's song comes.
        let fight = seen.iter().position(|s| s.0 == "battle_trainer").unwrap();
        assert!(seen[fight].2 < 1., "the battle's song began to fade out after the battle: {seen:?}");
        assert!(seen[fight + 1].2 < 0.1, "the exit song faded out under fadedefaultbgm: {seen:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The field's weather through the field's own update, one TICK_HZ game frame at a time (weather_screen::step and shade_plain after it,
    /// as main.rs runs them):
    /// - Viridian Forest (WEATHER_SHADE) is met in its shade at once (FadeInScreenWithWeather: gammaIndex 3): the world's factor takes off
    ///   48/256 (the normal table's 208/256), the actors' nothing (the alt table); the kit's piece wears the field shader, another piece does not.
    /// - `setweather 0` / `doweather` (what HO-OH's scene does on Navel Rock's summit) clears it by None_Init's delay 0, a step a frame:
    ///   32/256, 16/256, 0; the kit's piece wears its own material again; the script's weather belongs to this map.
    /// - The Pokemon Tower's fog floor is met in the full fog (FogHorizontal_InitAll: 12/16 over 8/16) and the script's weather of the map
    ///   left is gone (SetSavedWeatherFromCurrMapHeader); the fog layer follows the player as he is drawn, a sixteenth of a cell a pixel; the
    ///   next map without fog has none from its first frame.
    #[test]
    fn the_weather_runs_in_the_fields_frames_and_meets_each_map_as_firered_starts_it() {
        use firered_native_prototype::weather as w;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let find = |weather: &str, name: &str| world.maps.iter().find(|m| m.weather == weather && m.id.contains(name)).unwrap_or_else(|| panic!("{name}")).id.clone();
        let (forest, tower) = (find(w::SHADE, "viridian_forest"), find(w::FOG, "pokemon_tower"));
        let dir = songs("weather", &[]);
        let mut a = app(&world, &forest, world.map(&forest).spawn, Cell(0, 1), &dir, &[], false);
        let kit = crate::weather_screen::tests::add(&mut a);
        let other = a.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let piece = a.world_mut().spawn(MeshMaterial3d(kit.clone())).id();
        let mark = a.world_mut().spawn(MeshMaterial3d(other)).id();
        let step = |a: &mut App| {
            // One game frame each: the field's clock starts every frame half a game frame in hand, so the frame's 1/TICK_HZ runs its loop once.
            a.world_mut().resource_mut::<Field>().actor_time = 0.5 / firered_native_prototype::TICK_HZ;
            let before = a.world().resource::<Field>().game_frames;
            frame(a, false);
            assert_eq!(a.world().resource::<Field>().game_frames, before + 1);
        };
        let worn = |a: &App, e: Entity| a.world().get::<MeshMaterial3d<crate::letsgo_material::FieldMaterial>>(e).is_some();
        step(&mut a);
        assert_eq!(crate::weather_screen::tests::shade(&a), Vec4::new(48. / 256., 0., 0., 0.), "the forest is met in its shade");
        assert!(worn(&a, piece) && !worn(&a, mark), "the kit's piece is in the field shader, the other piece is not");
        for _ in 0..30 {
            step(&mut a);
        }
        assert_eq!(crate::weather_screen::tests::shade(&a).x, 48. / 256., "the shade holds");
        // HO-OH's setweather 0 / doweather.
        a.world_mut().resource_mut::<Session>().state.weather = Some(0);
        let mut seen = Vec::new();
        for _ in 0..4 {
            step(&mut a);
            seen.push(crate::weather_screen::tests::shade(&a).x);
        }
        assert_eq!(seen, [32. / 256., 16. / 256., 0., 0.]);
        step(&mut a);
        assert!(!worn(&a, piece), "the kit's piece wears its own material again");
        assert_eq!(a.world().get::<MeshMaterial3d<StandardMaterial>>(piece).map(|m| m.0.id()), Some(kit.id()));
        assert_eq!(a.world().resource::<Session>().state.weather_map, forest, "the script's weather is this map's");
        // The fog's floor.
        {
            let mut s = a.world_mut().resource_mut::<Simulation>();
            s.game.map = tower.clone();
            s.game.position = world.map(&tower).spawn;
        }
        step(&mut a);
        let state = &a.world().resource::<Session>().state;
        assert_eq!((state.weather, state.weather_map.as_str()), (None, ""), "the map left takes its script's weather with it");
        let fog = crate::weather_screen::tests::fog(&a);
        assert!(fog.shown() && (fog.blend.eva, fog.blend.evb) == w::FOG_BLEND, "met in the full fog: {fog:?}");
        assert_eq!(crate::weather_screen::tests::shade(&a), Vec4::ZERO);
        let (look, place) = crate::weather_screen::tests::layer_of(&a, Vec3::new(10., 0., 4.));
        assert_eq!(look.truncate().truncate(), Vec2::new(12. / 16., 8. / 16.));
        assert_eq!(place.y, w::fog_offset_y(-64.));
        let (_, moved) = crate::weather_screen::tests::layer_of(&a, Vec3::new(10. + 1. / 16., 0., 4.));
        assert_eq!(w::fog_pos_x(place.x - 1., 0), moved.x, "a sixteenth of a cell to the right moves the fog a pixel to the left");
        // A battle on the fog's floor and back: CB2_ReturnToField's ResumeMap (overworld.c 2103-2119) starts the weather again, so the fog is
        // FogHorizontal_InitAll's once more, not where it had run to.
        for _ in 0..40 {
            step(&mut a);
        }
        assert_ne!(crate::weather_screen::tests::fog(&a), w::Fog::entered(true), "the fog has run on since the arrival");
        a.world_mut().resource_mut::<crate::battle_screen::Screen>().active = true;
        frame(&mut a, false);
        a.world_mut().resource_mut::<crate::battle_screen::Screen>().active = false;
        frame(&mut a, false);
        assert_eq!(crate::weather_screen::tests::fog(&a), w::Fog::entered(true), "back from the battle the fog starts again as FogHorizontal_InitAll leaves it");
        // And off the fog's floor: no fog from the first frame.
        {
            let mut s = a.world_mut().resource_mut::<Simulation>();
            s.game.map = forest.clone();
            s.game.position = world.map(&forest).spawn;
        }
        step(&mut a);
        assert!(!crate::weather_screen::tests::fog(&a).shown(), "the fog is gone with the map");
        assert_eq!(crate::weather_screen::tests::shade(&a).x, 48. / 256., "and the forest is met in its shade again");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// SWEET SCENT through the field's own update, one TICK_HZ frame at a time (the party card sets `sweet_use` when the Pokemon's scene is
    /// over, team_screen.rs): its frames run inside the update's game-frame loop, once a game frame; the world's red takes its steps on the
    /// scent's frames 5, 11, 17 and 23 and the people's on 6, 12, 18 and 24 (the object palettes' pass, palette.c 411-437); on Route 1 (land,
    /// with a table) the try on frame 94 starts a wild battle, and the red stays on into it at 8 of 16 (fldeff_sweetscent.c 72-75).
    #[test]
    fn sweet_scent_runs_in_the_fields_frames_and_its_red_stays_into_the_battle() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let dir = songs("scent", &[]);
        // Where he stands must be a land encounter tile (SweetScentWildEncounter, wild_encounter.c 464-505: the tile's type is land): the first
        // cell of Route 1, by the map's own data, that is land encounter, can be stood on and holds no person. (The map's spawn is the importer's
        // computed start, not a grass cell.)
        let route = world.map("route1");
        let at = (0..route.height() as i32)
            .flat_map(|y| (0..route.width() as i32).map(move |x| Cell(x, y)))
            .find(|&c| route.encounter_type(c) == 1 && route.terrain_walkable(c) && route.npcs.iter().all(|n| n.at != c))
            .expect("Route 1 has a land encounter cell");
        let mut a = app(&world, "route1", at, Cell(0, 1), &dir, &[], true);
        // The map's entry first: the scent is used from a field that takes keys.
        for _ in 0..600 {
            let f = a.world().resource::<Field>();
            if f.entry.is_empty() && !f.entering && !f.active() {
                break;
            }
            frame(&mut a, false);
        }
        a.world_mut().resource_mut::<Field>().sweet_use = Some(firered_native_prototype::field_move::Scent::default());
        let (mut world_y, mut people_y) = (Vec::new(), Vec::new());
        let mut tried = None;
        for n in 0..200u32 {
            // One game frame each: the field's clock starts every frame half a game frame in hand, so the frame's 1/TICK_HZ (a whole number of
            // nanoseconds, a hair either side of it) runs the field's loop exactly once.
            a.world_mut().resource_mut::<Field>().actor_time = 0.5 / firered_native_prototype::TICK_HZ;
            frame(&mut a, false);
            let s = a.world().resource::<Field>().sweet_use.expect("the scent is on until its battle is over");
            world_y.push(s.y());
            people_y.push(s.people_y());
            if s.answered {
                tried = Some(n);
                break;
            }
        }
        assert_eq!(tried, Some(94), "the try on the scent's frame 94 answered with a battle");
        let want: Vec<u32> = (0..=94u32).map(|t| match t { 0..=4 => 0, 5..=10 => 2, 11..=16 => 4, 17..=22 => 6, _ => 8 }).collect();
        assert_eq!(world_y, want);
        let want: Vec<u32> = (0..=94u32).map(|t| match t { 0..=5 => 0, 6..=11 => 2, 12..=17 => 4, 18..=23 => 6, _ => 8 }).collect();
        assert_eq!(people_y, want);
        assert!(a.world().resource::<crate::battle_screen::Screen>().active, "the wild battle began on the try's frame");
        frame(&mut a, false);
        let s = a.world().resource::<Field>().sweet_use.expect("the red stays on into the battle");
        assert_eq!((s.y(), s.people_y()), (8, 8));
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// BL-3259, through the real path: the PC's script (EventScript_PC) on the runner, the list, the boxes, and the controller's B (the
/// keys the game's own context gives it) backing out one level at a time: a held Pokemon is put back, the action list shuts, the
/// boxes close to the PC's list, and the list's B is LOG OFF, which ends the visit. Every level answers B; none needs another key.
#[cfg(test)]
mod pc_back_out_tests {
    use super::*;
    use bevy::input::gamepad::GamepadButton as Gb;
    use super::super::team_screen::Team;
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

    /// D-2156 (the owner: "I don't like how the camera is locked like let's go so revert it and open it up"): on a made zone the
    /// turn is whole and stays where the player leaves it, in the middle of a zone, at its bare edge and in a room.
    #[test]
    fn a_made_zone_s_camera_stays_where_the_player_turns_it() {
        use std::f32::consts::{FRAC_PI_2, PI};
        for (map, at) in [("pallet", Cell(10, 8)), ("pallet", Cell(0, 8)), ("viridian_center", Cell(7, 6))] {
            let mut app = pc_app(&[]);
            let mut world = app.world().resource::<Simulation>().world.clone();
            let made = world.maps.iter_mut().find(|m| m.id == map).unwrap();
            made.heights = vec![0.; made.width() * made.height()];
            let mut game = Game::new(&world, map);
            game.position = at;
            {
                let mut s = app.world_mut().resource_mut::<Simulation>();
                (s.world, s.displayed) = (world, Vec3::new(at.0 as f32, 0., at.1 as f32));
                (s.free, s.game) = (firered_native_prototype::free::Controller::new(&game), game);
                let mut p = app.world_mut().resource_mut::<Preferences>();
                (p.third_person, p.orbit) = (true, true);
            }
            // (he has turned it once: only then did the old arc take hold of it)
            frame(&mut app, &[KeyCode::KeyE]);
            for turn in [FRAC_PI_2, PI, 3. * FRAC_PI_2, -FRAC_PI_2] {
                app.world_mut().resource_mut::<Preferences>().angle = turn;
                // (two seconds with nothing pressed)
                for _ in 0..120 {
                    frame(&mut app, &[]);
                }
                assert_eq!(app.world().resource::<Preferences>().angle, turn, "{map} at {at:?}");
            }
            // And the keys take it all the way round.
            app.world_mut().resource_mut::<Preferences>().angle = 0.;
            for _ in 0..150 {
                frame(&mut app, &[KeyCode::KeyE]);
            }
            let angle = app.world().resource::<Preferences>().angle;
            assert!(angle > PI, "{map} at {at:?}: {angle}");
        }
    }

    /// The PC of the Viridian Center with one Pokemon on the team and `flags` set, its script (EventScript_PC) started, the screens
    /// the PC opens running in main.rs's order.
    fn pc_app(flags: &[u16]) -> App {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "viridian_center");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 8, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        for flag in flags {
            session.state.events.flag_set(*flag);
        }
        game.pending_script = Some(("EventScript_PC".into(), String::new()));
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = false;
        prefs.music = false;
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<Team>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<super::super::gamepad::Pad>()
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::start_menu::StartMenu>()
        .init_resource::<super::super::bag_screen::BagScreen>()
        .init_resource::<super::super::trainer_card::TrainerCard>()
        .init_resource::<super::super::fame_screen::FameScreen>()
        .init_resource::<super::super::ride_field::SelectPicker>()
        .init_resource::<super::super::town_map_screen::TownMapScreen>()
        .init_resource::<super::super::hall_of_fame_screen::HallOfFameScreen>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::pokedex_screen::PokedexScreen>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::report::ReportScreen>()
        .init_resource::<super::super::launcher::Launcher>()
        .init_resource::<super::super::menu_repeat::MenuRepeat>()
        .init_resource::<super::super::choice_screen::ChoiceDraw>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap()))
        .add_message::<AppExit>()
        .add_message::<bevy::window::CursorMoved>()
        .add_systems(
            Update,
            (super::super::hand_back::new_frame, super::super::choice_screen::controls, super::super::boxes_screen::controls, super::super::hall_of_fame_screen::controls, update, super::super::input).chain(),
        );
        app.world_mut().spawn((Window::default(), bevy::window::CursorOptions::default(), bevy::window::PrimaryWindow));
        app
    }


    // One frame with `keys` pressed (and nothing else), or none.
    fn frame(app: &mut App, keys: &[KeyCode]) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            for k in keys {
                input.press(*k);
            }
        }
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
        app.update();
    }
    // The controller's button as the game's own context turns it into keys, for the screen that is up.
    fn pad(app: &mut App, button: Gb) {
        let keys = {
            let w = app.world();
            let ctx = super::super::gamepad::context(
                &w.resource::<Preferences>(),
                &w.resource::<Simulation>(),
                &w.resource::<super::super::battle_screen::Screen>(),
                &w.resource::<Field>(),
                &w.resource::<Session>(),
                &w.resource::<super::super::start_menu::StartMenu>(),
                &w.resource::<super::super::launcher::Launcher>(),
                &w.resource::<super::super::boxes_screen::BoxesScreen>(),
                &w.resource::<super::super::team_screen::Team>(),
                false,
            );
            super::super::gamepad::button_keys(ctx, button)
        };
        assert!(!keys.is_empty(), "{button:?} does something on this screen");
        frame(app, &keys);
        frame(app, &[]);
    }
    // Until `done` holds (the script's lines are passed with A), at most 3000 frames.
    fn until(app: &mut App, what: &str, done: fn(&App) -> bool) {
        for _ in 0..3000 {
            if done(app) {
                return;
            }
            let reading = app.world().resource::<Simulation>().game.dialogue.is_some();
            frame(app, if reading { &[KeyCode::Space] } else { &[] });
            frame(app, &[]);
        }
        panic!("never reached: {what}; waiting on {}", app.world().resource::<Field>().waiting_on());
    }

    /// The PC's HALL OF FAME row with no record, through the PC's own script (EventScript_PC, special HallOfFamePCBeginFade, hof_pc.c):
    /// the screen fades to black and FireRed's corrupted-data screen opens (hall_of_fame.c 969-982, gText_HOFCorrupted from strings.c);
    /// B, the D-pad and the other keys do nothing, A alone leaves (Task_HofPC_ExitOnButtonPress); then the PC's list is asked again under
    /// Text_AccessWhichPC as the screen fades in from black (ReshowPCMenuAfterHallOfFamePC), and its B logs off.
    #[test]
    fn the_hall_of_fame_row_with_no_record_shows_the_corrupted_line_then_the_pc_list_again() {
        const FLAG_SYS_GAME_CLEAR: u16 = 0x82c;
        let mut app = pc_app(&[FLAG_SYS_GAME_CLEAR]);
        assert!(app.world().resource::<Session>().state.hall_of_fame.is_empty());
        // SOMEONE'S PC, the player's PC, PROF. OAK's PC, HALL OF FAME, LOG OFF: the game cleared, five rows (pc_menu::rows,
        // CreatePCMenuWindow); row 3 answers 3, EventScript_AccessHallOfFame.
        let menu_up = |a: &App| a.world().resource::<Field>().wants_choice() && a.world().resource::<Field>().choice().is_some_and(|l| l.rows.len() == 5);
        until(&mut app, "the PC's list", menu_up);
        assert_eq!(app.world().resource::<Field>().choice().unwrap().rows[3].left, "HALL OF FAME");
        for _ in 0..3 {
            frame(&mut app, &[KeyCode::ArrowDown]);
            frame(&mut app, &[]);
        }
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[]);
        let hof = |a: &App| {
            let s = a.world().resource::<super::super::hall_of_fame_screen::HallOfFameScreen>();
            (s.open, s.corrupted, s.pc)
        };
        // HallOfFamePCBeginFade (hof_pc.c 23-29): the fade to black starts and the script waits on it (Task_WaitFadeAndSetCallback); the
        // screen does not open while the fade runs.
        until(&mut app, "the fade to black of HallOfFamePCBeginFade", |a| a.world().resource::<Field>().hof_fade);
        assert!(app.world().resource::<Field>().fade.active(), "the fade to black runs");
        for _ in 0..3000 {
            if !app.world().resource::<Field>().fade.active() {
                break;
            }
            assert!(app.world().resource::<Field>().hof_fade, "the wait on the fade holds while it runs");
            assert!(!hof(&app).0, "the screen does not open during the fade to black");
            assert!(app.world().resource::<Field>().active(), "the script waits during the fade");
            frame(&mut app, &[]);
        }
        assert!(!app.world().resource::<Field>().fade.active(), "the fade to black never ended");
        until(&mut app, "the HALL OF FAME's screen", |a| a.world().resource::<super::super::hall_of_fame_screen::HallOfFameScreen>().open);
        assert_eq!(hof(&app), (true, true, true), "the PC's screen with no record: the corrupted-data line");
        assert!(app.world().resource::<Field>().fade.is_held(), "the field stays black under the screen");
        assert!(app.world().resource::<Field>().active(), "the script waits on the screen");
        for k in [KeyCode::Escape, KeyCode::Backspace, KeyCode::ShiftLeft, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
            frame(&mut app, &[k]);
            frame(&mut app, &[]);
            assert_eq!(hof(&app), (true, true, true), "{k:?} does not leave: A alone does");
        }
        // The line the screen shows is FireRed's own.
        let strings = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("reference/pokefirered/src/strings.c")).expect("the decomp's strings.c");
        let line = strings.lines().find(|l| l.contains("gText_HOFCorrupted[]")).expect("gText_HOFCorrupted");
        let line = &line[line.find("_(\"").unwrap() + 3..line.rfind("\")").unwrap()];
        assert_eq!(super::super::hall_of_fame_screen::CORRUPTED_LINE, line.replace("\\n", "\n"));
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[]);
        assert!(!hof(&app).0, "A leaves");
        // ReshowPCMenuAfterHallOfFamePC: the list again, under the startup prompt, fading in from black.
        assert!(menu_up(&app), "the PC's list is asked again");
        let prompt = {
            let field = app.world().resource::<Field>();
            field.data.text(field.data.labels["Text_AccessWhichPC"]).unwrap().to_string()
        };
        assert_eq!(app.world().resource::<Simulation>().game.dialogue.as_ref().map(|d| d.1.clone()), Some(vec![prompt]));
        assert!(app.world().resource::<Field>().fade.active(), "the screen fades in from black");
        // The list's B is LOG OFF: the visit ends.
        pad(&mut app, Gb::East);
        until(&mut app, "the visit ends", |a| !a.world().resource::<Field>().active() && a.world().resource::<Simulation>().game.dialogue.is_none());
    }

    /// The PC's HALL OF FAME row with teams recorded (hof_pc.c, hall_of_fame.c Task_HofPC_*): the newest team is shown first, left turns to the
    /// older one and right back, neither goes past the first or the last, B leaves, and the PC's list is asked again.
    #[test]
    fn the_hall_of_fame_row_shows_the_saved_teams_newest_first_and_turns_between_them() {
        use firered_native_prototype::core::HofRecord;
        const FLAG_SYS_GAME_CLEAR: u16 = 0x82c;
        let mut app = pc_app(&[FLAG_SYS_GAME_CLEAR]);
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            let team = session.state.party.clone();
            session.state.hall_of_fame = vec![HofRecord { play_seconds: 3600, team: team.clone() }, HofRecord { play_seconds: 7200, team }];
        }
        let menu_up = |a: &App| a.world().resource::<Field>().wants_choice() && a.world().resource::<Field>().choice().is_some_and(|l| l.rows.len() == 5);
        until(&mut app, "the PC's list", menu_up);
        for _ in 0..3 {
            frame(&mut app, &[KeyCode::ArrowDown]);
            frame(&mut app, &[]);
        }
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[]);
        let shown = |a: &App| {
            let s = a.world().resource::<super::super::hall_of_fame_screen::HallOfFameScreen>();
            (s.open, s.corrupted, s.pc, s.index)
        };
        until(&mut app, "the HALL OF FAME's screen", |a| a.world().resource::<super::super::hall_of_fame_screen::HallOfFameScreen>().open);
        assert_eq!(shown(&app), (true, false, true, 1), "two teams saved: not the corrupted line, the newest (the last) first");
        let press = |app: &mut App, k: KeyCode| {
            frame(app, &[k]);
            frame(app, &[]);
        };
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(shown(&app).3, 1, "right past the newest stays");
        press(&mut app, KeyCode::ArrowLeft);
        assert_eq!(shown(&app).3, 0, "left turns to the older team");
        press(&mut app, KeyCode::ArrowLeft);
        assert_eq!(shown(&app).3, 0, "left past the oldest stays");
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(shown(&app).3, 1, "right turns back");
        assert!(shown(&app).0, "turning does not leave");
        press(&mut app, KeyCode::Escape);
        assert!(!shown(&app).0, "B leaves");
        assert!(menu_up(&app), "the PC's list is asked again");
        pad(&mut app, Gb::East);
        until(&mut app, "the visit ends", |a| !a.world().resource::<Field>().active() && a.world().resource::<Simulation>().game.dialogue.is_none());
    }

    #[test]
    fn b_backs_out_of_every_level_of_the_pc() {
        let mut app = pc_app(&[]);
        let boxes = |a: &App| a.world().resource::<super::super::boxes_screen::BoxesScreen>().open;
        let menu_up = |a: &App| a.world().resource::<Field>().wants_choice() && a.world().resource::<Field>().choice().is_some_and(|l| l.rows.len() == 3);

        // Level 1: the PC's list is up; A on row 0 opens the storage.
        until(&mut app, "the PC's list", menu_up);
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[]);
        until(&mut app, "the boxes open", |a| a.world().resource::<super::super::boxes_screen::BoxesScreen>().open);
        // Level 3: the action list opens on a Pokemon; B shuts it, the boxes stay.
        frame(&mut app, &[KeyCode::Space]);
        assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().actions.is_some());
        pad(&mut app, Gb::East);
        assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().actions.is_none() && boxes(&app), "B shuts the action list");
        // MOVE picks it up; B puts it back; the boxes stay.
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[KeyCode::Space]);
        assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().held.is_some(), "MOVE holds it");
        pad(&mut app, Gb::East);
        assert!(app.world().resource::<super::super::boxes_screen::BoxesScreen>().held.is_none() && boxes(&app), "B puts it back");
        // B again leaves the boxes: back to the PC's list.
        pad(&mut app, Gb::East);
        assert!(!boxes(&app), "B leaves the boxes");
        until(&mut app, "the PC's list again", menu_up);
        // The list's B is LOG OFF: the visit ends.
        pad(&mut app, Gb::East);
        until(&mut app, "the visit ends", |a| !a.world().resource::<Field>().active() && a.world().resource::<Simulation>().game.dialogue.is_none());
        assert!(!app.world().resource::<Field>().pc.lit(), "the screen is dark again");
    }

    /// The controller's context while the boxes are up from the PC (its script waits under them), as the game reads it.
    fn ctx(app: &App) -> super::super::gamepad::Ctx {
        let w = app.world();
        super::super::gamepad::context(
            &w.resource::<Preferences>(),
            &w.resource::<Simulation>(),
            &w.resource::<super::super::battle_screen::Screen>(),
            &w.resource::<Field>(),
            &w.resource::<Session>(),
            &w.resource::<super::super::start_menu::StartMenu>(),
            &w.resource::<super::super::launcher::Launcher>(),
            &w.resource::<super::super::boxes_screen::BoxesScreen>(),
            &w.resource::<super::super::team_screen::Team>(),
            false,
        )
    }

    /// BUG-166059b4, the boxes' other ways out on a controller: at the PC a script waits under the boxes, and the BAG that GIVE opens from
    /// them read the controller as a line of words (B was A: it gave the highlighted POTION). B in that BAG goes back to the boxes with
    /// nothing given, and B then leaves the boxes for the PC's list.
    #[test]
    fn the_pads_b_leaves_gives_bag_for_the_boxes_and_then_the_boxes_at_the_pc() {
        use super::super::bag_screen::BagScreen;
        use super::super::boxes_screen::BoxesScreen;
        use super::super::gamepad::Ctx;
        let mut app = pc_app(&[]);
        let potion = {
            let mut s = app.world_mut().resource_mut::<Session>();
            let Session { data, state, .. } = &mut *s;
            let potion = data.ids["ITEM_POTION"];
            state.party[0].held_item = 0;
            assert!(state.bag.add(data, &mut state.events, potion, 3));
            potion
        };
        app.init_resource::<super::super::ride_field::RideAsk>()
            .init_resource::<super::super::escape_scene::EscapeScene>()
            .init_resource::<super::super::fishing_scene::FishingScene>()
            .init_resource::<super::super::itemfinder_scene::ItemfinderScene>()
            .init_resource::<super::super::vs_seeker_scene::VsSeekerScene>()
            .add_systems(Update, super::super::bag_screen::controls.after(super::super::boxes_screen::controls).before(super::super::input));
        let boxes = |a: &App| {
            let b = a.world().resource::<BoxesScreen>();
            (b.open, b.bag_pick, b.actions, b.item_menu)
        };
        let bag = |a: &App| a.world().resource::<BagScreen>().open;
        let given = |a: &App| {
            let s = a.world().resource::<Session>();
            (s.state.party[0].held_item, super::super::bag_screen::items(s, 0))
        };
        let menu_up = |a: &App| a.world().resource::<Field>().wants_choice() && a.world().resource::<Field>().choice().is_some_and(|l| l.rows.len() == 3);
        until(&mut app, "the PC's list", menu_up);
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[]);
        until(&mut app, "the boxes open", |a| a.world().resource::<BoxesScreen>().open);
        assert!(app.world().resource::<Field>().active(), "the PC's script waits under the boxes");
        assert_eq!(ctx(&app), Ctx::Boxes, "the boxes from the PC read the controller as the boxes");
        // A on the party's Pokemon, down twice to ITEM, A: the ITEM menu on GIVE (it holds nothing); A on GIVE opens the BAG.
        for k in [KeyCode::Space, KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::Space] {
            frame(&mut app, &[k]);
            frame(&mut app, &[]);
        }
        assert_eq!(boxes(&app), (true, false, Some(2), Some(0)), "the ITEM menu, on GIVE");
        frame(&mut app, &[KeyCode::Space]);
        frame(&mut app, &[]);
        assert!(bag(&app) && boxes(&app).1 && !boxes(&app).0, "GIVE opens the BAG and the boxes step aside");
        assert!(app.world().resource::<Field>().active(), "the PC's script still waits under the BAG");
        assert_eq!(ctx(&app), Ctx::Boxes, "GIVE's BAG reads the controller as the boxes do, not as a line of words");
        let before = (0, vec![(potion, 3)]);
        assert_eq!(given(&app), before);
        // The BAG's B goes back to the boxes; nothing is given.
        pad(&mut app, Gb::East);
        assert!(!bag(&app), "B closes GIVE's BAG");
        assert_eq!(boxes(&app), (true, false, None, None), "B is back in the boxes, on their grid");
        assert_eq!(given(&app), before, "B gave nothing");
        // B leaves the boxes: back to the PC's list, then its B logs off.
        pad(&mut app, Gb::East);
        assert!(!boxes(&app).0, "B leaves the boxes");
        until(&mut app, "the PC's list again", menu_up);
        pad(&mut app, Gb::East);
        until(&mut app, "the visit ends", |a| !a.world().resource::<Field>().active() && a.world().resource::<Simulation>().game.dialogue.is_none());
    }
}

/// 0.11.3: the gym leaders of the first two badges can be fought, and every text the first maps' scripts show can be shown.
#[cfg(test)]
mod gym_leader_text_tests {
    use super::*;
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

    /// The player talks to a gym leader (the cell below him, facing up, A) in a Story game, the lines are read (A every fourth frame):
    /// the battle with that leader starts. FireRed's two leaders' intros end with {PLAY_BGM}{MUS_ENCOUNTER_GYM_LEADER}.
    fn talk_to(map: &str, script: &str, key: &str) {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let core = firered_native_prototype::core::Data::source();
        let leader: u16 = core.trainers.iter().find(|(_, t)| t.key == key).map(|(id, _)| id.parse().unwrap()).expect("the leader's trainer number");
        let mut game = Game::new(&world, map);
        game.map = map.into();
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 60, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        // The other trainers of the gym have been fought (none of them stops the player); the leader has not.
        let probe = Field::new(0);
        for npc in &world.map(map).npcs {
            if let Some(id) = Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data)) {
                if id != leader {
                    session.state.events.flag_set(0x500 + id);
                }
            }
        }
        let at = world.map(map).npcs.iter().find(|n| n.script == script).expect("the leader stands in his gym").at;
        game.position = Cell(at.0, at.1 + 1);
        game.facing = Cell(0, -1);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.battle_slice = true;
        prefs.music = false;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-gym-leader-{}-{}", key, firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("music")).unwrap();
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .insert_resource(super::super::music::Music::new(dir.clone(), true))
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .add_systems(Update, (update, super::super::music::update).chain());
        app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
        let frame = |app: &mut App, press: bool| {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if press {
                keys.press(KeyCode::Space);
            }
            drop(keys);
            app.update();
        };
        // The map's entry is over before A is pressed on him.
        for _ in 0..200 {
            frame(&mut app, false);
        }
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
            assert!(sim.game.pending_script.as_ref().is_some_and(|s| s.0 == script), "A on {key}: {:?}", sim.game.pending_script);
        }
        let mut began = false;
        for n in 0..6000u32 {
            frame(&mut app, n % 4 == 0);
            if app.world().resource::<super::super::battle_screen::Screen>().active {
                began = true;
                break;
            }
        }
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        assert!(
            began,
            "{key}'s battle never began: script {:?} waits on {}; line {:?}; error {:?}",
            field.script_label,
            field.waiting_on(),
            game.dialogue.as_ref().map(|d| d.1.clone()),
            app.world().resource::<Session>().error
        );
        assert!(field.waiting_on().contains(&format!("trainer: {leader}")), "the battle is {key}'s: {}", field.waiting_on());
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// {PLAY_BGM}{MUS_x} (and Erika's {PLAY_BGM MUS_x}) is the song of the text's end and leaves the words; the pauses and {KUN} leave
    /// nothing; a control not known stays an error.
    #[test]
    fn a_text_s_song_and_pauses_leave_the_words() {
        let (words, song) = split_text_song("Hi.\\p{PLAY_BGM}{MUS_ENCOUNTER_GYM_LEADER}$");
        assert_eq!((words.as_str(), song), ("Hi.\\p$", firered_native_prototype::sound::song_number("MUS_ENCOUNTER_GYM_LEADER")));
        let (words, song) = split_text_song("Fine.{PLAY_BGM MUS_ENCOUNTER_GYM_LEADER}$");
        assert_eq!((words.as_str(), song.is_some()), ("Fine.$", true));
        assert_eq!(split_text_song("Hi{PLAY_BGM}{MUS_NOT_A_SONG}$"), ("Hi{PLAY_BGM}{MUS_NOT_A_SONG}$".to_string(), None));
        let names = ["RED".to_string(), "BLUE".to_string()];
        let said = decode_pages("{PLAYER}{KUN}!{PAUSE_MUSIC}{PLAY_BGM}{MUS_OBTAIN_BADGE}{PAUSE 0xFE}{RESUME_MUSIC}$", &[], &names);
        assert!(said.is_err(), "a song inside a text that is not split first stays an error: {said:?}");
        let said = decode_pages("{PLAYER}{KUN}!{PAUSE_MUSIC}{PAUSE 0xFE}{PAUSE 0x56}{RESUME_MUSIC}$", &[], &names).unwrap();
        assert_eq!(said, ["RED!"]);
        assert!(decode_pages("A {CIRCLE_1} B$", &[], &names).is_err());
    }

    /// Every gym leader built so far (BROCK, MISTY, LT. SURGE, ERIKA) is fought through the real path: A on the leader, his intro read,
    /// and the battle that begins is his, with his team. ERIKA's gym's trainers are fought already and its cut trees are not in the way.
    #[test]
    fn every_gym_leader_built_so_far_can_be_fought() {
        talk_to("pewter_gym", "PewterCity_Gym_EventScript_Brock", "TRAINER_LEADER_BROCK");
        talk_to("cerulean_gym", "CeruleanCity_Gym_EventScript_Misty", "TRAINER_LEADER_MISTY");
        talk_to("vermilion_gym", "VermilionCity_Gym_EventScript_LtSurge", "TRAINER_LEADER_LT_SURGE");
        talk_to("celadon_gym", "CeladonCity_Gym_EventScript_Erika", "TRAINER_LEADER_ERIKA");
    }

    /// Every text of the maps from Pallet Town to Cerulean City and Routes 24 and 25 (their buildings, and the shared texts the
    /// scripts call) decodes as the game shows it: with no placeholder or control left that the game does not know.
    #[test]
    fn every_text_of_the_first_maps_decodes() {
        let data = Data::source();
        let prefixes = [
            "PalletTown", "Route1_", "ViridianCity", "Route2_", "ViridianForest", "Route22_", "PewterCity", "Route3_", "MtMoon", "Route4_", "CeruleanCity", "Route24_",
            "Route25_", "Text_",
        ];
        let strings: Vec<String> = ["one", "two", "three", "four"].iter().map(|s| s.to_string()).collect();
        let names = ["RED".to_string(), "BLUE".to_string()];
        let mut failures: Vec<String> = Vec::new();
        let mut checked = 0;
        let mut labels: Vec<(&String, &u32)> = data.labels.iter().collect();
        labels.sort();
        for (label, at) in labels {
            let Some(raw) = data.texts.get(at) else { continue };
            // (The Dodrio berry-picking game's text is no map's script: its {PLUS} is not a story text.)
            if !prefixes.iter().any(|p| label.starts_with(p)) || label == "Text_DodrioBerryPickingInfo" {
                continue;
            }
            checked += 1;
            let raw = split_text_song(raw).0;
            if let Err(e) = decode_pages(&raw, &strings, &names) {
                let mut left = Vec::new();
                let mut rest = strip_look_controls(&raw);
                while let Some(open) = rest.find('{') {
                    match rest[open..].find('}') {
                        Some(close) => {
                            left.push(rest[open..open + close + 1].to_string());
                            rest = rest[open + close + 1..].to_string();
                        }
                        None => break,
                    }
                }
                failures.push(format!("{label}: {e} {left:?}"));
            }
        }
        assert!(checked > 500, "the texts are looked at: {checked}");
        assert!(failures.is_empty(), "{} of {checked} texts do not decode:\n{}", failures.len(), failures.join("\n"));
    }
}

#[cfg(test)]
mod tower_tests;
#[cfg(test)]
mod swimmer_sight_tests;
#[cfg(test)]
mod scene_proof;

#[cfg(test)]
mod flute_tests;
#[cfg(test)]
mod map_sound_tests;
#[cfg(test)]
mod fame_tests;
#[cfg(test)]
mod end_row_tests;
#[cfg(test)]
mod trainer_census;
#[cfg(test)]
mod day_care_tests;
#[cfg(test)]
mod pad_chooser_tests;
#[cfg(test)]
mod tower_floor_tests;
#[cfg(test)]
mod field_move_cry_tests;

#[cfg(test)]
mod safari_tests;

#[cfg(test)]
mod lift_tests;
#[cfg(test)]
#[path = "field_screen/heal_tests.rs"]
mod heal_tests;

#[cfg(test)]
mod puzzle_cells;

#[cfg(test)]
mod puzzle_tests;

#[cfg(test)]
mod warp_arrival_tests;

#[cfg(test)]
mod vermilion_gym_tests {
    use super::*;
    use firered_native_prototype::{
        core::{OtId, Pokemon},
        gym_beams::{Beams, Glow},
        Cell, Game, Input,
    };

    const GYM: &str = "vermilion_gym";
    const BOTH_FOUND: u16 = 0x264;
    const FIRST_FOUND: u16 = 1;

    /// One frame of the game as it runs: the field's system and the music's.
    fn frame(app: &mut App, keys: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        if keys {
            input.press(KeyCode::Space);
        }
        app.update();
    }
    fn idle(app: &App) -> bool {
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        !field.active() && !field.entering() && !field.sighting() && game.dialogue.is_none() && !game.script_locked && game.pending_script.is_none()
    }
    /// Runs the game until nothing is going on, pressing A on every line (the lines said are collected).
    fn settle(app: &mut App, said: &mut Vec<String>) {
        for n in 0..4000 {
            frame(app, n % 4 == 0);
            if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
                if let Some(line) = pages.get(*at) {
                    if said.last() != Some(line) {
                        said.push(line.clone());
                    }
                }
            }
            if n > 4 && idle(app) {
                return;
            }
        }
        panic!("the game never settled: {said:?} waiting on {}", app.world().resource::<Field>().waiting_on());
    }
    /// The player stands below the can and presses A facing it (the game's own `tick` with the A button), then the lines are answered.
    fn press_a_on_can(app: &mut App, can: u16) -> Vec<String> {
        let at = {
            let sim = app.world().resource::<Simulation>();
            sim.world.map(GYM).signs.iter().find(|s| s.script == format!("VermilionCity_Gym_EventScript_TrashCan{can}")).expect("the can").at
        };
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.position = Cell(at.0, at.1 + 1);
            sim.game.facing = Cell(0, -1);
            sim.game.motion = None;
            sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
            assert!(sim.game.pending_script.is_some(), "A on can {can} starts its script");
        }
        let mut said = Vec::new();
        settle(app, &mut said);
        said
    }
    fn cans(app: &App) -> (u16, u16) {
        let events = &app.world().resource::<Session>().state.events;
        (events.var_get(0x4000).unwrap(), events.var_get(0x4001).unwrap())
    }
    /// What the player sees of the beams, and whether the map asked to be drawn again since the last look.
    fn seen(app: &mut App) -> (Option<Glow>, bool) {
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        let glow = Beams::of(sim.world.map(GYM)).expect("the gym").state();
        (glow, std::mem::replace(&mut sim.dirty, false))
    }
    /// Cells FireRed blocks in the beams' rows between the posts: x 4 to 6, y 6 and 7.
    fn way_open(app: &App) -> bool {
        let map = app.world().resource::<Simulation>().world.map(GYM);
        (4..=6).all(|x| (6..=7).all(|y| map.walkable(Cell(x, y))))
    }
    fn flag(app: &App, id: u16) -> bool {
        app.world().resource::<Session>().state.events.flag_get(id)
    }
    /// The map is entered again (FireRed's LoadMapFromWarp, also onto the same map): the field loads it afresh.
    fn enter_again(app: &mut App) {
        app.world_mut().resource_mut::<Simulation>().game.warps += 1;
        let mut said = Vec::new();
        settle(app, &mut said);
    }
    /// The player walks up the middle (the game's own `tick` with the Up key) as far as he can in `ticks`.
    fn walk_up(app: &mut App, from: Cell, ticks: u32) -> Cell {
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.game.position = from;
            sim.game.facing = Cell(0, -1);
            sim.game.motion = None;
        }
        for _ in 0..ticks {
            frame(app, false);
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.tick(&sim.world, Input { direction: Some(Cell(0, -1)), ..Default::default() });
        }
        app.world().resource::<Simulation>().game.position
    }

    /// T-5 (R4): LT. SURGE's trash-can puzzle PLAYED through the real path (A pressed on cans, the field and music systems running as
    /// the game runs them): the first right can gives FireRed's line and half-opens the beams; a wrong second can resets them with
    /// FireRed's line and new cans; the right second can opens the way (cells x 4 to 6, y 6 and 7) and LT. SURGE can be reached and
    /// talked to; his battle starts with no encounter song (his own command is NO_MUSIC). What the player SEES of the beams is the map's
    /// own tile state, read as the drawing reads it (gym_beams): on at entry, half after the first switch, gone after both; a re-entry
    /// shows what FireRed would (a layout loaded afresh, the OnLoad script putting back what the flags say).
    #[test]
    fn the_trash_can_puzzle_opens_the_way_to_lt_surge_and_his_battle_has_no_encounter_song() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = Game::new(&world, GYM);
        game.map = GYM.into();
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mon = Pokemon::create(&session.data, &mut session.state.rng, 4, 60, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
        session.state.party.push(mon);
        // The gym's three trainers have been fought (so none of them stops the player); LT. SURGE's script starts with a famechecker, so he is not among them.
        let probe = Field::new(0);
        let trainers: Vec<u16> = world.map(GYM).npcs.iter().filter_map(|npc| Vm::start(&probe.data, &npc.script).ok().and_then(|vm| vm.peek_trainer(&probe.data))).collect();
        for id in &trainers {
            session.state.events.flag_set(0x500 + id);
        }
        assert_eq!(trainers.len(), 3, "the gym's three trainers: {trainers:?}");
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.battle_slice = true;
        prefs.music = false;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-vermilion-gym-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("music")).unwrap();
        let gym_song = super::super::music::map_song(world.map(GYM).music);
        let encounter_files: Vec<&str> = [283, 284, 285].iter().filter_map(|s| super::super::music::encounter_file(*s)).collect();
        for f in encounter_files.iter().copied().chain(["battle_trainer", "battle_gym_leader", "song-342", gym_song]) {
            std::fs::write(dir.join("music").join(format!("{f}.wav")), b"").unwrap();
        }
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .insert_resource(super::super::music::Music::new(dir.clone(), true))
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .add_systems(Update, (update, super::super::music::update).chain());
        app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
        let mut said = Vec::new();
        settle(&mut app, &mut said);

        // ENTRY: both beams on, the way blocked; two cans are the switches (FireRed's SetVermilionTrashCans: the second is beside the first).
        let (first, second) = cans(&app);
        assert!((1..=15).contains(&first) && matches!(first.abs_diff(second), 1 | 5), "{first} {second}");
        assert_eq!(seen(&mut app).0, Some(Glow::Full));
        assert!(!way_open(&app));
        let wrong_of = |not: &[u16]| (1..=15u16).find(|c| !not.contains(c)).unwrap();
        // Not a switch: FireRed's line, nothing changes.
        let said = press_a_on_can(&mut app, wrong_of(&[first, second]));
        assert!(said.iter().any(|l| l.contains("Nope!") && l.contains("only trash here")), "{said:?}");
        assert_eq!(seen(&mut app).0, Some(Glow::Full));
        // The first switch: FireRed's line and the half-open beams (the map asks to be drawn again); the way is still shut.
        let said = press_a_on_can(&mut app, first);
        assert!(said.iter().any(|l| l.contains("There's a switch under the")) && said.iter().any(|l| l.contains("The first electric lock opened!")), "{said:?}");
        assert_eq!(seen(&mut app), (Some(Glow::Half), true));
        assert!(flag(&app, FIRST_FOUND) && !way_open(&app));
        // Leaving and coming back: FireRed's layout is loaded afresh, the first lock is not remembered (a temporary flag): the beams are on.
        enter_again(&mut app);
        assert_eq!(seen(&mut app).0, Some(Glow::Full), "re-entry with one lock found shows what FireRed shows");
        assert!(!flag(&app, FIRST_FOUND) && !way_open(&app));
        // The first switch again, then a wrong second can: FireRed's reset line, the beams on, new cans.
        let (first, second) = cans(&app);
        let said = press_a_on_can(&mut app, first);
        assert!(said.iter().any(|l| l.contains("The first electric lock opened!")), "{said:?}");
        assert_eq!(seen(&mut app).0, Some(Glow::Half));
        let said = press_a_on_can(&mut app, wrong_of(&[second]));
        assert!(said.iter().any(|l| l.contains("only trash here")) && said.iter().any(|l| l.contains("The electric locks were reset!")), "{said:?}");
        assert_eq!(seen(&mut app), (Some(Glow::Full), true));
        assert!(!flag(&app, FIRST_FOUND) && !way_open(&app));
        let (first, second) = cans(&app);
        assert!((1..=15).contains(&first) && matches!(first.abs_diff(second), 1 | 5), "new cans: {first} {second}");
        // The way is shut for the player too: walking up the middle stops below the beams.
        let stopped = walk_up(&mut app, Cell(5, 9), 120);
        assert_eq!(stopped, Cell(5, 8), "the beams stop him");
        // The two right cans: the second lock opens, the motorized door opens: nothing is drawn, the cells are free.
        press_a_on_can(&mut app, first);
        let said = press_a_on_can(&mut app, second);
        assert!(said.iter().any(|l| l.contains("The second electric lock opened!")) && said.iter().any(|l| l.contains("The motorized door opened!")), "{said:?}");
        assert_eq!(seen(&mut app), (Some(Glow::Off), true));
        assert!(way_open(&app) && flag(&app, BOTH_FOUND));
        // Re-entry: the OnLoad script puts the open way back from the flag.
        enter_again(&mut app);
        assert_eq!(seen(&mut app).0, Some(Glow::Off));
        assert!(way_open(&app));
        // LT. SURGE is reachable: the player walks up the middle through the beams' cells to the cell below him.
        let reached = walk_up(&mut app, Cell(5, 9), 400);
        assert_eq!(reached, Cell(5, 3), "the way to LT. SURGE is open");
        // He is talked to (A facing him): his own line, then the battle; no encounter song is asked for at any point.
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.facing = Cell(0, -1);
            sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
            assert!(sim.game.pending_script.as_ref().is_some_and(|s| s.0 == "VermilionCity_Gym_EventScript_LtSurge"), "{:?}", sim.game.pending_script);
        }
        let mut heard: Vec<&'static str> = Vec::new();
        let mut began = false;
        let mut trail: Vec<String> = Vec::new();
        for n in 0..6000u32 {
            frame(&mut app, n % 4 == 0);
            let state = {
                let game = &app.world().resource::<Simulation>().game;
                let line = game.dialogue.as_ref().and_then(|(_, pages, at)| pages.get(*at).cloned()).unwrap_or_default();
                format!("{} | {} | locked {} | pending {:?}", app.world().resource::<Field>().waiting_on(), line, game.script_locked, game.pending_script.as_ref().map(|s| s.0.clone()))
            };
            if trail.last() != Some(&state) {
                trail.push(format!("{n}: {state}"));
            }
            let wanted = app.world().resource::<super::super::music::Music>().wanted.unwrap_or("");
            if heard.last() != Some(&wanted) {
                heard.push(wanted);
            }
            if app.world().resource::<super::super::battle_screen::Screen>().active {
                began = true;
                break;
            }
        }
        assert!(began, "LT. SURGE's battle never began: {heard:?} ended because: {} {:?}", app.world().resource::<Field>().ended_because, &trail[..trail.len().min(8)]);
        assert_eq!(app.world().resource::<Field>().encounter, None, "NO_MUSIC: no encounter song for LT. SURGE");
        assert!(!heard.iter().any(|h| encounter_files.contains(h)), "an encounter song was asked for: {heard:?}");
        // The gym leader's song is the text's own, at the end of his intro ({PLAY_BGM}{MUS_ENCOUNTER_GYM_LEADER}), not the script's.
        assert!(heard.contains(&"song-342"), "his intro's own song (MUS_ENCOUNTER_GYM_LEADER): {heard:?}");
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }
}

/// R-2 D-7: the Route 8 Twins can be fought, and a place that falls in the middle of a double turn is refilled by the team chooser
/// and the turn goes on. The battle's own systems that need a window (the buttons, the director) are not run: the choices are made
/// through the same `Screen` calls the buttons and keys make (`act`, `double_keys`), and the field's own systems (`update`,
/// `send_in`) run as the game runs them.
#[cfg(test)]
mod twins_battle_tests {
    use super::*;
    use super::super::battle_screen::{Action, Screen};
    use firered_native_prototype::{core::{OtId, Pokemon}, Cell, Game, Input};

    /// One frame of the game as the field runs it: its step, the double battle's step, with A pressed or not.
    fn frame(app: &mut App, press: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_micros(16_667));
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if press {
            keys.press(KeyCode::Space);
        }
        drop(keys);
        app.update();
    }
    fn idle(app: &App) -> bool {
        let field = app.world().resource::<Field>();
        let game = &app.world().resource::<Simulation>().game;
        !field.active() && !field.entering() && !field.sighting() && game.dialogue.is_none() && !game.script_locked && game.pending_script.is_none()
    }
    /// The game runs until nothing is going on, A pressed on every line; the lines read are collected.
    fn settle(app: &mut App, said: &mut Vec<String>) {
        for n in 0..6000 {
            frame(app, n % 4 == 0);
            if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
                if let Some(line) = pages.get(*at) {
                    if said.last() != Some(line) {
                        said.push(line.clone());
                    }
                }
            }
            if n > 4 && idle(app) {
                return;
            }
        }
        panic!("the game never settled: {said:?} waiting on {}; the script ended because: {:?}; error {:?}", app.world().resource::<Field>().waiting_on(), app.world().resource::<Field>().ended_because, app.world().resource::<Session>().error);
    }
    /// A button of the battle (what a click or its key does).
    fn act(app: &mut App, action: Action) {
        app.world_mut().resource_scope(|world, mut session: Mut<Session>| {
            world.resource_mut::<Screen>().act(action, &mut session);
        });
    }
    /// A on the target the cursor is on (B-2: the keys of a double battle's choices).
    fn confirm(screen: &mut Screen) {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Space);
        assert!(screen.double_keys(&keys), "the target was being picked");
    }
    /// Two level-80 CHARMANDER that know TACKLE only (level 80: they strike first and strike hard; not level 100, which gets no experience).
    fn pair(session: &mut Session) -> Vec<Pokemon> {
        let tackle = session.data.ids["MOVE_TACKLE"];
        (0..2)
            .map(|_| {
                let mut m = Pokemon::create(&session.data, &mut session.state.rng, 4, 80, 31, Some(0), OtId::Player, session.state.trainer_id).unwrap();
                m.moves = [tackle, 0, 0, 0];
                m.pp = [35, 0, 0, 0];
                m
            })
            .collect()
    }

    /// B-1, B-2, B-8, B-10 and the write-back as the player meets them: standing in ELI's sight on Route 8 with two able Pokemon, the
    /// twins' script runs to the double battle (trainerbattle mode 4) which starts with both of the player's places and both of the
    /// twins'; the player's two choices are made (battler 0 then 2, a target for each); the turns play to the win. Each foe place that
    /// falls gives its experience to the Pokemon that were out against it (B-10: both of them, by `engine_items::exp_shares` for two
    /// sent in), the trainer's mark is set, the prize is paid (a double's prize is twice a single's, `Trainer::prize`), and then ANNE,
    /// talked to, says her after-battle line.
    #[test]
    fn twins_can_be_fought() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = Game::new(&world, "route8");
        game.map = "route8".into();
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let party = pair(&mut session);
        let before: Vec<u32> = party.iter().map(|p| p.experience).collect();
        session.state.party = party;
        let prize = session.data.trainer(484).expect("the Twins").prize();
        let money = session.state.money;
        // What each of the two gets for the twins' two Pokemon (Cmd_getexp, two sent in against each place, a trainer's x1.5).
        let rules = firered_native_prototype::battle::Data::source();
        let (_, twins) = trainer_foes(&rules, &session.data, 484).unwrap();
        let expected: u32 = twins
            .iter()
            .map(|foe| {
                let yield_exp = rules.species.iter().find(|s| s.name.eq_ignore_ascii_case(&foe.species)).unwrap().exp_yield;
                let (share, _) = firered_native_prototype::engine_items::exp_shares(yield_exp * u32::from(foe.level) / 7, 2, 0);
                firered_native_prototype::engine_items::exp_gained(share, 0, true, None, true, false)
            })
            .sum();
        assert!(expected > 0);
        let mut prefs = Preferences::load(Default::default());
        prefs.field_scripts = true;
        prefs.actor_scenes = true;
        prefs.battle_slice = true;
        prefs.music = false;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-twins-battle-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("music")).unwrap();
        let mut app = App::new();
        app.insert_resource(Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .insert_resource(prefs)
        .insert_resource(Field::new(0))
        .insert_resource(Replay::new(false, Default::default(), false))
        .insert_resource(Screen::new(false))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::script_music::ScriptMusic>()
        .init_resource::<super::super::field_hud::BoxPrinter>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .init_resource::<super::super::boxes_screen::BoxesScreen>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(Time::<()>::default())
        .insert_resource(super::super::music::Music::new(dir.clone(), true))
        .init_resource::<super::super::battle_director::Director>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .insert_resource(super::super::welcome_screen::WelcomeScreen::new(intro))
        .add_systems(Update, (update, send_in, super::super::music::update).chain());
        app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
        // The map's entry is over, and the twins are on it.
        for _ in 0..200 {
            frame(&mut app, false);
        }
        let twin = |app: &App, script: &str| {
            let field = app.world().resource::<Field>();
            let a = field.actors.actors.iter().find(|a| a.object.script == script).unwrap_or_else(|| panic!("{script} stands on Route 8"));
            (a.at, a.facing)
        };
        let (at, facing) = twin(&app, "Route8_EventScript_Eli");
        // The player steps into the cell she looks at: she sees him, and her own script goes on to the battle.
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.game.position = Cell(at.0 + facing.0, at.1 + facing.1);
            sim.game.facing = Cell(-facing.0, -facing.1);
            sim.game.motion = None;
        }
        let mut said = Vec::new();
        for n in 0..6000u32 {
            frame(&mut app, n % 4 == 0);
            if let Some((_, pages, at)) = &app.world().resource::<Simulation>().game.dialogue {
                if let Some(line) = pages.get(*at) {
                    if said.last() != Some(line) {
                        said.push(line.clone());
                    }
                }
            }
            if app.world().resource::<Screen>().active {
                break;
            }
        }
        {
            let screen = app.world().resource::<Screen>();
            assert!(screen.active, "the twins' battle never began: {said:?} waiting on {}; error {:?}", app.world().resource::<Field>().waiting_on(), app.world().resource::<Session>().error);
            assert!(screen.battle.double, "a double battle (trainerbattle mode 4)");
            assert_eq!(screen.battle.mons.len(), 4, "four battlers");
            assert!(app.world().resource::<Field>().waiting_on().contains("trainer: 484"), "{}", app.world().resource::<Field>().waiting_on());
        }
        // The turns: each frame the field's step begins the choices; then battler 0's move and target, battler 2's move and target.
        let mut turns = 0;
        for guard in 0..400 {
            frame(&mut app, false);
            let screen = app.world().resource::<Screen>();
            assert!(screen.error.is_empty(), "turn {turns}: {}", screen.error);
            if screen.battle.winner.is_some() {
                break;
            }
            assert!(guard < 399, "the battle never ended: {}", screen.battle.log.join(" | "));
            assert!(screen.team.is_none(), "nobody is left to come in: no chooser");
            let Some(pick) = screen.double_pick.clone() else { continue };
            if pick.aiming.is_some() {
                let mut screen = app.world_mut().resource_mut::<Screen>();
                // R-2 D-8: the marker starts on a foe, goes to the partner and back with the arrows (and so does the question's word).
                if turns == 0 {
                    let arrow = |screen: &mut Screen, key: KeyCode| {
                        let mut keys = ButtonInput::<KeyCode>::default();
                        keys.press(key);
                        assert!(screen.double_keys(&keys));
                    };
                    let first = screen.marked().expect("a marker while a target is picked");
                    assert_eq!(first % 2, 1, "the marker starts on a foe, not on the partner");
                    arrow(&mut screen, KeyCode::ArrowRight);
                    let moved = screen.marked().unwrap();
                    assert_eq!((moved % 2, moved), (0, pick.battler ^ 2), "the marker is on the partner");
                    assert!(screen.double_question(false, "B", "A").unwrap().contains(&screen.battle.mons[moved].name));
                    arrow(&mut screen, KeyCode::ArrowLeft);
                    assert_eq!(screen.marked(), Some(first), "the marker is back on the foe");
                }
                confirm(&mut screen);
                turns += 1;
            } else {
                // R-2 D-8: the prompt names the battler choosing (FireRed's "What will X do?"), and that battler's card is the outlined one.
                {
                    let screen = app.world().resource::<Screen>();
                    let name = &screen.battle.mons[pick.battler].name;
                    assert!(screen.double_question(false, "B", "A").is_some_and(|q| q.starts_with(&format!("What will {name} do?"))), "battler {}: {:?}", pick.battler, screen.double_question(false, "B", "A"));
                    assert_eq!(screen.acting(), Some(pick.battler));
                    assert_eq!(screen.marked(), None);
                }
                act(&mut app, Action::Move(0));
            }
        }
        {
            let screen = app.world().resource::<Screen>();
            assert_eq!(screen.battle.winner, Some(0), "the player wins");
            assert!(turns >= 2, "both of the player's places chose (battler 0, then 2)");
            assert_eq!(screen.battle.mons[1].hp + screen.battle.mons[3].hp, 0, "both of the twins' places are down");
        }
        // The win's lines are said and the director would end the battle after them: it ends here.
        frame(&mut app, false);
        assert!(app.world().resource::<Field>().end_said, "the win's lines are said once");
        app.world_mut().resource_mut::<Screen>().active = false;
        settle(&mut app, &mut said);
        let session = app.world().resource::<Session>();
        assert!(session.state.events.flag_get(0x500 + 484), "the twins' mark is set");
        assert_eq!(session.state.money, money + prize, "the prize of a double battle");
        for (i, p) in session.state.party.iter().enumerate() {
            assert_eq!(p.experience - before[i], expected, "party member {i} was out against both places and gets the experience of both");
            assert!(p.hp > 0);
        }
        assert!(said.iter().any(|l| l.contains("Twin power is fantastic")), "ELI's intro: {said:?}");
        // ANNE, talked to, says her after-battle line (the mark is set: no battle).
        let (at, facing) = twin(&app, "Route8_EventScript_Anne");
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            let sim = &mut *sim;
            sim.game.position = Cell(at.0 + facing.0, at.1 + facing.1);
            sim.game.facing = Cell(-facing.0, -facing.1);
            sim.game.motion = None;
            sim.game.tick(&sim.world, Input { interact: true, ..Default::default() });
            assert!(sim.game.pending_script.as_ref().is_some_and(|s| s.0 == "Route8_EventScript_Anne"), "A on ANNE: {:?}", sim.game.pending_script);
        }
        let mut after = Vec::new();
        settle(&mut app, &mut after);
        assert!(after.iter().any(|l| l.contains("raising")), "ANNE's after-battle line (Route8_Text_AnnePostBattle): {after:?}");
        assert!(!app.world().resource::<Screen>().active, "no second battle");
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// R-2 D-9 (section 4): a double battle draws two foe people: the one talked to, and the other person of the map whose script names the
    /// same trainer (ELI and ANNE at Route 8, GIA and JES at Route 12, LEA and JED at Route 16), whichever of the two is talked to. With
    /// nobody talked to (a battle no person started) no person is drawn twice: the trainer's picture stands once.
    #[test]
    fn a_doubles_second_foe_person_is_the_other_person_of_the_same_trainer() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (girl, beauty, man) = ("OBJ_EVENT_GFX_LITTLE_GIRL", "OBJ_EVENT_GFX_BEAUTY", "OBJ_EVENT_GFX_MAN");
        for (map, local, trainer, first, second) in [
            ("route8", 12u16, 484u16, girl, girl),
            ("route8", 13, 484, girl, girl),
            ("route12", 12, 486, beauty, man),
            ("route12", 13, 486, man, beauty),
            ("route16", 8, 489, beauty, man),
            ("route16", 9, 489, man, beauty),
        ] {
            let mut game = Game::new(&world, map);
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            session.state.party = pair(&mut session);
            let mut field = Field::new(0);
            field.actors.load(&field.actor_data, map, &session.state, &[]).unwrap();
            field.selected = local;
            let mut screen = Screen::new(false);
            start_double_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_graphics2.as_deref()), (Some(first), Some(second)), "{map} person {local}");
            assert!(screen.second_person() && screen.foe2_specs() == vec![second]);
            // Nobody talked to: no second person either.
            field.selected = 0;
            start_double_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            assert_eq!((screen.trainer_graphics.as_deref(), screen.trainer_graphics2.as_deref()), (None, None), "{map}: no person talked to");
            assert!(!screen.second_person());
        }
    }

    /// BUG-62b49e98: a script that never lets go is named by the check's own failure line: its label, the command it stands at, and what the
    /// field waits on (Four Island's rival scene starts at its `lockall`; with no script the line says so).
    #[test]
    fn a_stalled_field_names_its_script_and_the_command_it_stands_at() {
        let mut field = Field::new(0);
        let none = field.stall_report();
        assert!(none.contains("script none at None command none"), "{none}");
        field.vm = Some(Vm::start(&field.data, "FourIsland_EventScript_RivalScene").unwrap());
        let at = field.stall_report();
        assert!(at.contains("script FourIsland_EventScript_RivalScene at Some(") && at.contains("command lockall"), "{at}");
        assert!(at.contains("waiting None") && at.contains("a person still walking false (tasks held by [])") && at.contains("fade active false held false"), "{at}");
    }

    /// The owner's find (0.17.3 on): a trainer's "sent out" line with a blank where its name goes. The rules' lines for a trainer's own acts
    /// (withdrew, sent out, used an item) read `Battle::foe_label`; a double battle's start never set it, so they said " sent out X!". Through
    /// the real start of a single and of a double battle, then the foe's replacement lines the rules make: the label is the trainer's, and a
    /// foe's switch says it.
    #[test]
    fn a_trainers_own_lines_say_who_sent_the_pokemon_out_in_a_single_and_a_double_battle() {
        use firered_native_prototype::battle::Mon;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "route8");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut party = pair(&mut session);
        party.push(pair(&mut session).remove(0));
        session.state.party = party;
        for (trainer, double) in [(102u16, false), (484, true)] {
            let mut field = Field::new(0);
            let mut screen = Screen::new(false);
            if double {
                start_double_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            } else {
                start_trainer_battle(&mut field, &mut screen, &mut session, trainer).unwrap();
            }
            assert!(!field.trainer_label.trim().is_empty(), "trainer {trainer}");
            assert_eq!(screen.battle.foe_label, field.trainer_label, "trainer {trainer}: the rules say the label the field says");
            // The mons that come out carry their kind's own name, and the line the rules make for a foe's next one has both names.
            let next: Mon = screen.battle.foe_bench.first().cloned().unwrap_or_else(|| screen.battle.mons[1].clone());
            assert!(!next.name.trim().is_empty(), "trainer {trainer}");
            let line = format!("{} sent out {}!", screen.battle.foe_label, next.name.to_uppercase());
            assert!(!line.starts_with(' ') && !line.contains(" sent out !"), "{line:?}");
        }
    }

    
    /// B-8 (R-2 D-7): a place that falls in the middle of a turn is refilled at once by the team chooser, and the turn goes on. The
    /// player's two (1 HP) meet the twins' two, each with QUICK ATTACK only: the first strike of the turn is a faint, whichever place
    /// it falls on. The turn stops there (`replacement_owed`), the chooser opens for that place and no other, refuses the Pokemon
    /// already out, takes the third; the newcomer does not move this turn (Cmd_switchineffects cancels its action) and the turn
    /// runs on: the foe's second strike, the end of the turn, and the next turn's choices begin.
    #[test]
    fn a_fallen_place_is_refilled_and_the_turn_goes_on() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "route8");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let mut party = pair(&mut session);
        party.push(pair(&mut session).remove(0));
        party[0].hp = 1;
        party[1].hp = 1;
        session.state.party = party;
        let mut field = Field::new(0);
        let mut screen = Screen::new(false);
        start_double_battle(&mut field, &mut screen, &mut session, 484).unwrap();
        // The twins know QUICK ATTACK only: it goes first, it hits (a 1 HP Pokemon falls), whichever of the two each aims at.
        for b in [1usize, 3] {
            screen.battle.mons[b].moves = vec!["MOVE_QUICK_ATTACK".into()];
            screen.battle.mons[b].pp = vec![30];
        }
        double_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!(screen.double_pick.as_ref().map(|p| p.battler), Some(0), "the choices begin with battler 0");
        for b in [0usize, 2] {
            assert_eq!(screen.double_pick.as_ref().map(|p| p.battler), Some(b));
            screen.act(Action::Move(0), &mut session);
            assert!(screen.double_pick.as_ref().is_some_and(|p| p.aiming.is_some()), "TACKLE has a target to pick");
            confirm(&mut screen);
        }
        assert!(screen.error.is_empty(), "{}", screen.error);
        assert!(screen.battle.double_turn_waiting(), "the turn stopped at the faint");
        let place = [0usize, 2].into_iter().find(|&b| screen.battle.replacement_owed[b]).expect("a place of the player's is owed a replacement");
        let partner = place ^ 2;
        let fallen = screen.battle.party_active[place];
        assert_eq!(screen.battle.mons[place].hp, 0);
        // The chooser opens for that place alone.
        double_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!(field.double_fill, Some(place));
        assert!(screen.team.as_ref().is_some_and(|t| t.forced), "no way back");
        // Never one that is out already (either place's) or one that is down.
        for slot in [screen.battle.party_active[partner], fallen] {
            screen.act(Action::Slot(slot), &mut session);
            assert!(screen.team.as_ref().is_some_and(|t| t.note.is_some()), "slot {slot} is refused");
            assert!(screen.switch_to.is_none());
        }
        // The third comes in; the turn goes on.
        screen.act(Action::Slot(2), &mut session);
        assert_eq!(screen.switch_to, Some((2, true)));
        double_in_battle(&mut field, &mut screen, &mut session);
        assert_eq!(screen.battle.party_active[place], 2, "the third Pokemon is in the fallen one's place");
        assert!(session.state.party[fallen].hp == 0, "the fallen one is down in the team");
        assert!(screen.battle.log.iter().any(|l| l.starts_with("Go! ")), "its send-out line: {:?}", screen.battle.log);
        assert!(!screen.battle.double_turn_waiting(), "the turn ran on to its end");
        assert!(screen.battle.winner.is_none() && screen.battle.turn == 1);
        assert!(!screen.battle.case6_due, "case 6 ran once the place was filled");
        assert!(screen.error.is_empty(), "{}", screen.error);
        assert!(screen.double_pick.is_some(), "the next turn's choices begin");
    }

    /// B-9 (the board's `doubles-foe-replacements`), from the data: how many Pokemon each double battle's trainer has. FireRed's every
    /// double trainer that is in a script (the 26 couples and twins, with their VS SEEKER rematch teams 2 to 4: trainers.h doubleBattle,
    /// each party two) has exactly two, and a Trainer Tower double floor's foes are two (trainer_tower.rs `every_double_floor_has_two_foes_and_no_reserve`), so no foe place
    /// ever has a replacement to send in; the placeholders of Ruby and Sapphire (TRAINER_RS_*, INTERVIEWER, TATE_LIZA, SR_AND_JR, OLD_COUPLE)
    /// are no battle of the game's. The count is what keeps `bring_double_foe` a path no shipped battle takes.
    #[test]
    fn every_double_trainer_of_the_data_has_two_pokemon_and_a_tower_double_floor_two_foes() {
        let data = firered_native_prototype::core::Data::source();
        let placeholders = ["INTERVIEWER", "LEADER_TATE_LIZA", "SR_AND_JR", "RS_TWINS", "RS_YOUNG_COUPLE", "OLD_COUPLE", "RS_SIS_AND_BRO"];
        let (mut real, mut wrong) = (0, Vec::new());
        for (key, t) in &data.trainers {
            if !t.double || placeholders.iter().any(|p| key.ends_with(p)) {
                continue;
            }
            real += 1;
            if t.party.len() != 2 {
                wrong.push(format!("{key}: {} Pokemon", t.party.len()));
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(real, 26, "the 14 couples and twins of FireRed's scripts, with their rematch teams");
    }

    /// A double battle's foe place that fell is refilled as FireRed has it (OpponentHandleChoosePokemon, GetMostSuitableMonToSwitchInto's
    /// double branch): the trainer sends in the party Pokemon its choice makes (a third, here, which the data's trainers never have),
    /// saying "TRAINER sent out X!"; the fallen one stays down in its party place; it is the place's Pokemon from now on and seen in the POKeDEX.
    /// The choice weighs the candidates against ONE of the player's battlers, `Random() & BIT_FLANK`, the other when that one is absent:
    /// a FIRE left battler and a GRASS right one, a GRASS candidate that has WATER GUN and a WATER one that has EMBER, so absent left picks
    /// the WATER one (it is weighed against the GRASS) and absent right picks the GRASS one.
    #[test]
    fn a_double_foe_place_that_fell_is_refilled_by_firereds_choice() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (absent, expect_water) in [(0usize, true), (2usize, false)] {
            let mut game = Game::new(&world, "route8");
            let mut session = Session::open(Default::default(), false, &mut game, &world);
            let mut party = pair(&mut session);
            party.push(pair(&mut session).remove(0));
            session.state.party = party;
            let mut field = Field::new(0);
            let mut screen = Screen::new(false);
            start_double_battle(&mut field, &mut screen, &mut session, 484).unwrap();
            let (fire, water, grass) = (10u8, 11u8, 12u8);
            screen.battle.mons[0].types = [fire, fire];
            screen.battle.mons[2].types = [grass, grass];
            // Two more for the trainer, behind the twins' two.
            let mut with = |types: [u8; 2], moves: &str| {
                let mut m = screen.battle.party_order[1][0].clone();
                m.hp = m.stats[0].max(1);
                (m.types, m.moves, m.pp) = (types, vec![moves.to_string()], vec![25]);
                m
            };
            let (a_grass, b_water) = (with([grass, grass], "MOVE_WATER_GUN"), with([water, water], "MOVE_EMBER"));
            screen.battle.party_order[1].push(a_grass);
            screen.battle.party_order[1].push(b_water);
            // Place 1 fell, and the player's battler `absent` is gone, so the choice is weighed against the other.
            screen.battle.mons[1].hp = 0;
            screen.battle.replacement_owed[1] = true;
            screen.battle.absent[absent] = true;
            let before = screen.battle.party_active[1];
            bring_double_foe(&field, &mut screen, &mut session, 1);
            assert!(screen.error.is_empty(), "{}", screen.error);
            let slot = screen.battle.party_active[1];
            let want = if expect_water { 3 } else { 2 };
            assert_eq!(slot, want, "absent battler {absent}: the {} one comes in", if expect_water { "WATER" } else { "GRASS" });
            assert!(screen.battle.mons[1].hp > 0 && !screen.battle.replacement_owed[1], "the place is filled");
            assert_eq!(screen.battle.party_order[1][before].hp, 0, "the one that fell stays down in its party place");
            assert!(screen.battle.log.iter().any(|l| l.contains(" sent out ") && l.starts_with(field.trainer_label.as_str())), "its send-out line: {:?}", screen.battle.log);
            assert!(screen.battle.case6_due, "case 6 runs once every place is filled");
        }
    }
}

/// The VS SEEKER as the player meets it (design VS-SEEKER-and-rematches.md T-3, T-6, T-9). The proof starts at the use of the device
/// (`vs_seeker_scene::use_it`, which the BAG's USE row and SELECT call), and ends at what the player sees: the marks, the battery, a
/// rematch battle begun by a talk and its win.
#[cfg(test)]
mod seeker_tests {
    use super::*;
    use super::super::vs_seeker_scene::{self, VsSeekerScene};
    use firered_native_prototype::Cell;

    const FLAG_GOT_VS_SEEKER: u16 = 0x292;
    /// BEN (trainer 89, Route3_EventScript_Ben), who has a stronger team 101 from the VS SEEKER's first slot.
    const BEN: u16 = 89;
    const BEN_LOCAL: u16 = 9;
    const BEN_2: u16 = 101;

    fn route3() -> App {
        let mut app = super::chooser_tests::app_in("Route3", &[("CHARMANDER", 50)], &[FLAG_GOT_VS_SEEKER, 0x500 + BEN], &[]);
        app.init_resource::<VsSeekerScene>().add_systems(Update, vs_seeker_scene::drive);
        // RED stands beside BEN, with every other trainer of Route 3 who is in reach unfought.
        app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.game.position = Cell(17, 5);
        sim.game.facing = Cell(0, -1);
        app
    }
    fn frame(app: &mut App, press: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if press {
            keys.press(KeyCode::Space);
        }
        drop(keys);
        app.update();
    }
    fn use_device(app: &mut App) -> bool {
        app.world_mut().resource_scope(|world, mut scene: Mut<VsSeekerScene>| {
            let sim = world.resource::<Simulation>();
            vs_seeker_scene::use_it(world.resource::<Session>(), sim, &mut scene)
        })
    }
    fn run_use(app: &mut App) -> Vec<String> {
        let mut said = Vec::new();
        for _ in 0..1000 {
            frame(app, false);
            if let Some((_, pages, _)) = &app.world().resource::<Simulation>().game.dialogue {
                let all = pages.join(" | ");
                if said.last() != Some(&all) {
                    said.push(all);
                }
            }
            if !app.world().resource::<VsSeekerScene>().busy() {
                break;
            }
        }
        said
    }

    /// T-6: a battery of 99 says how many steps are missing and changes nothing; indoors the device is refused.
    #[test]
    fn a_battery_not_full_says_the_steps_still_needed() {
        let mut app = route3();
        app.world_mut().resource_mut::<Session>().state.vs_seeker.battery = 99;
        assert!(use_device(&mut app), "on a route the use begins");
        let said = run_use(&mut app);
        assert!(said.iter().any(|l| l.contains("battery: 1")), "{said:?}");
        let session = app.world().resource::<Session>();
        assert_eq!(session.state.vs_seeker.battery, 99);
        assert!(!app.world().resource::<Simulation>().game.script_locked);
    }

    /// T-3, T-6 and T-9: a full battery beside BEN (fought, the device in hand): the use empties the battery and BEN answers "X" or
    /// "!!" (the draw), the rest in reach "!"; a trainer made ready then fights his stronger team when talked to, and a win sets that
    /// team's flag and takes his readiness away.
    #[test]
    fn the_device_shows_the_marks_and_a_ready_trainer_is_rematched() {
        let mut app = route3();
        app.world_mut().resource_mut::<Session>().state.vs_seeker.battery = 100;
        assert!(use_device(&mut app));
        run_use(&mut app);
        {
            let state = &app.world().resource::<Session>().state;
            assert_eq!(state.vs_seeker.battery, 0, "the use empties the battery whatever the answers");
            assert!(!app.world().resource::<Simulation>().game.script_locked, "RED is free");
            let kind = app.world().resource::<Field>().actors.actors.iter().find(|a| a.object.local_id == BEN_LOCAL).map(|a| a.emote_kind).unwrap();
            assert_eq!(state.vs_seeker.is_ready(BEN_LOCAL), kind == firered_native_prototype::actors::EMOTE_DOUBLE_EXCLAMATION, "the mark and the state agree");
            assert!(kind != 0, "BEN, fought, answers X or !!, never !");
        }
        // BEN is made ready (the 30 percent the draw gave him is not left to chance), and A on him begins the rematch.
        app.world_mut().resource_mut::<Session>().state.vs_seeker.mark(BEN_LOCAL, 1);
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.game.position = Cell(17, 5);
            sim.game.facing = Cell(0, -1);
            let world = sim.world.clone();
            sim.game.interact(&world);
            assert_eq!(sim.game.pending_script.as_ref().map(|s| s.0.as_str()), Some("Route3_EventScript_Ben"));
        }
        for n in 0..3000 {
            frame(&mut app, n % 4 == 0);
            if app.world().resource::<super::super::battle_screen::Screen>().active {
                break;
            }
        }
        assert!(app.world().resource::<super::super::battle_screen::Screen>().active, "the rematch began: {}", app.world().resource::<Field>().waiting_on());
        assert!(app.world().resource::<Field>().waiting_on().contains(&format!("trainer: {BEN_2}")), "{}", app.world().resource::<Field>().waiting_on());
        // The win: the end of the battle as the field reads it.
        {
            let mut screen = app.world_mut().resource_mut::<super::super::battle_screen::Screen>();
            screen.battle.winner = Some(0);
            screen.active = false;
        }
        for n in 0..1200 {
            frame(&mut app, n % 4 == 0);
            if app.world().resource::<Session>().state.events.flag_get(0x500 + BEN_2) {
                break;
            }
        }
        let state = &app.world().resource::<Session>().state;
        assert!(state.events.flag_get(0x500 + BEN_2), "the stronger team is beaten: its flag is set");
        assert!(!state.vs_seeker.is_ready(BEN_LOCAL), "a won rematch takes his readiness away");
    }
}

/// The BADGE STAT BOOSTS row reaches the battle: with a badge held, a Modern game tells the battle of none and FireRed original of it
/// (the flags the TRAINER CARD reads); the row turned ON in Modern gives them.
#[cfg(test)]
pub(crate) mod badge_row_tests {
    use super::*;
    #[test]
    pub(crate) fn the_badge_row_decides_what_the_battle_is_told_of_the_badges() {
        let data = firered_native_prototype::core::Data::source();
        let mut state = firered_native_prototype::core::State::new(&data, 42, 1234);
        state.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG);
        state.rules = Some(firered_native_prototype::core::Rules::modern());
        assert_eq!(badge_bits(&state), 0, "Modern: today's games boost nothing");
        state.rules = Some(firered_native_prototype::core::Rules::firered());
        assert_eq!(badge_bits(&state), 1, "FireRed original: BOULDERBADGE counts");
        state.rules = Some(firered_native_prototype::core::Rules { badge_boost: Some(true), ..firered_native_prototype::core::Rules::modern() });
        assert_eq!(badge_bits(&state), 1, "the row ON in Modern gives it");
    }
}

/// BUG-11adf03a: the sound of a step on the Icefall Cave's ice (IcefallCaveIcePerStepCallback: SE_ICE_CRACK as it cracks, SE_ICE_BREAK as it breaks).
fn ice_hook(step: firered_native_prototype::specials_rest::IceStep) -> Option<&'static str> {
    use firered_native_prototype::specials_rest::IceStep;
    match step {
        IceStep::Cracks(_) => Some("ice.crack"),
        IceStep::Breaks(_) => Some("ice.break"),
        IceStep::Nothing => None,
    }
}

/// TRAINERS and WILD POKeMON (0.19.0 TA-1, TA-2): the battle's foes choose by the rows: `set_ai` hands the battle SMART trainers and SENSIBLE wild Pokemon
/// under Modern and neither under FireRed original, with the trainer's level from its class.
/// EscalatorWarpEffect_2: PlaySE(SE_ESCALATOR) as the ride starts; `asked` is the game's mark (Game::escalator), taken.
fn escalator_sound(asked: &mut bool, sounds: &mut firered_native_prototype::sound::Sounds) {
    if std::mem::take(asked) {
        sounds.effect("SE_ESCALATOR");
    }
}

#[cfg(test)]
pub(crate) mod ai_row_tests {
    use super::*;
    pub(crate) fn the_battle_is_told_how_its_foes_choose_by_the_trainers_and_wild_pokemon_rows() {
        use firered_native_prototype::ai_smart::level_of_class;
        let data = firered_native_prototype::core::Data::source();
        let battle_data = firered_native_prototype::battle::Data::source();
        for (rules, smart) in [(firered_native_prototype::core::Rules::modern(), true), (firered_native_prototype::core::Rules::firered(), false)] {
            let mut state = firered_native_prototype::core::State::new(&data, 42, 1234);
            state.rules = Some(rules);
            let mut battle = firered_native_prototype::battle::Battle::new(&battle_data, 1);
            set_ai(&mut battle, &state, Some("LEADER"));
            assert_eq!((battle.smart_ai.smart_trainers, battle.smart_ai.sensible_wild, battle.smart_ai.level), (smart, smart, level_of_class("LEADER")), "{rules:?}");
        }
    }
}

/// Every Pokemon that stands in the world and is fought by talking to it (the legendary birds, MEWTWO, LUGIA, HO-OH, DEOXYS, the two SNORLAX,
/// the Power Plant's ELECTRODE, the Berry Forest's HYPNO), through the real path of the player: A on the object, its script, the field's host
/// answers, the battle. Each begins with FireRed's kind and level; the legendary ones (`special StartLegendaryBattle`) are BATTLE_TYPE_LEGENDARY
/// with MUS_VS_MEWTWO for MEWTWO and MUS_VS_LEGEND for the rest, the others (`dowildbattle`) are plain wild battles.
#[cfg(test)]
mod standing_pokemon_tests {
    use super::*;
    use firered_native_prototype::Cell;

    const FLAG_GOT_POKE_FLUTE: u16 = 0x23D;
    /// (the map's decomp name, the object's script, the kind, FireRed's level, StartLegendaryBattle, flags the story has set before it).
    const STANDING: [(&str, &str, &str, u16, bool); 12] = [
        ("PowerPlant", "PowerPlant_EventScript_Zapdos", "ZAPDOS", 50, true),
        ("PowerPlant", "PowerPlant_EventScript_Electrode1", "ELECTRODE", 34, false),
        ("PowerPlant", "PowerPlant_EventScript_Electrode2", "ELECTRODE", 34, false),
        ("CeruleanCave_B1F", "CeruleanCave_B1F_EventScript_Mewtwo", "MEWTWO", 70, true),
        ("MtEmber_Summit", "MtEmber_Summit_EventScript_Moltres", "MOLTRES", 50, true),
        ("SeafoamIslands_B4F", "SeafoamIslands_B4F_EventScript_Articuno", "ARTICUNO", 50, true),
        ("NavelRock_Base", "NavelRock_Base_EventScript_Lugia", "LUGIA", 70, true),
        ("NavelRock_Summit", "NavelRock_Summit_EventScript_HoOh", "HO_OH", 70, true),
        ("BirthIsland_Exterior", "BirthIsland_Exterior_EventScript_Deoxys", "DEOXYS", 30, true),
        ("Route12", "Route12_EventScript_Snorlax", "SNORLAX", 30, false),
        ("Route16", "Route16_EventScript_Snorlax", "SNORLAX", 30, false),
        ("ThreeIsland_BerryForest", "ThreeIsland_BerryForest_EventScript_Lostelle", "HYPNO", 30, false),
    ];

    fn frame(app: &mut App, press: bool) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(17));
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if press {
            keys.press(KeyCode::Space);
        }
        drop(keys);
        // The sound player has no device here; its clock goes on so a fanfare the script waits for ends.
        app.world_mut().resource_mut::<super::super::sound_device::SoundPlayer>().sounds.advance(0.05);
        app.update();
    }

    #[test]
    fn every_standing_pokemon_starts_its_battle_with_firereds_kind_and_level() {
        let actors = firered_native_prototype::actors::Data::source();
        let mut failures = Vec::new();
        for (source, script, kind, level, legendary) in STANDING {
            let mut app = super::chooser_tests::app_in(source, &[("CHARMANDER", 60)], &[FLAG_GOT_POKE_FLUTE], &[]);
            // The map's people (and the legendary standing on it) are there only with MAP SCENES on, as the player has them.
            app.world_mut().resource_mut::<Preferences>().actor_scenes = true;
            for _ in 0..30 {
                frame(&mut app, false);
            }
            // HO-OH and DEOXYS are not talked to: their scripts are the map's own trigger (a coordinate event, the triangle's last touch).
            let triggered = ["NavelRock_Summit_EventScript_HoOh", "BirthIsland_Exterior_EventScript_Deoxys"].contains(&script);
            if triggered {
                app.world_mut().resource_mut::<Simulation>().game.pending_script = Some((script.to_string(), String::new()));
            } else {
                let (map, object) = {
                    let sim = app.world().resource::<Simulation>();
                    let map = sim.game.map.clone();
                    let object = actors.maps[&map].objects.iter().find(|o| o.script == script).unwrap_or_else(|| panic!("{script} stands on {map}")).clone();
                    (map, object)
                };
                // The player stands on a cell beside it, facing it, and presses A.
                let mut sim = app.world_mut().resource_mut::<Simulation>();
                let world = sim.world.clone();
                let beside = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().find(|d| world.map(&map).terrain_walkable(object.at.offset(*d))).unwrap_or_else(|| panic!("{script}: no cell beside it"));
                sim.game.position = object.at.offset(beside);
                sim.game.facing = Cell(-beside.0, -beside.1);
                sim.game.interact(&world);
                if sim.game.pending_script.as_ref().map(|s| s.0.as_str()) != Some(script) {
                    failures.push(format!("{script}: A on it starts {:?}, not its script", sim.game.pending_script));
                    continue;
                }
            }
            let mut began = false;
            for n in 0..6000 {
                // "Want to use the POKe FLUTE?" is answered YES.
                if app.world().resource::<Field>().wants_choice() {
                    app.world_mut().resource_mut::<Field>().answer_choice(1, true);
                }
                frame(&mut app, n % 4 == 0);
                if app.world().resource::<super::super::battle_screen::Screen>().active {
                    began = true;
                    break;
                }
            }
            if !began {
                let sim = app.world().resource::<Simulation>();
                failures.push(format!("{script}: no battle began; the script waits on {} ({:?}), dialogue {:?}, pending {:?}, active {}", app.world().resource::<Field>().waiting_on(), app.world().resource::<Session>().error, sim.game.dialogue, sim.game.pending_script, app.world().resource::<Field>().active()));
                continue;
            }
            let screen = app.world().resource::<super::super::battle_screen::Screen>();
            let foe = &screen.battle.mons[1];
            let same = |a: &str, b: &str| a.chars().filter(|c| c.is_alphanumeric()).collect::<String>().eq_ignore_ascii_case(&b.chars().filter(|c| c.is_alphanumeric()).collect::<String>());
            if !same(&foe.species, kind) || foe.level != level {
                failures.push(format!("{script}: the foe is {} level {}, FireRed's is {kind} level {level}", foe.species, foe.level));
            }
            if screen.battle.legendary != legendary {
                failures.push(format!("{script}: legendary battle is {}, FireRed's is {legendary}", screen.battle.legendary));
            }
            // StartLegendaryBattle (battle_setup.c 360 and 363): MEWTWO has MUS_VS_MEWTWO (340), DEOXYS MUS_VS_DEOXYS (339), the rest MUS_VS_LEGEND (0 here).
            // The test knew only MEWTWO's: the Deoxys song landed on the stack after it was written.
            let song = match kind { "MEWTWO" => 340, "DEOXYS" => 339, _ => 0 };
            if legendary && screen.battle.legendary_song != song {
                failures.push(format!("{script}: the song is {}, FireRed's is {}", screen.battle.legendary_song, match song { 340 => "MUS_VS_MEWTWO", 339 => "MUS_VS_DEOXYS", _ => "MUS_VS_LEGEND" }));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }
}

#[cfg(test)]
mod escalator_tests {
    use super::*;

    /// BUG-11adf03a: cracking and breaking ice each have their sound.
    #[test]
    fn the_ice_cracks_and_breaks_aloud() {
        use firered_native_prototype::{specials_rest::IceStep, Cell};
        assert_eq!([ice_hook(IceStep::Cracks(Cell(1, 1))), ice_hook(IceStep::Breaks(Cell(1, 1))), ice_hook(IceStep::Nothing)], [Some("ice.crack"), Some("ice.break"), None]);
    }

    /// BUG-11adf03a: the ride's mark is played as SE_ESCALATOR once.
    #[test]
    fn the_escalator_plays_its_sound_once() {
        use firered_native_prototype::sound::{song_number, Request, Sounds};
        let (mut s, mut asked) = (Sounds::new(None), true);
        escalator_sound(&mut asked, &mut s);
        escalator_sound(&mut asked, &mut s);
        assert_eq!(s.take_requests(), [Request::Effect(song_number("SE_ESCALATOR").expect("FireRed has it"))]);
    }
}
