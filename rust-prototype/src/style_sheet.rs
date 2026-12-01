//! `--style-sheet <dir>` (BL-2976, step L1 of the menu look, design BL-2961-menu-ui.md), hidden and silent:
//! builds every menu part in every state on one tall sheet, and the start menu over Route 1 with a team of
//! six, and saves pictures of both at the 720p layout and at twice that (2560-wide):
//! `style-sheet-720.png` (1280x2160), `style-sheet-1440.png` (2560x4320), `start-menu-720.png` (1280x720),
//! `start-menu-1440.png` (2560x1440), and `style-sheet.json` (what was drawn, any error). The team is made
//! by the game's own Pokémon creation and levelled by experience, as a save holds it.
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, CardInfo, CardState, Gender, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{Simulation, models, persistence, portraits};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::PrimaryWindow;
use firered_native_prototype::Cell;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Starter,
    /// The team's portraits being drawn (portraits.rs).
    Portraits,
    Sheet,
    Menu,
    /// Wide and long kinds' portraits (whole, never cut by the picture's edge).
    WidePortraits,
    Wide,
    /// `--style-all-portraits`: every kind's portrait, six at a time (BL-3112), then the run ends.
    AllPortraits,
    /// `--style-dex a,b,c`: the POKeDEX's live model of each kind named, as its own picture (BL-3112).
    Dex,
    Done,
}

/// The every-kind portrait check (BL-3112): which kinds are left, what came out.
#[derive(Default)]
struct AllKinds {
    kinds: Vec<String>,
    /// The first kind of the batch being drawn.
    next: usize,
    batch: Vec<String>,
    /// Kinds whose final picture had nothing drawn; whose model never appeared; whose picture touches its edge.
    empty: Vec<String>,
    missing: Vec<String>,
    edge: Vec<String>,
    /// Every final picture (RGBA8, `portraits::SIZE` square) in Pokedex order, for the contact sheet.
    pictures: Vec<(String, Vec<u8>)>,
}

/// Kinds drawn at once (the six team slots).
const BATCH: usize = 6;
/// Contact sheet: cells this many pixels square, this many across.
const CELL: u32 = 128;
const ACROSS: u32 = 13;

#[derive(Resource, Default)]
pub(super) struct StyleSheet {
    dir: Option<PathBuf>,
    stage: Stage,
    /// Which size within the stage (0: 720p layout, 1: twice that), and frames since it was set.
    size: usize,
    frames: u32,
    root: Option<Entity>,
    /// `--mock-colours`: the mock-up's own accent colours, for comparison with the corrected ones.
    mock: bool,
    pictures: Vec<String>,
    notes: Vec<String>,
    /// `--style-all-portraits` (BL-3112).
    all: Option<AllKinds>,
    /// `--style-dex` (BL-3112): the kinds whose POKeDEX live model is pictured, the one being pictured, and what came out.
    dex: Vec<String>,
    dex_at: usize,
    dex_ready: Option<u32>,
    /// The frame the model's own check of its view was done (FT-9's proof).
    dex_checked: Option<u32>,
    dex_notes: Vec<serde_json::Value>,
}

impl StyleSheet {
    /// This run is the style sheet (it draws its own portraits).
    pub fn active(&self) -> bool {
        self.dir.is_some()
    }
    pub fn new(dir: Option<PathBuf>) -> Self {
        let all = std::env::args().any(|a| a == "--style-all-portraits").then(AllKinds::default);
        let args: Vec<String> = std::env::args().collect();
        let dex = args.iter().position(|a| a == "--style-dex").and_then(|i| args.get(i + 1)).map(|v| v.split(',').map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()).collect()).unwrap_or_default();
        Self { dir, mock: std::env::args().any(|a| a == "--mock-colours"), all, dex, ..default() }
    }
}

/// The marker on everything this mode draws.
#[derive(Component)]
pub(super) struct SheetRoot;

/// Window sizes per stage (720p layout, then twice it).
const SHEET_SIZES: [(u32, u32); 2] = [(1280, 2700), (2560, 5400)];
/// Seconds to wait for the portraits before drawing without them (noted in the result).
const PORTRAIT_WAIT: u32 = 1800;
const MENU_SIZES: [(u32, u32); 2] = [(1280, 720), (2560, 1440)];
/// Frames to let a new window size and its layout settle before the picture, then to save it.
const SETTLE: u32 = 30;
const SAVE_WAIT: u32 = 20;

/// The start menu's entries in FireRed's order, with icon and icon accent.
const ENTRIES: [(&str, Icon, Accent); 7] = [
    ("POKéDEX", Icon::Pokedex, Accent::Leaf),
    ("POKéMON", Icon::Pokemon, Accent::Flame),
    ("BAG", Icon::Bag, Accent::Sky),
    (firered_native_prototype::core::DEFAULT_PLAYER_NAME, Icon::Trainer, Accent::Gold),
    ("SAVE", Icon::Save, Accent::Teal),
    ("OPTION", Icon::Options, Accent::Slate),
    ("EXIT", Icon::Exit, Accent::Flame),
];

