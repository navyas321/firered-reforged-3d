//! The setup window: a first-time setup wizard in the spirit of emulator setup screens
//! (Eden, DuckStation): pick a folder, point at your own game files, watch it install, play.

use crate::files::{self, Keys, Nsp, Rom};
use crate::install::{self, Job, LetsGo, Plan, State};
use crate::payload::Source;
use crate::system::{self, APP_NAME, GAME_EXE, Offer};
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Vec2};
use std::path::{Path, PathBuf};
use std::time::Instant;

// The game's menu look (SETUP-new-look.md L1, SL-1 and SL-9): the same numbers, from the shared palette.
// Some of the palette is for the pages of step L2.
#[allow(dead_code)]
#[path = "../../rust-prototype/src/palette.rs"]
mod palette;
const fn c(v: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied_const(v[0], v[1], v[2], v[3])
}
const ACCENT: Color32 = c(palette::FLAME);
const ACCENT_DARK: Color32 = c(palette::FLAME_DARK);
const OK: Color32 = c(palette::LEAF);
const BAD: Color32 = c(palette::REFUSE);
const DIM: Color32 = c(palette::INK_SOFT);
const INK: Color32 = c(palette::INK);
const CARD: Color32 = c(palette::PAPER);
const SCREEN: Color32 = c(palette::SCREEN_TOP);
const BAR: Color32 = c(palette::BAR);
const QUIET: Color32 = c(palette::PAPER_2);
const TRACK: Color32 = c(palette::TRACK);
const SHADOW: Color32 = c(palette::SHADOW_WARM);
/// A step pill's height.
const STEP_PILL_H: f32 = 30.0;
/// The header's name picture (assets/name.rgba), in pixels: twice the points it stands at.
const NAME_W: usize = 769;
const NAME_H: usize = 72;
/// A pill: half the 34 px button height.
const PILL: u8 = 17;
/// A card's corners (the game's panel radius, scaled to Setup's smaller window).
const CARD_RADIUS: u8 = (palette::PANEL_RADIUS * 0.6) as u8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Welcome,
    Location,
    GameFiles,
    Working,
    Done,
    Uninstall,
    Removed,
}

/// A file the player picked, and what setup made of it.
struct Pick<T> {
    path: Option<PathBuf>,
    result: Option<Result<T, String>>,
    /// The chosen file while it is read, on its own thread.
    reading: Option<crate::watched::Watched<Result<T, String>>>,
}

impl<T> Default for Pick<T> {
    fn default() -> Self {
        Self { path: None, result: None, reading: None }
    }
}

impl<T: Clone> Pick<T> {
    fn ok(&self) -> Option<T> {
        self.result.as_ref().and_then(|r| r.as_ref().ok().cloned())
    }
    fn error(&self) -> Option<&str> {
        self.result.as_ref().and_then(|r| r.as_ref().err().map(String::as_str))
    }
    fn clear(&mut self) {
        self.path = None;
        self.result = None;
        self.reading = None;
    }
}

impl<T: Clone + Send + 'static> Pick<T> {
    /// Takes the file chosen and starts its reading.
    fn choose(&mut self, path: PathBuf, read: fn(&Path, &std::sync::atomic::AtomicU64) -> Result<T, String>) {
        let file = path.clone();
        self.reading = Some(crate::watched::Watched::start(move |come| read(&file, come)));
        self.result = None;
        self.path = Some(path);
    }

    /// Takes the reading's result when it is in; true while it is still being read.
    fn poll(&mut self) -> bool {
        match self.reading.as_ref().map(|r| r.done(std::time::Duration::ZERO)) {
            Some(Ok(None)) => return true,
            Some(Ok(Some(result))) => self.result = Some(result),
            Some(Err(())) => self.result = Some(Err("This file can't be read.".into())),
            None => return false,
        }
        self.reading = None;
        false
    }

    /// While the file is read: what has come or what is waited for, and Stop, which goes on without the file. True when that line was drawn.
    fn reading_row(&mut self, ui: &mut egui::Ui) -> bool {
        let name = self.path.as_deref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(read) = &mut self.reading else { return false };
        let line = read.line(&name, crate::watched::QUIET);
        let mut stop = false;
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(line).color(DIM)).wrap());
            stop = ui.add(secondary("Stop")).clicked();
        });
        if stop {
            self.clear();
        }
        true
    }
}

