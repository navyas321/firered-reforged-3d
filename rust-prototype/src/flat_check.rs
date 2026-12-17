//! A flat picture fails every verdict that saved it (0.18.1, `capture-flat-check-everywhere`).
//!
//! The readme smoke passed with both pictures flat, and `capture` once reported PASS on flat black and flat blue (playtest-bugs-0.18.0:
//! capture-blank, flat-world-fresh-install). The flat check of #595 lived in two ride-smoke modes only. Now every picture a test run saves goes through
//! `shoot` (or `shoot_image`): the pixels are read as the picture is captured and counted, and
//!
//! * every smoke's result file is judged when it is written (`smoke_report::write` calls `judge`): a flat picture makes `passed` false and the file
//!   names the picture (`flat_pictures`); a picture whose pixels arrive after the file was written rewrites it (`late`);
//! * the capture runs (`--capture`, `--capture --shots`) end with `exit_code`, which is non-zero when a picture was flat, so the runner fails them.
//!
//! A picture is flat when the world's band of it (not the HUD strips: the top 12 % and the bottom 8 %) holds fewer than `FLAT_BELOW` distinct colours
//! (sampled every 5th pixel, 6 bits a channel): one colour, a sky and nothing else, black, or a plain fill.
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::path::PathBuf;
use std::sync::Mutex;

/// A picture with fewer distinct colours than this is flat. Measured on the stills of 2026-12-07 (#595): the blank ones count under 12, the
/// drawn worlds over 300.
pub const FLAT_BELOW: usize = 40;

/// What a picture is judged as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A picture of the world (with or without the HUD): the world band must hold `FLAT_BELOW` colours.
    World,
    /// A menu or a screen (a shop, the PC, the team, the launcher): mostly cream or white by design, so only a blank one fails: the whole frame holds
    /// fewer than `SCREEN_FLAT_BELOW` colours (one colour, or black).
    Screen,
}
/// A whole frame with fewer colours than this is blank (a screen has text, borders and fills: tens of colours).
pub const SCREEN_FLAT_BELOW: usize = 3;

/// Tests that fill the process's picture stores (this one and `sky_band`'s) hold this, so one never reads the other's pictures.
#[cfg(test)]
pub static STORE_LOCK: Mutex<()> = Mutex::new(());
/// Every picture saved so far: its file (with its folder), its distinct colours and the least that makes it not flat.
static PICTURES: Mutex<Vec<(PathBuf, usize, usize)>> = Mutex::new(Vec::new());
/// The last result file written, so a picture that lands after it can still fail it.
static REPORT: Mutex<Option<PathBuf>> = Mutex::new(None);

/// How many distinct colours a picture's pixels (4 bytes each) hold in its world band.
pub fn distinct_colours(data: &[u8], width: usize, height: usize) -> usize {
    let mut seen = std::collections::HashSet::new();
    for y in (height * 12 / 100..height * 92 / 100).step_by(5) {
        for x in (0..width).step_by(5) {
            let at = (y * width + x) * 4;
            if let Some(px) = data.get(at..at + 3) {
                seen.insert([px[0] >> 2, px[1] >> 2, px[2] >> 2]);
            }
        }
    }
    seen.len()
}

/// How many distinct colours the whole frame holds (every 5th pixel, 6 bits a channel).
pub fn screen_colours(data: &[u8], width: usize, height: usize) -> usize {
    let mut seen = std::collections::HashSet::new();
    for y in (0..height).step_by(5) {
        for x in (0..width).step_by(5) {
            let at = (y * width + x) * 4;
            if let Some(px) = data.get(at..at + 3) {
                seen.insert([px[0] >> 2, px[1] >> 2, px[2] >> 2]);
            }
        }
    }
    seen.len()
}

/// Notes a picture (its file and pixels). Returns whether it is flat.
pub fn record(file: &std::path::Path, data: Option<&[u8]>, width: usize, height: usize, kind: Kind) -> bool {
    // A picture with no pixels to read is as bad as a flat one: nothing proves anything was drawn.
    let (n, below) = match kind {
        Kind::World => (data.map_or(0, |d| distinct_colours(d, width, height)), FLAT_BELOW),
        Kind::Screen => (data.map_or(0, |d| screen_colours(d, width, height)), SCREEN_FLAT_BELOW),
    };
    pictures(&format!("the picture {}", file.display())).push((file.to_path_buf(), n, below));
    n < below
}

