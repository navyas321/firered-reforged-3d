//! The Team screen (BL-2861 T7 core; design BL-2861-catching-team-saving.md 4.3 and 15; decision D-40):
//! the six slots with level and HP, and changing their order, since the order now decides who fights
//! first (D-39: the first healthy one goes in when the lead faints). A line says how many Pokemon are in
//! the PC, once there is one. T on the keyboard or X on a controller opens and closes it, only where you can walk; the
//! world stands still while it is open, as with the settings panel. A on a slot picks it up, A on another
//! swaps the two; B puts a picked-up slot back, or closes; Esc always closes. Shown in the field text
//! box. The start menu (BL-2871) will open this same screen from Menu > Pokemon.
use super::{Preferences, Simulation, battle_screen, field_screen, persistence};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(super) struct Team {
    pub open: bool,
    pub cursor: usize,
    pub picked: Option<usize>,
    /// Closed this frame: the key that closed it (Esc, B, T) must not also act on the field.
    pub just_closed: bool,
}

/// One press on the open screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Press {
    Up,
    Down,
    /// A (Space or Enter on the keyboard).
    Confirm,
    /// B (Shift on the keyboard).
    Back,
    /// Esc, or T / X again.
    Close,
}

impl Team {
    /// Applies a press on a team of `len`; returns the two slots to swap, if any.
    pub fn press(&mut self, press: Press, len: usize) -> Option<(usize, usize)> {
        let len = len.max(1);
        match press {
            Press::Up => self.cursor = (self.cursor + len - 1) % len,
            Press::Down => self.cursor = (self.cursor + 1) % len,
            Press::Confirm => match self.picked.take() {
                None => self.picked = Some(self.cursor),
                Some(from) if from != self.cursor => return Some((from, self.cursor)),
                Some(_) => {}
            },
            Press::Back => {
                if self.picked.take().is_none() {
                    self.open = false;
                }
            }
            Press::Close => {
                self.open = false;
                self.picked = None;
            }
        }
        None
    }
}

/// A species' name from the core data ids ("SPECIES_BULBASAUR" -> "BULBASAUR").
fn species_name(data: &firered_native_prototype::core::Data, species: u16) -> String {
    data.ids
        .iter()
        .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
        .map_or_else(|| format!("#{species}"), |(k, _)| k.trim_start_matches("SPECIES_").replace('_', " "))
}

/// The screen in the field text box: the help line, then the slots and the PC line, each with whether it
/// is greyed (a fainted Pokemon, D-40).
pub(super) fn lines(team: &Team, session: &persistence::Session, pad_ui: bool, pad: &super::gamepad::Pad) -> (String, Vec<(String, bool)>) {
    use bevy::input::gamepad::GamepadButton as B;
    let (a, b, close) = if pad_ui { (pad.name(B::South), pad.name(B::East), pad.name(B::West)) } else { ("Space", "Shift", "T") };
    let help = match team.picked {
        None => format!("TEAM   {a}: Pick up   {b} or {close}: Close"),
        Some(_) => format!("TEAM   {a}: Swap with this slot   {b}: Put back"),
    };
    let mut lines = Vec::new();
    let party = &session.state.party;
    // The one that goes in first: slot 1, or the first healthy one after a fainted slot 1 (D-39, D-40).
    let lead = party.iter().position(|m| m.hp > 0);
    for (i, m) in party.iter().enumerate() {
        let name = m.nickname.clone().unwrap_or_else(|| species_name(&session.data, m.species));
        let marker = if team.picked == Some(i) { "*" } else if team.cursor == i { ">" } else { " " };
        let health = if m.hp == 0 { "fainted".to_string() } else { format!("HP {}/{}", m.hp, m.stats[0]) };
        let first = if lead == Some(i) { "   goes first" } else { "" };
        lines.push((format!("{marker} {}  {name:<12} Lv {:<3} {health}{first}", i + 1, m.level), m.hp == 0));
    }
    // From 1 up only: "0 in the PC" would tell a new player about something they do not have yet.
    let in_pc = session.state.storage.boxes.iter().flatten().filter(|s| s.is_some()).count();
    if in_pc > 0 {
        lines.push((format!("{in_pc} in the PC"), false));
    }
    (help, lines)
}

impl Team {
    /// The screen is open, or closed this frame: the field leaves the keys alone. Keys are not reset
    /// here, as the controller layer presses a held button's key again when it goes missing.
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

/// Where the screen may open (D-40): where you can walk. Not in a battle, its fade back, the settings,
/// text, a choice, a script or the start question, nor mid-step; and only with a team.
pub(super) fn can_open(
    p: &Preferences,
    s: &Simulation,
    battle: &battle_screen::Screen,
    returning: bool,
    field: &field_screen::Field,
    session: &persistence::Session,
) -> bool {
    !p.menu
        && !battle.active
        && !returning
        && s.game.dialogue.is_none()
        && !field.active()
        && !s.game.busy()
        && session.question.is_none()
        && !session.state.party.is_empty()
}

/// Before the input system: opens and closes the screen, moves the cursor and swaps slots.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut team: ResMut<Team>,
    keys: Res<ButtonInput<KeyCode>>,
    p: Res<Preferences>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    field: Res<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    director: Res<super::battle_director::Director>,
) {
    team.just_closed = false;
    if !team.open {
        if keys.just_pressed(KeyCode::KeyT) && can_open(&p, &s, &battle, director.returning(), &field, &session) {
            team.open = true;
            team.cursor = 0;
            team.picked = None;
        }
        return;
    }
    if battle.active || session.state.party.is_empty() {
        team.open = false;
        team.just_closed = true;
        return;
    }
    let presses = [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
        (KeyCode::Space, Press::Confirm),
        (KeyCode::Enter, Press::Confirm),
        (KeyCode::ShiftLeft, Press::Back),
        (KeyCode::Escape, Press::Close),
        (KeyCode::KeyT, Press::Close),
    ];
    let len = session.state.party.len();
    for (key, press) in presses {
        if keys.just_pressed(key) {
            if let Some((a, b)) = team.press(press, len) {
                session.state.party.swap(a, b);
            }
        }
    }
    team.just_closed = !team.open;
    team.cursor = team.cursor.min(len.saturating_sub(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_up_swap_put_back_and_close() {
        let mut t = Team { open: true, ..default() };
        // A on slot 1 picks it up, down to slot 3, A swaps 1 and 3.
        assert_eq!(t.press(Press::Confirm, 3), None);
        assert_eq!(t.picked, Some(0));
        t.press(Press::Down, 3);
        t.press(Press::Down, 3);
        assert_eq!(t.press(Press::Confirm, 3), Some((0, 2)));
        assert_eq!(t.picked, None);
        // B with a slot picked up puts it back and keeps the screen open; B again closes.
        t.press(Press::Confirm, 3);
        t.press(Press::Back, 3);
        assert!(t.open && t.picked.is_none());
        t.press(Press::Back, 3);
        assert!(!t.open);
        // The cursor wraps; Esc always closes, even with a slot picked up.
        let mut t = Team { open: true, ..default() };
        t.press(Press::Up, 6);
        assert_eq!(t.cursor, 5);
        t.press(Press::Confirm, 6);
        t.press(Press::Close, 6);
        assert!(!t.open && t.picked.is_none());
    }
}