pub struct App {
    page: Page,
    source: Source,
    version: String,
    /// When this setup's commit was made (payload::made), and the installed game's (system::installed_made):
    /// with the two versions, what this setup offers the install (system::offer, D-234).
    made: u64,
    installed_made: u64,
    payload_error: Option<String>,
    installed: Option<(PathBuf, String)>,
    dir: String,
    start_menu: bool,
    desktop: bool,
    rom: Pick<Rom>,
    /// The verified game file FireRed's lettering was last read from (frfont).
    lettered: Option<std::path::PathBuf>,
    /// The lettering on its way from the thread that reads the file (frfont::read_aside).
    lettering: Option<std::sync::mpsc::Receiver<Option<Vec<u8>>>>,
    /// The display scale FireRed's text sizes were last set for; None while the text is Poppins.
    sized_at: Option<f32>,
    game: Pick<Nsp>,
    update: Pick<Nsp>,
    keys: Pick<Keys>,
    bd_game: Pick<Nsp>,
    bd_update: Pick<Nsp>,
    job: Option<Job>,
    started: Option<Instant>,
    quiet: install::QuietWatch,
    fullscreen: bool,
    keep_save: bool,
    show_details: bool,
    message: Option<String>,
    exit_after_uninstall: bool,
    close_when_done: bool,
    message_page: Option<Page>,
    icon: Option<egui::TextureHandle>,
    name: Option<egui::TextureHandle>,
    /// The installed groups' states against the recipe table (BL-2928), read once per install folder.
    imports: Option<Vec<(crate::notes::Recipe, crate::notes::State, u32)>>,
    /// What this update could not add again by itself (D-58), one plain line per source.
    not_added_again: Vec<String>,
    /// `--pictures`: each page drawn and saved, nothing else done.
    pictures: Option<crate::pictures::Pictures>,
    /// The parts that drew wider than their panel last frame (the pictures' overflow check).
    wide: Vec<&'static str>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, source: Source, uninstall: bool, pictures: Option<PathBuf>) -> Self {
        style(&cc.egui_ctx);
        let (version, made, payload_error) = match source.open() {
            Ok(mut a) => (crate::payload::version(&mut a), crate::payload::made(&mut a), None),
            // Pictures need no payload: the version is this build's own.
            Err(_) if pictures.is_some() => (env!("CARGO_PKG_VERSION").to_string(), 0, None),
            Err(e) => (String::new(), 0, Some(e)),
        };
        // Pictures show a first install in a made-up folder: never this PC's install or its user name.
        let here = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
        let installed = if pictures.is_some() { None } else { system::installed_for(here.as_deref(), system::Registry::real().installed(), &version) };
        // A copy Windows does not name (this setup run from its own game folder) is this setup's own game.
        let installed_made = installed.as_ref().map_or(0, |(d, _)| system::Registry::real().installed_made(d).unwrap_or(made));
        let dir = match (&installed, pictures.is_some()) {
            (_, true) => PathBuf::from(r"C:\Games\FireRed Reforged 3D"),
            (Some((d, _)), _) => d.clone(),
            (None, _) => system::default_install_dir(),
        };
        // An existing install keeps the shortcuts the player chose (an unticked one stays away).
        let (start_menu, desktop) = match &installed {
            Some((d, _)) => {
                let has = |folder: Option<PathBuf>| {
                    folder.is_some_and(|f| system::shortcut_points_into(&f.join(format!("{APP_NAME}.lnk")), d))
                };
                (has(system::start_menu_dir()), has(system::desktop_dir()))
            }
            None => (true, true),
        };
        let fullscreen = system::fullscreen_default(installed.as_ref().map(|(d, _)| d.as_path()));
        let icon = crate::icon().map(|(rgba, w, h)| {
            cc.egui_ctx.load_texture(
                "icon",
                egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
                egui::TextureOptions::LINEAR,
            )
        });
        Self {
            page: if uninstall && installed.is_some() { Page::Uninstall } else { Page::Welcome },
            source,
            version,
            made,
            installed_made,
            payload_error,
            installed,
            dir: dir.to_string_lossy().into_owned(),
            start_menu,
            desktop,
            rom: Pick::default(),
            lettered: None,
            lettering: None,
            sized_at: None,
            game: Pick::default(),
            update: Pick::default(),
            keys: Pick::default(),
            bd_game: Pick::default(),
            bd_update: Pick::default(),
            job: None,
            started: None,
            quiet: Default::default(),
            fullscreen,
            keep_save: true,
            show_details: false,
            message: None,
            exit_after_uninstall: uninstall,
            close_when_done: false,
            message_page: None,
            icon,
            name: Some(cc.egui_ctx.load_texture(
                "name",
                egui::ColorImage::from_rgba_unmultiplied([NAME_W, NAME_H], include_bytes!("../assets/name.rgba")),
                egui::TextureOptions::LINEAR,
            )),
            imports: None,
            not_added_again: Vec::new(),
            pictures: pictures.map(crate::pictures::Pictures::new),
            wide: Vec::new(),
        }
    }

    fn dir(&self) -> PathBuf {
        PathBuf::from(self.dir.trim())
    }

    /// The Let's Go selection when it is complete and consistent, or why not.
    fn letsgo(&self) -> Result<Option<LetsGo>, String> {
        // The keys file alone is not a Let's Go import: Brilliant Diamond takes the same file (0.20.0).
        let any = self.game.path.is_some() || self.update.path.is_some() || (self.keys.path.is_some() && self.bd_game.path.is_none());
        if !any {
            return Ok(None);
        }
        let game = self.game.ok().ok_or("To add Let's Go, choose the game file too (or clear the Let's Go files).")?;
        if game.game == files::Game::BrilliantDiamond {
            return Err("That game file is Pokémon Brilliant Diamond. Choose it in the Brilliant Diamond row.".into());
        }
        if game.update {
            return Err("The game file you chose is an update. Choose the game itself in \"Game\" and the update in \"Update\".".into());
        }
        let update = match &self.update.path {
            None => None,
            Some(_) => {
                let u = self.update.ok().ok_or("The update file can't be used. Choose another or clear it.")?;
                if !u.update {
                    return Err("The update file you chose is a game, not an update.".into());
                }
                if u.game != game.game {
                    return Err(format!("That update is for {}, but your game is {}.", u.game.name(), game.game.name()));
                }
                Some(u)
            }
        };
        let keys = self.keys.ok().ok_or("To add Let's Go, choose your keys file (prod.keys) too.")?;
        Ok(Some(LetsGo { game, update, keys }))
    }

    /// Brilliant Diamond's files (0.20.0): its game file, its update when chosen, and the keys file chosen for Let's Go.
    fn bdsp(&self) -> Result<Option<crate::install::Bdsp>, String> {
        if self.bd_game.path.is_none() && self.bd_update.path.is_none() {
            return Ok(None);
        }
        let game = self.bd_game.ok().ok_or("To add Brilliant Diamond, choose its game file too (or clear the Brilliant Diamond files).")?;
        let update = match &self.bd_update.path {
            None => None,
            Some(_) => Some(self.bd_update.ok().ok_or("The Brilliant Diamond update file can't be used. Choose another or clear it.")?),
        };
        let keys = self.keys.ok().ok_or("To add Brilliant Diamond, choose your keys file (prod.keys) in the Let's Go row too: it opens both games.")?;
        // Its models join Let's Go's (the game reads the models folder only when Let's Go's are there): Let's Go comes first.
        let lg_there = self.installed.as_ref().is_some_and(|(d, _)| d.join("assets/models/slice-models.json").is_file());
        if !lg_there && self.game.path.is_none() {
            return Err("Brilliant Diamond adds to Let's Go's models: add Let's Go too (or first).".into());
        }
        crate::install::Bdsp::checked(game, update, keys).map(Some)
    }

    fn plan(&self) -> Result<Plan, String> {
        let letsgo = self.letsgo()?;
        let bdsp = self.bdsp()?;
        if self.rom.path.is_some() && self.rom.ok().is_none() {
            return Err("The FireRed file can't be used. Choose another or clear it.".into());
        }
        Ok(Plan {
            dir: self.dir(),
            start_menu: self.start_menu,
            desktop: self.desktop,
            leave_shortcuts: false,
            register: true,
            registry: crate::system::Registry::real(),
            rom: self.rom.ok(),
            // A file chosen in the window is the player asking for its whole import ("Choose a file only to add it
            // again"); what an update adds by itself from the remembered files makes only what is out of date.
            again: crate::install::Again { firered: self.rom.ok().is_some(), letsgo: letsgo.is_some(), bdsp: bdsp.is_some() },
            letsgo,
            bdsp,
            fullscreen: None,
            source: self.source.clone(),
            not_added_again: Vec::new(),
        })
    }

    fn start(&mut self, ctx: &egui::Context) {
        // N6: a folder kept with its save keeps its fullscreen choice (the Done page shows and saves it).
        if let Some(on) = system::fullscreen_in(&self.dir()) {
            self.fullscreen = on;
        }
        self.not_added_again.clear();
        match self.plan() {
            Ok(plan) => {
                let ctx = ctx.clone();
                let repaint = move || ctx.request_repaint();
                // An installed game: what was added before is added again from the remembered files, which the job reads (D-58).
                self.job = Some(if self.installed.is_some() { install::start_remembering(plan, repaint) } else { install::start(plan, repaint) });
                self.started = Some(Instant::now());
                self.quiet = Default::default();
                self.show_details = false;
                self.page = Page::Working;
            }
            Err(e) => self.message = Some(e),
        }
    }
}

/// Setup's fonts: Poppins Medium for text, Bold for strong text and headings (SL-8); ahead of both FireRed's own lettering once a
/// verified game file has given it (D-1791), with Poppins standing in for a sign it lacks.
pub(crate) fn fonts(firered: Option<Vec<u8>>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("poppins".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../rust-prototype/fonts/Poppins-Medium.ttf"))));
    fonts.font_data.insert("poppins-bold".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../rust-prototype/fonts/Poppins-Bold.ttf"))));
    fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "poppins".into());
    fonts.families.insert(egui::FontFamily::Name("bold".into()), vec!["poppins-bold".into(), "poppins".into()]);
    if let Some(ttf) = firered {
        fonts.font_data.insert("firered".into(), std::sync::Arc::new(egui::FontData::from_owned(ttf)));
        // Behind FireRed's letters Poppins is drawn smaller, its capitals as tall as FireRed's (0.7 of the em against 0.5), and moved
        // down so that it still stands on the line: a sign FireRed lacks does not jump in size.
        for name in ["poppins", "poppins-bold"] {
            let mut data = (*fonts.font_data[name]).clone();
            data.tweak.scale = FALLBACK_SCALE;
            data.tweak.y_offset_factor = 0.3 * (1.0 - FALLBACK_SCALE) / FALLBACK_SCALE;
            fonts.font_data.insert(format!("{name}-beside"), std::sync::Arc::new(data));
        }
        for family in fonts.families.values_mut().filter(|f| f.first().is_some_and(|n| n.starts_with("poppins"))) {
            for name in family.iter_mut().filter(|n| n.starts_with("poppins")) {
                name.push_str("-beside");
            }
            family.insert(0, "firered".into());
        }
    }
    fonts
}

const FALLBACK_SCALE: f32 = 0.72;

/// A size for FireRed's letters at a display scale: each of their 16 pixel cell's pixels is a whole number of screen pixels, the
/// nearest below the scale (at 125% or 150% the design's own size would draw some strokes one pixel wide and some two).
fn whole(size: f32, scale: f32) -> f32 {
    16.0 * (size * scale / 16.0 + 0.001).floor().max(1.0) / scale
}

/// The sizes of the four text styles: FireRed's letters stand on whole multiples of their 16 pixel cell, in screen pixels.
fn sizes(ctx: &egui::Context, firered: bool, scale: f32) {
    use egui::{FontFamily, FontId, TextStyle};
    let (heading, body, small) = if firered { (32.0, 16.0, 16.0) } else { (26.0, 15.0, 12.5) };
    // The word beside the header's name, a game's name on its card, and a step pill.
    let (title, card, pill) = if firered { (32.0, 16.0, 16.0) } else { (21.0, 18.0, 15.0) };
    ctx.all_styles_mut(|s| {
        let fit = |size| if firered { whole(size, scale) } else { size };
        let (heading, body, small) = (fit(heading), fit(body), fit(small));
        for (name, size) in [("title", fit(title)), ("card", fit(card)), ("pill", fit(pill))] {
            s.text_styles.insert(TextStyle::Name(name.into()), FontId::new(size, FontFamily::Proportional));
        }
        s.text_styles.insert(TextStyle::Heading, FontId::new(heading, FontFamily::Name("bold".into())));
        s.text_styles.insert(TextStyle::Body, FontId::new(body, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(body, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(small, FontFamily::Proportional));
    });
}

fn style(ctx: &egui::Context) {
    ctx.set_fonts(fonts(None));
    ctx.set_theme(egui::Theme::Light);
    sizes(ctx, false, 1.0);
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.item_spacing = Vec2::new(10.0, 9.0);
        // A thin bar beside a page that scrolls, always drawn while there is more (not only on hover).
        s.spacing.scroll = egui::style::ScrollStyle { floating: false, bar_width: 6.0, foreground_color: true, ..egui::style::ScrollStyle::solid() };
        let v = &mut s.visuals;
        v.override_text_color = Some(INK);
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = egui::Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = ACCENT_DARK;
        v.panel_fill = SCREEN;
        v.window_fill = CARD;
        v.extreme_bg_color = CARD;
        v.faint_bg_color = QUIET;
        // Pill buttons and fields in the game's quiet paper; the main action is the flame pill.
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(PILL);
            w.fg_stroke.color = INK;
        }
        v.widgets.noninteractive.corner_radius = CornerRadius::same(CARD_RADIUS / 2);
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, TRACK);
        v.widgets.inactive.weak_bg_fill = QUIET;
        v.widgets.inactive.bg_fill = QUIET;
        // A thin edge so a quiet pill still reads on the paper behind it.
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, TRACK);
        v.widgets.hovered.weak_bg_fill = TRACK;
        v.widgets.hovered.bg_fill = TRACK;
        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        v.widgets.active.weak_bg_fill = TRACK;
        v.widgets.active.bg_fill = TRACK;
    });
}

