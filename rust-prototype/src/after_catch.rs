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

/// The nickname the player typed, or None (NO, B, or the kind's own name left as it was): `Entry`'s empty name is no nickname.
fn nickname(typed: &str, species_name: &str) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty() && !typed.eq_ignore_ascii_case(species_name)).then(|| typed.to_string())
}

/// Opens the screen the director waits at, takes the player's answers, and lets the director go on when it is answered.
pub(super) fn drive(mut screen: ResMut<Screen>, mut director: ResMut<Director>, session: Res<Session>, keys: Res<ButtonInput<KeyCode>>, mut typed: MessageReader<KeyboardInput>) {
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
    let Some(flow) = screen.after.as_mut() else { return };
    let a = keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter);
    let b = [KeyCode::ShiftLeft, KeyCode::Escape, KeyCode::Backspace].iter().any(|k| keys.just_pressed(*k));
    let up = [KeyCode::ArrowUp, KeyCode::KeyW].iter().any(|k| keys.just_pressed(*k));
    let down = [KeyCode::ArrowDown, KeyCode::KeyS].iter().any(|k| keys.just_pressed(*k));
    let mut answer: Option<Option<String>> = None;
    match flow.stage {
        FlowStage::Dex => {
            if a || b {
                answer = Some(None);
            }
        }
        FlowStage::Ask => {
            if let Some(entry) = flow.entry.as_mut() {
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
            } else if up || down {
                flow.cursor = usize::from(down);
            } else if a {
                if flow.cursor == 0 {
                    flow.entry = Some(Entry::new("", POKEMON_NAME_MAX));
                } else {
                    answer = Some(None);
                }
            } else if b {
                answer = Some(None);
            }
        }
    }
    if let Some(nick) = answer {
        if flow.stage == FlowStage::Ask {
            screen.caught_nick = nick;
        }
        screen.after = None;
        director.player.flow_done = true;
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
    let state = format!("{:?} {}", flow, model.is_some());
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
    let root = c
        .spawn((full.clone(), GlobalZIndex(t::MENU_Z), AfterCatchUi))
        .with_children(|root| match flow.stage {
            FlowStage::Dex => {
                // The kind's page (DexScreen_RegisterMonToPokedex): number, name, category, height, weight, FireRed's entry text.
                let number = firered_native_prototype::core::species_to_national_dex(flow.species).unwrap_or(0);
                let name = super::team_screen::species_name(data, flow.species);
                let category = data.text.dex_categories.get(&number.to_string()).map(|c| format!("{c} POKéMON")).unwrap_or_default();
                let (h, w) = super::pokedex_screen::height_weight(data, flow.species);
                let entry = data.text.dex_descriptions.get(&number.to_string()).cloned().unwrap_or_default();
                parts::dim(root);
                root.spawn(Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|centre| {
                    parts::panel(centre, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, max_width: px(t::TEXT_BOX_W), ..default() }, |p| {
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                            parts::big_disc(top, &kit, Some(picture));
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|id| {
                                id.spawn(kit.text(t::DETAIL_NUMBER, format!("No. {number:03}"), t::INK_SOFT));
                                id.spawn(kit.text(t::DETAIL_NAME, name.clone(), t::INK));
                                id.spawn(kit.text(t::ROW_NAME, category.clone(), t::INK_SOFT));
                                id.spawn(kit.text(t::ROW_NAME, format!("HT {h}   WT {w}"), t::INK));
                            });
                        });
                        p.spawn(kit.text(t::BODY, entry.replace('\n', " "), t::INK));
                        parts::wait_cue(p, &kit, super::prompt_keys::OK);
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
    use super::nickname;

    /// The name typed is the nickname; an empty name, or the kind's own name typed back, is none (naming_screen.c: an empty name is the species').
    #[test]
    fn an_empty_name_or_the_kind_s_own_is_no_nickname() {
        assert_eq!(nickname("", "PIDGEY"), None);
        assert_eq!(nickname("  ", "PIDGEY"), None);
        assert_eq!(nickname("pidgey", "PIDGEY"), None);
        assert_eq!(nickname("BIRDY", "PIDGEY"), Some("BIRDY".into()));
    }
}