/// FireRed's help sentence for POKéMON (the highlighted entry in the picture).
const HELP_POKEMON: &str = "Check and organize POKéMON that are traveling with you in your party.";

/// Saves a still picture from its CPU copy.
fn save_picture(images: &Assets<Image>, handle: &Handle<Image>, path: &std::path::Path) {
    if let Some(img) = images.get(handle) {
        if let Ok(picture) = img.clone().try_into_dynamic() {
            let _ = picture.to_rgba8().save(path);
        }
    }
}

/// Saves an RGBA8 picture (sRGB) as a PNG.
fn save_rgba(data: &[u8], width: u32, height: u32, path: &std::path::Path) {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let img = Image::new(size, TextureDimension::D2, data.to_vec(), TextureFormat::Rgba8UnormSrgb, bevy::asset::RenderAssetUsages::MAIN_WORLD);
    if let Ok(picture) = img.try_into_dynamic() {
        let _ = picture.to_rgba8().save(path);
    }
}

/// Every kind's portrait on one sheet (BL-3112), `CELL` px cells over a dark ground so a clear picture shows
/// as an empty cell, in Pokedex order, `ACROSS` to a row. Each 512 px picture is averaged down, 4 by 4.
fn contact_sheet(pictures: &[(String, Vec<u8>)], path: &std::path::Path) {
    let size = portraits::SIZE;
    let step = size / CELL;
    let rows = (pictures.len() as u32).div_ceil(ACROSS).max(1);
    let (w, h) = (ACROSS * CELL, rows * CELL);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for (n, (_, data)) in pictures.iter().enumerate() {
        let (cx, cy) = ((n as u32 % ACROSS) * CELL, (n as u32 / ACROSS) * CELL);
        // A ground that alternates by cell, so neighbouring cells are told apart.
        let ground: [f32; 3] = if (n as u32 % ACROSS + n as u32 / ACROSS) % 2 == 0 { [40., 48., 58.] } else { [52., 60., 72.] };
        for y in 0..CELL {
            for x in 0..CELL {
                let mut sum = [0f32; 4];
                if data.len() == (size * size * 4) as usize {
                    for dy in 0..step {
                        for dx in 0..step {
                            let at = (((y * step + dy) * size + x * step + dx) * 4) as usize;
                            let a = f32::from(data[at + 3]) / 255.;
                            for k in 0..3 {
                                sum[k] += f32::from(data[at + k]) * a;
                            }
                            sum[3] += a;
                        }
                    }
                }
                let cover = sum[3] / (step * step) as f32;
                let at = (((cy + y) * w + cx + x) * 4) as usize;
                for k in 0..3 {
                    out[at + k] = (sum[k] / (step * step) as f32 + ground[k] * (1. - cover)).round().clamp(0., 255.) as u8;
                }
                out[at + 3] = 255;
            }
        }
    }
    save_rgba(&out, w, h, path);
}

/// FT-9's check of one kind's POKeDEX view over its measured motion (dex_model.rs: every moment's box of drawn pixels
/// in the shown view): how many moments are cut by the edge or empty, how far the motion's box is off centre (share of
/// the picture), and how much of the picture's side the motion's box and each moment fill.
fn dex_check(key: &str, file: &str, checked: &[Option<[u32; 4]>]) -> serde_json::Value {
    let size = portraits::SIZE as f32;
    let cut = checked.iter().filter(|b| b.is_none_or(portraits::at_edge)).count();
    let empty_at: Vec<usize> = (0..checked.len()).filter(|k| checked[*k].is_none()).collect();
    let edge_at: Vec<usize> = (0..checked.len()).filter(|k| checked[*k].is_some_and(portraits::at_edge)).collect();
    let union = checked.iter().fold(None, |u, b| portraits::merge_box(u, *b));
    let side = |b: [u32; 4]| (b[2] - b[0]).max(b[3] - b[1]) as f32 / size;
    let (off, fill) = union.map_or((1., 0.), |u| {
        let c = Vec2::new((u[0] + u[2]) as f32, (u[1] + u[3]) as f32) / 2.;
        ((c - Vec2::splat(size / 2.)).length() / size, side(u))
    });
    let mut each: Vec<f32> = checked.iter().flatten().map(|b| side(*b)).collect();
    each.sort_by(f32::total_cmp);
    let r = |v: f32| (f64::from(v) * 1000.).round() / 1000.;
    serde_json::json!({
        "kind": key, "picture": file, "moments": checked.len(), "cut_moments": cut, "empty_at": empty_at, "edge_at": edge_at,
        "off_centre": r(off), "fill": r(fill),
        "fill_each_min": each.first().map(|v| r(*v)), "fill_each_median": each.get(each.len() / 2).map(|v| r(*v)),
        "box": union,
    })
}

/// Wide and long kinds, to see once that a portrait holds the whole Pokémon.
const WIDE: [&str; 4] = ["BUTTERFREE", "ONIX", "GYARADOS", "DRAGONITE"];

