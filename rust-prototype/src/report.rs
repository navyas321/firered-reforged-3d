//! Reporting a problem (RP1, design REPORT-a-problem-from-the-game.md). One press of F8 saves the moment: a
//! folder `reports\<date time>\` beside the saves with exactly three files, `picture.png` (the screen),
//! `report.txt` (plain words: where, what was open, the rules, the settings, which game files are in, the
//! game's last lines) and `state.json` (the game at that instant in the save's own format). Nothing is sent:
//! the game has no network call for this (RP-12). Nothing personal is written: every path is given as
//! `<game folder>\...`, and the Windows user and PC names are replaced (RP-6). The newest ten are kept (RP-9).
use super::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::{Path, PathBuf};

/// The files a report holds, and no other (RP-3).
pub(super) const FILES: [&str; 3] = ["picture.png", "report.txt", "state.json"];
/// Reports kept; the oldest goes when one more is made (RP-9).
pub(super) const KEEP: usize = 10;

/// A report's folder: `reports\<stamp>` beside the saves.
pub(super) fn folder(saves: &Path, stamp: &str) -> PathBuf {
    saves.join("reports").join(stamp)
}

/// Text with nothing personal in it (RP-6): the game's folder becomes `<game folder>`, the Windows user's
/// folder `<user folder>`, and the user and PC names `<user>` and `<pc>`.
pub(super) fn scrub(text: &str, game: &Path, user_folder: Option<&str>, user: Option<&str>, pc: Option<&str>) -> String {
    let mut out = text.to_string();
    let game = game.to_string_lossy().to_string();
    let mut swaps: Vec<(String, &str)> = Vec::new();
    if !game.is_empty() {
        swaps.push((game.clone(), "<game folder>"));
        swaps.push((game.replace('\\', "/"), "<game folder>"));
    }
    if let Some(u) = user_folder.filter(|u| !u.is_empty()) {
        swaps.push((u.to_string(), "<user folder>"));
        swaps.push((u.replace('\\', "/"), "<user folder>"));
    }
    for (from, to) in swaps {
        out = replace_ignore_case(&out, &from, to);
    }
    for (name, to) in [(user, "<user>"), (pc, "<pc>")] {
        if let Some(n) = name.filter(|n| n.len() >= 2) {
            out = replace_ignore_case(&out, n, to);
        }
    }
    out
}

