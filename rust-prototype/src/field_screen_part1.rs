//! A part of `field_screen.rs` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.
use super::*;


/// heal_location.c:sWhiteoutRespawnHealCenterMapIdxs and
/// SetWhiteoutRespawnWarpAndHealerNpc. Unsupported locations stay explicit until
/// their source maps are imported.
/// The one whiteout (BL-2926), for a lost wild battle, a lost trainer battle and poison alike:
/// money by FireRed's rule, the team healed, the player moved to the last place they healed (or
/// home, if that place is not in the game yet) through Simulation::place, and FireRed's two lines.
/// It never fails: a healing problem is returned for the text box, and the player is still moved.
pub(crate) fn white_out(
    simulation: &mut Simulation,
    state: &mut firered_native_prototype::core::State,
    data: &firered_native_prototype::core::Data,
    field: &mut Field,
) -> (Vec<String>, Option<String>) {
    let (loss, problem) = match state.whiteout(data) {
        Ok(loss) => (loss, None),
        Err(e) => (0, Some(format!("Healing after the whiteout failed: {e}"))),
    };
    let (map, cell) = simulation.world.respawn(state.respawn);
    let home = map == "home";
    // Face the nurse behind the counter (at home, Mom is not straight ahead: keep the facing).
    simulation.place(&map, cell, (!home).then_some(firered_native_prototype::Cell(0, -1)));
    field.last_step_cell = Some((map, cell));
    // BL-2959: after the two lines, the nurse (or Mom at home) plays FireRed's own scene
    // (white_out.inc), run by the same script engine as talking to her.
    field.after_whiteout = Some(if home { "EventScript_AfterWhiteOutMomHeal" } else { "EventScript_AfterWhiteOutHeal" }.into());
    // The player's own name, as every line says it (#114): the save's, RED only by default.
    let player = state.player_name().to_string();
    let pages = vec![
        format!("{player} paid {} as prize money… {player} whited out!", firered_native_prototype::money(loss)),
        if home {
            format!("{player} scurried back home, protecting the exhausted and fainted Pokémon from further harm…")
        } else {
            format!("{player} scurried to a Pokémon Center, protecting the exhausted and fainted Pokémon from further harm…")
        },
    ];
    (pages, problem)
}


/// What a line the field shows waits for (Field::text_wait).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextWait {
    Button,
    Nothing,
}

/// Whether a script stopped at `waiting` is waiting for the player's button.
pub(crate) fn button_wait(waiting: Option<&Host>) -> bool {
    matches!(waiting, None | Some(Host::WaitMessage | Host::WaitButton | Host::Choice(_)))
}

/// A scene that starts by itself (a trainer's sighting, a story tile, an entry script) has no one to name when it starts: its speaker is the
/// person the script itself deals with (`person_name`), said at its first command that names one; until then, and if none does, the line
/// carries no tag. Never a label of the game's own.
pub(crate) const SPEAKER_FROM_SCRIPT: &str = "\u{1}";

impl Field {
    /// A trade's chooser took the boxed Pokemon at (box, place).
    pub(crate) fn set_trade_from(&mut self, b: usize, i: usize) {
        self.trade_from = Some((b, i));
    }
}

/// The Pokemon a trade sends (D-566): the party's in `slot`, or the boxed one (box, place) the chooser took from the boxes, read where it sits.
pub(crate) fn trade_sent_in(from: Option<(usize, usize)>, data: &firered_native_prototype::core::Data, state: &firered_native_prototype::core::State, slot: usize) -> Option<firered_native_prototype::core::Pokemon> {
    match from {
        Some((b, i)) => state.storage.boxes.get(b)?.get(i)?.clone()?.into_pokemon(data).ok(),
        None => state.party.get(slot).cloned(),
    }
}
pub(crate) fn trade_sent(field: &Field, session: &Session, slot: usize) -> Option<firered_native_prototype::core::Pokemon> {
    trade_sent_in(field.trade_from, &session.data, &session.state, slot)
}

/// Whom a script names by its command (D-569): the person an `applymovement` moves or a `turnobject` turns; nothing else names anyone.
pub(crate) fn host_speaker(map: &firered_native_prototype::Map, host: &Host) -> Option<String> {
    match host {
        Host::ApplyMovement { id, .. } => person_name(map, *id),
        Host::Object { command, id, .. } if command == "turnobject" => person_name(map, *id),
        _ => None,
    }
}

/// The name of the person with this local id on the map (None for the player, the camera, no one, or a person with no name).
pub(crate) fn person_name(map: &firered_native_prototype::Map, id: u16) -> Option<String> {
    (id != 0).then(|| map.npcs.iter().find(|n| n.local_id == id).map(|n| n.name.clone()).filter(|n| !n.is_empty())).flatten()
}