/// Whether the picture `file` is captured and saved: `on_captured_as` writes the file itself and notes it only once the write succeeded (a
/// failed write ends the run).
/// A poisoned list (a capture observer panicked while holding it) can never say: the run stops here, naming the picture.
pub fn captured(file: &std::path::Path) -> bool {
    pictures(&format!("a smoke waiting for the capture of {},", file.display())).iter().any(|p| p.0 == file)
}

/// How many pictures for `file` have been captured so far (each `ScreenshotCaptured` that reached `on_captured*`, which writes the file itself
/// and notes it only once the write succeeded, is one row): a capture asked for after this count is in once the count has grown, its file
/// written (a failed write ends the run there). A second picture of the same name is told from the first by the count.
pub fn captures(file: &std::path::Path) -> Result<usize, String> {
    PICTURES.lock().map(|v| captures_in(&v, file)).map_err(|e| format!("the pictures list is poisoned: {e}"))
}

/// The rows of `file` in a pictures list (`captures` reads the game's own list through it).
pub fn captures_in(list: &[(PathBuf, usize, usize)], file: &std::path::Path) -> usize {
    list.iter().filter(|(f, _, _)| f == file).count()
}

fn named((f, n, _): &(PathBuf, usize, usize)) -> String {
    format!("{} ({n} colours)", f.file_name().map_or(String::new(), |f| f.to_string_lossy().to_string()))
}

/// The pictures list, read for a verdict. A poisoned list (a capture observer panicked while holding it) can never say which pictures were flat:
/// the run stops here, naming what asked, so a broken list never reads as "no flat pictures".
fn pictures(asked: &str) -> std::sync::MutexGuard<'static, Vec<(PathBuf, usize, usize)>> {
    PICTURES.lock().unwrap_or_else(|e| panic!("flat check: {asked} reads the pictures list, but it is poisoned: {e}"))
}

/// Whether the capture of `file` has come back from the render side (`on_captured` recorded it).
pub fn capture_recorded(file: &std::path::Path) -> bool {
    pictures("capture_recorded").iter().any(|p| p.0 == file)
}

/// The flat pictures so far (all folders), named with their colours.
pub fn flat_pictures() -> Vec<String> {
    pictures("the flat pictures of the run").iter().filter(|p| p.1 < p.2).map(named).collect()
}

/// The flat pictures saved in the folder of a result file (or below it): the pictures of the run that wrote it. Another run's pictures, in
/// another folder, never judge it.
pub fn flat_pictures_of(report: &std::path::Path) -> Vec<String> {
    let Some(dir) = report.parent() else { return Vec::new() };
    pictures(&format!("the verdict of {}", report.display())).iter().filter(|p| p.1 < p.2 && p.0.starts_with(dir)).map(named).collect()
}

/// The exit of a capture run: success, or code 4 when a picture was flat (the runner fails any non-zero exit).
pub fn exit_code() -> AppExit {
    let flat = flat_pictures();
    let sky = super::sky_band::all_faults();
    if !sky.is_empty() {
        eprintln!("[sky-band] FAIL: ground in the sky: {}", sky.join("; "));
    }
    if flat.is_empty() && sky.is_empty() {
        AppExit::Success
    } else {
        if !flat.is_empty() {
            eprintln!("[flat-check] FAIL: flat picture(s): {}", flat.join(", "));
        }
        AppExit::from_code(4)
    }
}

/// A smoke's result (a JSON object) as it is judged: with a flat picture among the saved ones, `passed` is false and `flat_pictures` names them.
pub fn judge(m: &mut serde_json::Map<String, serde_json::Value>, report: &std::path::Path) {
    // C17: ground drawn in the sky in one of its field pictures fails it too (sky_band).
    super::sky_band::judge(m, report);
    let flat = flat_pictures_of(report);
    if flat.is_empty() {
        return;
    }
    m.insert("passed".into(), false.into());
    m.insert("flat_pictures".into(), flat.into());
}

/// Remembers the result file just written (for `late`).
pub fn wrote(path: &std::path::Path) {
    if let Ok(mut r) = REPORT.lock() {
        *r = Some(path.to_path_buf());
    }
}