/// The wide and long kinds as cards and on big discs, over the screen backdrop.
fn spawn_wide(c: &mut Commands, kit: &Kit, pictures: &[Portrait]) -> Entity {
    c.spawn((SheetRoot, full_screen(), GlobalZIndex(t::MENU_Z)))
        .with_children(|root| {
            parts::screen_backdrop(root);
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(t::MARGIN),
                right: px(t::MARGIN),
                top: px(t::MARGIN / 2.),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::SHEET_SECTION_GAP),
                ..default()
            })
            .with_children(|col| {
                section(col, kit, "Portraits of wide and long kinds: whole, smaller in the disc, never cut", |r| {
                    for (i, name) in WIDE.iter().enumerate() {
                        let info = CardInfo { name: (*name).into(), level: 30, hp: 90, max_hp: 90, gender: None, status: None, portrait: pictures.get(i).cloned(), tag: None };
                        parts::card(r, kit, &info, CardState::Normal, Accent::Flame);
                    }
                });
                section(col, kit, "The same on the big disc", |r| {
                    for i in 0..WIDE.len() {
                        parts::big_disc(r, kit, pictures.get(i).cloned());
                    }
                });
            });
        })
        .id()
}

/// The picture's money (mock-up 1).
const SAMPLE_MONEY: u32 = 1240;

/// The team of the picture: kind, level, HP share (of max), status, gender.
const TEAM: [(&str, u8, f32, Option<&str>, Option<Gender>); 6] = [
    ("CHARMANDER", 14, 1.0, None, Some(Gender::Male)),
    ("PIDGEY", 9, 0.46, None, None),
    ("PIKACHU", 8, 0.78, Some("PSN"), None),
    ("BUTTERFREE", 10, 0.16, None, Some(Gender::Female)),
    ("RATTATA", 7, 1.0, None, None),
    ("MANKEY", 6, 0.0, None, None),
];