#[derive(Resource)]
pub(crate) struct Field {
    pub(crate) data: Data,
    pub(crate) vm: Option<Vm>,
    pub(crate) before: Option<State>,
    pub(crate) name: String,
    /// The speaker follows the script (`SPEAKER_FROM_SCRIPT`): each person it moves or turns becomes the one named.
    pub(crate) name_auto: bool,
    pub(crate) waiting: Option<Host>,
    /// D-570(2): the closing card (closing_card.rs) is shown after the credits' last page when armed; `card` is the seconds it has been on screen.
    pub(crate) card_armed: bool,
    pub(crate) card: Option<f32>,
    /// The scripted battle `special StartOldManTutorialBattle` plays (the old man's lesson unless a test names another row).
    pub(crate) lesson_row: Option<&'static super::super::scripted_battle::Row>,
    /// The list a script asked for (choice_list.rs, LP-12), open or suspended; drawn by choice_screen.rs.
    pub(crate) choice: Option<ChoiceList>,
    /// The answer the player gave it this frame (choice_screen::controls): the value and whether the list closes.
    pub(crate) choice_answer: Option<(u16, bool)>,
    /// The real buttons of the device in use, by the Game Boy name a table line's {BUTTON:X} mark uses (own_words.rs, OW-3).
    pub(crate) buttons: std::collections::HashMap<String, String>,
    pub(crate) remaining: f64,
    pub(crate) message_ack: bool,
    /// The name tag of the line in the box: the person whose script it is, none for a system text (`field::SYSTEM_TEXTS`).
    pub(crate) speaker: String,
    /// What the line in the box waits for: a button (the default: the wait mark and the Continue prompt show, #255) or
    /// nothing (fishing's dots: neither shows).
    pub(crate) text_wait: TextWait,
    /// The wild battle about to start is a fished one: on water, for the conditions that ask (the DIVE BALL under MODERN).
    pub(crate) wild_on_water: bool,
    /// gBattleOutcome (include/constants/battle.h 76-85) of the last battle a script waited for: what `GetBattleOutcome` answers.
    pub(crate) battle_outcome: u16,
    /// The last page a script's message left on screen: FireRed keeps it in the box under a yes / no or a
    /// multiple choice that follows (cleared by closemessage).
    pub(crate) last_page: String,
    pub(crate) comparison: u8,
    pub actors: Actors,
    pub(crate) actor_data: ActorData,
    pub(crate) fixture: Option<firered_native_prototype::World>,
    pub(crate) entry: std::collections::VecDeque<u8>,
    /// The map's OnTransition script is running: FireRed makes the map's people after it (Actors::make_from_templates).
    pub(crate) transition: bool,
    /// A map was just entered: the player is held, as FireRed holds him, until the map's entry scripts and its OnFrame
    /// table have been looked at; a scene they start then starts where the player came in.
    pub(crate) entering: bool,
    /// The game's count of warps taken when the field last loaded a map: a warp since is a map load, whatever map it
    /// lands on (BL-3205).
    pub(crate) warps_seen: u32,
    /// Where the player stood (the map and his cell) when the running script took him, and whether that script has
    /// moved him since (a movement of his own on the grid). In free movement he stands between cells: a script that
    /// does not move him leaves him exactly where he stood (BL-3200).
    pub(crate) stood: Option<(String, firered_native_prototype::Cell)>,
    pub(crate) player_walked: bool,
    /// The gap between where he stood and the cell a script's walk starts him from, walked off at a walk's pace as
    /// that walk begins (never jumped).
    pub(crate) slide: [f32; 2],
    /// FireRed's after-whiteout script, started once the whiteout's lines are read (BL-2959).
    pub after_whiteout: Option<String>,
    pub(crate) blocked: std::collections::HashSet<String>,
    pub(crate) coord_cell: Option<(String, firered_native_prototype::Cell)>,
    pub(crate) selected: u16,
    /// A field move chosen in the party card (the object it works on, the party slot of its Pokemon), until the script it starts
    /// has begun.
    pub(crate) field_move: Option<(u16, usize)>,
    /// The kind of the lent default Pokemon a field move chosen on a card runs with (field_move.rs FH-18; its slot is LENT_SLOT).
    pub(crate) field_lent: Option<u16>,
    /// The field move's scene while it plays.
    pub(crate) fx: Option<FieldMoveFx>,
    /// D-585: a technique's use whose line is up or whose scene plays (field_move_use.rs).
    pub(crate) hm_use: Option<super::super::field_move_use::HmUse>,
    /// The screen shake of the field move's scene this frame, in tiles (field_fx.rs).
    pub(crate) fx_shake: f32,
    /// The scenes of Navel Rock and Birth Island under way (legend.rs): the screen's shaking, the wing beats, the rock's bursting and the
    /// triangle's journey.
    pub(crate) legend: firered_native_prototype::legend::Stage,
    /// DIG chosen in the party card: where it takes the player. The escape effect (escape_scene.rs) starts from it once the
    /// Pokemon's scene is released.
    pub(crate) dig: Option<firered_native_prototype::escape::Destination>,
    /// The town map screen (town_map_screen.rs): 1 asked for (a script's `ShowTownMap`, or FLY chosen in the party card), 2 open, 0
    /// none; a script's `waitstate` waits while it is not 0. `town_map_fly` is the party slot of a FLY.
    pub(crate) town_map: u8,
    pub(crate) town_map_fly: Option<usize>,
    /// The HALL OF FAME's record screen (hall_of_fame_screen.rs): 1 asked for (`EnterHallOfFame`, or the PC's row), 2 open, 0 none; a script's
    /// `waitstate` waits while it is not 0. `hof_pc` is set when it was asked for by the PC (the other teams can be turned to).
    pub(crate) hall_of_fame: u8,
    pub(crate) hof_pc: bool,
    /// FLASH chosen in the party card (fldeff_flash.c FieldCallback_Flash): the Pokemon's scene is playing; once it is released
    /// FldEff_UseFlash lights the cave (the flag) and runs EventScript_FldEffFlash.
    pub(crate) flash_use: bool,
    /// SURF began (A at the water, or the party card's SURF): the Pokemon's scene is playing; once it is released he jumps onto the
    /// water on it (surf_field.rs).
    pub(crate) surf_use: Option<firered_native_prototype::surf::Surfer>,
    /// WATERFALL began (A at the waterfall, or the party card's WATERFALL): the Pokemon's scene is playing; once it is released he
    /// climbs (waterfall.rs, surf_field.rs).
    pub(crate) waterfall_use: bool,
    /// AnimateFlash's circle growing (flash.rs), while the script waits for it. darkness.rs draws it.
    pub(crate) flash_open: Option<firered_native_prototype::flash::Opening>,
    /// What the running script's lock / lockall / release did to the people (actors::Hold).
    pub(crate) hold: firered_native_prototype::actors::Hold,
    pub(crate) before_game: Option<firered_native_prototype::Game>,
    pub(crate) before_actors: Option<Actors>,
    pub(crate) actor_time: f64,
    pub(crate) script_label: String,
    /// Why the last script ended early (end_early), for the tests that ask.
    pub(crate) ended_because: String,
    /// The song a shown text ends with ({PLAY_BGM}{MUS_x}): played when its last page is on the screen (`note_text_song`).
    pub(crate) text_song: Option<u16>,
    /// The money box is up (showmoneybox until hidemoneybox); S-6's shop draws it.
    pub(crate) money_box: bool,
    /// The frames the lift's ride has left (special AnimateElevator, then waitstate): the script goes on when they are over.
    pub(crate) elevator_frames: u32,
    /// The Seagallop's crossing (special DoSeagallopFerryScene, then waitstate): the frames it has left and the place it sails to
    /// (VAR_0x8006); when they are over the script goes on at the place's arrival (seagallop.rs).
    pub(crate) ferry_frames: u32,
    pub(crate) ferry_to: u16,
    /// The boat sails east (seagallop::eastbound), for the picture of the crossing (ferry_screen.rs).
    pub(crate) ferry_east: bool,
    /// The frames of the ride that have gone (the shake's count), and the floor the current-floor window names while it is up.
    pub(crate) elevator_elapsed: u32,
    pub(crate) lift_floor: Option<&'static str>,
    /// The Pokemon League room's lighting (DoPokemonLeagueLightingEffect, league.rs): the palette it shows, ticked a game frame at a time.
    /// None outside the League rooms. The renderer reads `step` for the room's tint.
    pub(crate) league_light: Option<firered_native_prototype::league::Lighting>,
    /// The coins box is up (showcoinsbox until hidecoinsbox): field_hud.rs draws it with the money box.
    pub(crate) coins_box: bool,
    /// The berry powder vendor's POWDER window is up (field_hud.rs draws it with what the player holds).
    pub(crate) powder_box: bool,
    /// The slot machine being played (slot_screen.rs), while a `playslotmachine` waits.
    pub(crate) slots: Option<firered_native_prototype::slots::Game>,
    /// A close look at a thing is shown (the model key of the exhibit row the script's special named, until it closes it): exhibit.rs
    /// draws it. A script's own state: `stop` clears it, however the script ends.
    pub(crate) exhibit: Option<String>,
    /// A trainer that has seen the player, its scene under way (S-5): the "!", then its walk up, then its script.
    pub(crate) sighting: Option<Sighting>,
    /// The song a trainer plays now that he has spotted the player or been talked to (battle_setup.c PlayTrainerEncounterMusic,
    /// by FireRed's number): from his "!" (or his first line) until the battle starts its own. music.rs plays it.
    pub(crate) encounter: Option<u16>,
    /// The Pokémon a script shows (FireRed's showmonpic, S-4's choosing scene, mon_pic.rs), until hidemonpic or the
    /// script's end.
    pub(crate) mon_pic: Option<u16>,
    pub encounter_data: firered_native_prototype::encounter::Data,
    pub last_step_cell: Option<(String, firered_native_prototype::Cell)>,
    /// FldEffPoison_Start was called this frame: the mosaic pulse begins (mosaic.rs takes it).
    pub(crate) poison_fx: bool,
    /// Who was waving for a rematch when an offer of the VS SEEKER ended on a step: EventScript_VsSeekerChargingDone turns each to a
    /// random facing (VsSeekerResetObjectMovementAfterChargeComplete).
    pub(crate) seeker_waved: Vec<u16>,
    pub(crate) encounters: firered_native_prototype::encounter::EncounterState,
    pub(crate) wild_mon: Option<firered_native_prototype::core::Pokemon>,
    pub(crate) wild_party_slot: usize,
    /// Team slots that fought the current wild foe, as a bit set (D-42 shared experience).
    pub(crate) participants: u8,
    /// The benched participants' experience for the foe has been credited.
    pub(crate) exp_credited: bool,
    /// The battle's end has been said (say_battle_end): once per battle.
    pub(crate) end_said: bool,
    /// The save's player and rival names ({PLAYER}, {RIVAL}) for the scripts' texts (Y-6), kept from the session.
    pub names: [String; 2],
    /// The one in battle has been offered its level-up moves at the battle's end (BL-2967).
    pub(crate) learned: bool,
    /// An in-game trade's Pokemon, made by `special CreateInGameTradePokemon` (gEnemyParty[0]) and taken by `special DoInGameTradeScene`.
    pub(crate) trade_mon: Option<firered_native_prototype::core::Pokemon>,
    /// A trade's conversation is on (`GetInGameTradeSpeciesInfo` ran): the next `ChoosePartyMon` is the trade's chooser (D-566).
    pub(crate) trade_pending: bool,
    /// The sent Pokemon is a boxed one (box, place), chosen from the boxes under Modern (D-566): read and written in the box, never in the party.
    pub(crate) trade_from: Option<(usize, usize)>,
    pub(crate) trainer_party_slot: usize,
    /// A trainer battle (BL-2951): the trainer's Pokémon still to come, in party order, and the trainer's
    /// name as the battle text shows it.
    pub(crate) trainer_bench: std::collections::VecDeque<firered_native_prototype::battle::Mon>,
    /// The trainer's party order (ROAR and WHIRLWIND draw over it): each benched Pokemon's party index, in step with
    /// trainer_bench; the party index of the one in battle; the party's size (the fainted ones keep their places).
    pub(crate) trainer_bench_index: std::collections::VecDeque<usize>,
    /// BL-3150: the one of trainer_bench the trainer chose to send next, chosen before BATTLE STYLE SHIFT's question
    /// names it (FireRed chooses first, then asks).
    pub(crate) next_foe_pick: Option<usize>,
    pub(crate) trainer_active_index: usize,
    pub(crate) trainer_party_len: usize,
    /// The trainer's fainted Pokemon with their party indexes (ASSIST draws from their moves too).
    pub(crate) trainer_fainted: Vec<(usize, firered_native_prototype::battle::Mon)>,
    pub(crate) trainer_label: String,
    /// BATTLE STYLE SHIFT (N-7): the question is up after a trainer's Pokémon fainted; its next one waits
    /// until the player has switched or kept theirs.
    pub(crate) shift_pending: bool,
    /// A double battle (R-2 D-7): the battler whose empty place the team chooser is open for (B-8), None when it is not open.
    pub(crate) double_fill: Option<usize>,
    /// The PC's screen coming on and going off (FireRed's AnimatePcTurnOn / AnimatePcTurnOff), drawn by pc_screen.rs.
    pub(crate) pc: firered_native_prototype::pc_menu::Screen,
    /// The player's PC's item storage while its script waits for it (item_pc.rs): the lists it asks are the field's own.
    pub(crate) item_pc: Option<firered_native_prototype::item_pc::Flow>,
    /// The screen's fade a script asked for (script_music.rs); it ends with the script, in `stop`, as everything a script lit.
    pub(crate) fade: super::super::script_music::ScriptFade,
    /// Bill's teleporter scene (Route 25's Sea Cottage): the machines' lamps, the cable's ball and the sliding doors, drawn
    /// by teleporter_screen.rs.
    pub(crate) teleporter: firered_native_prototype::teleporter_scene::Scene,
    /// The S.S. ANNE leaving (Vermilion's harbour): the ship, its wake and its smoke, drawn by ss_anne_screen.rs.
    pub(crate) departure: firered_native_prototype::ss_anne_scene::Departure,
}
impl Field {
    /// The present person nearest to this place (a map object's local id), for a run that starts a battle with them.
    pub(crate) fn person_nearest(&self, at: [f32; 2]) -> Option<u16> {
        self.actors.actors.iter().filter(|a| a.present && a.visible && a.object.local_id != 0)
            .filter_map(|a| self.actors.displayed(a.object.local_id).map(|(p, _)| (a.object.local_id, (p[0] - at[0]).hypot(p[1] - at[1]))))
            .min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
    }
    /// How far the lift's ride has moved the picture, in tiles (16 GBA pixels to a tile; lift::shake_pixels): 0 while it is not riding.
    pub(crate) fn lift_shake(&self) -> f32 {
        if self.elevator_frames == 0 {
            return self.fx_shake;
        }
        firered_native_prototype::lift::shake_pixels(self.elevator_elapsed) as f32 / 16. + self.fx_shake
    }