impl App {
    /// Update or repair: copy the game files again without importing anything.
    fn update_game(&mut self, ctx: &egui::Context) {
        self.rom.clear();
        self.game.clear();
        self.update.clear();
        self.keys.clear();
        self.start(ctx);
    }
}

impl App {
    /// What this setup is to the installed game of `installed_version` (system::offer).
    fn offer(&self, installed_version: &str) -> Offer {
        system::offer((&self.version, self.made), (installed_version, self.installed_made))
    }
}

fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(ACCENT).corner_radius(CornerRadius::same(PILL)).min_size(Vec2::new(120.0, 34.0))
}

fn secondary(text: &str) -> egui::Button<'_> {
    egui::Button::new(text).min_size(Vec2::new(100.0, 34.0))
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: SHADOW })
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Small drawn marks (the built-in fonts have no circle or check glyphs, which showed as boxes).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Done,
    Current,
    Waiting,
    Bad,
    Note,
}

fn mark(ui: &mut egui::Ui, m: Mark) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
    paint_mark(ui.painter(), rect.center(), m);
}

fn paint_mark(p: &egui::Painter, c: egui::Pos2, m: Mark) {
    use egui::{Stroke, vec2};
    let white = Stroke::new(2.0, Color32::WHITE);
    match m {
        Mark::Done => {
            p.circle_filled(c, 8.0, OK);
            p.line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.2, 3.0)], white);
            p.line_segment([c + vec2(-1.2, 3.0), c + vec2(4.0, -3.2)], white);
        }
        Mark::Bad => {
            p.circle_filled(c, 8.0, BAD);
            p.line_segment([c + vec2(-3.2, -3.2), c + vec2(3.2, 3.2)], white);
            p.line_segment([c + vec2(-3.2, 3.2), c + vec2(3.2, -3.2)], white);
        }
        Mark::Current => {
            p.circle_filled(c, 6.5, ACCENT);
        }
        Mark::Waiting => {
            p.circle_stroke(c, 6.0, Stroke::new(1.5, DIM));
        }
        Mark::Note => {
            p.circle_filled(c, 3.5, DIM);
        }
    }
}

/// Working's bar in the look of the game's HP bar (SL-6): a rounded track, filled in flame, the share in
/// words beside it; a moving piece when the step cannot measure itself.
fn bar(ui: &mut egui::Ui, fraction: Option<f32>) {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 56.0).max(80.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 12.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(6), TRACK);
        let (from, to) = match fraction {
            Some(f) => (0.0, f.clamp(0.0, 1.0)),
            None => {
                let t = (ui.input(|i| i.time) * 0.6).fract() as f32;
                ui.ctx().request_repaint();
                ((t * 1.3 - 0.3).max(0.0), (t * 1.3).min(1.0))
            }
        };
        if to > from {
            let fill = egui::Rect::from_min_max(egui::pos2(rect.left() + rect.width() * from, rect.top()), egui::pos2(rect.left() + rect.width() * to, rect.bottom()));
            p.rect_filled(fill, CornerRadius::same(6), ACCENT);
        }
        if let Some(f) = fraction {
            ui.label(RichText::new(format!("{:.0}%", f * 100.0)).strong());
        }
    });
}

/// A running step's mark: three quarters of a flame ring, turning (a still picture shows a ring, not a
/// stray tick).
fn ring(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
    let start = (ui.input(|i| i.time) * 4.0) as f32;
    let points: Vec<egui::Pos2> = (0..=24).map(|k| {
        let a = start + k as f32 / 24.0 * std::f32::consts::TAU * 0.75;
        rect.center() + 7.0 * egui::vec2(a.cos(), a.sin())
    }).collect();
    ui.painter().add(egui::Shape::line(points, egui::Stroke::new(2.5, ACCENT)));
    ui.ctx().request_repaint();
}

/// A pill switch in the game's colours (SL-7): flame when on.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) {
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), egui::Sense::click());
        if response.clicked() {
            *on = !*on;
        }
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(11), if *on { ACCENT } else { TRACK });
        let x = if *on { rect.right() - 11.0 } else { rect.left() + 11.0 };
        p.circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
        if ui.add(egui::Label::new(label).sense(egui::Sense::click())).clicked() {
            *on = !*on;
        }
    });
}

/// A game file card's state (SETUP-new-look.md SL-4), as the chip in its title row says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileChip {
    Added,
    AddedByOlder,
    NotAdded,
    NotChosen,
    Chosen,
    Problem,
}

/// The chip for a game file card: a problem with a chosen file first, then a choice, then what an
/// install already has.
fn file_chip(installed: bool, added: bool, older: bool, chosen: bool, problem: bool) -> FileChip {
    match (problem, chosen, added, older) {
        (true, _, _, _) => FileChip::Problem,
        (_, true, _, _) => FileChip::Chosen,
        (_, _, true, true) => FileChip::AddedByOlder,
        (_, _, true, false) => FileChip::Added,
        _ if installed => FileChip::NotAdded,
        _ => FileChip::NotChosen,
    }
}

/// A small pill with a state's word in it; none for a file not chosen on a first install (its row already
/// says "Not chosen").
fn chip(ui: &mut egui::Ui, state: FileChip) {
    let (text, fill, ink) = match state {
        FileChip::NotChosen => return,
        FileChip::Added => ("Added", OK, Color32::WHITE),
        FileChip::AddedByOlder => ("Added by an older version", ACCENT, Color32::WHITE),
        FileChip::NotAdded => ("Not added", QUIET, DIM),
        FileChip::Chosen => ("Chosen", QUIET, INK),
        FileChip::Problem => ("Can't be used", BAD, Color32::WHITE),
    };
    Frame::new().fill(fill).corner_radius(CornerRadius::same(PILL)).inner_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
        ui.label(RichText::new(text).small().color(ink));
    });
}