/// A picture landed flat (or showed ground in the sky, `sky_band`) after the result was written: the file is judged again.
pub(super) fn late() {
    let Some(path) = REPORT.lock().ok().and_then(|r| r.clone()) else { return };
    let Ok(Ok(serde_json::Value::Object(mut m))) = std::fs::read(&path).map(|b| serde_json::from_slice(&b)) else { return };
    judge(&mut m, &path);
    let _ = std::fs::write(path, serde_json::to_vec_pretty(&m).unwrap_or_default());
}

pub fn on_captured(file: impl Into<PathBuf>) -> impl FnMut(On<ScreenshotCaptured>) {
    on_captured_as(file, Kind::World)
}

/// Writes a captured picture to `file` as Bevy's `save_to_disk` does (the alpha channel dropped: under HDR it holds brightness), and says
/// why it could not. Bevy's own observer only logs a failed write, so a run would go on and pass with the picture missing (#750 third read).
fn save(file: &std::path::Path, image: &Image) -> Result<(), String> {
    let picture = image.clone().try_into_dynamic().map_err(|e| e.to_string())?;
    picture.to_rgb8().save(file).map_err(|e| e.to_string())
}

/// The capture observer of every still: writes the picture to `file`, then notes it (`record`). A picture that cannot be written fails the run
/// here, naming the file: a still that is not on disk can never be judged, so the run never reads as passed without it.
pub fn on_captured_as(file: impl Into<PathBuf>, kind: Kind) -> impl FnMut(On<ScreenshotCaptured>) {
    let file = file.into();
    move |cap: On<ScreenshotCaptured>| {
        if let Err(e) = save(&file, &cap.image) {
            panic!("flat check: the picture {} could not be saved: {e}", file.display());
        }
        if record(&file, cap.image.data.as_deref(), cap.image.width() as usize, cap.image.height() as usize, kind) {
            late();
        }
    }
}

/// A picture asked for and not yet taken: every smoke's still goes through `shoot*`, and none is taken while the render side still has
/// meshes or textures to upload (`gpu_uploads`: it shows the sky and blank labels, finds c18-bike-world-not-drawn-1207, c06-screens-blank-
/// text-flat-blue, c13-start-hint-after-starter-c15-pad-blu) or a texture's mip chain is still being built. The game's own state decides,
/// never a count of frames; `release_shots` takes the picture the frame the render side has everything.
#[derive(Component)]
pub struct PendingShot {
    file: PathBuf,
    take: Option<Box<dyn FnOnce(&mut Commands) + Send + Sync>>,
    /// The render side's extract count the frame it was asked for (`GpuUploads::extracts`): it is taken only when the report that cannot have
    /// missed the assets of that frame says they are on the GPU (`GpuUploads::done_since`), not on a prepare that never saw them.
    asked_at: Option<u64>,
    /// Frames it has waited (the hang guard fails the run on it).
    waited: u32,
    /// The order it was asked in: stills are taken in this order, one a frame.
    seq: u64,
}

static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A still held this many frames for the render side's uploads is a hang: the run fails and names the still (a hang guard, not a wait: 4 MiB a
/// frame uploads 8 GB in about 2000, so 20 000 is ten times what the biggest place needs).
pub const UPLOAD_HANG_GUARD: u32 = 20_000;

fn ask(c: &mut Commands, file: PathBuf, take: impl FnOnce(&mut Commands) + Send + Sync + 'static) {
    let seq = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    c.spawn(PendingShot { file, take: Some(Box::new(take)), asked_at: None, waited: 0, seq });
}