/// The team's kinds: TEAM's, or up to six named with the hidden `--style-team a,b,c,d,e,f` (lower-case keys, as
/// the models are named), so the portraits of every kind can be drawn six at a time (BL-3106).
fn team_kinds() -> Vec<String> {
    let args: Vec<String> = std::env::args().collect();
    let named = args.iter().position(|a| a == "--style-team").and_then(|i| args.get(i + 1)).map(|v| v.split(',').map(|k| k.trim().to_uppercase()).filter(|k| !k.is_empty()).take(6).collect::<Vec<_>>());
    named.filter(|k| !k.is_empty()).unwrap_or_else(|| TEAM.iter().map(|e| e.0.to_string()).collect())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sheet: ResMut<StyleSheet>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
    (mut portraits, catalog, mut images, parts_q): (ResMut<portraits::Portraits>, Option<Res<models::Catalog>>, ResMut<Assets<Image>>, Query<Entity, With<portraits::PortraitPart>>),
    mut roots: Query<(&mut Visibility, Has<ImageNode>), (With<Node>, Without<ChildOf>, Without<SheetRoot>)>,
    server: Res<AssetServer>,
    (mut dex, mut live): (ResMut<super::pokedex_screen::PokedexScreen>, ResMut<super::dex_model::DexModel>),
) {
    let sheet = &mut *sheet;
    let Some(dir) = sheet.dir.clone() else { return };
    if sheet.stage == Stage::Done {
        return;
    }
    keys.release(KeyCode::Digit1);
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let kit = Kit { fonts: &fonts, icons: &icons, mock: sheet.mock };
    sheet.frames += 1;
    // Only this mode's pictures and the 3D scene: the game's own text box and panels are hidden.
    if matches!(sheet.stage, Stage::Sheet | Stage::Menu) {
        for (mut v, scene) in &mut roots {
            if !scene && *v != Visibility::Hidden {
                *v = Visibility::Hidden;
            }
        }
    }
    let mut set_size = |size: (u32, u32)| {
        if let Ok(mut w) = windows.single_mut() {
            w.resolution.set(size.0 as f32, size.1 as f32);
        }
    };
    match sheet.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sheet.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            std::fs::create_dir_all(&dir).ok();
            if let Err(e) = make_team(&mut session) {
                sheet.notes.push(format!("team: {e}"));
            }
            s.place("route1", Cell(10, 6), Some(Cell(10, 5)));
            let Some(catalog) = catalog else { return };
            if let Some(all) = sheet.all.as_mut() {
                all.kinds = catalog.pokemon_keys();
                all.batch = all.kinds.iter().take(BATCH).cloned().collect();
                portraits.draw(&mut c, &mut images, &server, &catalog, &all.batch, &parts_q);
                sheet.stage = Stage::AllPortraits;
                sheet.frames = 0;
                return;
            }
            if !sheet.dex.is_empty() {
                sheet.stage = Stage::Dex;
                sheet.frames = 0;
                return;
            }
            let keys: Vec<String> = team_kinds().iter().map(|k| firered_native_prototype::battle::kind_key_of(k)).collect();
            portraits.draw(&mut c, &mut images, &server, &catalog, &keys, &parts_q);
            sheet.stage = Stage::Portraits;
            sheet.frames = 0;
        }
        Stage::AllPortraits => {
            let Some(catalog) = catalog else { return };
            let Some(all) = sheet.all.as_mut() else { return };
            // A model that never appeared is given up by portraits.rs: the batch is drawn again without it.
            if portraits.redraw {
                portraits.draw(&mut c, &mut images, &server, &catalog, &all.batch, &parts_q);
                return;
            }
            if !portraits.done && sheet.frames < PORTRAIT_WAIT {
                return;
            }
            let lines: Vec<String> = portraits.framing.clone();
            sheet.notes.extend(lines.iter().map(|f| format!("portrait framing: {f}")));
            let pics = std::fs::create_dir_all(dir.join("portraits")).is_ok();
            for (i, key) in all.batch.iter().enumerate() {
                let (_, first, blank) = portraits.first_pass(i);
                let whole = (portraits::SIZE * portraits::SIZE * 4) as usize;
                let picture = portraits.images.get(i).and_then(|h| images.get(h)).filter(|_| portraits.done).and_then(|img| img.data.clone()).filter(|d| d.len() == whole);
                let n = all.pictures.len() + 1;
                if pics {
                    if let Some(first) = first {
                        save_rgba(first, portraits::SIZE, portraits::SIZE, &dir.join(format!("portraits/{n:03}-{key}-first.png")));
                    }
                    if let Some(p) = &picture {
                        save_rgba(p, portraits::SIZE, portraits::SIZE, &dir.join(format!("portraits/{n:03}-{key}.png")));
                    }
                }
                if picture.is_none() || portraits.failed.contains(key) {
                    all.missing.push(key.clone());
                } else if blank {
                    all.empty.push(key.clone());
                } else if lines.iter().any(|l| l.starts_with(&format!("{key}: final")) && l.contains("TOUCHES THE EDGE")) {
                    all.edge.push(key.clone());
                }
                all.pictures.push((key.clone(), picture.unwrap_or_default()));
            }
            all.next += all.batch.len();
            sheet.frames = 0;
            if all.next < all.kinds.len() {
                all.batch = all.kinds.iter().skip(all.next).take(BATCH).cloned().collect();
                portraits.draw(&mut c, &mut images, &server, &catalog, &all.batch, &parts_q);
                return;
            }
            contact_sheet(&all.pictures, &dir.join("all-portraits.png"));
            let passed = all.kinds.len() == all.pictures.len() && all.empty.is_empty() && all.missing.is_empty() && all.edge.is_empty();
            let json = serde_json::json!({
                "passed": passed,
                "kinds": all.kinds.len(),
                "drawn": all.pictures.len() - all.empty.len() - all.missing.len(),
                "empty": all.empty,
                "missing": all.missing,
                "touching_the_edge": all.edge,
                "contact_sheet": format!("all-portraits.png: {} cells of {CELL} px, {ACROSS} across, in Pokedex order", all.pictures.len()),
                "notes": sheet.notes,
            });
            let text = serde_json::to_string_pretty(&json).unwrap_or_default();
            let _ = super::smoke_report::write(dir.join("all-portraits.json"), &text);
            // The runner's result file (tools/run-smoke.ps1 -Mode style-sheet), beside the exe.
            let base = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf)).unwrap_or_default();
            let _ = super::smoke_report::write(base.join("style-sheet-result.json"), &text);
            println!("all portraits: {} kinds, {} empty, {} missing, {} touching the edge", all.kinds.len(), all.empty.len(), all.missing.len(), all.edge.len());
            if !sheet.dex.is_empty() {
                sheet.stage = Stage::Dex;
                return;
            }
            sheet.stage = Stage::Done;
            exit.write(AppExit::Success);
        }
        // The POKeDEX open on each kind named, caught, until its live model is framed (dex_model.rs); then, 30 frames
        // on, its picture is saved as dex-<kind>.png and the next kind follows. dex-models.json says what came out.
        Stage::Dex => {
            const SETTLE_DEX: u32 = 30;
            const GIVE_UP: u32 = 2400;
            let Some(key) = sheet.dex.get(sheet.dex_at).cloned() else {
                dex.open = false;
                let json = serde_json::json!({ "kinds": sheet.dex, "notes": sheet.dex_notes });
                let _ = super::smoke_report::write(dir.join("dex-models.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
                println!("dex models: {} kinds, {} cut, {} off centre, {} outside 0.6..0.9", sheet.dex_notes.len(), sheet.dex_notes.iter().filter(|n| n["cut_moments"].as_u64().unwrap_or(1) > 0).count(), sheet.dex_notes.iter().filter(|n| n["off_centre"].as_f64().unwrap_or(1.) > 1. / 20.).count(), sheet.dex_notes.iter().filter(|n| { let f = n["fill"].as_f64().unwrap_or(0.); !(0.6..=0.9).contains(&f) }).count());
                sheet.stage = Stage::Done;
                exit.write(AppExit::Success);
                return;
            };
            let next = |sheet: &mut StyleSheet| {
                sheet.dex_at += 1;
                sheet.dex_ready = None;
                sheet.dex_checked = None;
                sheet.frames = 0;
            };
            let Some(id) = session.data.ids.get(&format!("SPECIES_{}", key.to_uppercase())).copied() else {
                sheet.dex_notes.push(serde_json::json!({ "kind": key, "error": "no such kind" }));
                next(sheet);
                return;
            };
            if sheet.frames == 1 {
                let number = session.data.species.get(&id).map_or(1, |s| s.dex.max(1));
                let _ = session.state.pokedex.set_seen(id, 0);
                let _ = session.state.pokedex.set_caught(id, 0);
                dex.open = true;
                dex.cursor = number as usize - 1;
                // FT-9's proof: the model's own check of the shown view over its motion (dex_model.rs).
                live.verify = true;
                return;
            }
            let Some(Portrait::Model(handle)) = live.picture(&key) else {
                if sheet.frames > GIVE_UP {
                    sheet.dex_notes.push(serde_json::json!({ "kind": key, "error": format!("the live model was not framed in {GIVE_UP} frames") }));
                    next(sheet);
                }
                return;
            };
            // Shown: the frames from opening the page to the model being drawn (FT-9: as before it, no wait).
            let shown_at = *sheet.dex_ready.get_or_insert(sheet.frames);
            // Then the model's own check over its motion (dex_model.rs), then the picture, after it turns from the front.
            if !live.checked_done {
                return;
            }
            let checked = *sheet.dex_checked.get_or_insert(sheet.frames);
            if sheet.frames == checked + SETTLE_DEX {
                let file = format!("dex-{key}.png");
                c.spawn(Screenshot::image(handle)).observe(save_to_disk(dir.join(&file)));
                let mut note = dex_check(&key, &file, &live.checked);
                note["frames_to_shown"] = serde_json::json!(shown_at.saturating_sub(1));
                note["framed_by_envelope"] = serde_json::json!(live.framed_by_envelope());
                sheet.dex_notes.push(note);
            }
            if sheet.frames >= checked + SETTLE_DEX + SAVE_WAIT {
                next(sheet);
            }
        }
        Stage::Portraits => {
            if !portraits.done && sheet.frames < PORTRAIT_WAIT {
                return;
            }
            if !portraits.done {
                sheet.notes.push("portraits: not every model was ready in time".into());
            }
            sheet.notes.extend(portraits.framing.iter().map(|f| format!("portrait framing: {f}")));
            // The portrait pictures themselves, for checking.
            for (i, img) in portraits.images.iter().enumerate() {
                save_picture(&images, img, &dir.join(format!("portrait-{i}.png")));
            }
            set_size(SHEET_SIZES[0]);
            sheet.root = Some(spawn_sheet(&mut c, &kit, &portraits.pictures()));
            sheet.stage = Stage::Sheet;
            sheet.frames = 0;
        }
        Stage::WidePortraits => {
            if !portraits.done && sheet.frames < PORTRAIT_WAIT {
                return;
            }
            if !portraits.done {
                sheet.notes.push("wide portraits: not every model was ready in time".into());
            }
            sheet.notes.extend(portraits.framing.iter().map(|f| format!("wide portrait framing: {f}")));
            // draw() adds RED after the kinds asked for (the Trainer Card's): only the four wide kinds are saved.
            for (img, name) in portraits.images.iter().zip(WIDE) {
                save_picture(&images, img, &dir.join(format!("portrait-{}.png", name.to_lowercase())));
            }
            set_size(MENU_SIZES[0]);
            sheet.root = Some(spawn_wide(&mut c, &kit, &portraits.pictures()));
            sheet.stage = Stage::Wide;
            sheet.frames = 0;
        }
        Stage::Sheet | Stage::Menu | Stage::Wide => {
            let (sizes, name) = match sheet.stage {
                Stage::Sheet => (SHEET_SIZES, "style-sheet"),
                Stage::Menu => (MENU_SIZES, "start-menu"),
                _ => (MENU_SIZES, "portraits-wide"),
            };
            if sheet.frames == SETTLE {
                let file = format!("{name}-{}{}.png", if sheet.size == 0 { 720 } else { 1440 }, if sheet.mock { "-mock-colours" } else { "" });
                c.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&file)));
                sheet.pictures.push(file);
            }
            if sheet.frames < SETTLE + SAVE_WAIT {
                return;
            }
            sheet.frames = 0;
            if sheet.size == 0 {
                sheet.size = 1;
                set_size(sizes[1]);
                return;
            }
            sheet.size = 0;
            if let Some(root) = sheet.root.take() {
                c.entity(root).despawn();
            }
            if sheet.stage == Stage::Sheet {
                set_size(MENU_SIZES[0]);
                sheet.root = Some(spawn_start_menu(&mut c, &kit, &session, &portraits.pictures()));
                sheet.stage = Stage::Menu;
            } else if sheet.stage == Stage::Menu {
                let Some(catalog) = catalog else { return };
                let keys: Vec<String> = WIDE.iter().map(|k| k.to_lowercase()).collect();
                portraits.draw(&mut c, &mut images, &server, &catalog, &keys, &parts_q);
                sheet.stage = Stage::WidePortraits;
            } else {
                let json = serde_json::json!({
                    "pictures": sheet.pictures,
                    "notes": sheet.notes,
                    "team": session.state.party.len(),
                    "error": (!session.error.is_empty()).then(|| session.error.clone()),
                });
                let _ = std::fs::write(dir.join("style-sheet.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
                println!("style sheet: {} pictures", sheet.pictures.len());
                sheet.stage = Stage::Done;
                exit.write(AppExit::Success);
            }
        }
        Stage::Done => {}
    }
}

