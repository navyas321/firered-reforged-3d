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
}

/// The open team chooser.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TeamPick {
    /// A faint: no way back, and no trap check.
    pub forced: bool,
    pub cursor: usize,
    /// FireRed's answer to the last refused pick ("X has no energy left to battle!").
    pub note: Option<String>,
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
    pub fn new(active: bool) -> Self {
        let data = Data::source();
        let battle = Battle::new(&data, 0x1234);
        Self {
            active,
            integrated: false,
            battle,
            data,
            error: String::new(),
            team: None,
            switch_to: None,
            party_slot: 0,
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
        } else if !team.forced {
            self.battle.switch_blocked()
        } else {
            None
        };
        if team.note.is_none() {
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
                        self.team = Some(TeamPick { forced: false, cursor: first, note: None });
                    }
                }
            }
            Action::Slot(slot) => self.pick(slot, session),
            Action::Move(slot) => {
                if let Err(e) = self.battle.play(&self.data, slot) {
                    self.error = e;
                }
            }
            Action::Reset => {
                if self.integrated {
                    self.error = "A world battle cannot be restarted.".into();
                } else {
                    self.battle = Battle::new(&self.data, 0x1234);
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
                    self.error = "OAK: You cannot run from a TRAINER battle!".into();
                } else if self.battle.winner.is_some() {
                    self.active = false;
                } else {
                    let escaped = self.battle.flee();
                    if !escaped {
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

fn sprite_path(name: &str, is_foe: bool) -> String {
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
#[derive(Component)]
pub(super) struct MonLabel(usize);
#[derive(Component)]
pub(super) struct HpBar(usize);
#[derive(Component)]
pub(super) struct MonImage(usize);
#[derive(Component)]
pub(super) struct ButtonLabel(Action);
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
}
/// The row of team slots shown instead of the actions while the chooser is open.
#[derive(Component)]
pub(super) struct SlotRow;
/// The row of battle actions.
#[derive(Component)]
pub(super) struct ActionRow;

pub(super) fn setup(mut c: Commands, server: Res<AssetServer>) {
    c.spawn((Panel,GlobalZIndex(200),Node {
        position_type:PositionType::Absolute,width:percent(100),height:percent(100),
        flex_direction:FlexDirection::Column,padding:UiRect::all(px(28)),row_gap:px(12),
        display:Display::None,..default()
    },BackgroundColor(Color::srgb_u8(19,31,44))))
    .with_children(|panel| {
        panel.spawn((Header,Text::new("FIRST RIVAL BATTLE"),TextFont{font_size:28.,..default()},TextColor(Color::WHITE)));
        panel.spawn((Subtitle,Text::new("Original FireRed trainer AI and four opening moves. Fixed test starter and random seed."),TextFont{font_size:17.,..default()},TextColor(Color::srgb_u8(168,191,209))));
        panel.spawn(Node{width:percent(100),height:px(255),column_gap:px(24),..default()}).with_children(|row| {
            for (index,name) in [(0,"charmander"),(1,"squirtle")] {
                row.spawn((Node{width:percent(50),padding:UiRect::all(px(16)),column_gap:px(16),align_items:AlignItems::Center,..default()},BackgroundColor(Color::srgb_u8(31,48,61)))).with_children(|card| {
                    card.spawn((MonImage(index),ImageNode::new(server.load(format!("battle/{name}.png"))),Node{width:px(192),height:px(192),..default()}));
                    card.spawn(Node{flex_direction:FlexDirection::Column,flex_grow:1.,row_gap:px(12),..default()}).with_children(|info| {
                        info.spawn((MonLabel(index),Text::new(""),TextFont{font_size:22.,..default()},TextColor(Color::WHITE)));
                        info.spawn((Node{width:percent(100),height:px(12),..default()},BackgroundColor(Color::srgb_u8(10,20,25)))).with_children(|track| {
                            track.spawn((HpBar(index),Node{width:percent(100),height:percent(100),..default()},BackgroundColor(Color::srgb_u8(101,205,131))));
                        });
                    });
                });
            }
        });
        panel.spawn((Status,Text::new(""),TextFont{font_size:17.,..default()},TextColor(Color::srgb_u8(168,191,209))));
        panel.spawn((Log,Text::new(""),Node{flex_grow:1.,..default()},BackgroundColor(Color::NONE),TextFont{font_size:21.,..default()},TextColor(Color::srgb_u8(255,244,211))));
        panel.spawn((ActionRow,Node{column_gap:px(10),height:px(54),flex_wrap:FlexWrap::Wrap,row_gap:px(8),..default()})).with_children(|row| {
            for (action,label) in [
                (Action::Move(0),"1 Move 1"),
                (Action::Move(1),"2 Move 2"),
                (Action::Move(2),"3 Move 3"),
                (Action::Move(3),"4 Move 4"),
                (Action::Catch,"C Poké Ball"),
                (Action::Run,"5 Run"),
                (Action::Team,"6 Pokémon"),
                (Action::Reset,"R Restart"),
                (Action::Close,"Esc Return"),
            ] {
                row.spawn((Button,action,Node{padding:UiRect::all(px(12)),align_items:AlignItems::Center,justify_content:JustifyContent::Center,..default()},BackgroundColor(Color::srgb_u8(48,76,91))))
                    .with_children(|button| {button.spawn((ButtonLabel(action),Text::new(label),TextFont{font_size:18.,..default()},TextColor(Color::WHITE)));});
            }
        });
        // The team chooser (D-42): one button per slot, in two rows of three.
        panel.spawn((SlotRow,Node{column_gap:px(10),flex_wrap:FlexWrap::Wrap,row_gap:px(8),display:Display::None,..default()})).with_children(|row| {
            for slot in 0..6 {
                let action = Action::Slot(slot);
                row.spawn((Button,action,Node{width:percent(32),padding:UiRect::all(px(10)),..default()},BackgroundColor(Color::srgb_u8(48,76,91))))
                    .with_children(|button| {button.spawn((ButtonLabel(action),Text::new(""),TextFont{font_size:18.,..default()},TextColor(Color::WHITE)));});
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
    // The team chooser has the keys while it is open (D-42): 1-6, or arrows and Space (D-pad and A);
    // Shift (B) or Esc goes back, unless a faint forced the choice.
    if let Some(team) = screen.team.clone() {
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
    } else {
        let action = if keys.just_pressed(KeyCode::Digit6) {
            Some(Action::Team)
        } else {
            battle_key(&keys, &screen)
        };
        if let Some(a) = action {
            screen.act(a, &mut session);
        }
    }
    for (interaction, action, mut color) in &mut interactions {
        color.0 = match interaction {
            Interaction::Hovered => Color::srgb_u8(67, 104, 119),
            _ => Color::srgb_u8(48, 76, 91),
        };
        if *interaction == Interaction::Pressed {
            screen.act(*action, &mut session);
        }
    }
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
pub(super) fn draw(
    screen: Res<Screen>,
    p: Res<Preferences>,
    pad: Res<super::gamepad::Pad>,
    mut shown: Local<Option<(bool, super::gamepad::Style)>>,
    mut panels: Query<&mut Node, With<Panel>>,
    mut labels: Query<(&MonLabel, &mut Text)>,
    mut bars: Query<(&HpBar, &mut Node), Without<Panel>>,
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
        Query<(&Action, &mut Visibility, &mut BackgroundColor), With<Button>>,
        Res<super::persistence::Session>,
        Query<(&mut Node, Has<SlotRow>), (Or<(With<SlotRow>, With<ActionRow>)>, Without<Panel>, Without<HpBar>)>,
    ),
    mut buttons: Query<
        (&ButtonLabel, &mut Text, &mut TextColor),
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
    let (director, mut played, mut button_vis, session, mut rows) = directed;
    // The team chooser (D-42), shown while the buttons are up.
    let picking = if screen.integrated && director.choosing() { screen.team.clone() } else { None };
    let can_switch = screen.integrated && screen.battle.is_wild && !switch_targets(&screen, &session).is_empty();
    for (mut node, slots) in &mut rows {
        let want = if slots == picking.is_some() { Display::Flex } else { Display::None };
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
                .replace("[C]", &format!("[{}]", n(Gb::LeftTrigger)))
                .replace("[5]", &format!("[{}]", n(Gb::RightTrigger)))
        } else {
            s
        }
    };
    // Scene loading completes independently of turn changes. Update portraits
    // when ready while retaining stable text shaping between actions.
    if screen.active {
        for (img, mut node) in &mut images {
            let name = &screen.battle.mons[img.0].name;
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
    if screen.active && screen.integrated {
        let up = director.choosing();
        let party = session.state.party.len();
        for (action, mut v, mut bg) in &mut button_vis {
            // A world battle returns by itself and cannot restart: no Return or Restart button.
            let shown = match action {
                Action::Close | Action::Reset => false,
                Action::Slot(slot) => up && *slot < party,
                _ => up,
            };
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
            // The chooser's cursor.
            if let (Action::Slot(slot), Some(team)) = (action, &picking) {
                let c = if *slot == team.cursor { Color::srgb_u8(67, 104, 119) } else { Color::srgb_u8(48, 76, 91) };
                if bg.0 != c {
                    bg.0 = c;
                }
            }
        }
    } else {
        for (_, mut v, _) in &mut button_vis {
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
                    n(Gb::LeftTrigger),
                    n(Gb::RightTrigger2),
                    n(Gb::RightTrigger)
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
    for (label, mut text) in &mut labels {
        let m = &screen.battle.mons[label.0];
        let status = m.status_label().map(|s| format!("  {s}")).unwrap_or_default();
        text.0 = if label.0 == 0 {
            format!("{}  Lv. {}{status}\nHP  {} / {}", m.name, m.level, m.hp, m.stats[0])
        } else {
            format!("{}  Lv. {}{status}", m.name, m.level)
        };
    }
    for (bar, mut node) in &mut bars {
        let m = &screen.battle.mons[bar.0];
        node.width = percent(100. * m.hp as f32 / m.stats[0] as f32);
    }
    // The chooser's question, or FireRed's answer to a refused pick, and its keys: the last line of the
    // battle text, which both the panel and the 3D battle view show.
    let prompt = picking.as_ref().map(|team| {
        let help = match (ui, team.forced) {
            (true, true) => format!("D-pad + {}: Send in", n(Gb::South)),
            (true, false) => format!("D-pad + {}: Send in   {}: Back", n(Gb::South), n(Gb::East)),
            (false, true) => "1-6, or arrows + Space: Send in".into(),
            (false, false) => "1-6, or arrows + Space: Send in   Shift: Back".into(),
        };
        let ask = if team.forced { "Who will you send in?" } else { "Choose a POKéMON." };
        format!("{}   {help}", team.note.as_deref().unwrap_or(ask))
    });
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
        text.0 = if picking.is_some() {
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
            "Charmander: Hardy, IVs 31 / EVs 0. Rival Squirtle: original trainer-generated stats."
                .into()
        };
    }
    let grey = Color::srgb_u8(120, 132, 140);
    for (label, mut text, mut color) in &mut buttons {
        let mut c = Color::WHITE;
        match label.0 {
            Action::Team => {
                text.0 = if screen.integrated {
                    format!("{}  Pokémon", if ui { n(Gb::RightTrigger2) } else { "6" })
                } else {
                    "-".into()
                };
                // Greyed, not hidden, when there is nobody to switch to: the row does not jump.
                if !can_switch {
                    c = grey;
                }
            }
            Action::Slot(slot) => {
                let Some(m) = session.state.party.get(slot) else {
                    text.0.clear();
                    continue;
                };
                let key = if ui { String::new() } else { format!("{}  ", slot + 1) };
                let health = if m.hp == 0 { "fainted".to_string() } else { format!("HP {}/{}", m.hp, m.stats[0]) };
                text.0 = format!("{key}{}  Lv {}  {health}", party_name(&session, slot), m.level);
                // The one in battle and fainted ones cannot be picked.
                if m.hp == 0 || slot == screen.party_slot {
                    c = grey;
                }
            }
            Action::Move(slot) => {
                let m = &screen.battle.mons[0];
                if slot < m.moves.len() {
                    let move_name = m.moves[slot].trim_start_matches("MOVE_").replace('_', " ");
                    let key = if ui { n(super::gamepad::MOVE_BUTTONS[slot]).to_string() } else { (slot + 1).to_string() };
                    text.0 = format!("{key}  {}  PP {}", move_name, m.pp[slot]);
                } else {
                    text.0 = "-".into();
                }
            }
            Action::Catch => {
                text.0 = if screen.battle.is_wild {
                    format!("{}  Poké Ball", if ui { n(Gb::LeftTrigger) } else { "C" })
                } else {
                    "-".into()
                };
            }
            Action::Run => {
                text.0 = if screen.battle.is_wild {
                    format!("{}  Run", if ui { n(Gb::RightTrigger) } else { "5" })
                } else {
                    "-".into()
                };
            }
            Action::Reset => {
                text.0 = if screen.integrated {
                    "-".into()
                } else {
                    format!("{}  Restart", if ui { n(Gb::RightThumb) } else { "R" })
                };
            }
            Action::Close => {
                text.0 = if ui { format!("{}  Return", n(Gb::Select)) } else { "Esc Return".into() };
            }
        }
        if color.0 != c {
            color.0 = c;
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
        let passed = replay.closed
            && replay.snapshot.as_ref() == Some(&(s.game.map.clone(), s.game.position))
            && screen.battle.turn == 0
            && screen.battle.mons[0].hp == 20;
        std::fs::write(&replay.path,serde_json::json!({"passed":passed,"native_input":true,"returned_to_same_world_position":passed,"restart_verified":passed}).to_string()).unwrap();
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