/// A mark and a line of text, the text wrapping beside the mark.
fn marked(ui: &mut egui::Ui, m: Mark, text: RichText) {
    ui.horizontal_top(|ui| {
        mark(ui, m);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Width of the label column in the game-files rows; file names and statuses line up after it.
const LABEL_W: f32 = 170.0;

fn status_line(ui: &mut egui::Ui, ok: Option<&str>, err: Option<&str>, empty: &str) {
    if let Some(e) = err {
        marked(ui, Mark::Bad, RichText::new(e).color(BAD));
    } else if let Some(o) = ok {
        marked(ui, Mark::Done, RichText::new(o).color(OK));
    } else if !empty.is_empty() {
        marked(ui, Mark::Note, RichText::new(empty).color(DIM));
    }
}

/// The status under a file row, starting where the file name starts.
fn row_status(ui: &mut egui::Ui, ok: Option<&str>, err: Option<&str>, empty: &str) {
    ui.horizontal(|ui| {
        ui.add_space(LABEL_W + ui.spacing().item_spacing.x);
        ui.vertical(|ui| status_line(ui, ok, err, empty));
    });
}

/// A row with something to do (an import made by an older version, D-45): the accent dot and colour,
/// not the finished row's tick.
fn row_todo(ui: &mut egui::Ui, line: &str) {
    ui.horizontal(|ui| {
        ui.add_space(LABEL_W + ui.spacing().item_spacing.x);
        ui.vertical(|ui| marked(ui, Mark::Current, RichText::new(line).color(ACCENT)));
    });
}

/// One row: label | file name | Browse | Clear, all left-aligned in fixed columns.
#[cfg(test)]
std::thread_local! {
    /// The longer title the card may come to carry, laid out by the fit test.
    static BD_TITLE_LONG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The title of the optional Switch game's card.
fn bd_card_title() -> &'static str {
    #[cfg(test)]
    if BD_TITLE_LONG.get() {
        return "Pokémon Brilliant Diamond or Shining Pearl";
    }
    "Pokémon Brilliant Diamond"
}

/// Returns a newly chosen path, and whether Clear was pressed.
fn file_row(ui: &mut egui::Ui, label: &str, current: Option<&Path>, filter: (&str, &[&str]), title: &str) -> (Option<PathBuf>, bool) {
    let mut picked = None;
    let mut cleared = false;
    let left = egui::Layout::left_to_right(egui::Align::Center);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(LABEL_W, 34.0), left, |ui| {
            ui.set_min_width(LABEL_W);
            ui.label(RichText::new(label).strong());
        });
        let shown = current
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Not chosen".into());
        let name_w = (ui.available_width() - 200.0).max(80.0);
        ui.allocate_ui_with_layout(Vec2::new(name_w, 34.0), left, |ui| {
            ui.set_min_width(name_w);
            let color = if current.is_some() { INK } else { DIM };
            ui.add(egui::Label::new(RichText::new(shown).color(color)).truncate());
        });
        if ui.add(secondary("Browse…")).clicked() {
            let mut dialog = rfd::FileDialog::new().set_title(title).add_filter(filter.0, filter.1);
            if let Some(dir) = current.and_then(Path::parent) {
                dialog = dialog.set_directory(dir);
            }
            picked = dialog.pick_file();
        }
        if current.is_some() && ui.add(egui::Button::new("Clear").min_size(Vec2::new(70.0, 34.0))).clicked() {
            cleared = true;
        }
    });
    (picked, cleared)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // FireRed's own lettering as soon as his game file is verified (D-1791).
        if let Some(path) = self.rom.ok().map(|r| r.path.clone()).filter(|p| self.lettered.as_ref() != Some(p)) {
            let again = ctx.clone();
            self.lettering = Some(crate::frfont::read_aside(path.clone(), move || again.request_repaint()));
            self.lettered = Some(path);
        }
        if let Some(read) = self.lettering.as_ref().and_then(|from| from.try_recv().ok()) {
            self.lettering = None;
            if let Some(ttf) = read {
                ctx.set_fonts(fonts(Some(ttf)));
                self.sized_at = Some(0.0);
            }
        }
        // FireRed's sizes follow the display scale, also when the window moves to another screen.
        if self.sized_at.is_some_and(|at| at != ctx.pixels_per_point()) {
            sizes(&ctx, true, ctx.pixels_per_point());
            self.sized_at = Some(ctx.pixels_per_point());
        }
        if let Some(p) = self.pictures.as_mut() {
            if let Some(page) = p.page() {
                // Working and Done need an install to show: a made-up one, halfway or finished.
                if page != self.page || p.current() == Some("game-files-long") {
                    self.job = matches!(page, Page::Working | Page::Done).then(|| crate::pictures::sample_job(page == Page::Done));
                    self.started = Some(Instant::now());
                    self.quiet = Default::default();
                }
                // The longest names and a problem on every row (L3): a 120-letter path for each file.
                if p.current() == Some("game-files") {
                    for pick in [&mut self.game, &mut self.update] {
                        pick.clear();
                    }
                    self.rom.clear();
                    self.keys.clear();
                }
                if p.current() == Some("game-files-long") && self.rom.path.is_none() {
                    let long = |f: &str| PathBuf::from(format!(r"C:\{}\{f}", "Very long folder name ".repeat(5).trim_end().replace(' ', "-")));
                    let problem = "This is not the file setup expected. Choose your own copy of the game, as it came from the cartridge or the eShop.".to_string();
                    (self.rom.path, self.rom.result) = (Some(long("Pokemon - FireRed Version (USA, Europe) (Rev 1) copy.gba")), Some(Err(problem.clone())));
                    (self.game.path, self.game.result) = (Some(long("Pokemon Lets Go Pikachu [0100187003A36000][v0] copy.nsp")), Some(Err(problem.clone())));
                    (self.update.path, self.update.result) = (Some(long("Pokemon Lets Go Pikachu [0100187003A36800][v131072] copy.nsp")), Some(Err(problem.clone())));
                    (self.keys.path, self.keys.result) = (Some(long("prod.keys")), Some(Err(problem)));
                }
                self.page = page;
            }
            // After the pictures, the keys do what the bar says (L3 test 4): Enter on Location goes on, Esc comes back.
            if p.page().is_none() && p.key_step < crate::pictures::KEY_STEPS {
                let step = p.key_step;
                p.key_step += 1;
                match step {
                    0 => {
                        self.page = Page::Location;
                        crate::pictures::press(&ctx, egui::Key::Enter);
                    }
                    1 => {
                        p.keys.push(format!("Enter on Location: {:?}", self.page));
                        if self.page != Page::GameFiles {
                            p.overflow.push("Enter did not do Next".into());
                        }
                        crate::pictures::press(&ctx, egui::Key::Escape);
                    }
                    _ => {
                        p.keys.push(format!("Esc on Your game files: {:?}", self.page));
                        if self.page != Page::Location {
                            p.overflow.push("Esc did not do Back".into());
                        }
                    }
                }
            }
            p.frame(&ctx, &self.wide);
        }
        self.wide.clear();
        // A message belongs to the page it was shown on.
        if self.message_page != Some(self.page) {
            self.message = None;
            self.message_page = Some(self.page);
        }
        // Closing the window mid-install cancels first and closes once the cleanup ran (temporary
        // title keys and unpacked files removed, helper programs stopped).
        let running = self.job.as_ref().is_some_and(|j| !j.status.lock().unwrap().finished);
        if ctx.input(|i| i.viewport().close_requested()) {
            if running {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if let Some(job) = &self.job {
                    job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                self.close_when_done = true;
            } else if self.page == Page::Done {
                self.save_fullscreen();
            }
        }
        if self.close_when_done && !running {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let reading = [self.rom.poll(), self.game.poll(), self.update.poll(), self.keys.poll(), self.bd_game.poll(), self.bd_update.poll()];
        if reading.contains(&true) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        // SL-1, SL-3, SL-5: the header in the game's flame, the steps as pills under it, the prompt bar.
        egui::Panel::top("header")
            .exact_size(64.0)
            .resizable(false)
            .frame(Frame::new().fill(ACCENT).inner_margin(Margin::symmetric(24, 10)))
            .show(ui, |ui| {
                self.header(ui);
                if ui.min_rect().width() > ui.max_rect().width() + 1.0 {
                    self.wide.push("the header");
                }
            });
        egui::Panel::top("steps")
            .resizable(false)
            .frame(Frame::new().fill(SCREEN).inner_margin(Margin { left: 28, right: 28, top: 14, bottom: 10 }))
            .show(ui, |ui| self.steps(ui));
        egui::Panel::bottom("nav")
            .frame(Frame::new().fill(BAR).inner_margin(Margin::symmetric(24, 12)))
            .show(ui, |ui| {
                self.nav(ui, &ctx);
                if ui.min_rect().width() > ui.max_rect().width() + 1.0 {
                    self.wide.push("the bottom bar");
                }
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(SCREEN).inner_margin(Margin::symmetric(28, 24)))
            .show(ui, |ui| {
                let out = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.page(ui, &ctx);
                    if ui.min_rect().width() > ui.max_rect().width() + 1.0 {
                        self.wide.push("the page");
                    }
                });
                // A page with more below must show its bar (Fable's review): a floating bar hides until hovered.
                if out.content_size.y > out.inner_rect.height() + 1.0 && ui.style().spacing.scroll.floating {
                    self.wide.push("a page that scrolls without its bar");
                }
            });
        if let Some(job) = &self.job {
            let s = job.status.lock().unwrap();
            if s.finished && self.page == Page::Working {
                drop(s);
                self.page = Page::Done;
            } else if !s.finished {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }
}

impl App {
    /// The header: the game's icon and name, and the version on the right, white on flame.
    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            if let Some(icon) = &self.icon {
                ui.add(egui::Image::new(icon).fit_to_exact_size(Vec2::splat(40.0)).corner_radius(CornerRadius::same(10)));
            }
            ui.add_space(4.0);
            // The name in our own drawing of the title's lettering: it stands before any game file is read (D-1791).
            if let Some(name) = &self.name {
                ui.add(egui::Image::new(name).fit_to_exact_size(Vec2::new(NAME_W as f32, NAME_H as f32) / 2.0)).on_hover_text(APP_NAME);
            }
            ui.label(RichText::new("Setup").text_style(egui::TextStyle::Name("title".into())).color(Color32::WHITE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.version.is_empty() {
                    ui.label(RichText::new(format!("Version {}", self.version)).small().color(Color32::WHITE));
                }
            });
        });
    }

    /// The steps as a row of pills (SL-3): the current one filled, finished ones with a tick.
    fn steps(&mut self, ui: &mut egui::Ui) {
        let fresh = self.installed.is_none();
        let steps: Vec<(Page, &str)> = if matches!(self.page, Page::Uninstall | Page::Removed) {
            vec![(Page::Uninstall, "Remove"), (Page::Removed, "Done")]
        } else if fresh {
            vec![(Page::Welcome, "Welcome"), (Page::Location, "Install folder"), (Page::GameFiles, "Your game files"), (Page::Working, "Installing"), (Page::Done, "Ready to play")]
        } else {
            vec![(Page::Welcome, "Welcome"), (Page::GameFiles, "Your game files"), (Page::Working, "Installing"), (Page::Done, "Ready to play")]
        };
        let current = steps.iter().position(|(p, _)| *p == self.page).unwrap_or(0);
        // Every pill one height on one centre line, in every state (Fable's review): drawn, not laid out.
        let mut rects = Vec::new();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (i, (_, name)) in steps.iter().enumerate() {
                let (fill, ink) = if i == current { (ACCENT, Color32::WHITE) } else { (CARD, if i < current { INK } else { DIM }) };
                let family = if i == current { egui::FontFamily::Name("bold".into()) } else { egui::FontFamily::Proportional };
                let size = egui::TextStyle::Name("pill".into()).resolve(ui.style()).size;
                let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::new(size, family), ink);
                let tick = if i < current { 22.0 } else { 0.0 };
                let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 28.0 + tick, STEP_PILL_H), egui::Sense::hover());
                let p = ui.painter();
                let stroke = if i == current { egui::Stroke::NONE } else { egui::Stroke::new(1.0, TRACK) };
                p.rect(rect, CornerRadius::same(PILL), fill, stroke, egui::StrokeKind::Inside);
                if tick > 0.0 {
                    paint_mark(p, egui::pos2(rect.left() + 19.0, rect.center().y), Mark::Done);
                }
                p.galley(egui::pos2(rect.left() + 14.0 + tick, rect.center().y - galley.size().y / 2.0), galley, ink);
                rects.push(rect);
            }
        });
        // The pictures' check: one height and one line for all of them.
        if rects.windows(2).any(|w| (w[0].height() - w[1].height()).abs() > 0.5 || (w[0].center().y - w[1].center().y).abs() > 0.5) {
            self.wide.push("the step pills");
        }
    }

    fn nav(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // SL-5: going back (Back, Cancel) on the left, the page's actions on the right.
        ui.horizontal(|ui| {
            self.nav_back(ui, ctx);
            self.nav_actions(ui, ctx);
        });
    }

    /// The bar's left end: the way back from this page, if it has one.
    fn nav_back(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Esc does what the left button says (SL-11).
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        match self.page {
            Page::Location => {
                if ui.add(secondary("Back")).clicked() || esc {
                    self.page = Page::Welcome;
                }
            }
            Page::GameFiles => {
                if ui.add(secondary("Back")).clicked() || esc {
                    self.page = if self.installed.is_some() { Page::Welcome } else { Page::Location };
                }
            }
            Page::Working => {
                if let Some(job) = &self.job {
                    let stopping = job.cancel.load(std::sync::atomic::Ordering::Relaxed);
                    // While one of the player's files is read the button is Stop: Setup goes on without that file.
                    let reading = job.status.lock().unwrap().reading;
                    let label = if stopping { "Stopping…" } else if reading { "Stop" } else { "Cancel" };
                    if ui.add_enabled(!stopping, secondary(label)).clicked() || (esc && !stopping) {
                        if reading {
                            job.status.lock().unwrap().skip = true;
                        } else {
                            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                }
            }
            Page::Done => {
                if ui.add(secondary("Back to game files")).clicked() || esc {
                    self.installed = system::Registry::real().installed().or(self.installed.take());
                    self.installed_made = self.installed.as_ref().map_or(0, |(d, _)| system::Registry::real().installed_made(d).unwrap_or(self.made));
                    self.imports = None;
                    self.page = Page::GameFiles;
                }
            }
            Page::Uninstall => {
                if ui.add(secondary("Cancel")).clicked() || esc {
                    if self.exit_after_uninstall {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.page = Page::Welcome;
                    }
                }
            }
            Page::Welcome | Page::Removed => {}
        }
    }

    /// The bar's right end: the page's main action (the filled pill) and any others.
    fn nav_actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Enter does what the filled pill says (SL-11); never Remove, which asks for the mouse or Tab.
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let main = |ui: &mut egui::Ui, enabled: bool, label: &str| ui.add_enabled(enabled, primary(label)).clicked() || (enabled && enter);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            match self.page {
                Page::Welcome => {
                    let ready = self.payload_error.is_none();
                    if let Some((installed_dir, installed_version)) = self.installed.clone() {
                        if !installed_dir.join(GAME_EXE).exists() {
                            // A removal that stopped halfway (a file was in use) left the game
                            // without its exe: offer to put it back; Uninstall stays in the sidebar.
                            if main(ui, ready, "Repair") {
                                self.update_game(ctx);
                            }
                        } else if self.offer(&installed_version) != Offer::Nothing {
                            // A newer setup's main job is the update; Play would start the old version.
                            if main(ui, true, "Update") {
                                self.update_game(ctx);
                            }
                            if ui.add(secondary("Play the installed version")).clicked() {
                                self.play(ctx);
                            }
                        } else if main(ui, true, "Play") {
                            self.play(ctx);
                        }
                    } else if main(ui, ready, "Next") {
                        self.page = Page::Location;
                    }
                }
                Page::Location => {
                    let ok = self.location_problem().is_none();
                    if main(ui, ok, "Next") {
                        self.page = Page::GameFiles;
                    }
                }
                Page::GameFiles => {
                    let ready = self.plan().is_ok();
                    let label = if self.installed.is_some() { "Add files" } else { "Install" };
                    if main(ui, ready, label) {
                        self.start(ctx);
                    }
                }
                Page::Working => {}
                Page::Done => {
                    let game_ok = self.job.as_ref().is_some_and(|j| j.status.lock().unwrap().parts.first().is_some_and(|p| p.state == State::Done));
                    if game_ok && main(ui, true, "Play now") {
                        self.play(ctx);
                    }
                    if ui.add(secondary("Close")).clicked() {
                        self.save_fullscreen();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Page::Uninstall => {
                    let remove = egui::Button::new(RichText::new("Remove").strong().color(Color32::WHITE)).fill(BAD).corner_radius(CornerRadius::same(PILL)).min_size(Vec2::new(120.0, 34.0));
                    if ui.add(remove).clicked() {
                        if let Some((dir, _)) = &self.installed {
                            match install::uninstall(dir, self.keep_save, &system::Registry::real()) {
                                Ok(()) => self.page = Page::Removed,
                                Err(e) => self.message = Some(e),
                            }
                        }
                    }
                }
                Page::Removed => {
                    if main(ui, true, "Close") {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            if let Some(msg) = &self.message {
                ui.label(RichText::new(msg).color(BAD));
            }
        });
    }

    fn save_fullscreen(&self) {
        let dir = self.dir();
        if dir.join(GAME_EXE).exists() {
            let _ = system::set_config(&dir, "fullscreen", if self.fullscreen { "1" } else { "0" });
        }
    }

    fn play(&mut self, ctx: &egui::Context) {
        self.save_fullscreen();
        let dir = self.installed.as_ref().map(|(d, _)| d.clone()).unwrap_or_else(|| self.dir());
        match system::launch_game(&dir) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(_) => self.message = Some("The game couldn't be started.".into()),
        }
    }

    fn location_problem(&self) -> Option<String> {
        let dir = self.dir();
        if self.dir.trim().is_empty() || !dir.is_absolute() {
            return Some("Choose a folder.".into());
        }
        let lower = dir.to_string_lossy().to_lowercase();
        if lower.contains(r"\windows\") || lower.ends_with(r"\windows") || lower.contains("program files") {
            return Some("Windows protects that folder. Choose one in your user folder or on another drive.".into());
        }
        // Empty, an earlier install, or what "keep my save" left behind are all fine.
        if !system::folder_is_ours_or_empty(&dir) {
            return Some("That folder already has other files in it. Choose an empty or new folder.".into());
        }
        None
    }

    fn page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.page {
            Page::Welcome => self.welcome(ui, ctx),
            Page::Location => self.location(ui),
            Page::GameFiles => self.game_files(ui),
            Page::Working | Page::Done => self.working(ui),
            Page::Uninstall => self.uninstall_page(ui),
            Page::Removed => {
                ui.heading(format!("{APP_NAME} has been removed"));
                ui.add_space(8.0);
                ui.label(if self.keep_save {
                    "Your save and settings were kept, in case you install it again."
                } else {
                    "Everything setup added is gone. Your own game files were not touched."
                });
            }
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if let Some(e) = &self.payload_error {
            ui.heading("This setup file is damaged");
            ui.add_space(8.0);
            ui.label(e);
            return;
        }
        if let Some((dir, version)) = self.installed.clone() {
            let offer = self.offer(&version);
            match offer {
                Offer::Nothing => ui.heading(format!("{APP_NAME} is installed")),
                Offer::SameNumber => ui.heading(format!("An update to version {} is ready to install", self.version)),
                Offer::Newer | Offer::Replaces => ui.heading(format!("Version {} is ready to install", self.version)),
            };
            ui.add_space(6.0);
            let v = if version.is_empty() { String::new() } else { format!(" (version {version})") };
            ui.label(RichText::new(format!("It's in {}{v}.", dir.display())).color(DIM));
            if offer == Offer::Replaces {
                ui.label(RichText::new(format!("Version {version} was withdrawn. Version {} takes its place.", self.version)).color(DIM));
            }
            ui.add_space(18.0);
            let has = |p: &str| dir.join("assets").join(p).is_dir();
            card(ui, |ui| {
                ui.label(RichText::new("What's added").strong());
                status_line(ui, has("battle").then_some("Battle sprites, music and sounds from Pokémon FireRed"), None, "Battle sprites, music and sounds: not added yet");
                status_line(ui, has("letsgo").then_some("Let's Go models, scenery and battle arenas"), None, "Let's Go models and scenery: not added yet");
                // S-1: Setup remembers where the files were, so an update can add from them again.
                if crate::choices::any(&dir) && ui.link("Forget where my game files are").clicked() {
                    crate::choices::forget(&dir);
                }
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.add(primary("Add or change game files")).clicked() {
                    self.page = Page::GameFiles;
                }
                let label = if offer != Offer::Nothing {
                    format!("Update to version {}", self.version)
                } else {
                    "Repair the game".to_string()
                };
                if ui.add(secondary(&label)).on_hover_text("Copies the game files again. Your save, settings and added files stay.").clicked() {
                    self.update_game(ctx);
                }
                if ui.add(secondary("Remove the game")).clicked() {
                    self.page = Page::Uninstall;
                }
            });
            return;
        }
        ui.heading("Welcome");
        ui.add_space(8.0);
        ui.label("This sets up FireRed Reforged 3D: Pokémon FireRed remade from scratch as a 3D game for your PC. Play with a keyboard and mouse or an Xbox or PlayStation controller, in a window or fullscreen.");
        ui.add_space(14.0);
        card(ui, |ui| {
            ui.label(RichText::new("It takes about a minute, or half an hour or more with Let's Go").strong());
            ui.label("1.  Choose where to install it.");
            ui.label("2.  Optionally, point setup to your own copies of the games. They unlock the battle sprites, music and sounds, and the Pokémon: Let's Go look.");
            ui.label("3.  Play.");
        });
        ui.add_space(12.0);
        ui.label(RichText::new("Setup only reads these files.").color(DIM));
    }

    fn location(&mut self, ui: &mut egui::Ui) {
        ui.heading("Where should it go?");
        ui.add_space(8.0);
        ui.label("Setup puts the game here. Your save and settings live in the same folder.");
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 120.0).max(200.0);
            ui.add_sized([width, 30.0], egui::TextEdit::singleline(&mut self.dir));
            if ui.add(secondary("Browse…")).clicked()
                && let Some(mut picked) = rfd::FileDialog::new().set_title("Choose where to install FireRed Reforged 3D").pick_folder()
            {
                if picked.file_name().is_none_or(|n| n != APP_NAME) {
                    picked = picked.join(APP_NAME);
                }
                self.dir = picked.to_string_lossy().into_owned();
            }
        });
        if let Some(free) = system::free_space(&self.dir()) {
            ui.label(RichText::new(format!("Needs about 0.6 GB. {:.1} GB free on this drive.", free as f64 / (1u64 << 30) as f64)).small().color(DIM));
        }
        if let Some(problem) = self.location_problem() {
            ui.label(RichText::new(problem).color(BAD));
        }
        ui.add_space(14.0);
        toggle(ui, &mut self.start_menu, "Add it to the Start menu");
        toggle(ui, &mut self.desktop, "Add a shortcut on the desktop");
    }

    fn game_files(&mut self, ui: &mut egui::Ui) {
        ui.heading("Your game files");
        ui.add_space(6.0);
        ui.label("Optional. Point setup to your own copies and it adds what they unlock. You can skip this now and add them later: open FireRed Reforged 3D Setup from the Start menu.");
        ui.add_space(12.0);
        let added = |p: &str| self.installed.as_ref().is_some_and(|(d, _)| d.join("assets").join(p).is_dir());
        // An import made by an older version says what adding the files again gets (D-45).
        if self.imports.is_none() {
            self.imports = self.installed.as_ref().map(|(d, _)| crate::notes::status(d));
        }
        let stale = |from: &str| self.imports.as_ref().and_then(|s| crate::notes::stale_line(s, from));
        let (rom_stale, lg_stale) = (stale("FireRed"), stale("Let's Go"));

        let rom_added = added("battle");
        let installed = self.installed.is_some();
        let rom_chip = file_chip(installed, rom_added, rom_stale.is_some(), self.rom.path.is_some(), self.rom.error().is_some());
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pokémon FireRed").text_style(egui::TextStyle::Name("card".into())).strong());
                ui.label(RichText::new("adds battle sprites, music and sounds").color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| chip(ui, rom_chip));
            });
            let (picked, cleared) = file_row(ui, "Game file (.gba)", self.rom.path.as_deref(), ("Game Boy Advance game", &["gba"]), "Choose your Pokémon FireRed (USA) file");
            if cleared {
                self.rom.clear();
            }
            if let Some(p) = picked {
                self.rom.choose(p, files::identify_rom_counted);
            }
            if self.rom.reading_row(ui) {
            } else if let (true, None, Some(line)) = (rom_added, &self.rom.path, &rom_stale) {
                row_todo(ui, line);
            } else if rom_added && self.rom.path.is_none() {
                row_status(ui, Some("Already added. Choose a file only to add it again."), None, "");
            } else {
                let empty = "Optional. Without it the game has no battle sprites, music or sounds.";
                row_status(ui, self.rom.ok().map(|r| r.name).as_deref(), self.rom.error(), empty);
            }
        });
        ui.add_space(12.0);

        let lg_added = added("letsgo");
        let bd_added = added("bdsp");
        let bd_stale = stale("Brilliant Diamond");
        let lg_chosen = self.game.path.is_some() || self.update.path.is_some() || self.keys.path.is_some();
        let lg_problem = self.game.error().is_some() || self.update.error().is_some() || self.keys.error().is_some() || self.letsgo().is_err();
        let lg_chip = file_chip(installed, lg_added, lg_stale.is_some(), lg_chosen, lg_problem);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pokémon: Let's Go").text_style(egui::TextStyle::Name("card".into())).strong());
                ui.label(RichText::new("adds 3D models, scenery and battle arenas").color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| chip(ui, lg_chip));
            });
            ui.label(RichText::new("Use your own copy of Let's Go, Pikachu! or Let's Go, Eevee!, and the keys file from your Switch (the same prod.keys file Switch emulators ask for).").color(DIM));
            ui.add_space(4.0);
            let tested = files::display_version(files::TESTED_UPDATE);
            let update_hint = format!("Recommended: update {tested} (v{}), the version setup was tested with.", files::TESTED_UPDATE);
            for (which, label, title) in [
                (0, "Game (.nsp)", "Choose your Let's Go game file"),
                (1, "Update (.nsp)", "Choose the Let's Go update file"),
            ] {
                let pick = if which == 0 { &mut self.game } else { &mut self.update };
                let (picked, cleared) = file_row(ui, label, pick.path.as_deref(), ("Switch game", &["nsp"]), title);
                if cleared {
                    pick.clear();
                }
                if let Some(p) = picked {
                    pick.choose(p, files::identify_nsp_counted);
                }
                let empty = if which == 0 { "Needed to add Let's Go." } else { update_hint.as_str() };
                if !pick.reading_row(ui) {
                    row_status(ui, pick.ok().map(|n| n.describe()).as_deref(), pick.error(), empty);
                }
                if let Some(note) = pick.ok().and_then(|n| n.version_note()) {
                    row_status(ui, None, None, &note);
                }
            }
            let (picked, cleared) = file_row(ui, "Keys (prod.keys)", self.keys.path.as_deref(), ("Keys file", &["keys", "txt"]), "Choose your prod.keys file");
            if cleared {
                self.keys.clear();
            }
            if let Some(p) = picked {
                self.keys.choose(p, files::identify_keys_counted);
            }
            if !self.keys.reading_row(ui) {
                row_status(ui, self.keys.ok().map(|_| "Keys file found".to_string()).as_deref(), self.keys.error(), "Needed to open the Let's Go files.");
            }
            ui.add_space(4.0);
            match self.letsgo() {
                Err(e) => {
                    marked(ui, Mark::Bad, RichText::new(e).color(ACCENT_DARK));
                }
                Ok(Some(lg)) => {
                    marked(ui, Mark::Note, RichText::new(install::letsgo_note(install::letsgo_program(&lg))).color(DIM));
                    if let Some(note) = install::world_memory_note(system::free_memory()) {
                        marked(ui, Mark::Current, RichText::new(note).color(ACCENT));
                    }
                }
                // Something to do: the accent dot and colour, never the finished row's tick.
                Ok(None) if lg_added && lg_stale.is_some() => {
                    marked(ui, Mark::Current, RichText::new(lg_stale.as_deref().unwrap_or_default()).color(ACCENT));
                }
                Ok(None) if lg_added => {
                    marked(ui, Mark::Done, RichText::new("Already added. Choose files only to add them again.").color(OK));
                }
                Ok(None) => {}
            }
        });
        // Brilliant Diamond (0.20.0, switched on; road item 9): optional. Its game file and update, opened with the keys file chosen for Let's
        // Go; the row says what it takes, what it adds and what you see without it (recipes.json, the README the same words).
        if let Some(row) = crate::notes::optional_row("bdsp_pokemon") {
            ui.add_space(12.0);
            let bd_chosen = self.bd_game.path.is_some() || self.bd_update.path.is_some();
            let bd_problem = self.bd_game.error().is_some() || self.bd_update.error().is_some() || self.bdsp().is_err();
            let bd_chip = file_chip(installed, bd_added, bd_stale.is_some(), bd_chosen, bd_problem);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(bd_card_title()).text_style(egui::TextStyle::Name("card".into())).strong());
                    ui.label(RichText::new("adds the Pokémon beyond the first 151").color(DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| chip(ui, bd_chip));
                });
                for (head, text) in [("Takes", &row.takes), ("Adds", &row.adds), ("Without it", &row.without)] {
                    ui.add(egui::Label::new(RichText::new(format!("{head}: {text}.")).color(DIM)).wrap());
                }
                ui.add_space(4.0);
                for (which, label, title) in [(0, "Game (.nsp)", "Choose your Brilliant Diamond game file"), (1, "Update (.nsp)", "Choose the Brilliant Diamond update file")] {
                    let pick = if which == 0 { &mut self.bd_game } else { &mut self.bd_update };
                    let (picked, cleared) = file_row(ui, label, pick.path.as_deref(), ("Switch game", &["nsp"]), title);
                    if cleared {
                        pick.clear();
                    }
                    if let Some(p) = picked {
                        pick.choose(p, files::identify_nsp_counted);
                    }
                    let empty = if which == 0 { "Needed to add Brilliant Diamond." } else { "Recommended: update 1.3.0 (v393216)." };
                    if !pick.reading_row(ui) {
                        row_status(ui, pick.ok().map(|n| n.describe()).as_deref(), pick.error(), empty);
                    }
                }
                ui.add_space(4.0);
                match self.bdsp() {
                    Err(e) => {
                        marked(ui, Mark::Bad, RichText::new(e).color(ACCENT_DARK));
                    }
                    Ok(Some(bd)) => {
                        let gb = install::bdsp_space(&bd).div_ceil(1 << 30);
                        marked(ui, Mark::Note, RichText::new(format!("Unpacking the game and building its Pokémon takes a quarter of an hour or more, and needs about {gb} GB of free space while it unpacks. Afterwards it uses about 0.4 GB.")).color(DIM));
                    }
                    // Its models gone (Let's Go's Pokémon made again replace the folder): the files are needed again.
                    Ok(None) if bd_added && bd_stale.is_some() => {
                        marked(ui, Mark::Current, RichText::new(bd_stale.as_deref().unwrap_or_default()).color(ACCENT));
                    }
                    Ok(None) if bd_added => {
                        marked(ui, Mark::Done, RichText::new("Already added. Choose files only to add them again.").color(OK));
                    }
                    Ok(None) => {}
                }
            });
        }
    }

    fn working(&mut self, ui: &mut egui::Ui) {
        let Some(job) = &self.job else { return };
        let s = job.status.lock().unwrap().clone();
        if s.finished {
            self.not_added_again = s.not_added.clone();
        }
        let failed = s.parts.iter().any(|p| p.state == State::Failed);
        let unfinished = if s.finished && !s.cancelled && !failed { s.unfinished } else { 0 };
        if s.finished {
            ui.heading(done_heading(s.cancelled, failed, s.unfinished));
        } else {
            ui.heading(if self.installed.is_some() { "Working…" } else { "Installing…" });
        }
        ui.add_space(12.0);
        card(ui, |ui| {
            for part in &s.parts {
                ui.horizontal(|ui| {
                    match part.state {
                        State::Waiting => mark(ui, Mark::Waiting),
                        State::Running => {
                            ring(ui);
                        }
                        State::Done => mark(ui, Mark::Done),
                        State::Failed => mark(ui, Mark::Bad),
                    }
                    ui.label(RichText::new(&part.title).strong());
                });
                if !part.message.is_empty() && (part.state == State::Failed || s.finished) {
                    let color = if part.state == State::Failed { BAD } else { DIM };
                    ui.horizontal(|ui| {
                        // Line the message up with the part title, past the 18 px mark.
                        ui.add_space(18.0 + ui.spacing().item_spacing.x);
                        ui.add(egui::Label::new(RichText::new(&part.message).color(color)).wrap());
                    });
                }
            }
        });
        ui.add_space(12.0);
        if unfinished > 0 {
            ui.add(egui::Label::new(unfinished_line(unfinished)).wrap());
            ui.add_space(8.0);
        }
        if !s.finished {
            ui.label(&s.activity);
            bar(ui, s.fraction);
            if let Some(t) = self.started {
                let secs = t.elapsed().as_secs();
                ui.label(RichText::new(format!("{}:{:02} elapsed", secs / 60, secs % 60)).small().color(DIM));
                // Nothing is stopped by itself here: the player is told, and decides. The line goes with the next sign of work.
                if let Some(minutes) = self.quiet.look(&s, t.elapsed()) {
                    ui.label(RichText::new(install::quiet_line(minutes)).color(BAD));
                }
            }
            return;
        }
        let game_ok = s.parts.first().is_some_and(|p| p.state == State::Done);
        // D-58: a file this update could not use is named in one line, with one button to choose it.
        if game_ok && !self.not_added_again.is_empty() {
            card(ui, |ui| {
                for line in &self.not_added_again {
                    ui.add(egui::Label::new(RichText::new(line).color(DIM)).wrap());
                }
                if ui.add(secondary("Choose files")).clicked() {
                    self.page = Page::GameFiles;
                }
            });
            ui.add_space(8.0);
        }
        if game_ok {
            ui.add_space(4.0);
            toggle(ui, &mut self.fullscreen, "Play in fullscreen (F12, or hold View on a controller, switches it any time)");
            ui.add_space(8.0);
            card(ui, |ui| {
                ui.label(RichText::new("Controls").strong());
                ui.add_space(2.0);
                egui::Grid::new("controls").num_columns(3).spacing([28.0, 6.0]).show(ui, |ui| {
                    for (i, (action, keys, pad)) in [
                        ("", "Keyboard and mouse", "Controller"),
                        ("Move", "W A S D", "Left stick"),
                        ("Talk, continue", "Space", "A"),
                        ("Run", "Hold Shift", "Hold B"),
                        ("Look around", "Mouse", "Right stick"),
                        ("Settings", "Tab", "Menu"),
                        ("Fullscreen", "F12", "Hold View"),
                        ("Hide the text box", "F1", "Tap View"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if i == 0 {
                            ui.label("");
                            ui.label(RichText::new(keys).color(DIM));
                            ui.label(RichText::new(pad).color(DIM));
                        } else {
                            ui.label(action);
                            ui.label(RichText::new(keys).strong());
                            ui.label(RichText::new(pad).strong());
                        }
                        ui.end_row();
                    }
                });
            });
        }
        if failed {
            ui.add_space(8.0);
            ui.label(RichText::new("You can fix the problem and try again with \"Back to game files\". The game itself still works.").color(DIM));
            if ui.add(egui::Button::new(if self.show_details { "Hide details" } else { "Show details" }).small()).clicked() {
                self.show_details = !self.show_details;
            }
            if self.show_details && let Some(log) = &s.log_path {
                let text = std::fs::read_to_string(log).unwrap_or_default();
                let tail: Vec<&str> = text.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
                ui.add(egui::TextEdit::multiline(&mut tail.join("\n")).font(egui::TextStyle::Monospace).desired_rows(10).desired_width(f32::INFINITY));
                ui.label(RichText::new(format!("Full log: {}", log.display())).small().color(DIM));
            }
        }
    }

    fn uninstall_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(format!("Remove {APP_NAME}?"));
        ui.add_space(8.0);
        if let Some((dir, _)) = &self.installed {
            ui.label(format!("This removes the game from {}, its shortcuts, and the files setup made from your games.", dir.display()));
        }
        ui.label(RichText::new("Your own game files (FireRed, Let's Go, keys) are not touched.").color(DIM));
        ui.add_space(12.0);
        toggle(ui, &mut self.keep_save, "Keep my save and settings");
    }
}