    /// How far the scenes of legend.rs pan the camera (ShakeScreen's, the rock burst's), in tiles: across to the camera's right and down.
    pub(crate) fn legend_pan(&self) -> (f32, f32) {
        let (x, y) = self.legend.pan();
        (x as f32 / 16., y as f32 / 16.)
    }

    /// A script applies the movement at `address` to the person `id`: the bows in it are counted for them (actors.rs).
    pub(crate) fn count_bows(&mut self, id: u16, address: u32) {
        self.actors.count_bows(&self.data, id, address);
    }
    /// Whether the line in the box waits for a button press: a script's own wait for one (waitmessage, waitbutton, a list)
    /// or no wait at all (a line of the game's own). A line held up by anything else a script waits for (an effect, a
    /// movement, a sound) waits for no button: the wait mark and the Continue prompt are not shown (FireRed's waitmessage
    /// is not a button wait).
    pub(crate) fn waits_for_button(&self) -> bool {
        self.text_wait == TextWait::Button && button_wait(self.waiting.as_ref())
    }
    /// PlayTrainerEncounterMusic, the one place that decides song or none for a trainer who spotted the player and one who was
    /// talked to alike: his song begins, unless the battle's mode (the one his own `trainerbattle` names) is one of FireRed's two that
    /// play none (TRAINER_BATTLE_CONTINUE_SCRIPT_NO_MUSIC and ..._DOUBLE_NO_MUSIC), or a song is already playing (a sighting began it).
    pub(crate) fn start_encounter_music(&mut self, data: &firered_native_prototype::core::Data, trainer: u16, mode: u8) {
        if matches!(mode, 1 | 8) || self.encounter.is_some() {
            return;
        }
        self.encounter = data.encounter_song(trainer);
    }
    /// The local id of the person talked to (the nurse, for the healing scene).
    pub(crate) fn selected_person(&self) -> u16 {
        self.selected
    }
    /// Every trainer a map's objects make that can see a player (its script starts with the trainer's battle, as
    /// `first_seeing` reads it), by the game's own data and not by who stands there now: its hide flag clear, where it
    /// stands, the lines it looks along (one for a trainer that faces one way, all four for one that turns or walks)
    /// and how far, and its trainer number. The story smoke's training rule reads it (0.12.0 G-2).
    pub(crate) fn stands_on(&self, map: &str, state: &State) -> Vec<Stand> {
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
    pub fn new(seed: u16) -> Self {
        Self {
            data: Data::source(),
            vm: None,
            before: None,
            name: String::new(),
            name_auto: false,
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
            warps_seen: 0,
            stood: None,
            player_walked: false,
            slide: [0.; 2],
            after_whiteout: None,
            blocked: Default::default(),
            coord_cell: None,
            selected: 0,
            hold: Default::default(),
            before_game: None,
            before_actors: None,
            actor_time: 0.,
            script_label: String::new(),
            ended_because: String::new(),
            text_song: None,
            money_box: false,
            elevator_frames: 0,
            ferry_frames: 0,
            ferry_to: 0,
            ferry_east: false,
            elevator_elapsed: 0,
            lift_floor: None,
            league_light: None,
            coins_box: false,
            powder_box: false,
            slots: None,
            exhibit: None,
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
            hall_of_fame: 0,
            hof_pc: false,
            flash_use: false,
            hm_use: None,
            fx_shake: 0.,
            surf_use: None,
            waterfall_use: false,
            flash_open: None,
            encounter_data: firered_native_prototype::encounter::Data::source(),
            last_step_cell: None,
            poison_fx: false,
            seeker_waved: Vec::new(),
            encounters: firered_native_prototype::encounter::EncounterState::seeded(seed),
            wild_mon: None,
            wild_party_slot: 0,
            participants: 0,
            exp_credited: false,
            end_said: false,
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
            fade: Default::default(),
            teleporter: Default::default(),
            departure: Default::default(),
        }
    }
    /// A host step (battle result, movement, ...) is still pending.
    pub(crate) fn waiting_on_host(&self) -> bool {
        self.waiting.is_some()
    }
    /// The size of the trainer's party in the battle that is on (0 before any trainer battle), for the party balls.
    pub(crate) fn foe_party_len(&self) -> usize {
        self.trainer_party_len
    }
    /// The trainer's party slot of the Pokemon in battle.
    pub(crate) fn foe_active_index(&self) -> usize {
        self.trainer_active_index
    }
    /// The trainer's party balls (party_balls.rs): the one in battle (its live HP and status), the ones still to come and the fainted ones,
    /// each in its own place of the trainer's party order.
    pub(crate) fn foe_balls(&self, hp: u16, status: u32) -> [super::super::party_balls::Ball; super::super::party_balls::SLOTS] {
        let bench: Vec<(usize, u16, u32)> = self.trainer_bench_index.iter().zip(self.trainer_bench.iter()).map(|(i, m)| (*i, m.hp, m.status)).collect();
        let fainted: Vec<usize> = self.trainer_fainted.iter().map(|(i, _)| *i).collect();
        super::super::party_balls::foe_balls(self.trainer_party_len, (self.trainer_active_index, hp, status), &bench, &fainted)
    }
    /// D-570(2): seconds the credits' closing card has been on screen, None when it is not.
    pub(crate) fn card(&self) -> Option<f32> {
        self.card
    }
    pub fn active(&self) -> bool {
        self.vm.is_some()
    }
    /// The model key of the thing shown in a close look (exhibit.rs), while the script that opened it is still running.
    pub(crate) fn exhibit(&self) -> Option<&str> {
        self.exhibit.as_deref().filter(|_| self.vm.is_some())
    }
    /// The script that took the player has not moved him: he is on the map and the cell it found him on, and it has
    /// given him no movement of his own.
    pub(crate) fn stands_where_he_stood(&self, game: &firered_native_prototype::Game) -> bool {
        !self.player_walked && self.stood.as_ref().is_some_and(|(map, cell)| *map == game.map && *cell == game.position)
    }
    /// The person the running script speaks for (the one talked to), 0 when none.
    pub(crate) fn spoken_to(&self) -> u16 {
        self.selected
    }
    /// A map is being entered: its entry scripts and its ON_FRAME table have not all been looked at yet (the player is held).
    pub fn entering(&self) -> bool {
        self.entering
    }
    /// The number of the trainer a person's script battles (None where it battles nobody): what a high flyer's landing question reads
    /// to know who has not yet been fought and watches the way (flight_field.rs, FL-10).
    pub(crate) fn trainer_of(&self, script: &str) -> Option<u16> {
        Vm::start(&self.data, script).ok().and_then(|vm| vm.peek_trainer(&self.data))
    }
    /// A trainer's sighting scene is under way (the player has no control; no other scene starts).
    pub fn sighting(&self) -> bool {
        self.sighting.is_some()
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
        (matches!(self.waiting, Some(Host::Choice(_))) || self.item_pc.is_some()) && self.choice.as_ref().is_some_and(ChoiceList::is_open)
    }
    /// The script's list, open or suspended, for the part that draws it and the prompt bar.
    pub fn choice(&self) -> Option<&ChoiceList> {
        self.choice.as_ref()
    }
    pub(crate) fn choice_mut(&mut self) -> Option<&mut ChoiceList> {
        self.choice.as_mut()
    }
    /// The player answered the open list: the value to write into VAR_RESULT and whether the list closes.
    pub(crate) fn answer_choice(&mut self, value: u16, closes: bool) {
        self.choice_answer = Some((value, closes));
    }
    pub fn reset_world(&mut self, simulation: &mut Simulation) {
        if let Some(world) = self.fixture.take() {
            simulation.world = world;
            simulation.dirty = true;
        }
    }
    pub(crate) fn stop(&mut self) {
        // The object a script belongs to is the script's own: no script, no one selected.
        self.selected = 0;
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
        // A fade that was still going stops at once, and a colour it held is gone.
        self.fade.abandon();
    }
    /// The player's PC's item storage is up (its script waits for it).
    pub(crate) fn item_pc_active(&self) -> bool {
        self.item_pc.is_some()
    }
    /// The item storage asks a quantity: the arrows' repeat is the game's list repeat (menu_repeat.rs), as FireRed's JOY_REPT.
    pub(crate) fn item_pc_asking(&self) -> bool {
        self.item_pc.as_ref().is_some_and(|f| matches!(f.phase, firered_native_prototype::item_pc::Phase::Ask { .. }))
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
    pub(crate) fn scene(
        &mut self,
        simulation: &mut Simulation,
        session: &mut Session,
        enabled: bool,
    ) -> Result<(), String> {
        if self.active() {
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
            if self.actors.map != map || !self.actors.fixture {
                self.actors.send_home(&mut simulation.world);
                self.actors.load_fixture(&self.actor_data, &map, &mut simulation.world);
                simulation.dirty = true;
            }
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
                    if m.cells != pristine.cells || m.tiles != pristine.tiles || m.behaviors != pristine.behaviors || m.terrains != pristine.terrains {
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
            // FieldCB_FallWarpExit (field_effect.c 1283): a player who fell through a hole onto water in the Seafoam Islands' B3F or B4F is on
            // the current: VAR_TEMP_1 is 1, which the two maps' OnFrame tables answer (the current carries him on unless both of its boulders
            // are in place). The map load above cleared the temporary variables, so it is set after it.
            if std::mem::take(&mut simulation.game.fell)
                && matches!(map.as_str(), "seafoam_islands_b3f" | "seafoam_islands_b4f")
                && firered_native_prototype::surfable_behavior(simulation.world.map(&map).behavior(simulation.game.position))
            {
                session.state.events.var_set(0x4001, 1)?;
            }
            // FireRed gives the player no step before the map's entry scripts and its OnFrame scenes have run: a way
            // through ends with the player held (not a step while the screen is dark), so a scripted walk starts
            // where the player came in and ends on FireRed's cell.
            self.entering = true;
        }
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
        let cell = (map.clone(), simulation.game.position);
        // FireRed's order (field_control_avatar.c ProcessPlayerFieldInput 209-227): CheckForTrainersWantingBattle first, then the OnFrame
        // table (TryRunOnFrameMapScript), then the step's coord events (TryStartStepBasedScript): a trainer who sees the player on a
        // trigger's cell has him before the trigger's scene does (FL-11: nothing on the ground happens to a high flyer).
        let fresh = address.is_none() && self.coord_cell.as_ref() != Some(&cell) && simulation.game.sky.is_none();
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
        if fresh && address.is_none() {
            self.coord_cell = Some(cell);
            if let Some(coord) = self.actor_data.maps[&map].coord_at(simulation.game.position, simulation.game.elevation, &session.state)? {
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
    pub(crate) fn target(&self, map: Option<[u8; 2]>) -> Result<(), String> {
        if let Some(number) = map {
            if self.actor_data.map_id(number)? != self.actors.map {
                return Err("Off-map object operation not ported".into());
            }
        }
        Ok(())
    }
    pub(crate) fn text(&self, address: u32) -> Result<Vec<String>, String> {
        let vm = self.vm.as_ref().ok_or("No current script")?;
        // A text the script shows in place of the original (the aide's last line under EXP. SHARE ON, A-149).
        if let Some((at, raw)) = vm.text_override.as_ref().filter(|(at, _)| *at == address) {
            let _ = at;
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
    pub(crate) fn song_of_text(&self, address: u32) -> Option<u16> {
        self.data.text(address).ok().and_then(|t| split_text_song(t).1)
    }
}

/// FireRed's text control {PLAY_BGM}{MUS_x} (the text printer's EXT_CTRL_CODE_PLAY_BGM: PlayBGM of the song, with nothing saved; one
/// text spells it {PLAY_BGM MUS_x}): the words without it, and the song's number. A gym leader's intro ends with it
/// (`MUS_ENCOUNTER_GYM_LEADER`), which is why his script says NO_MUSIC: the song is the text's. A name the song table does not know
/// is left in the text (not ported, an error as every control not ported is).
pub(crate) fn split_text_song(raw: &str) -> (String, Option<u16>) {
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
pub(crate) fn note_text_song(field: &mut Field, simulation: &Simulation, script_music: &mut super::super::script_music::ScriptMusic) {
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
pub(crate) fn note_device(mut field: ResMut<Field>, pad: Res<super::super::gamepad::Pad>) {
    let named: std::collections::HashMap<String, String> =
        super::super::field_hud::prompts(pad.shows_pad(), &pad, false, None, true).into_iter().map(|(glyph, action)| (action, glyph)).collect();
    if field.buttons != named {
        field.buttons = named;
    }
}

/// The controls of an original text that only choose how the letters look: {FONT_NORMAL}, {FONT_MALE}, {FONT_FEMALE}, {FONT_SMALL}
/// (the JP games' way of marking who speaks), {COLOR x} and {SHADOW x} (the speaker's colours). The words are the same
/// whichever they are, and the game shows its one font, so they are dropped (Daisy's "There you go! All done." says
/// {FONT_NORMAL} and {FONT_FEMALE}); every other control stays "not ported".
pub(crate) fn strip_look_controls(text: &str) -> String {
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

pub(crate) fn is_look_control(inner: &str) -> bool {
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
pub(crate) fn decode_pages(raw: &str, strings: &[String], names: &[String; 2]) -> Result<Vec<String>, String> {
    let mut text = raw.trim_end_matches('$').replace("{PLAYER}", &names[0]).replace("{RIVAL}", &names[1]);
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
pub(crate) fn trainer_foes(
    battle_data: &firered_native_prototype::battle::Data,
    data: &firered_native_prototype::core::Data,
    trainer: u16,
) -> Result<(firered_native_prototype::core::Trainer, std::collections::VecDeque<firered_native_prototype::battle::Mon>), String> {
    trainer_foes_with(battle_data, data, trainer, None)
}
/// `trainer_foes` with the trainer's Mega Evolution (0.17.0, mega_teams): the team holds its stone, a Pokemon of the kind put in
/// the place of the closest one where the team has none (D-521, D-533), the team no larger.
pub(crate) fn trainer_foes_with(
    battle_data: &firered_native_prototype::battle::Data,
    data: &firered_native_prototype::core::Data,
    trainer: u16,
    mega: Option<&firered_native_prototype::mega_teams::Row>,
) -> Result<(firered_native_prototype::core::Trainer, std::collections::VecDeque<firered_native_prototype::battle::Mon>), String> {
    let mut t = data.trainer(trainer).cloned().ok_or_else(|| format!("Trainer {trainer} is not in the game data"))?;
    if let Some(row) = mega {
        firered_native_prototype::mega_teams::apply(data, &mut t, row)?;
    }
    let kind_key = |id: u16| super::super::models::species_key(data, id);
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
pub(crate) fn first_usable(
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
pub(crate) fn practice_rival(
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
    let mut battle = firered_native_prototype::battle::Battle::from_matchup(battle_data, player_mon, first, state.rng.state);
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
pub(crate) const PRACTICE_NO_TEAM: &str = "There is no POKéMON on your team that can battle.";

/// The battle's rule ground for a battle starting where the player stands (BattleSetup_GetTerrainId; design
/// BATTLE-B0 section 1): CAMOUFLAGE, NATURE POWER and SECRET POWER read it.
pub(crate) fn rule_ground(simulation: &Simulation) -> u8 {
    simulation.world.map(&simulation.game.map).battle_ground(simulation.game.position)
}
/// The Trainer Tower's battle waits as a trainer battle of this mode and this row of the trainers' table (made for each battle by
/// `start_tower_battle`; no real trainer has either number). Its end is the trainer battle's, with no money, no pickup, no flag and no
/// whiteout (a loss goes on to the script's WarpToLobbyLost).
pub(crate) const TOWER_MODE: u8 = 200;
pub(crate) const TOWER_TRAINER: u16 = 1000;
/// DoTrainerTowerBattle (trainer_tower.c): the Tower's foes (`trainer_tower::Encounter`) fight as a trainer's party: a row of the table
/// for the opponent's name, class and picture, the foes' kinds, levels, held items and moves (their IVs as one number, their EVs and
/// personalities as a trainer's are made), a double battle when the floor is one. BATTLE_TYPE_TRAINER_TOWER: no experience, and the row pays
/// no money (class money 0).
pub(crate) fn start_tower_battle(
    field: &mut Field,
    battle: &mut super::super::battle_screen::Screen,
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
