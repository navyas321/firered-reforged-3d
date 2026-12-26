//! What follows "Gotcha!" in FireRed's order (CT-2, CT-3; BattleScript_SuccessBallThrow, battle_scripts_2.s 73-98):
//! `trysetcaughtmondexflags` (a kind never caught: "{mon}'s data was added to the POKéDEX." and, by `displaydexinfo`, the kind's page,
//! DexScreen_RegisterMonToPokedex, passed with A), then "Give a nickname to the captured {mon}?" with YES / NO (`trygivecaughtmonnick`:
//! A on YES opens the naming screen, A on NO or B goes on) and the naming screen (DoNamingScreen, ten letters), then where it went
//! (`givecaughtmon`, the director's PC pages). The lines are the director's; these two screens are this part's: the director waits at
//! `Beat::Flow` until the player has answered. NICKNAME AFTER A CATCH (RULES, Modern off, FireRed original on) turns the question off.
//!
//! The page is drawn in the POKéDEX panel's style: the kind's live model (dex_model, followed to the caught kind while the page is
//! open), its number, name, category, height and weight and FireRed's entry text (a kind just caught shows it). The naming screen is
//! the game's own name entry (name_entry, ui_parts::text_entry); the name chosen goes onto the Pokemon when the field gives it to the
//! team or the box. With a controller A is the confirm key and the D-pad the arrows, as in every battle text.
use super::battle_director::{Director, FlowStage};
use super::battle_screen::Screen;
use super::name_entry::{Entry, Outcome, POKEMON_NAME_MAX};
use super::persistence::Session;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit, ListView};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;

/// The after-catch screen that is open.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flow {
    pub stage: FlowStage,
    pub species: u16,
    /// The caught kind's name as the battle shows it (upper case) and its model's key.
    pub name: String,
    pub key: String,
    /// The question's cursor (0 YES, 1 NO) and the naming screen once YES is chosen.
    pub cursor: usize,
    pub entry: Option<Entry>,
}

/// FD-1, FireRed's `displaydexinfo` (battle_script_commands.c 9662-9718, pokedex_screen.c 3326-3430): the battle fades to white (16 frames),
/// the page zooms in over 6 steps of 4 frames (`DexScreen_DexPageZoomEffectFrame`), the kind's cry plays when the zoom ends, A or B closes
/// the page, and the battle comes back from black (16 frames).
pub(super) const DEX_FADE: f32 = 16. / 60.;
pub(super) const DEX_ZOOM_STEP: f32 = 4. / 60.;
pub(super) const DEX_ZOOM_STEPS: u32 = 6;
pub(super) const DEX_OPEN: f32 = DEX_FADE + DEX_ZOOM_STEP * DEX_ZOOM_STEPS as f32;

/// How far the page's opening has gone, in seconds since the Dex stage began (0 when it is not open), and the fade back after it.
#[derive(Resource, Default)]
pub(super) struct DexPage {
    pub age: f32,
    pub cried: bool,
    /// Seconds since the page closed while the battle comes back from black; None when not coming back.
    pub back: Option<f32>,
    overlay: Option<Entity>,
}

/// The page's scale at `age`: hidden while the white comes up (None), then the six zoom steps, 1/6 to the full size.
pub(super) fn dex_zoom(age: f32) -> Option<f32> {
    (age >= DEX_FADE).then(|| {
        let step = (((age - DEX_FADE) / DEX_ZOOM_STEP) as u32).min(DEX_ZOOM_STEPS - 1);
        (step + 1) as f32 / DEX_ZOOM_STEPS as f32
    })
}

/// The nickname the player typed, or None (NO, B, or the kind's own name left as it was): `Entry`'s empty name is no nickname.
fn nickname(typed: &str, species_name: &str) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty() && !typed.eq_ignore_ascii_case(species_name)).then(|| typed.to_string())
}

/// The keys on the Dex page and on the nickname question: the answer that ends the screen, if this press gave one. YES opens the
/// naming screen, which `drive` runs.
fn answered(flow: &mut Flow, zoomed: bool, a: bool, b: bool, up: bool, down: bool) -> Option<Option<String>> {
    match flow.stage {
        // A or B closes it once the zoom has ended (pokedex_screen.c: the input waits for the zoom).
        FlowStage::Dex => ((a || b) && zoomed).then_some(None),
        FlowStage::Ask if up || down => {
            flow.cursor = usize::from(down);
            None
        }
        FlowStage::Ask if a && flow.cursor == 0 => {
            flow.entry = Some(Entry::new("", POKEMON_NAME_MAX));
            None
        }
        FlowStage::Ask => (a || b).then_some(None),
    }
}