/// `text` with every `from` (any letter case: Windows paths and names ignore it) replaced by `to`.
fn replace_ignore_case(text: &str, from: &str, to: &str) -> String {
    let (low, find) = (text.to_lowercase(), from.to_lowercase());
    if find.is_empty() || low.len() != text.len() {
        return text.replace(from, to);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = low[at..].find(&find) {
        out.push_str(&text[at..at + i]);
        out.push_str(to);
        at += i + find.len();
    }
    out.push_str(&text[at..]);
    out
}

/// Removes the oldest reports so that `KEEP` remain, counting by folder name (the name is the date).
pub(super) fn prune(reports: &Path) {
    let Ok(read) = std::fs::read_dir(reports) else { return };
    let mut names: Vec<PathBuf> = read.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    names.sort();
    while names.len() > KEEP {
        let old = names.remove(0);
        // Only a report's own three files and its folder: nothing else is ever deleted.
        for f in FILES {
            let _ = std::fs::remove_file(old.join(f));
        }
        let _ = std::fs::remove_dir(&old);
    }
}

/// What a report says, in the design's order (RP-4).
pub(super) struct Facts {
    pub version: String,
    pub when: String,
    pub place: String,
    pub open: String,
    pub rules: String,
    pub settings: String,
    pub device: String,
    pub screen: String,
    pub imports: Vec<(String, bool)>,
    pub lines: Vec<String>,
}

/// report.txt (RP-4).
pub(super) fn text(f: &Facts) -> String {
    let mut out = String::new();
    out.push_str("FireRed Reforged 3D: a report of a problem\n\n");
    out.push_str("Kind: not chosen yet\n\n");
    out.push_str(&format!("Version: {}\nWhen: {}\n", f.version, f.when));
    out.push_str(&format!("Where: {}\nOpen: {}\n", f.place, f.open));
    out.push_str(&format!("Rules: {}\n", f.rules));
    out.push_str(&format!("Controls: {}\nScreen: {}\n", f.device, f.screen));
    out.push_str("Game files brought in by Setup:\n");
    for (what, yes) in &f.imports {
        out.push_str(&format!("  {what}: {}\n", if *yes { "yes" } else { "no" }));
    }
    out.push_str("\nSettings (config.ini):\n");
    for l in f.settings.lines() {
        out.push_str(&format!("  {l}\n"));
    }
    out.push_str(&format!("\nThe game's last {} lines:\n", f.lines.len()));
    for l in &f.lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// Which game files Setup has brought in, as yes or no per game (RP-4): by the folders the imports make.
pub(super) fn imports(assets: &Path) -> Vec<(String, bool)> {
    let some = |p: PathBuf| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some());
    vec![
        ("FireRed (music, battle pictures)".into(), some(assets.join("music")) || some(assets.join("battle"))),
        ("Let's Go (people, Pokémon, scenery)".into(), some(assets.join("models")) || some(assets.join("letsgo"))),
    ]
}

/// F8 (RP-1): saves the moment. The picture is taken by the engine a frame later into the same folder.
#[allow(clippy::too_many_arguments)]
pub(super) fn press(
    mut c: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<persistence::Session>,
    s: Res<Simulation>,
    p: Res<Preferences>,
    battle: Res<battle_screen::Screen>,
    (menu, pad, log): (Res<start_menu::StartMenu>, Res<gamepad::Pad>, Res<GameLog>),
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::F8) || !session.active {
        return;
    }
    let stamp = persistence::local_stamp();
    let saves = session.folder();
    let dir = folder(&saves, &stamp);
    let game = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let map = s.world.map(&s.game.map);
    let open = if battle.active {
        format!("a battle, turn {}: {} against {}", battle.battle.turn, battle.battle.mons[0].name, battle.battle.mons[1].name)
    } else if s.game.dialogue.is_some() {
        "a conversation".into()
    } else if p.menu {
        "OPTION".into()
    } else if menu.open {
        "the start menu".into()
    } else {
        "the field".into()
    };
    let facts = Facts {
        version: format!("{} (build {})", env!("CARGO_PKG_VERSION"), option_env!("FIRERED_BUILD").unwrap_or("local")),
        when: stamp.clone(),
        place: format!("{} ({}), tile {}, {}, facing {:?}", map.name, map.source, s.game.position.0, s.game.position.1, s.game.facing),
        open,
        rules: format!("{:?}", session.state.rules),
        settings: std::fs::read_to_string(&p.path).unwrap_or_default(),
        device: if pad.shows_pad() { "a controller".into() } else { "keyboard and mouse".into() },
        screen: format!("{} x {}", window.physical_width(), window.physical_height()),
        imports: imports(&game.join("assets")),
        lines: log.lines(),
    };
    let user_folder = std::env::var("USERPROFILE").ok();
    let text = scrub(&text(&facts), &game, user_folder.as_deref(), std::env::var("USERNAME").ok().as_deref(), std::env::var("COMPUTERNAME").ok().as_deref());
    let written = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(dir.join(FILES[1]), text))
        .map_err(|e| e.to_string())
        .and_then(|_| session.snapshot(&s.game))
        .and_then(|state| std::fs::write(dir.join(FILES[2]), state).map_err(|e| e.to_string()));
    match written {
        Ok(()) => {
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(FILES[0])));
            prune(&saves.join("reports"));
            session.notice = Some((format!("A report was saved: reports\\{stamp}"), 4.));
        }
        Err(e) => session.notice = Some((format!("The report could not be saved: {e}"), 4.)),
    }
}

/// The game's last lines (RP-4), kept in memory as they are written: everything the game prints to its
/// error stream goes through `GameLog::tee` once at start.
#[derive(Resource, Clone, Default)]
pub(super) struct GameLog(pub std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<String>>>);

/// Lines kept (RP-4).
pub(super) const LINES: usize = 300;

/// The one store of the game's last lines, filled from the first line on (before the app exists).
static LOG: std::sync::OnceLock<GameLog> = std::sync::OnceLock::new();
pub(crate) fn game_log() -> &'static GameLog {
    LOG.get_or_init(GameLog::default)
}
/// One line the game printed (the crate's `eprintln!` comes through here).
pub(crate) fn log_line(line: &str) {
    for l in line.lines() {
        game_log().push(l);
    }
}