/// The picture's team, made by the game's own Pokémon creation; levels come from experience.
fn make_team(session: &mut persistence::Session) -> Result<(), String> {
    let persistence::Session { data, state, .. } = session;
    let mut rng = firered_native_prototype::core::Rng { state: 11, calls: 0 };
    state.party.clear();
    let kinds = team_kinds();
    for (i, kind) in kinds.iter().enumerate() {
        let (_, level, share, status, _) = TEAM[i.min(TEAM.len() - 1)];
        let id = data.id(&format!("SPECIES_{kind}"))?;
        let mut m = firered_native_prototype::core::Pokemon::create(data, &mut rng, id, level, 0, None, firered_native_prototype::core::OtId::Player, 1)?;
        m.hp = (f32::from(m.stats[0]) * share).round() as u16;
        if status == Some("PSN") {
            m.status = 1 << 3;
        }
        state.party.push(m);
    }
    state.money = SAMPLE_MONEY;
    Ok(())
}

fn card_infos(session: &persistence::Session, pictures: &[Portrait]) -> Vec<CardInfo> {
    session
        .state
        .party
        .iter()
        .enumerate()
        .map(|(i, m)| CardInfo {
            name: super::battle_screen::party_name_of(&session.data, m),
            level: m.level,
            hp: m.hp,
            max_hp: m.stats[0],
            gender: TEAM.get(i).and_then(|e| e.4),
            status: if m.hp == 0 { Some("FNT") } else if m.status & (1 << 3) != 0 { Some("PSN") } else { None },
            portrait: pictures.get(i).cloned(),
            tag: None,
        })
        .collect()
}