/// The last screen's heading for a finished run.
fn done_heading(cancelled: bool, failed: bool, unfinished: usize) -> String {
    match (cancelled, failed, unfinished) {
        (true, _, _) => "Stopped".into(),
        (false, true, _) => "Finished, with a problem".into(),
        (false, false, 0) => "All set!".into(),
        (false, false, 1) => "Finished, with 1 place unfinished".into(),
        (false, false, n) => format!("Finished, with {n} places unfinished"),
    }
}

/// Under it, when places were left unbuilt: what builds them.
fn unfinished_line(n: usize) -> String {
    let (places, them) = if n == 1 { ("place", "it") } else { ("places", "them") };
    format!("{n} {places} could not be built. Open Setup again and click Repair the game to build {them} (your save stays).")
}

#[cfg(test)]
mod tests {
    use super::{FileChip, file_chip};
    use crate::system::version_newer;

    #[test]
    fn the_readme_says_the_brilliant_diamond_row_once() {
        // The row's words live in recipes.json (notes tests hold the README to them); the old "is not used yet" sentence is gone.
        let readme = include_str!("../../README.md");
        assert_eq!(readme.matches("Pokémon Brilliant Diamond or Shining Pearl is optional").count(), 0);
        assert_eq!(readme.matches("**Pokémon Brilliant Diamond**").count(), 1);
    }