/// Opens the screen the director waits at, takes the player's answers, and lets the director go on when it is answered.
pub(super) fn drive(mut screen: ResMut<Screen>, mut director: ResMut<Director>, session: Res<Session>, keys: Res<ButtonInput<KeyCode>>, mut typed: MessageReader<KeyboardInput>, time: Res<Time<Real>>, mut page: ResMut<DexPage>) {
    let typed: Vec<KeyboardInput> = typed.read().cloned().collect();
    match (director.player.flow, screen.after.is_some()) {
        (Some(stage), false) if screen.active => {
            let name = screen.battle.mons[1].name.to_uppercase();
            let species = super::battle_director::cry_species(&session.data, &screen.battle.mons[1].species).unwrap_or(0);
            let key = super::models::species_key(&session.data, species);
            screen.after = Some(Flow { stage, species, name, key, cursor: 0, entry: None });
            return;
        }
        (None, true) => screen.after = None,
        _ => {}
    }
    let dt = time.delta_secs().min(0.1);
    if screen.after.as_ref().is_some_and(|f| f.stage == FlowStage::Dex) {
        page.age += dt;
        page.back = None;
        // The cry when the zoom ends (a kind with no cry unpacked yet is silence).
        if page.age >= DEX_OPEN && !page.cried {
            page.cried = true;
            let species = screen.battle.mons[1].species.clone();
            director.player.sounds.push(super::battle_director::Ask::Cry { species, mode: firered_native_prototype::sound::CryMode::Normal, pan: 0, of: None });
        }
    } else if page.age > 0. {
        // The page has closed: the battle comes back from black.
        *page = DexPage { back: Some(0.), overlay: page.overlay, ..default() };
    }
    let Some(flow) = screen.after.as_mut() else { return };
    let a = keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter);
    let b = [KeyCode::ShiftLeft, KeyCode::Escape, KeyCode::Backspace].iter().any(|k| keys.just_pressed(*k));
    let up = [KeyCode::ArrowUp, KeyCode::KeyW].iter().any(|k| keys.just_pressed(*k));
    let down = [KeyCode::ArrowDown, KeyCode::KeyS].iter().any(|k| keys.just_pressed(*k));
    let mut answer: Option<Option<String>> = None;
    if let (FlowStage::Ask, Some(entry)) = (flow.stage, flow.entry.as_mut()) {
        for press in super::team_screen::name_presses(&keys, &typed) {
            match entry.press(press) {
                Outcome::Open => {}
                Outcome::Done(name) => {
                    answer = Some(name.and_then(|n| nickname(&n, &super::team_screen::species_name(&session.data, flow.species))));
                    break;
                }
                // The naming screen left as it was: no nickname.
                Outcome::Cancelled => {
                    answer = Some(None);
                    break;
                }
            }
        }
    } else {
        answer = answered(flow, page.age >= DEX_OPEN, a, b, up, down);
    }
    if let Some(nick) = answer {
        if flow.stage == FlowStage::Ask {
            screen.caught_nick = nick;
        }
        screen.after = None;
        director.player.flow_done = true;
    }
}

/// The page's root (hidden while the white comes up) and the panel that zooms.
#[derive(Component)]
pub(super) struct DexPageRoot;
#[derive(Component)]
pub(super) struct DexZoom;
#[derive(Component)]
pub(super) struct DexOverlay;

/// FD-1's looks: the white over the battle while the page opens, the page's zoom, and the black the battle comes back from.
pub(super) fn effects(mut c: Commands, time: Res<Time<Real>>, screen: Res<Screen>, mut page: ResMut<DexPage>, mut roots: Query<&mut Visibility, With<DexPageRoot>>, mut zoom: Query<&mut UiTransform, With<DexZoom>>, mut overlay: Query<&mut BackgroundColor, With<DexOverlay>>) {
    let open = screen.after.as_ref().is_some_and(|f| f.stage == FlowStage::Dex);
    if let Some(t) = page.back.as_mut() {
        *t += time.delta_secs().min(0.1);
    }
    let want = if open {
        Some(Color::srgba(1., 1., 1., (page.age / DEX_FADE).clamp(0., 1.)))
    } else {
        page.back.map(|t| Color::srgba(0., 0., 0., 1. - t / DEX_FADE)).filter(|c| c.alpha() > 0.)
    };
    match (want, page.overlay) {
        (Some(colour), None) => {
            let e = c.spawn((DexOverlay, Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() }, BackgroundColor(colour), GlobalZIndex(t::MENU_Z - 1))).id();
            page.overlay = Some(e);
        }
        (Some(colour), Some(e)) => {
            if let Ok(mut bg) = overlay.get_mut(e) {
                bg.0 = colour;
            }
        }
        (None, Some(e)) => {
            c.entity(e).despawn();
            page.overlay = None;
            page.back = None;
        }
        (None, None) => {}
    }
    let scale = dex_zoom(page.age);
    for mut v in &mut roots {
        let want = if open && scale.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    for mut tf in &mut zoom {
        *tf = UiTransform::from_scale(Vec2::splat(scale.unwrap_or(1.)));
    }
}