/// Takes each asked-for picture once the render side has uploaded everything (see `PendingShot`). Runs in `Last`, after the frame's
/// commands, so a picture asked for in `Update` is taken on that same frame when nothing waits.
pub fn release_shots(
    mut c: Commands,
    uploads: Option<Res<super::gpu_uploads::GpuUploads>>,
    mip: Option<Res<super::letsgo_material::MipWork>>,
    mut pending: Query<(Entity, &mut PendingShot)>,
) {
    let now = uploads.as_deref().copied().unwrap_or_default();
    let mips = mip.is_some_and(|m| m.0 > 0);
    // In the order asked, and at most ONE a frame: the engine takes one picture of a window a frame and throws every other asked for in the
    // same frame away (bevy_render 0.17.3 screenshot.rs 241-247, "Duplicate render target"), so stills that waited together for the render
    // side and were all let go in one frame left one file of twelve (the timed looks run).
    let mut order: Vec<_> = pending.iter_mut().collect();
    order.sort_by_key(|(_, p)| p.seq);
    for (id, mut p) in order {
        // Asked for in `Update` of this very frame (this system runs in `Last`): the extract count the assets of the frame will be taken at.
        let since = *p.asked_at.get_or_insert(now.extracts);
        let busy = mips || !now.done_since(since);
        if busy && p.waited < UPLOAD_HANG_GUARD {
            p.waited += 1;
            continue;
        }
        assert!(
            !busy,
            "the still {} was held {UPLOAD_HANG_GUARD} frames and the render side is not done (mip chains being built: {mips}; uploads {now:?}: busy = the budget used up, unprepared = materials waiting for a picture, unmade = views with a pipeline not made, failed = things shown that can never be drawn): the run fails here",
            p.file.display()
        );
        if let Some(take) = p.take.take() {
            take(&mut c);
        }
        c.entity(id).despawn();
        break;
    }
}

/// Saves the window's picture to `file` and counts its colours. A field picture: the frame it is taken, it is checked for ground in the
/// sky from the game's camera and meshes (C17, `sky_band::check`; test runs only).
pub fn shoot(c: &mut Commands, file: impl Into<PathBuf>) {
    let file = file.into();
    ask(c, file.clone(), move |c| {
        let sky = file.clone();
        c.queue(move |w: &mut World| {
            super::sky_band::check(w, &sky);
            super::still_camera::write(w, &sky);
        });
        c.spawn(Screenshot::primary_window()).observe(on_captured(file));
    });
}

/// `shoot`, and when the still is taken `then` runs too (a sheet's still writes the screen box of its two Pokemon beside it). Through the same queue,
/// so it too is taken one a frame, in the order asked.
pub fn shoot_then(c: &mut Commands, file: impl Into<PathBuf>, then: impl FnMut(On<ScreenshotCaptured>) + Send + Sync + 'static) {
    let file = file.into();
    ask(c, file.clone(), move |c| {
        let sky = file.clone();
        c.queue(move |w: &mut World| {
            super::sky_band::check(w, &sky);
            super::still_camera::write(w, &sky);
        });
        c.spawn(Screenshot::primary_window()).observe(on_captured(file)).observe(then);
    });
}

/// Saves the window's picture of a menu or screen (a shop, the PC, the team, the launcher) to `file`: judged on the whole frame for blank only.
pub fn shoot_screen(c: &mut Commands, file: impl Into<PathBuf>) {
    let file = file.into();
    ask(c, file.clone(), move |c| {
        c.spawn(Screenshot::primary_window()).observe(on_captured_as(file, Kind::Screen));
    });
}

