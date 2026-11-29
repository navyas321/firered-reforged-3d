//! The POKéDEX (menu look step L6, BL-2981; designs BL-2961 section 5, BL-2871 5.4): the start menu's first
//! entry once the player has the Pokédex (FLAG_SYS_POKEDEX_GET). A green header with FireRed's SEEN and OWN
//! totals; the Kanto list in order (the National list once it is enabled): number, name, a mark for caught
//! and one for seen, "-----" for a kind not seen yet; a panel for the highlighted kind with its picture,
//! FireRed's category, height and weight (FireRed USA's feet and pounds) and, once caught, FireRed's
//! entry text. Up and down move (held: they repeat, the list end to end in under 6 s); LB / RB (Q / E)
//! jump a page. B closes it and the menu comes back. The picture is FireRed's battle picture or the letter
//! disc for now; the 3D model on the big disc comes with the menu's polish pass (provisional, P-9).
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::Data;

/// FLAG_SYS_POKEDEX_GET (set when Oak gives the Pokédex; the quick start sets it).
pub(super) const POKEDEX_FLAG: u16 = 0x829;
/// Rows shown at once, and one page for LB / RB.
pub(super) const ROWS: usize = 8;
/// A held key repeats after this long, this often (151 rows in about 4 s).
const REPEAT_AFTER: f32 = 0.3;
const REPEAT_EVERY: f32 = 0.025;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub seen: u16,
    pub owned: u16,
    /// The rows on screen: number, name ("-----" unseen), caught, seen.
    pub rows: Vec<(u16, String, bool, bool)>,
    pub cursor_number: u16,
    /// The panel: name, category line, height, weight, entry text (empty until caught).
    pub panel: Vec<String>,
    pub prompts: Vec<(String, String)>,
}