fn full_screen() -> Node {
    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() }
}

/// A labelled section of the sheet.
fn section(p: &mut ChildSpawnerCommands, kit: &Kit, title: &str, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::SHEET_LABEL_GAP), ..default() }).with_children(|s| {
        s.spawn(kit.text(t::SHEET_LABEL, title, t::INK_SOFT));
        s.spawn(Node { flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, column_gap: px(t::SHEET_GAP), row_gap: px(t::SHEET_GAP), ..default() })
            .with_children(build);
    });
}

/// Every part in every state, on one sheet 1280 x 2160 at the 720p layout.
fn spawn_sheet(c: &mut Commands, kit: &Kit, pictures: &[Portrait]) -> Entity {
    let pic = |i: usize| pictures.get(i).cloned();
    let sample = CardInfo { name: "CHARMANDER".into(), level: 14, hp: 41, max_hp: 41, gender: Some(Gender::Male), status: None, portrait: pic(0), tag: None };
    let poisoned = CardInfo { name: "PIKACHU".into(), level: 8, hp: 18, max_hp: 23, gender: None, status: Some("PSN"), portrait: pic(2), tag: None };
    let fainted = CardInfo { name: "MANKEY".into(), level: 6, hp: 0, max_hp: 22, gender: Some(Gender::Female), status: Some("FNT"), portrait: pic(5), tag: None };
    let low = CardInfo { name: "BUTTERFREE".into(), level: 10, hp: 5, max_hp: 31, gender: Some(Gender::Female), status: None, portrait: pic(3), tag: None };
    c.spawn((SheetRoot, full_screen(), GlobalZIndex(t::MENU_Z)))
        .with_children(|root| {
            parts::screen_backdrop(root);
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(t::MARGIN),
                right: px(t::MARGIN),
                top: px(t::MARGIN / 2.),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::SHEET_SECTION_GAP),
                ..default()
            })
            .with_children(|col| {
                col.spawn(kit.text(t::TITLE, "Menu parts (BL-2961 step L1)", t::INK));
                section(col, kit, "The dim behind the start menu, over white (measured in the picture: left, middle, right)", |r| {
                    r.spawn((Node { width: px(t::SHEET_W), height: px(t::SHEET_DIM_H), ..default() }, BackgroundColor(t::UNTINTED))).with_children(parts::dim);
                });
                section(col, kit, "Party cards: normal, selected, picked up, fainted; HP above half, a fifth to half, below a fifth", |r| {
                    parts::card(r, kit, &sample, CardState::Normal, Accent::Flame);
                    parts::card(r, kit, &poisoned, CardState::Selected, Accent::Flame);
                    parts::card(r, kit, &low, CardState::PickedUp, Accent::Flame);
                    parts::card(r, kit, &fainted, CardState::Fainted, Accent::Flame);
                });
                section(col, kit, "Menu buttons: normal; selected (accent, grown 4%, moved 18 towards the centre, pointer)", |r| {
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::GAP_BUTTONS), padding: UiRect::left(px(t::SHEET_POINTER_ROOM)), ..default() })
                        .with_children(|m| {
                            for (i, (label, icon, a)) in ENTRIES.iter().enumerate().take(4) {
                                parts::menu_button(m, kit, label, *icon, *a, i == 1, Accent::Flame);
                            }
                        });
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::GAP_BUTTONS), padding: UiRect::left(px(t::SHEET_POINTER_ROOM)), ..default() })
                        .with_children(|m| {
                            for (i, (label, icon, a)) in ENTRIES.iter().enumerate().skip(4) {
                                parts::menu_button(m, kit, label, *icon, *a, i == 5, Accent::Slate);
                            }
                        });
                });
                section(col, kit, "Header bands, one accent per screen (U-7), with tabs, a count or money on the right", |r| {
                    r.spawn(Node { width: px(t::SHEET_W), flex_direction: FlexDirection::Column, row_gap: px(t::GAP_CARDS), ..default() }).with_children(|h| {
                        let on_fill = |a: Accent| if kit.mock { t::ON_ACCENT } else { a.text() };
                        parts::header(h, kit, Accent::Flame, Icon::Pokemon, "POKéMON", |x| {
                            x.spawn(kit.text(t::HEADER_INFO, "6 / 6", on_fill(Accent::Flame)));
                        });
                        parts::header(h, kit, Accent::Sky, Icon::Bag, "BAG", |x| parts::tabs(x, kit, Accent::Sky, &["ITEMS", "KEY ITEMS", "POKé BALLS"], 0, "LB", "RB"));
                        parts::header(h, kit, Accent::Leaf, Icon::Pokedex, "POKéDEX", |x| {
                            x.spawn(kit.text(t::HEADER_INFO, "SEEN 23   OWN 9", on_fill(Accent::Leaf)));
                        });
                        parts::header(h, kit, Accent::Gold, Icon::Trainer, firered_native_prototype::core::DEFAULT_PLAYER_NAME, |x| {
                            parts::info_chip(x, kit, Icon::Coin, "$1,240", None);
                        });
                        parts::header(h, kit, Accent::Teal, Icon::Save, "SAVE", |_| {});
                        parts::header(h, kit, Accent::Slate, Icon::Options, "OPTION", |x| parts::tabs(x, kit, Accent::Slate, &["GAME", "SOUND", "CONTROLS"], 1, "Q", "E"));
                    });
                });
                section(col, kit, "Panel buttons and list rows: normal and selected in each accent", |r| {
                    for a in Accent::ALL {
                        r.spawn(Node { width: px(t::SHEET_BUTTON_PAIR_W), column_gap: px(t::GAP_PANEL_BUTTONS), ..default() }).with_children(|b| {
                            parts::panel_button(b, kit, "SUMMARY", true, a);
                            parts::panel_button(b, kit, "CANCEL", false, a);
                        });
                    }
                    parts::list_row(r, kit, Icon::Potion, "POTION", "× 3", true, Accent::Sky, t::SHEET_ROW_W);
                    parts::list_row(r, kit, Icon::Ball, "POKé BALL", "× 10", false, Accent::Sky, t::SHEET_ROW_W);
                    parts::list_row(r, kit, Icon::KeyItem, "OAK'S PARCEL", "", false, Accent::Sky, t::SHEET_ROW_W);
                    parts::list_row(r, kit, Icon::Berry, "ORAN BERRY", "× 1", false, Accent::Sky, t::SHEET_ROW_W);
                    parts::list_row(r, kit, Icon::Tm, "TM28", "× 1", false, Accent::Sky, t::SHEET_ROW_W);
                    parts::list_row(r, kit, Icon::Item, "NUGGET", "× 2", false, Accent::Sky, t::SHEET_ROW_W);
                });
                section(col, kit, "Chips: place and time, money; status; gender; the eighteen types", |r| {
                    parts::info_chip(r, kit, Icon::Place, "ROUTE 1", Some("3:42"));
                    parts::info_chip(r, kit, Icon::Coin, "$1,240", None);
                    for w in ["PSN", "PAR", "SLP", "BRN", "FRZ", "FNT"] {
                        parts::status_badge(r, kit.fonts, w, t::CARD_BADGE_H);
                    }
                    parts::gender_chip(r, kit, Gender::Male);
                    parts::gender_chip(r, kit, Gender::Female);
                    for ty in 0..t::TYPE_COLOURS.len() {
                        parts::type_chip(r, kit, ty);
                    }
                });
                section(col, kit, "Bars: HP above half, a fifth to half, below a fifth; experience", |r| {
                    for (hp, max) in [(41, 41), (12, 26), (5, 31)] {
                        parts::hp_bar(r, hp, max, Some(t::SHEET_BAR_W));
                    }
                    parts::exp_bar(r, 0.62, Some(t::SHEET_BAR_W));
                });
                section(col, kit, "Big disc; dialogs (Yes / No, and Toss's how many); text box; nickname keyboard", |r| {
                    parts::big_disc(r, kit, pic(2));
                    parts::big_disc(r, kit, Some(Portrait::Item(kit.icons.get(Icon::Potion))));
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::GAP_CARDS), ..default() }).with_children(|d| {
                        parts::dialog(d, kit, "Would you like to save the game?", true, None, Accent::Teal);
                        parts::dialog(d, kit, "Toss how many POTIONS?", false, Some(2), Accent::Sky);
                    });
                    parts::text_box(r, kit, Some("MOM"), "...Right. All boys leave home someday. It said so on TV.", t::SHEET_TEXT_BOX_W, None);
                    parts::text_entry(r, kit, &super::name_entry::Entry::new("PIKA", super::name_entry::POKEMON_NAME_MAX), Accent::Flame, None);
                });
                section(col, kit, "Help line and prompt bar (controller glyphs; keyboard keys)", |r| {
                    for items in [&[("A", "OK"), ("B", "BACK"), ("X", "PARTY ORDER")][..], &[("Space", "OK"), ("Esc", "BACK"), ("T", "PARTY ORDER")][..]] {
                        r.spawn(Node { width: px(t::SHEET_W), height: px(t::SHEET_BAR_BLOCK_H), ..default() }).with_children(|b| {
                            parts::help_line(b, kit, HELP_POKEMON);
                            parts::prompt_bar(b, kit, items);
                        });
                    }
                });
            });
        })
        .id()
}

