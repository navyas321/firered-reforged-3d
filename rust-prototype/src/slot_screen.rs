//! The Game Corner's slot machine on the screen (the rules are `firered_native_prototype::slots`, a port of FireRed's
//! `src/slot_machine.c`; this file turns keys into the GBA's joypad presses at sixty frames a second, plays its sounds and draws
//! what the game says with the game's own interface parts: the header and chips, panels, the prompt bar, the text box and the
//! question). `Field::slots` holds the play while a `playslotmachine` command waits; when the game is done it is taken away and the
//! script goes on.
//!
//! Keys (the controller sends the same ones, gamepad.rs): Space is A (bet is placed with S or the down arrow, stop a reel with
//! Space), R bets the most (three), the right arrow opens the COMBOS and the left shuts them, Shift, Backspace or Esc is B (leave),
//! Enter is START (while a win is paid: take it all at once).
use super::field_screen::Field;
use super::persistence::Session;
use super::sound_device::SoundPlayer;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::Preferences;
use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use firered_native_prototype::slot_art::{self, Art, Scene};
use firered_native_prototype::slots::{self, Clefairy, Keys, Sound, Task};
use std::sync::Arc;

/// The reel window's cell: the icons are 24 pixels apart on the GBA's 160 pixel screen; here a square this many design pixels.
const CELL: f32 = 92.;
/// Gaps between the parts.
const GAP: f32 = 18.;
const CELL_PAD: f32 = 6.;
/// The GBA's picture is drawn this many screen pixels to one of its own, and this far from the top (the 1280 by 720 screen).
const PICTURE_SCALE: f32 = 4.;
const PICTURE_TOP: f32 = 14.;
/// How far the Clefairy discs are across.
const FAIRY: f32 = 120.;

#[derive(Resource, Default)]
pub(super) struct SlotDraw {
    root: Option<Entity>,
    drawn: Option<String>,
    /// The QUIT? question's cursor: YES to start with.
    quit_yes: bool,
    /// FireRed's slot machine pictures (assets/battle/slot_machine.json, made by Setup from the player's own file); None until looked
    /// for, and when Setup has not made them the screen is the words box below.
    art: Option<Arc<Art>>,
    art_tried: bool,
    /// The machine's frames run so far (the GBA's tasks count in frames: the win's flash and CLEFAIRY's animation start from here).
    frames: u32,
    flash_from: Option<u32>,
    clefairy_from: u32,
    clefairy_mood: Option<Clefairy>,
}

/// The keys of a frame as the machine reads them (the first frame of an update gets the new presses, the rest only the held A).
fn presses(keys: &ButtonInput<KeyCode>, quit_yes: bool) -> Keys {
    let any = |list: &[KeyCode]| list.iter().any(|k| keys.just_pressed(*k));
    Keys {
        down: any(&[KeyCode::ArrowDown, KeyCode::KeyS]),
        up: any(&[KeyCode::ArrowUp, KeyCode::KeyW]),
        left: any(&[KeyCode::ArrowLeft, KeyCode::KeyA]),
        right: any(&[KeyCode::ArrowRight, KeyCode::KeyD]),
        r: any(&[KeyCode::KeyR]),
        a: any(&[KeyCode::Space]),
        b: any(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape]),
        start: any(&[KeyCode::Enter]),
        a_held: keys.pressed(KeyCode::Space),
        quit_yes,
    }
}

/// Two sets of presses as one (a press is a press if either has it).
fn merge(a: Keys, b: Keys) -> Keys {
    Keys {
        down: a.down || b.down,
        up: a.up || b.up,
        left: a.left || b.left,
        right: a.right || b.right,
        r: a.r || b.r,
        a: a.a || b.a,
        b: a.b || b.b,
        start: a.start || b.start,
        a_held: b.a_held,
        quit_yes: b.quit_yes,
    }
}