    const BOTH_GAMES_KEYS: &str = "To add Brilliant Diamond or Shining Pearl, choose your keys file (prod.keys) in the Let's Go row too: it opens these games too.";
    const BOTH_GAMES_PROGRESS: &str = "Building the Brilliant Diamond or Shining Pearl Pokémon: 268 of 268";

    /// Every page at both window sizes, in today's font and in FireRed's: nothing draws wider than its box. The made-up game file's letters are
    /// 7 pixels wide, a pixel over most of FireRed's; the "long" page holds the longest names and a problem on every row.
    #[test]
    fn every_screen_fits_its_box_in_both_fonts() {
        use eframe::egui;
        assert_eq!(crate::pictures::PAGES[5].1, "done");
        // (and once with the card's title as long as it may come to be: "or Shining Pearl")
        for (firered, long, scale) in [(false, false, 1.0), (true, false, 1.0), (false, true, 1.0), (true, true, 1.0), (true, true, 1.25), (true, true, 1.5)] {
            super::BD_TITLE_LONG.set(long);
            for (w, h, _) in crate::pictures::SIZES {
                // (the last page also as a Setup that left 2 places unbuilt ends: "Finished, with 2 places unfinished" and its line)
                let pages = crate::pictures::PAGES.iter().enumerate().map(|(at, (_, page))| (at, *page, 0)).chain([(5, "done", 2)]);
                for (at, page, unfinished) in pages {
                    let ctx = egui::Context::default();
                    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
                    let source = crate::payload::Source::locate(Some("no-payload.zip".into())).unwrap();
                    let mut app = super::App::new(&cc, source, false, Some(std::env::temp_dir()));
                    app.pictures.as_mut().unwrap().show(at);
                    if firered {
                        ctx.set_fonts(super::fonts(crate::frfont::from_game(&crate::frfont::tests::made_up(64, 7))));
                        super::sizes(&ctx, true, scale);
                    }
                    ctx.set_pixels_per_point(scale);
                    let mut frame = eframe::Frame::_new_kittest();
                    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
                    for _ in 0..6 {
                        let _ = ctx.run_ui(input.clone(), |ui| eframe::App::ui(&mut app, ui, &mut frame));
                        if let Some(job) = app.job.as_ref().filter(|_| unfinished > 0) {
                            job.status.lock().unwrap().unfinished = unfinished;
                        }
                        // (the longest sentences that name both games, in the message line and the progress line; a page's first frame
                        // clears the message, so they are put back after each)
                        if long {
                            app.message = Some(BOTH_GAMES_KEYS.into());
                            if let Some(job) = app.job.as_ref() {
                                job.status.lock().unwrap().activity = BOTH_GAMES_PROGRESS.into();
                            }
                        }
                    }
                    assert!(unfinished == 0 || app.job.as_ref().is_some_and(|j| j.status.lock().unwrap().unfinished == 2), "the unfinished screen was not laid out");
                    assert!(app.wide.is_empty(), "{page} ({unfinished} unfinished) at {w}x{h}, FireRed's font {firered}, long title {long}, scale {scale}: {:?}", app.wide);
                }
            }
        }
    }