/// The page's panel. It grows with its text, and the button's cue stands in its corner taking no room in the layout, so the
/// panel keeps the cue's own room under the last line: an entry of any length ends above the button (BL-3292).
fn page_panel() -> Node {
    Node {
        padding: UiRect { bottom: px(t::CUE_ROOM), ..UiRect::all(px(t::PANEL_PAD)) },
        flex_direction: FlexDirection::Column,
        row_gap: px(t::PANEL_ROW_GAP),
        align_items: AlignItems::Center,
        max_width: px(t::TEXT_BOX_W),
        ..default()
    }
}

/// The screen on the stage: the kind's page, or the question with its YES / NO, or the naming screen.
#[derive(Component)]
pub(super) struct AfterCatchUi;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    screen: Res<Screen>,
    session: Res<Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    server: Res<AssetServer>,
    (live, portraits): (Res<super::dex_model::DexModel>, Res<super::portraits::Portraits>),
    pad: Res<super::gamepad::Pad>,
    mut shown: Local<Option<(Entity, String)>>,
    old: Query<Entity, With<AfterCatchUi>>,
) {
    let Some(flow) = screen.after.as_ref() else {
        if let Some((e, _)) = shown.take() {
            if old.contains(e) {
                c.entity(e).despawn();
            }
        }
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let model = live.picture(&flow.key);
    // The cue names the confirm button for the device in use; the page is drawn again when the device switches.
    let cue = super::field_hud::confirm_key(pad.shows_pad(), &pad);
    let state = format!("{:?} {} {cue}", flow, model.is_some());
    if shown.as_ref().is_some_and(|(_, s)| *s == state) {
        return;
    }
    if let Some((e, _)) = shown.take() {
        if old.contains(e) {
            c.entity(e).despawn();
        }
    }
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let data = &session.data;
    let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
    let picture = model.unwrap_or_else(|| portraits.of_kind(&server, &flow.key));
    let mut spawned = c.spawn((full.clone(), GlobalZIndex(t::MENU_Z), AfterCatchUi));
    // Only the page's own screen waits for the white (the question and the naming screen are shown at once).
    if flow.stage == FlowStage::Dex {
        spawned.insert((DexPageRoot, Visibility::Hidden));
    }
    let root = spawned
        .with_children(|root| match flow.stage {
            FlowStage::Dex => {
                // The kind's page (DexScreen_RegisterMonToPokedex): number, name, category, height, weight, FireRed's entry text.
                let number = firered_native_prototype::core::species_to_national_dex(flow.species).unwrap_or(0);
                let name = super::team_screen::species_name(data, flow.species);
                let category = data.text.dex_categories.get(&number.to_string()).map(|c| format!("{c} POKéMON")).unwrap_or_default();
                let (h, w) = super::pokedex_screen::height_weight(data, flow.species);
                let entry = data.text.dex_descriptions.get(&number.to_string()).cloned().unwrap_or_default();
                // No dim: the page stands on the white the battle faded to.
                root.spawn((DexZoom, Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })).with_children(|centre| {
                    parts::panel(centre, page_panel(), |p| {
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                            parts::big_disc(top, &kit, Some(picture));
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|id| {
                                id.spawn(kit.text(t::DETAIL_NUMBER, format!("No. {number:03}"), t::INK_SOFT));
                                id.spawn(kit.text(t::DETAIL_NAME, name.clone(), t::INK));
                                id.spawn(kit.text(t::ROW_NAME, category.clone(), t::INK_SOFT));
                                id.spawn(kit.text(t::ROW_NAME, format!("HT {h}   WT {w}"), t::INK));
                            });
                        });
                        // The entry wraps in a box of the panel's inner width: alone under the panel's max_width it is measured as one line and drawn
                        // as two, and its last line then runs into the room kept for the cue (BL-3292).
                        p.spawn(Node { width: px(t::TEXT_BOX_W - 2. * t::PANEL_PAD), ..default() }).with_child(kit.text(t::BODY, entry.replace('\n', " "), t::INK));
                        parts::wait_cue(p, &kit, &cue);
                    });
                });
            }
            FlowStage::Ask => {
                if let Some(entry) = &flow.entry {
                    // The naming screen (DoNamingScreen), under FireRed's own question.
                    root.spawn(Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|centre| {
                        parts::panel(centre, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }, |p| {
                            p.spawn(kit.text(t::TITLE, format!("{}'s nickname?", flow.name), t::INK));
                            parts::text_entry(p, &kit, entry, Accent::Flame, Some(picture));
                        });
                    });
                } else {
                    // "Give a nickname to the captured X?" and the YES / NO box (the battle's own box stays under it).
                    let text = format!("Give a nickname to the\ncaptured {}?", flow.name);
                    root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), bottom: px(t::TEXT_BOX_BOTTOM), justify_content: JustifyContent::Center, ..default() })
                        .with_children(|b| parts::text_box(b, &kit, None, &text, t::TEXT_BOX_W, None));
                    let rows = [("YES".to_string(), String::new()), ("NO".to_string(), String::new())];
                    let view = ListView { rows: &rows, columns: 1, first: 0, shown: 2, cursor: flow.cursor, arrows: (false, false) };
                    parts::choice_panel(root, &kit, &view, Accent::Teal, (percent(70.), percent(46.)), (), |_| ());
                }
            }
        })
        .id();
    *shown = Some((root, state));
}