/// Before the field's update: sixty frames a second of the machine, with the player's keys; the mouse is free while it is open.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut field: ResMut<Field>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut sound: ResMut<SoundPlayer>,
    mut prefs: ResMut<Preferences>,
    mut cursor: Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
    mut owed: Local<f64>,
    mut pending: Local<Keys>,
    mut screen: ResMut<SlotDraw>,
    mut was_captured: Local<Option<bool>>,
) {
    if field.slots.is_none() {
        if let Some(was) = was_captured.take() {
            prefs.captured = was;
        }
        *owed = 0.;
        *pending = Keys::default();
        return;
    }
    if was_captured.is_none() {
        *was_captured = Some(prefs.captured);
    }
    prefs.captured = false;
    cursor.visible = true;
    cursor.grab_mode = bevy::window::CursorGrabMode::None;
    *owed += f64::from(time.delta_secs()) * firered_native_prototype::TICK_HZ;
    // A press is kept until a frame of the machine reads it: an update that owes no frame must not lose it.
    *pending = merge(*pending, presses(&keys, screen.quit_yes));
    let mut first = true;
    // At most a few frames a call, so a stall does not play the machine through by itself.
    let mut budget = 6;
    while *owed >= 1. && budget > 0 {
        *owed -= 1.;
        budget -= 1;
        let Some(game) = field.slots.as_mut() else { break };
        let asked_before = game.asking_quit;
        let mut frame = if first { std::mem::take(&mut *pending) } else { Keys { a_held: keys.pressed(KeyCode::Space), quit_yes: screen.quit_yes, ..Default::default() } };
        // The QUIT? question's cursor: YES to start with, the arrows move it.
        if game.asking_quit && first {
            if frame.up || frame.left {
                screen.quit_yes = true;
            } else if frame.down || frame.right {
                screen.quit_yes = false;
            }
            frame.quit_yes = screen.quit_yes;
        }
        first = false;
        game.step(frame, &mut session.state);
        if std::mem::take(&mut game.played) {
            session.departure.played_slots = true;
        }
        screen.frames += 1;
        if game.asking_quit && !asked_before {
            screen.quit_yes = true;
        }
        for s in std::mem::take(&mut game.sounds) {
            match s {
                Sound::Bet => sound.sounds.effect("SE_RS_SHOP"),
                Sound::Stop => sound.sounds.effect("SE_CONTEST_PLACE"),
                Sound::Pin => sound.sounds.effect("SE_PIN"),
                Sound::Window => sound.sounds.effect("SE_WIN_OPEN"),
                Sound::Fanfare { jackpot } => {
                    let name = if jackpot { "MUS_SLOTS_JACKPOT" } else { "MUS_SLOTS_WIN" };
                    if let Some(song) = firered_native_prototype::sound::song_number(name) {
                        sound.sounds.fanfare(song);
                    }
                }
            }
        }
        if game.done {
            field.slots = None;
            break;
        }
    }
}

/// A word for each icon on the reel (FireRed's art: SLOWPOKE, VOLTORB and STARYU belong to LeafGreen).
fn icon_word(icon: u8) -> &'static str {
    match icon {
        slots::ICON_7 => "7",
        slots::ICON_ROCKET => "ROCKET",
        slots::ICON_PIKACHU => "PIKACHU",
        slots::ICON_PSYDUCK => "PSYDUCK",
        slots::ICON_CHERRIES => "CHERRIES",
        slots::ICON_MAGNEMITE => "MAGNEMITE",
        _ => "SHELLDER",
    }
}