#[derive(Resource, Default)]
pub(super) struct PokedexScreen {
    pub open: bool,
    pub just_closed: bool,
    pub cursor: usize,
    held: f32,
    repeat: f32,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

impl PokedexScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

/// The list's kinds by Pokédex number, 1 to 151 (or 386 with the National Pokédex).
pub(super) fn dex_list(data: &Data, national: bool) -> Vec<(u16, u16)> {
    let last = if national { 386 } else { 151 };
    let mut by_number: Vec<(u16, u16)> = data.species.iter().filter(|(_, s)| s.dex >= 1 && s.dex <= last).map(|(id, s)| (s.dex, *id)).collect();
    by_number.sort();
    by_number.dedup_by_key(|(n, _)| *n);
    by_number
}

/// FireRed (USA)'s height and weight lines from the data's decimetres and hectograms (pokedex.c
/// PrintMonHeight / PrintMonWeight): feet and inches, pounds to one decimal.
pub(super) fn height_weight(data: &Data, species: u16) -> (String, String) {
    let Some(s) = data.species.get(&species) else { return ("?'??\"".into(), "????.? lbs.".into()) };
    let (dm, hg) = (u32::from(s.height_dm), u32::from(s.weight_hg));
    // pokedex.c: inches = height * 10000 / 254 and pounds = weight * 100000 / 4536, rounded at the last digit.
    let round = |v: u32| if v % 10 >= 5 { v / 10 + 1 } else { v / 10 };
    let inches = round(dm * 10000 / 254);
    let tenths = round(hg * 100000 / 4536);
    (format!("{}'{:02}\"", inches / 12, inches % 12), format!("{}.{} lbs.", tenths / 10, tenths % 10))
}

/// Opens or closes on its keys; up / down with repeat; LB / RB a page.
pub(super) fn controls(mut dex: ResMut<PokedexScreen>, keys: Res<ButtonInput<KeyCode>>, session: Res<persistence::Session>, time: Res<Time<Real>>) {
    dex.just_closed = false;
    if !dex.open {
        return;
    }
    let len = dex_list(&session.data, session.state.national_pokedex_enabled()).len().max(1);
    if [KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape].iter().any(|k| keys.just_pressed(*k)) {
        dex.open = false;
        dex.just_closed = true;
        return;
    }
    let up = keys.pressed(KeyCode::ArrowUp) || keys.pressed(KeyCode::KeyW);
    let down = keys.pressed(KeyCode::ArrowDown) || keys.pressed(KeyCode::KeyS);
    let fresh = keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS);
    let mut steps = 0i32;
    if up || down {
        let dir = if up { -1 } else { 1 };
        if fresh {
            dex.held = 0.;
            dex.repeat = 0.;
            steps = dir;
        } else {
            dex.held += time.delta_secs();
            if dex.held > REPEAT_AFTER {
                dex.repeat += time.delta_secs();
                while dex.repeat >= REPEAT_EVERY {
                    dex.repeat -= REPEAT_EVERY;
                    steps += dir;
                }
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        steps -= ROWS as i32;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        steps += ROWS as i32;
    }
    if steps != 0 {
        // A single fresh step wraps; a held key or a page stops at either end.
        let next = dex.cursor as i32 + steps;
        dex.cursor = if fresh && steps.abs() == 1 { next.rem_euclid(len as i32) as usize } else { next.clamp(0, len as i32 - 1) as usize };
    }
}

/// What the screen shows now.
pub(super) fn shown(dex: &PokedexScreen, session: &persistence::Session, pad_ui: bool, pad: &super::gamepad::Pad) -> Shown {
    let data = &session.data;
    let st = &session.state;
    let national = st.national_pokedex_enabled();
    let list = dex_list(data, national);
    let cursor = dex.cursor.min(list.len().saturating_sub(1));
    let first = cursor.saturating_sub(ROWS / 2).min(list.len().saturating_sub(ROWS));
    let name = |id: u16| super::team_screen::species_name(data, id);
    let rows = list
        .iter()
        .skip(first)
        .take(ROWS)
        .map(|(n, id)| {
            let (seen, caught) = (st.pokedex.seen(*id), st.pokedex.caught(*id));
            (*n, if seen || caught { name(*id) } else { "-----".into() }, caught, seen || caught)
        })
        .collect();
    let (number, id) = list.get(cursor).copied().unwrap_or((0, 0));
    let (seen, caught) = (st.pokedex.seen(id), st.pokedex.caught(id));
    let panel = if seen || caught {
        let (h, w) = height_weight(data, id);
        let category = data.text.dex_categories.get(&number.to_string()).cloned().unwrap_or_default();
        vec![
            name(id),
            format!("{category} POKéMON"),
            format!("HT {h}"),
            format!("WT {w}"),
            if caught { data.text.dex_descriptions.get(&number.to_string()).cloned().unwrap_or_default() } else { String::new() },
        ]
    } else {
        vec!["-----".into()]
    };
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let prompts = if pad_ui {
        vec![p(pad.name(Gb::LeftTrigger), "PAGE UP"), p(pad.name(Gb::RightTrigger), "PAGE DOWN"), p(pad.name(Gb::East), "BACK")]
    } else {
        vec![p("Q", "PAGE UP"), p("E", "PAGE DOWN"), p("Shift", "BACK")]
    };
    Shown { seen: st.pokedex.count(false, national), owned: st.pokedex.count(true, national), rows, cursor_number: number, panel, prompts }
}

/// Draws the screen while it is open.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut dex: ResMut<PokedexScreen>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    server: Res<AssetServer>,
) {
    let dex = &mut *dex;
    if !dex.open {
        if let Some(root) = dex.root.take() {
            c.entity(root).despawn();
        }
        dex.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let shown = shown(dex, &session, pad.shows_pad(), &pad);
    let state = format!("{shown:?}");
    if dex.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = dex.root.take() {
        c.entity(root).despawn();
    }
    dex.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Leaf;
    let data = &session.data;
    let list = dex_list(data, session.state.national_pokedex_enabled());
    let highlighted = list.iter().find(|(n, _)| *n == shown.cursor_number).map(|(_, id)| *id);
    let picture = highlighted.filter(|_| shown.panel.len() > 1).map(|id| super::portraits::fallback(&server, &super::models::species_key(data, id)));
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Pokedex, "POKéDEX", |r| {
                r.spawn(kit.text(t::CHIP, format!("SEEN {}   OWN {}", shown.seen, shown.owned), accent.text()));
            });
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                body.spawn(Node { width: px(t::CARD_W), flex_shrink: 0., flex_direction: FlexDirection::Column, row_gap: px(t::GAP_DEX_ROWS), ..default() }).with_children(|col| {
                    for (n, name, caught, seen) in &shown.rows {
                        let icon = if *caught { Icon::Ball } else { Icon::Pokedex };
                        let mark = if *caught { "OWN" } else if *seen { "SEEN" } else { "" };
                        parts::list_row(col, &kit, icon, &format!("{n:03}  {name}"), mark, *n == shown.cursor_number, accent, t::CARD_W);
                    }
                });
                parts::panel(
                    body,
                    Node { flex_grow: 1., padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
                    |p| {
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                            parts::big_disc(top, &kit, Some(picture.clone().unwrap_or(Portrait::Letter('?'))));
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|n| {
                                n.spawn(kit.text(t::DETAIL_NUMBER, format!("No. {:03}", shown.cursor_number), t::INK_SOFT));
                                n.spawn(kit.text(t::DETAIL_NAME, shown.panel[0].clone(), t::INK));
                                for line in shown.panel.iter().skip(1).take(3) {
                                    n.spawn(kit.text(t::ROW_NAME, line.clone(), t::INK));
                                }
                            });
                        });
                        if let Some(entry) = shown.panel.get(4).filter(|e| !e.is_empty()) {
                            p.spawn(kit.text(t::BODY, entry.clone(), t::INK));
                        }
                    },
                );
            });
            parts::help_line(root, &kit, "A device that records POKéMON secrets upon meeting or catching them.");
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    dex.root = Some(root);
    dex.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kanto_list_and_firered_s_units() {
        let data = Data::source();
        let list = dex_list(&data, false);
        assert_eq!(list.len(), 151);
        assert_eq!(list[0].0, 1);
        assert_eq!(dex_list(&data, true).len(), 386);
        // Bulbasaur: 0.7 m and 6.9 kg are 2'04" and 15.2 lbs. in FireRed (USA).
        let (h, w) = height_weight(&data, data.ids["SPECIES_BULBASAUR"]);
        assert_eq!((h.as_str(), w.as_str()), ("2'04\"", "15.2 lbs."));
    }
}