/// The start menu over the game, as mock-up 1: chips, the party, the column with POKéMON highlighted, the
/// help line and the prompt bar.
fn spawn_start_menu(c: &mut Commands, kit: &Kit, session: &persistence::Session, pictures: &[Portrait]) -> Entity {
    let cards = card_infos(session, pictures);
    let money = format!("${}", group_thousands(session.state.money));
    c.spawn((SheetRoot, full_screen(), GlobalZIndex(t::MENU_Z)))
        .with_children(|root| {
            parts::dim(root);
            root.spawn(Node { position_type: PositionType::Absolute, left: px(t::MARGIN), top: px(t::CHIP_TOP), ..default() })
                .with_children(|x| parts::info_chip(x, kit, Icon::Place, "ROUTE 1", Some("3:42")));
            root.spawn(Node { position_type: PositionType::Absolute, right: px(t::MARGIN), top: px(t::CHIP_TOP), ..default() })
                .with_children(|x| parts::info_chip(x, kit, Icon::Coin, &money, None));
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(t::MARGIN),
                top: px(t::COLUMN_TOP),
                width: px(t::CARD_W),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::GAP_CARDS),
                ..default()
            })
            .with_children(|p| {
                for info in &cards {
                    let state = if info.hp == 0 { CardState::Fainted } else { CardState::Normal };
                    parts::card(p, kit, info, state, Accent::Flame);
                }
            });
            root.spawn(Node {
                position_type: PositionType::Absolute,
                right: px(t::MARGIN),
                top: px(t::COLUMN_TOP),
                width: px(t::MENU_W),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::GAP_BUTTONS),
                ..default()
            })
            .with_children(|m| {
                for (i, (label, icon, a)) in ENTRIES.iter().enumerate() {
                    parts::menu_button(m, kit, label, *icon, *a, i == 1, Accent::Flame);
                }
            });
            parts::help_line(root, kit, HELP_POKEMON);
            parts::prompt_bar(root, kit, &[("A", "OK"), ("B", "BACK"), ("X", "PARTY ORDER")]);
        })
        .id()
}