/// One icon's cell: its colour, its word and the type it is set in.
fn cell(p: &mut ChildSpawnerCommands, kit: &Kit, icon: u8) {
    let (fill, ink, style) = match icon {
        slots::ICON_7 => (t::PAPER, t::HP_LOW, t::DETAIL_NAME),
        slots::ICON_ROCKET => (t::INK, t::HP_LOW_TOP, t::BODY_SMALL),
        slots::ICON_PIKACHU => (t::GOLD, t::INK, t::BODY_SMALL),
        slots::ICON_PSYDUCK => (t::SKY_2, t::INK, t::BODY_SMALL),
        slots::ICON_CHERRIES => (t::PAPER, t::HP_LOW, t::BODY_SMALL),
        slots::ICON_MAGNEMITE => (t::SLATE, t::ON_ACCENT, t::BODY_SMALL),
        _ => (t::TEAL, t::ON_ACCENT, t::BODY_SMALL),
    };
    p.spawn((
        Node {
            width: px(CELL),
            height: px(CELL),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(fill),
        BorderRadius::all(px(t::PANEL_RADIUS / 2.)),
    ))
    .with_children(|c| {
        if icon == slots::ICON_CHERRIES {
            c.spawn(Node { column_gap: px(CELL_PAD), ..default() }).with_children(|r| {
                for _ in 0..2 {
                    r.spawn((Node { width: px(CELL / 4.), height: px(CELL / 4.), ..default() }, BackgroundColor(t::HP_LOW), BorderRadius::MAX));
                }
            });
        }
        c.spawn(kit.text(style, icon_word(icon), ink));
    });
}

/// Everything the screen shows, so a frame that shows the same is not built again.
#[derive(Clone, Debug, PartialEq)]
struct View {
    reels: [(i16, i16); slots::NUM_REELS],
    bet: u16,
    coins: u16,
    payout: u16,
    lit: [bool; slots::NUM_MATCH_LINES],
    won: [bool; slots::NUM_MATCH_LINES],
    flashing: bool,
    flash_on: bool,
    clefairy: Clefairy,
    help: u32,
    quit: Option<bool>,
    out_of_coins: bool,
    machine: usize,
    pressed: [bool; slots::NUM_REELS],
    task: Task,
}

/// The line names the wager lights (sLineStateTileIdxs order: tl-br, top, middle, bottom, bl-tr).
const LINES: [&str; slots::NUM_MATCH_LINES] = ["DIAGONAL", "TOP", "MIDDLE", "BOTTOM", "DIAGONAL"];

/// FireRed's combos, from the payout table (sPayoutTable): what each pays.
fn combos() -> Vec<(String, u16)> {
    let t = slots::PAYOUT_TABLE;
    vec![
        ("7 7 7".into(), t[slots::PAYOUT_7]),
        ("ROCKET x3".into(), t[slots::PAYOUT_ROCKET]),
        ("PIKACHU or PSYDUCK x3".into(), t[slots::PAYOUT_PIKAPSY]),
        ("MAGNEMITE or SHELLDER x3".into(), t[slots::PAYOUT_MAGSHELL]),
        ("CHERRIES, reels 1 and 2".into(), t[slots::PAYOUT_CHERRIES3]),
        ("CHERRIES, reel 1".into(), t[slots::PAYOUT_CHERRIES2]),
    ]
}

/// Draws the machine over the field; builds again only when what it shows changes.
pub(super) fn draw(mut c: Commands, mut d: ResMut<SlotDraw>, mut images: ResMut<Assets<Image>>, field: Res<Field>, session: Res<Session>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>, time: Res<Time<Real>>) {
    let Some(game) = field.slots.as_ref() else {
        if let Some(root) = d.root.take() {
            c.entity(root).despawn();
        }
        d.drawn = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let m = &game.machine;
    let view = View {
        reels: [(m.reel_pos[0], m.reel_subpixel[0]), (m.reel_pos[1], m.reel_subpixel[1]), (m.reel_pos[2], m.reel_subpixel[2])],
        bet: m.bet,
        coins: session.state.coins,
        payout: m.payout,
        lit: game.lit_lines(),
        won: m.win_flags,
        flashing: game.flashing,
        flash_on: (time.elapsed_secs() * 4.) as u32 % 2 == 0,
        clefairy: game.clefairy,
        help: game.help,
        quit: game.asking_quit.then_some(d.quit_yes),
        out_of_coins: game.out_of_coins,
        machine: m.machine_idx,
        pressed: game.pressed,
        task: game.task,
    };
    if !d.art_tried {
        d.art_tried = true;
        d.art = Art::load(&super::models::asset_root()).map(Arc::new);
    }
    // The animations start when the machine starts them: a win's flash, CLEFAIRY's mood.
    let frames = d.frames;
    match (game.flashing, d.flash_from) {
        (true, None) => d.flash_from = Some(frames),
        (false, Some(_)) => d.flash_from = None,
        _ => {}
    }
    if d.clefairy_mood != Some(game.clefairy) {
        d.clefairy_mood = Some(game.clefairy);
        d.clefairy_from = frames;
    }
    let scene = Scene {
        reel_pos: m.reel_pos,
        reel_sub: m.reel_subpixel,
        coins: session.state.coins,
        payout: m.payout,
        lit: game.lit_lines(),
        won: m.win_flags,
        flash: d.flash_from.map(|from| frames - from),
        pressed: game.pressed,
        clefairy: game.clefairy,
        clefairy_frames: frames - d.clefairy_from,
        help: game.help,
    };
    let signature = if d.art.is_some() { format!("{scene:?} {:?} {} {:?}", view.quit, view.out_of_coins, view.task) } else { format!("{view:?}") };
    if d.drawn.as_ref() == Some(&signature) {
        return;
    }
    if let Some(root) = d.root.take() {
        c.entity(root).despawn();
    }
    d.drawn = Some(signature);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    // The GBA's own picture (slot_art.rs), whole to the screen: each of its pixels a whole number of the screen's, sharp.
    let picture = d.art.as_ref().map(|art| {
        let mut image = Image::new(
            Extent3d { width: slot_art::W as u32, height: slot_art::H as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            slot_art::render(art, &scene),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::nearest();
        images.add(image)
    });
    let root = c
        .spawn((Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() }, GlobalZIndex(t::MENU_Z)))
        .with_children(|root| {
            parts::screen_backdrop(root);
            if let Some(handle) = &picture {
                root.spawn(Node { position_type: PositionType::Absolute, top: px(PICTURE_TOP), width: percent(100.), justify_content: JustifyContent::Center, ..default() }).with_children(|row| {
                    row.spawn((ImageNode::new(handle.clone()), Node { width: px(slot_art::W as f32 * PICTURE_SCALE), height: px(slot_art::H as f32 * PICTURE_SCALE), ..default() }));
                });
            } else {
            parts::header(root, &kit, Accent::Flame, Icon::Coin, "SLOT MACHINE", |r| {
                parts::info_chip(r, &kit, Icon::Coin, &format!("{} COINS", view.coins), None);
                parts::info_chip(r, &kit, Icon::Coin, &format!("PAYOUT {}", view.payout), None);
            });
            // The machine: a Clefairy on each side, the three reels between them.
            root.spawn(Node { flex_grow: 1., align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: px(GAP * 2.), ..default() }).with_children(|row| {
                fairy(row, &kit, view.clefairy);
                parts::panel(row, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(GAP), align_items: AlignItems::Center, ..default() }, |panel| {
                    panel.spawn(Node { column_gap: px(GAP), ..default() }).with_children(|reels| {
                        for (reel, (pos, sub)) in view.reels.iter().enumerate() {
                            reels
                                .spawn((
                                    Node { width: px(CELL), height: px(CELL * 3.), overflow: Overflow::clip(), flex_direction: FlexDirection::Column, ..default() },
                                    BackgroundColor(if view.pressed[reel] { t::PAPER_2 } else { t::TRACK }),
                                ))
                                .with_children(|window| {
                                    // Five cells, the window shows the middle three: one above and one below wait out of sight.
                                    // The reel moves a third of a cell for each of the GBA's three steps between two icons.
                                    window
                                        .spawn(Node {
                                            flex_direction: FlexDirection::Column,
                                            position_type: PositionType::Absolute,
                                            top: px(-CELL + f32::from(*sub) * CELL / 3.),
                                            ..default()
                                        })
                                        .with_children(|col| {
                                            for j in 0..5i16 {
                                                cell(col, &kit, slots::REEL_ICONS[reel][(pos + j).rem_euclid(slots::REEL_LENGTH) as usize]);
                                            }
                                        });
                                });
                        }
                    });
                    // The wager's lines: lit as the bet is (SetLineStatesByBet); a winning one flashes.
                    panel.spawn(Node { column_gap: px(CELL_PAD), ..default() }).with_children(|lines| {
                        for (i, name) in LINES.iter().enumerate() {
                            let (fill, ink) = if view.flashing && view.won[i] {
                                if view.flash_on { (t::GOLD, t::INK) } else { (t::FLAME, t::ON_ACCENT) }
                            } else if view.lit[i] {
                                (t::LEAF, t::ON_ACCENT)
                            } else {
                                (t::TRACK, t::INK_SOFT)
                            };
                            lines
                                .spawn((Node { padding: UiRect::horizontal(px(t::TAB_PAD)), height: px(t::TAB_H), align_items: AlignItems::Center, ..default() }, BackgroundColor(fill), BorderRadius::MAX))
                                .with_child(kit.text(t::BODY_SMALL, *name, ink));
                        }
                    });
                    panel.spawn(kit.text(t::BODY, format!("MACHINE {}   BET {}", view.machine + 1, view.bet), t::INK));
                });
                fairy(row, &kit, view.clefairy);
            });
            // The COMBOS window (right arrow), as the GBA slides it in over the reels.
            if view.help > 0 {
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
                    .with_children(|c| {
                        parts::panel(c, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(CELL_PAD), ..default() }, |p| {
                            p.spawn(kit.text(t::TITLE, "COMBOS", t::INK));
                            for (what, pays) in combos() {
                                p.spawn(kit.text(t::BODY, format!("{what}: {pays}"), t::INK));
                            }
                            p.spawn(kit.text(t::BODY_SMALL, "Per line. A bet of 2 plays the top and bottom rows, 3 the diagonals.", t::INK_SOFT));
                        });
                    });
            }
            }
            // The question and the lines FireRed's machine says (gString_QuitPlaying, gString_OutOfCoins).
            if let Some(yes) = view.quit {
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
                    .with_children(|c| parts::dialog(c, &kit, "Quit playing?", yes, None, Accent::Flame));
            }
            if view.out_of_coins {
                root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), bottom: px(t::TEXT_BOX_BOTTOM), justify_content: JustifyContent::Center, ..default() })
                    .with_children(|c| parts::text_box(c, &kit, None, "You've run out of COINS.\nGame over!", t::TEXT_BOX_W, None));
            }
            let items: Vec<(&str, &str)> = match view.task {
                Task::Help => vec![("Left", "CLOSE")],
                Task::ConfirmExit => vec![("Space", "CHOOSE"), ("Shift", "NO")],
                Task::WinPayout => vec![("Enter", "TAKE ALL"), ("Space", "FASTER")],
                Task::NoCoins => vec![("Space", "LEAVE")],
                _ => vec![("Right", "COMBOS"), ("S", "BET 1"), ("R", "BET 3"), ("Space", "PLAY / STOP"), ("Shift", "EXIT")],
            };
            parts::prompt_bar(root, &kit, &items);
        })
        .id();
    d.root = Some(root);
}

