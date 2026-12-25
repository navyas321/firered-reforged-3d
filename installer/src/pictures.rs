//! `--pictures <folder>`: Setup draws each page in a window that is never shown and saves a picture of
//! it, at the normal size and at the smallest (SETUP-new-look.md L3), for the owner's review and the
//! README. Nothing is installed, read from the player's game files or changed; the test computer is
//! streamed, so no window may appear.
use crate::ui::Page;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The pages drawn, by name, and the two window sizes.
pub const PAGES: [(Page, &str); 7] = [
    (Page::Welcome, "welcome"),
    (Page::Location, "location"),
    (Page::GameFiles, "game-files"),
    // The same page with the longest names and a problem on every row (L3, test 3).
    (Page::GameFiles, "game-files-long"),
    (Page::Working, "working"),
    (Page::Done, "done"),
    (Page::Uninstall, "uninstall"),
];
pub const SIZES: [(f32, f32, &str); 2] = [(900., 640., ""), (780., 560., "-small")];
/// The key check's frames: Enter on Location, see Your game files, Esc, see Location again.
pub const KEY_STEPS: u8 = 3;

/// A key press as the window would send it.
pub fn press(ctx: &egui::Context, key: egui::Key) {
    ctx.input_mut(|i| i.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }));
}

/// Frames drawn before each picture (a new page or size settles in a few).
const SETTLE: u32 = 6;

pub struct Pictures {
    dir: PathBuf,
    /// Index into SIZES x PAGES.
    at: usize,
    frames: u32,
    asked: bool,
    /// The picture, filled in by the window's screenshot callback.
    arrived: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    pub saved: Vec<String>,
    /// Pictures whose page drew something wider than its panel (L3): must stay empty.
    pub overflow: Vec<String>,
    /// After the pictures, the keys (L3 test 4): which press is next, and what each did.
    pub key_step: u8,
    pub keys: Vec<String>,
}

impl Pictures {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir, at: 0, frames: 0, asked: false, arrived: Arc::default(), saved: Vec::new(), overflow: Vec::new(), key_step: 0, keys: Vec::new() }
    }

    /// Sets up the page of PAGES[at] for a test, with no window to picture it.
    #[cfg(test)]
    pub fn show(&mut self, at: usize) {
        self.at = at;
    }

    /// The name of the picture being taken ("game-files-long"), to set up its page.
    pub fn current(&self) -> Option<&'static str> {
        self.page().map(|_| PAGES[self.at % PAGES.len()].1)
    }

    /// The page to show now, or None when every picture is saved (the window then closes).
    pub fn page(&self) -> Option<Page> {
        PAGES.get(self.at % PAGES.len()).filter(|_| self.at < PAGES.len() * SIZES.len()).map(|p| p.0)
    }

    fn name(&self) -> String {
        let (_, page) = PAGES[self.at % PAGES.len()];
        let (_, _, size) = SIZES[self.at / PAGES.len()];
        format!("setup-{page}{size}.png")
    }

    /// One frame: sizes the window, waits for the page to settle, asks for a picture, saves it when it
    /// arrives and moves on.
    pub fn frame(&mut self, ctx: &egui::Context, wide: &[&str]) {
        if self.page().is_none() {
            // The keys are checked by the App (it owns the pages); then the list is written and the window closes.
            if self.key_step < KEY_STEPS {
                ctx.request_repaint();
                return;
            }
            let _ = std::fs::write(self.dir.join("setup-pictures.json"), serde_json::json!({ "saved": self.saved, "overflow": self.overflow, "keys": self.keys }).to_string());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (w, h, _) = SIZES[self.at / PAGES.len()];
        if self.frames == 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        }
        self.frames += 1;
        ctx.request_repaint();
        let shot = self.arrived.lock().unwrap().take();
        if let Some(image) = shot {
            let name = self.name();
            if !wide.is_empty() {
                self.overflow.push(format!("{name}: {}", wide.join(", ")));
            }
            if save_png(&self.dir.join(&name), &image).is_ok() {
                self.saved.push(name);
            }
            self.at += 1;
            self.frames = 0;
            self.asked = false;
        } else if self.frames >= SETTLE && !self.asked {
            let slot = self.arrived.clone();
            ctx.request_screenshot(move |image| *slot.lock().unwrap() = Some(image));
            self.asked = true;
        }
    }
}

/// A made-up install for the Working and Done pictures: halfway through, or finished.
pub fn sample_job(finished: bool) -> crate::install::Job {
    use crate::install::{Part, State, Status};
    let part = |title: &str, state| Part { title: title.into(), state, message: String::new(), cause: String::new() };
    let mid = if finished { State::Done } else { State::Running };
    let last = if finished { State::Done } else { State::Waiting };
    let status = Status {
        parts: vec![part("Install the game", State::Done), part("Battle sprites, music and sounds from Pokémon FireRed", mid), part("Shortcuts", last)],
        activity: "Adding battle sprites, music and sounds".into(),
        fraction: Some(0.42),
        finished,
        ..Default::default()
    };
    crate::install::Job { status: Arc::new(Mutex::new(status)), cancel: Arc::default() }
}

fn save_png(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.size[0] as u32, image.size[1] as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    writer.write_image_data(&bytes).map_err(|e| e.to_string())
}