/// The engine's own log (warnings, errors and its info lines, as its filter lets through) into the same
/// store, beside the screen output Bevy already writes.
pub(super) fn log_layer(_app: &mut App) -> Option<bevy::log::BoxedLayer> {
    Some(Box::new(Tee))
}
struct Tee;
struct Message(String);
impl bevy::log::tracing::field::Visit for Message {
    fn record_debug(&mut self, field: &bevy::log::tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        } else {
            self.0.push_str(&format!(" {}={value:?}", field.name()));
        }
    }
}
impl<S: bevy::log::tracing::Subscriber> bevy::log::tracing_subscriber::Layer<S> for Tee {
    fn on_event(&self, event: &bevy::log::tracing::Event<'_>, _ctx: bevy::log::tracing_subscriber::layer::Context<'_, S>) {
        let mut m = Message(String::new());
        event.record(&mut m);
        let meta = event.metadata();
        log_line(&format!("{} {}: {}", meta.level(), meta.target(), m.0));
    }
}

impl GameLog {
    pub fn lines(&self) -> Vec<String> {
        self.0.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default()
    }
    /// Adds one line, dropping the oldest past `LINES`.
    pub fn push(&self, line: &str) {
        if let Ok(mut l) = self.0.lock() {
            l.push_back(line.trim_end().to_string());
            while l.len() > LINES {
                l.pop_front();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RP test 1: nothing personal. Made-up paths and names never reach the text.
    #[test]
    fn a_report_names_no_person_and_no_pc() {
        let game = Path::new(r"C:\Users\Somebody\Games\FireRed Reforged 3D");
        let raw = r"Screenshot saved to C:\Users\Somebody\Games\FireRed Reforged 3D\saves\reports\x\picture.png
asset c:/users/somebody/games/firered reforged 3d/assets/models/red.glb
config at C:\Users\Somebody\AppData\Local\x.ini on DESKTOP-ABC123 by Somebody";
        let out = scrub(raw, game, Some(r"C:\Users\Somebody"), Some("Somebody"), Some("DESKTOP-ABC123"));
        for gone in ["Somebody", "somebody", "DESKTOP-ABC123"] {
            assert!(!out.contains(gone), "{gone} is still in:\n{out}");
        }
        assert!(out.contains(r"<game folder>\saves\reports\x\picture.png"), "{out}");
        assert!(out.contains("<game folder>/assets/models/red.glb"), "{out}");
        assert!(out.contains(r"<user folder>\AppData") && out.contains("<pc>") && out.contains("<user>"), "{out}");
    }

    /// RP test 2: a report holds its three files and no other; ten are kept and only their own files go.
    #[test]
    fn ten_reports_are_kept_and_only_their_files_are_removed() {
        assert_eq!(FILES, ["picture.png", "report.txt", "state.json"]);
        let dir = std::env::temp_dir().join(format!("fr3d-report-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let reports = dir.join("reports");
        for i in 0..12 {
            let f = reports.join(format!("2026-11-29 10.00.{i:02}"));
            std::fs::create_dir_all(&f).unwrap();
            for name in FILES {
                std::fs::write(f.join(name), b"x").unwrap();
            }
        }
        // Something that is not a report's file stays, and so does its folder.
        std::fs::write(reports.join("2026-11-29 10.00.00").join("mine.txt"), b"keep").unwrap();
        prune(&reports);
        let left: Vec<String> = std::fs::read_dir(&reports).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left.len(), KEEP + 1, "{left:?}");
        assert!(reports.join("2026-11-29 10.00.00").join("mine.txt").exists());
        assert!(!reports.join("2026-11-29 10.00.01").exists(), "the oldest report goes");
        assert!(reports.join("2026-11-29 10.00.11").join("state.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_keeps_its_last_lines() {
        let log = GameLog::default();
        for i in 0..LINES + 5 {
            log.push(&format!("line {i}\n"));
        }
        let l = log.lines();
        assert_eq!(l.len(), LINES);
        assert_eq!(l[0], "line 5");
        assert_eq!(l.last().unwrap(), &format!("line {}", LINES + 4));
    }
}