/// One of the two Clefairy (FireRed's art is a sprite; here a disc with the mood in a word).
fn fairy(p: &mut ChildSpawnerCommands, kit: &Kit, mood: Clefairy) {
    let (word, fill) = match mood {
        Clefairy::Neutral => ("CLEFAIRY", t::DISC_EDGE),
        Clefairy::Spinning => ("(spinning)", t::SKY_2),
        Clefairy::Payout => ("(dancing)", t::GOLD),
        Clefairy::Lose => ("(oh no)", t::FAINTED_DISC),
    };
    p.spawn((
        Node { width: px(FAIRY), height: px(FAIRY), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(fill),
        BorderRadius::MAX,
    ))
    .with_child(kit.text(t::BODY_SMALL, word, t::INK));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon of the reels has a cell word, and the combos list is the payout table's (so a change to the table changes the
    /// window): the six rows, the best first.
    #[test]
    fn the_combos_window_reads_the_payout_table() {
        let c = combos();
        assert_eq!(c.len(), 6);
        assert_eq!(c[0], ("7 7 7".to_string(), 300));
        assert!(c.windows(2).all(|w| w[0].1 >= w[1].1));
        for reel in &slots::REEL_ICONS {
            for icon in reel {
                assert!(!icon_word(*icon).is_empty());
            }
        }
    }
}