/// 1240 -> "1,240".
fn group_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Loads the menu font once (Startup) and makes Poppins Medium the game's default font, so every text
/// in the game (text box, battle, HUD) writes é and the ellipsis (BL-2961 U-3).
pub(super) fn setup(mut c: Commands, mut fonts: ResMut<Assets<Font>>) {
    if let Ok(medium) = Font::try_from_bytes(t::POPPINS_MEDIUM.to_vec()) {
        let _ = fonts.insert(&Handle::<Font>::default(), medium);
    }
    c.insert_resource(Fonts::load(&mut fonts));
    parts::warm(&mut c);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_dex_check_counts_cut_moments_centre_and_fill() {
        let ok = Some([52, 52, 460, 460]);
        let j = super::dex_check("x", "x.png", &[ok, Some([100, 60, 400, 450]), None, Some([0, 60, 300, 300])]);
        assert_eq!(j["moments"], 4);
        assert_eq!(j["cut_moments"], 2, "an empty moment and one on the edge");
        assert_eq!(j["off_centre"], 0.051, "the moments together: x 0..460, y 52..460");
        assert_eq!(j["fill"], 0.898);
        let j = super::dex_check("y", "y.png", &[Some([0, 0, 100, 100])]);
        assert!(j["off_centre"].as_f64().unwrap() > 0.3);
    }

    #[test]
    fn money_is_grouped_by_thousands() {
        assert_eq!(super::group_thousands(1240), "1,240");
        assert_eq!(super::group_thousands(999), "999");
        assert_eq!(super::group_thousands(1_000_000), "1,000,000");
    }
}