#[cfg(test)]
mod tests {
    use super::{answered, dex_zoom, nickname, page_panel, Flow, FlowStage, DEX_FADE, DEX_ZOOM_STEP};
    use crate::{ui_parts, ui_tokens as t};
    use bevy::prelude::*;

    /// BL-3292: the page's last line never runs under the button. The cue as the game spawns it stands over the panel's
    /// bottom edge; the room the panel keeps under its text is at least as high as the cue's top at the top of its bob.
    #[test]
    fn every_screen_of_a_catch_ends_by_the_keys() {
        let flow = |stage| Flow { stage, species: 1, name: "BULBASAUR".into(), key: String::new(), cursor: 0, entry: None };
        let mut dex = flow(FlowStage::Dex);
        assert_eq!(answered(&mut dex, false, true, false, false, false), None, "the page waits for its zoom");
        assert_eq!(answered(&mut dex, true, true, false, false, false), Some(None));
        assert_eq!(answered(&mut dex, true, false, true, false, false), Some(None));
        let mut ask = flow(FlowStage::Ask);
        assert_eq!(answered(&mut ask, true, false, true, false, false), Some(None), "B is NO");
        assert_eq!(answered(&mut ask, true, false, false, false, true), None);
        assert_eq!(answered(&mut ask, true, true, false, false, false), Some(None), "NO chosen");
        let mut yes = flow(FlowStage::Ask);
        assert_eq!(answered(&mut yes, true, true, false, false, false), None);
        assert!(yes.entry.is_some(), "YES opens the naming screen");
    }

    #[test]
    fn the_page_keeps_the_button_s_room_under_its_text() {
        let mut world = World::new();
        let (fonts, icons) = (t::Fonts { bold: Handle::default(), medium: Handle::default() }, crate::ui_icons::Icons::default());
        let kit = ui_parts::Kit { fonts: &fonts, icons: &icons, mock: false };
        world.commands().spawn(Node::default()).with_children(|b| ui_parts::wait_cue(b, &kit, "Space / Enter"));
        world.flush();
        let cue = world.query_filtered::<&Node, With<ui_parts::WaitCue>>().single(&world).unwrap().clone();
        let (Val::Px(bottom), Val::Px(height), Val::Px(room)) = (cue.bottom, cue.height, page_panel().padding.bottom) else { panic!("pixels") };
        assert!(room >= bottom + height + t::CUE_BOB / 2., "{room} under the text, the cue's top is at {}", bottom + height + t::CUE_BOB / 2.);
    }

    /// FD-1: nothing shows while the white comes up, then six zoom steps of four frames from a sixth of the size to the full size.
    #[test]
    fn the_page_zooms_in_six_steps_after_the_white() {
        assert_eq!(dex_zoom(0.), None);
        assert_eq!(dex_zoom(DEX_FADE - 0.001), None);
        let sizes: Vec<f32> = (0..6).map(|k| dex_zoom(DEX_FADE + DEX_ZOOM_STEP * k as f32 + 0.001).unwrap()).collect();
        assert_eq!(sizes, [1. / 6., 2. / 6., 3. / 6., 4. / 6., 5. / 6., 1.]);
        assert_eq!(dex_zoom(5.), Some(1.));
    }

    /// The name typed is the nickname; an empty name, or the kind's own name typed back, is none (naming_screen.c: an empty name is the species').
    #[test]
    fn an_empty_name_or_the_kind_s_own_is_no_nickname() {
        assert_eq!(nickname("", "PIDGEY"), None);
        assert_eq!(nickname("  ", "PIDGEY"), None);
        assert_eq!(nickname("pidgey", "PIDGEY"), None);
        assert_eq!(nickname("BIRDY", "PIDGEY"), Some("BIRDY".into()));
    }
}