    #[test]
    fn firered_s_letters_stand_on_whole_screen_pixels_at_every_display_scale() {
        for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0] {
            for size in [16.0_f32, 32.0] {
                let pixels = super::whole(size, scale) * scale / 16.0;
                assert!((pixels - pixels.round()).abs() < 0.001 && pixels >= 1.0, "{size} at {scale}: {pixels} screen pixels to a font pixel");
                assert_eq!(pixels.round(), (size * scale / 16.0).floor(), "{size} at {scale}");
            }
        }
    }

    /// A Setup that left places unbuilt says so at its head, never "All set!"; with nothing unbuilt it is as it was.
    #[test]
    fn the_last_screen_names_the_places_left_unbuilt() {
        assert_eq!(super::done_heading(false, false, 0), "All set!");
        assert_eq!(super::done_heading(false, false, 1), "Finished, with 1 place unfinished");
        assert_eq!(super::done_heading(false, false, 2), "Finished, with 2 places unfinished");
        assert_eq!(super::done_heading(false, true, 2), "Finished, with a problem");
        assert_eq!(super::done_heading(true, false, 2), "Stopped");
        assert_eq!(super::unfinished_line(1), "1 place could not be built. Open Setup again and click Repair the game to build it (your save stays).");
        assert_eq!(super::unfinished_line(2), "2 places could not be built. Open Setup again and click Repair the game to build them (your save stays).");
        let stopped = [("t004pc01", "world"), ("t004pc01", "world dress"), ("t006r0501", "world")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(crate::install::unfinished_places(&stopped), 2);
    }

    #[test]
    fn a_game_file_card_s_chip_says_its_state() {
        // SL-4: a problem first, then a choice, then what the install already has.
        assert_eq!(file_chip(false, false, false, false, false), FileChip::NotChosen);
        assert_eq!(file_chip(true, false, false, false, false), FileChip::NotAdded);
        assert_eq!(file_chip(true, true, false, false, false), FileChip::Added);
        assert_eq!(file_chip(true, true, true, false, false), FileChip::AddedByOlder);
        assert_eq!(file_chip(true, true, true, true, false), FileChip::Chosen);
        assert_eq!(file_chip(false, false, false, true, true), FileChip::Problem);
    }

    #[test]
    fn only_a_newer_release_is_offered_as_an_update() {
        assert!(version_newer("0.3.0", "0.2.0"));
        assert!(version_newer("0.10.0", "0.9.0"));
        assert!(version_newer("1.0.0", "0.9.9"));
        assert!(!version_newer("0.2.0", "0.2.0"));
        assert!(!version_newer("0.2.0-dev.8", "0.2.0"));
        // After 1.0.0: betas are ordered, and a stable is newer than its own betas.
        assert!(version_newer("1.0.1-beta.2", "1.0.1-beta.1"));
        assert!(version_newer("1.0.1-beta.1", "1.0.0"));
        assert!(version_newer("1.0.1", "1.0.1-beta.9"));
        assert!(!version_newer("1.0.1-beta.1", "1.0.1"));
        assert!(!version_newer("1.0.1-beta.1", "1.0.1-beta.1"));
        assert!(!version_newer("0.1.0", "0.2.0"));
        assert!(!version_newer("", "0.2.0"));
        assert!(!version_newer("junk", "0.2.0"));
        assert!(!version_newer("0.3.0", "junk"));
    }
}