/// Saves a render target's picture to `file` and counts its colours.
pub fn shoot_image(c: &mut Commands, image: Handle<Image>, file: impl Into<PathBuf>) {
    let file = file.into();
    ask(c, file.clone(), move |c| {
        c.spawn(Screenshot::image(image)).observe(on_captured(file));
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn a_picture() -> Image {
        // Many colours (each sampled pixel its own), so the picture is never flat and never fails another test's verdict.
        let (w, h) = (64u32, 64u32);
        Image::new(
            bevy::render::render_resource::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            (0..w * h).flat_map(|i| [((i % w) * 4) as u8, ((i / w) * 4) as u8, (((i % w) ^ (i / w)) * 4) as u8, 0xFF]).collect(),
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        )
    }

    /// #750 third read: through the real capture path (an observed entity, `ScreenshotCaptured` triggered on it), the observer writes the file and
    /// the picture is captured only then; a picture that cannot be written (its folder does not exist) fails the run, naming the file.
    #[test]
    fn a_still_is_captured_only_once_its_file_is_written() {
        // The pictures list is one for the whole process: the tests that clear it or read it hold the store while they do (a parallel test clearing it
        // between the capture and the read took this one's row: it failed under load).
        let _store = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-flat-check-save-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("saved-still.png");
        // A still left by an earlier run is removed first (only "not there" is not an error), so the file below is this run's.
        if let Err(e) = std::fs::remove_file(&file) {
            assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{}: {e}", file.display());
        }
        assert!(!file.exists());
        let mut app = App::new();
        let still = app.world_mut().spawn_empty().observe(on_captured(file.clone())).id();
        assert!(!captured(&file));
        app.world_mut().trigger(ScreenshotCaptured { entity: still, image: a_picture() });
        assert!(file.exists(), "the observer wrote the picture");
        assert!(captured(&file), "and noted it once written");
    }

    #[test]
    #[should_panic(expected = "could not be saved")]
    fn a_still_that_cannot_be_saved_fails_the_run() {
        // The pictures list is one for the whole process: the tests that clear it or read it hold the store while they do (a parallel test clearing it
        // between the capture and the read took this one's row: it failed under load).
        let _store = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let file = firered_native_prototype::TestPath::new(format!("fr3d-flat-check-no-such-folder-{}", firered_native_prototype::test_run_id())).join("deeper").join("lost-still.png");
        let mut app = App::new();
        let still = app.world_mut().spawn_empty().observe(on_captured(file.to_path_buf())).id();
        app.world_mut().trigger(ScreenshotCaptured { entity: still, image: a_picture() });
    }

    /// A still asked for in the frame that assets were added is not taken on the report of a prepare that never saw them: it waits for the
    /// report two extracts after the one it was asked at, with the budget not used up and no material unprepared, and a mip chain waits too.
    #[test]
    fn a_still_waits_for_the_report_that_saw_its_frames_assets() {
        use super::super::gpu_uploads::GpuUploads;
        let mut app = App::new();
        app.insert_resource(GpuUploads { render_side: true, extracts: 5, ..default() }).add_systems(Last, release_shots);
        shoot(&mut app.world_mut().commands(), "a-still-test.png");
        app.world_mut().flush();
        let asked = |app: &mut App| app.world_mut().query::<&PendingShot>().iter(app.world()).count();
        app.update();
        assert_eq!(asked(&mut app), 1, "the report of the extract it was asked at has not seen the frame's assets");
        app.world_mut().resource_mut::<GpuUploads>().extracts = 6;
        app.update();
        assert_eq!(asked(&mut app), 1, "one extract later is the extract that took them in, not yet the one after their prepare");
        app.world_mut().resource_mut::<GpuUploads>().extracts = 7;
        app.world_mut().resource_mut::<GpuUploads>().unprepared = 2;
        app.update();
        assert_eq!(asked(&mut app), 1, "a material still waiting for a picture holds it");
        app.world_mut().resource_mut::<GpuUploads>().unprepared = 0;
        app.update();
        assert_eq!(asked(&mut app), 0, "taken once the report that saw the assets says they are on the GPU");
    }

    /// Stills asked for together are taken one a frame, in the order asked: the engine drops all but one picture of a window in a frame.
    #[test]
    fn stills_waiting_together_are_taken_one_a_frame() {
        use super::super::gpu_uploads::GpuUploads;
        let mut app = App::new();
        app.insert_resource(GpuUploads { render_side: true, extracts: 5, ..default() }).add_systems(Last, release_shots);
        for i in 0..3 {
            shoot(&mut app.world_mut().commands(), format!("together-{i}.png"));
        }
        app.world_mut().flush();
        let left = |app: &mut App| app.world_mut().query::<&PendingShot>().iter(app.world()).count();
        app.update();
        assert_eq!(left(&mut app), 3);
        app.world_mut().resource_mut::<GpuUploads>().extracts = 7;
        for want in [2, 1, 0] {
            app.update();
            assert_eq!(left(&mut app), want, "one still a frame");
        }
    }

    /// A frame of a drawn world, as a RGBA buffer: a sky band over ground with grass, paths and trees (hundreds of colours).
    fn a_drawn_world(w: usize, h: usize) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                if y < h / 3 {
                    [0x8A, 0xC8u8.wrapping_sub((y / 3) as u8), 0xE0, 0xFF]
                } else {
                    let grain = ((x * 7 + y * 13) ^ (x * y)) as u8;
                    [40u8.wrapping_add(grain / 3), 120u8.wrapping_add(grain / 2), 50u8.wrapping_add(grain / 5), 0xFF]
                }
            })
            .collect()
    }

    /// Through the real path of a smoke's verdict: pictures are noted as the capture observer notes them, the smoke writes its result as every
    /// smoke does (`smoke_report::write`), and the file on disk is what the runner reads. A real still leaves a PASS standing; a flat one (black,
    /// then flat blue) turns it into a FAIL that names the picture, in a smoke that said it passed; and a capture run's exit code is a failure.
    #[test]
    fn a_flat_picture_fails_the_verdict_and_a_real_still_does_not() {
        let _store = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (w, h) = (320usize, 180usize);
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-flat-check-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("smoke-result.json");
        let says_passed = || serde_json::json!({ "passed": true, "checks": [] }).to_string();
        let read = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&file).unwrap()).unwrap();

        // Case 1: the real still. Many colours in the world band: not flat, the smoke stays a PASS and the capture exits clean.
        PICTURES.lock().unwrap().clear();
        assert!(!record(&dir.join("still-route1.png"), Some(&a_drawn_world(w, h)), w, h, Kind::World), "a drawn world is not flat");
        crate::smoke_report::write(&file, says_passed()).unwrap();
        assert_eq!(read()["passed"], true, "a real still leaves the verdict alone");
        assert!(read().get("flat_pictures").is_none());
        assert_eq!(exit_code(), AppExit::Success);

        // Case 2: flat pictures. Flat black and flat blue (the capture-blank and flat-world rows): the same smoke now fails and names them.
        for (name, px) in [("flat-black.png", [0u8, 0, 0, 0xFF]), ("flat-blue.png", [0x20, 0x40, 0xC0, 0xFF])] {
            let flat: Vec<u8> = (0..w * h).flat_map(|_| px).collect();
            assert!(record(&dir.join(name), Some(&flat), w, h, Kind::World), "{name} is flat");
        }
        crate::smoke_report::write(&file, says_passed()).unwrap();
        let out = read();
        assert_eq!(out["passed"], false, "a flat picture fails a smoke that said it passed");
        let named = out["flat_pictures"].to_string();
        assert!(named.contains("flat-black.png") && named.contains("flat-blue.png") && !named.contains("still-route1.png"), "{named}");
        assert_ne!(exit_code(), AppExit::Success, "a capture run with a flat picture exits with a failure");

        // A menu screen (the shop: cream and white with a few lines and borders) is judged on the whole frame for blank only: it passes as a
        // screen though it is under 40 colours as a world picture; a blank (black) screen fails.
        let menu: Vec<u8> = (0..w * h).flat_map(|i| match (i % w / 40, i / w / 45) { (0, _) => [250u8, 245, 225, 255], (_, 0) => [255, 255, 255, 255], (1, _) => [200, 60, 40, 255], _ => [30, 30, 40, 255] }).collect();
        assert!(distinct_colours(&menu, w, h) < FLAT_BELOW, "the fixture menu is plain");
        assert!(!record(&dir.join("menu.png"), Some(&menu), w, h, Kind::Screen), "a plain menu is not a blank screen");
        assert!(record(&dir.join("blank-screen.png"), Some(&vec![0u8; w * h * 4]), w, h, Kind::Screen), "a black screen is blank");
        // Another folder's result is never judged by these pictures (the store is by folder, so tests and runs do not meet).
        let other = firered_native_prototype::TestPath::new(format!("fr3d-flat-check-test-other-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&other).unwrap();
        crate::smoke_report::write(other.join("smoke-result.json"), says_passed()).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(other.join("smoke-result.json")).unwrap()).unwrap()["passed"], true);
        crate::smoke_report::write(&file, says_passed()).unwrap();
        assert!(read()["flat_pictures"].to_string().contains("blank-screen.png") && !read()["flat_pictures"].to_string().contains("menu.png"));

        // A picture that lands after the result was written still fails it.
        PICTURES.lock().unwrap().clear();
        crate::smoke_report::write(&file, says_passed()).unwrap();
        assert_eq!(read()["passed"], true);
        assert!(record(&dir.join("late.png"), Some(&vec![9u8; w * h * 4]), w, h, Kind::World));
        wrote(&file);
        late();
        assert_eq!(read()["passed"], false);
        assert!(read()["flat_pictures"].to_string().contains("late.png"));

        // A picture that gave no pixels at all proves nothing and is flat.
        assert!(record(&dir.join("empty.png"), None, w, h, Kind::World));
        PICTURES.lock().unwrap().clear();
    }
}
