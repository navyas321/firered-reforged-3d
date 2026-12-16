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

/// The rules in plain words (RP-4): the preset as OPTION names it, and with CUSTOM each row that differs
/// from MODERN.
pub(super) fn rules_words(r: firered_native_prototype::core::Rules) -> String {
    use firered_native_prototype::core::{Preset, Rules};
    let on = |b: bool| if b { "ON" } else { "OFF" };
    match r.preset() {
        Preset::Modern => "MODERN".into(),
        Preset::FireRed => "FIRERED ORIGINAL".into(),
        Preset::Custom => {
            let m = Rules::modern();
            let mut rows = Vec::new();
            for (name, mine, theirs) in [
                ("BOXES FROM THE MENU", r.boxes_from_menu, m.boxes_from_menu),
                ("MOVE MEMORY", r.remember_moves, m.remember_moves),
                ("MODERN BATTLES", r.split, m.split),
                ("AUTOSAVE", r.autosave.unwrap_or(true), m.autosave.unwrap_or(true)),
                ("CATCH FORMULA MODERN", r.catch_formula(), m.catch_formula()),
                ("POISON IN THE FIELD", r.poison_in_field(), m.poison_in_field()),
            ] {
                if mine != theirs {
                    rows.push(format!("{name} {}", on(mine)));
                }
            }
            // ABILITIES reads MODERN or FIRERED (AB-1), not ON or OFF.
            if r.day_night() != m.day_night() {
                rows.push(format!("DAY AND NIGHT {}", r.day_night().label()));
            }
            if r.abilities() != m.abilities() {
                rows.push(format!("ABILITIES {}", if r.abilities() { "MODERN" } else { "FIRERED" }));
            }
            format!("CUSTOM (from MODERN: {})", rows.join(", "))
        }
    }
}

/// The Windows version (RP-4), as the system reports it, without opening anything.
#[cfg(windows)]
pub(super) fn windows_version() -> String {
    #[repr(C)]
    struct Info {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut Info) -> i32;
    }
    let mut info = Info { size: std::mem::size_of::<Info>() as u32, major: 0, minor: 0, build: 0, platform: 0, csd: [0; 128] };
    // SAFETY: RtlGetVersion fills a caller-owned OSVERSIONINFOW whose size is set.
    if unsafe { RtlGetVersion(&mut info) } == 0 {
        format!("Windows {}.{} build {}", info.major, info.minor, info.build)
    } else {
        "Windows (version not known)".into()
    }
}
#[cfg(not(windows))]
pub(super) fn windows_version() -> String {
    std::env::consts::OS.to_string()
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
    (menu, pad, log, mut screen): (Res<start_menu::StartMenu>, Res<gamepad::Pad>, Res<GameLog>, ResMut<ReportScreen>),
    (window, adapter): (Single<&Window, With<bevy::window::PrimaryWindow>>, Option<Res<bevy::render::renderer::RenderAdapterInfo>>),
) {
    // OPTION's REPORT A PROBLEM asks a few frames ahead, once OPTION is off the screen (RP-2).
    let asked = screen.pending == 1;
    screen.pending = screen.pending.saturating_sub(1);
    if !(keys.just_pressed(KeyCode::F8) || asked) || !session.active || screen.open {
        return;
    }
    let stamp = persistence::local_stamp();
    let saves = session.folder();
    let dir = folder(&saves, &stamp);
    let game = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let map = s.world.map(&s.game.map);
    let place_name = map.name.to_string();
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
        place: format!("{} ({}), tile {}, {}, facing {}", map.name, map.source, s.game.position.0, s.game.position.1, match (s.game.facing.0, s.game.facing.1) {
            (0, -1) => "north",
            (0, 1) => "south",
            (1, 0) => "east",
            (-1, 0) => "west",
            _ => "nowhere",
        }),
        open,
        rules: rules_words(session.state.rules.unwrap_or_else(firered_native_prototype::core::Rules::modern)),
        settings: std::fs::read_to_string(&p.path).unwrap_or_default(),
        device: if pad.shows_pad() { "a controller".into() } else { "keyboard and mouse".into() },
        screen: format!(
            "{} x {}; graphics: {}; {}",
            window.physical_width(),
            window.physical_height(),
            adapter.as_ref().map_or("not known yet".to_string(), |a| format!("{} ({:?}, driver {} {})", a.name, a.backend, a.driver, a.driver_info)),
            windows_version()
        ),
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
            crate::flat_check::shoot(&mut c, dir.join(FILES[0]));
            prune(&saves.join("reports"));
            // The small screen asks what kind of problem it is (RP-7); the game waits behind it.
            *screen = ReportScreen { open: true, just_changed: true, dir, stamp, map: place_name, ..default() };
        }
        Err(e) => session.notice = Some((format!("The report could not be saved: {e}"), super::persistence::NOTE_FRAMES)),
    }
}

/// The kinds of problem (RP-7), in capitals as the game's choices are.
pub(super) const KINDS: [&str; 6] = ["LOOKS WRONG", "STUCK OR CANNOT GO ON", "WRONG TEXT OR NUMBER", "SOUND", "CONTROLS", "SOMETHING ELSE"];
/// The longest line a player may add (RP-7).
pub(super) const LINE_MAX: usize = 80;
/// DONE's buttons (RP-8, RP-11).
pub(super) const DONE_CHOICES: [&str; 3] = ["SEND IT", "OPEN THE FOLDER", "CLOSE"];
/// The project's page for a new report (RP-11): a form in the repository, `.github/ISSUE_TEMPLATE/problem.yml`.
pub(super) const SEND_PAGE: &str = "https://github.com/navyas321/firered-reforged-3d/issues/new";

/// The address SEND IT opens (RP-11): the form with its title and four facts filled in, and nothing else. No
/// name, path or line of the player goes into an address; the report's text travels on the clipboard.
pub(super) fn send_address(kind: Option<usize>, version: &str, build: &str, map: &str) -> String {
    fn enc(s: &str) -> String {
        s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
    }
    let kind = kind.and_then(|k| KINDS.get(k)).copied().unwrap_or("SOMETHING ELSE");
    format!(
        "{SEND_PAGE}?template=problem.yml&title={}&kind={}&version={}&build={}&place={}",
        enc(&format!("{kind}: {map}")),
        enc(kind),
        enc(version),
        enc(build),
        enc(map)
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Kind,
    Line,
    Done,
}

/// One press on the report screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Up,
    Down,
    Choose,
    Back,
}

/// What a press leads to beside the page and highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Then {
    Stay,
    Close,
    OpenFolder,
    Send,
}

/// The screen's rule (RP-7, RP-8): on the kinds, A picks one and goes to the line; on the line, A goes on
/// to DONE; on DONE, A takes the highlighted button. B at any point closes, keeping the report as it is.
pub(super) fn step(page: Page, cursor: usize, p: Press) -> (Page, usize, Then) {
    let n = match page {
        Page::Kind => KINDS.len(),
        Page::Line => 1,
        Page::Done => DONE_CHOICES.len(),
    };
    match (page, p) {
        (_, Press::Back) => (page, cursor, Then::Close),
        (_, Press::Up) => (page, (cursor + n - 1) % n, Then::Stay),
        (_, Press::Down) => (page, (cursor + 1) % n, Then::Stay),
        (Page::Kind, Press::Choose) => (Page::Line, 0, Then::Stay),
        (Page::Line, Press::Choose) => (Page::Done, 0, Then::Stay),
        (Page::Done, Press::Choose) if cursor == 0 => (Page::Done, cursor, Then::Send),
        (Page::Done, Press::Choose) if cursor == 1 => (Page::Done, cursor, Then::OpenFolder),
        (Page::Done, Press::Choose) => (Page::Done, cursor, Then::Close),
    }
}

/// report.txt with the kind and the player's line in place of "Kind: not chosen yet".
pub(super) fn with_answers(text: &str, kind: Option<usize>, line: &str) -> String {
    let kind = kind.and_then(|k| KINDS.get(k)).copied().unwrap_or("not chosen");
    let mut answer = format!("Kind: {kind}");
    if !line.trim().is_empty() {
        answer.push_str(&format!("\nThe player's line: {}", line.trim()));
    }
    text.replacen("Kind: not chosen yet", &answer, 1)
}

/// The report screen (RP-7, RP-8).
#[derive(Resource, Default)]
pub(super) struct ReportScreen {
    pub open: bool,
    pub just_changed: bool,
    pub page: Page,
    pub cursor: usize,
    pub kind: Option<usize>,
    pub line: String,
    pub dir: PathBuf,
    pub stamp: String,
    root: Option<Entity>,
    drawn: Option<String>,
    /// The folders "opened" in a test run, where nothing is ever opened (RP test 7).
    pub opened: Vec<PathBuf>,
    /// The map's name when the report was made, for SEND IT's address.
    pub map: String,
    /// The addresses "sent to" in a test run, where no browser is ever opened (RP test 7).
    pub sent: Vec<String>,
    /// SEND IT was pressed: the page says what to do in the browser.
    pub sending: bool,
    /// Frames until OPTION's REPORT A PROBLEM makes the report (0: none asked).
    pub pending: u8,
}

impl ReportScreen {
    /// The game waits behind the screen.
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_changed
    }
    /// Writes the answers into report.txt (the picture and the state are not touched).
    fn save_answers(&self) {
        let path = self.dir.join(FILES[1]);
        if let Ok(text) = std::fs::read_to_string(&path) {
            let _ = std::fs::write(&path, with_answers(&text, self.kind, &self.line));
        }
    }
}

/// OPEN THE FOLDER (RP-8): the one way the game opens anything for a report. A test run only records it, so
/// no window opens on the test PC (the owner streams it).
fn open_folder(screen: &mut ReportScreen) {
    if test_run(&std::env::args().collect::<Vec<_>>()) {
        screen.opened.push(screen.dir.clone());
    } else {
        let _ = std::process::Command::new("explorer.exe").arg(&screen.dir).spawn();
    }
}

/// A smoke's folder: where SEND IT and the launcher's REPORT A PROBLEM write the address they would open and the text they would copy, instead of
/// opening the browser and the clipboard (report_smoke.rs). Unset in every real run and every other test.
static SEND_SEAM: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Sets the seam (the report smoke's start).
pub(super) fn set_send_seam(dir: PathBuf) {
    let _ = SEND_SEAM.set(dir);
}

/// With a seam set: the address and the text go to `report-smoke-<who>-address.txt` and `-text.txt` in its folder, and nothing is opened or copied.
/// True when it took them.
fn deliver_to_seam(who: &str, address: &str, text: &str) -> bool {
    let Some(dir) = SEND_SEAM.get() else { return false };
    let _ = std::fs::write(dir.join(format!("report-smoke-{who}-address.txt")), address);
    let _ = std::fs::write(dir.join(format!("report-smoke-{who}-text.txt")), text);
    true
}

/// SEND IT (RP-11): puts report.txt's text on the clipboard and opens the project's form in the browser, with
/// the title and four facts in the address. The game itself makes no network call (RP-12): the player sends
/// the report from the browser, or does not. A test run only records the address.
fn send(screen: &mut ReportScreen) {
    let address = send_address(screen.kind, env!("CARGO_PKG_VERSION"), option_env!("FIRERED_BUILD").unwrap_or("local"), &screen.map);
    screen.sending = true;
    let text = std::fs::read_to_string(screen.dir.join(FILES[1])).ok();
    if deliver_to_seam("ingame", &address, text.as_deref().unwrap_or_default()) {
        screen.sent.push(address);
        return;
    }
    if test_run(&std::env::args().collect::<Vec<_>>()) {
        screen.sent.push(address);
        return;
    }
    if let Some(text) = text {
        copy_text(&text);
    }
    let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &address]).spawn();
}

/// REPORT A PROBLEM on the launcher after a run that did not end by itself: the crash log's newest entries (nothing personal, RP-6) go on the
/// clipboard and the project's form opens, with the title and facts in the address. The game makes no network call (RP-12); a test run only
/// returns the address. Returns the address.
pub(super) fn send_crash(game_folder: &Path) -> Option<String> {
    let address = send_address(None, env!("CARGO_PKG_VERSION"), option_env!("FIRERED_BUILD").unwrap_or("local"), "the game closed unexpectedly");
    let user_folder = std::env::var("USERPROFILE").ok();
    let text = scrub(
        &firered_native_prototype::crash_log::latest_entries(game_folder, 2),
        game_folder,
        user_folder.as_deref(),
        std::env::var("USERNAME").ok().as_deref(),
        std::env::var("COMPUTERNAME").ok().as_deref(),
    );
    if deliver_to_seam("launcher", &address, &text) {
        return Some(address);
    }
    if test_run(&std::env::args().collect::<Vec<_>>()) {
        return Some(address);
    }
    copy_text(&text);
    let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &address]).spawn();
    Some(address)
}

/// Text onto the Windows clipboard (CF_UNICODETEXT). Says whether it got there.
#[cfg(windows)]
fn copy_text(text: &str) -> bool {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
    }
    const MOVEABLE: u32 = 0x0002;
    const UNICODE_TEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the block is as long as `wide`, is written while locked, and belongs to the clipboard once
    // SetClipboardData has taken it; it is freed here only when it was not taken.
    unsafe {
        let memory = GlobalAlloc(MOVEABLE, wide.len() * 2);
        if memory.is_null() {
            return false;
        }
        let to = GlobalLock(memory) as *mut u16;
        if to.is_null() {
            GlobalFree(memory);
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
        GlobalUnlock(memory);
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            GlobalFree(memory);
            return false;
        }
        EmptyClipboard();
        let taken = !SetClipboardData(UNICODE_TEXT, memory).is_null();
        CloseClipboard();
        if !taken {
            GlobalFree(memory);
        }
        taken
    }
}
#[cfg(not(windows))]
fn copy_text(_text: &str) -> bool {
    false
}

/// PreUpdate, after the controller is read: the screen takes every key while it is up, so nothing behind it
/// moves (RP-7: the game waits and goes on exactly where it was).
pub(super) fn controls(mut keys: ResMut<ButtonInput<KeyCode>>, mut typed: MessageReader<bevy::input::keyboard::KeyboardInput>, mut screen: ResMut<ReportScreen>) {
    let typed: Vec<bevy::input::keyboard::KeyboardInput> = typed.read().cloned().collect();
    if !screen.open {
        if screen.just_changed {
            // The key that closed the screen is not also a key for what is behind it.
            screen.just_changed = false;
            keys.reset_all();
        }
        return;
    }
    if screen.just_changed {
        // F8 is not also an answer.
        screen.just_changed = false;
        keys.reset_all();
        return;
    }
    let screen = &mut *screen;
    // On the line the keyboard types; Enter goes on and Esc keeps it as it is. A controller's A (Space with no
    // letter typed) goes on, its B (Backspace with no key typed) keeps it as it is.
    if screen.page == Page::Line {
        use bevy::input::keyboard::Key;
        let mut typed_space = false;
        let mut typed_backspace = false;
        for ev in typed.iter().filter(|e| e.state.is_pressed()) {
            match &ev.logical_key {
                Key::Backspace => {
                    typed_backspace = true;
                    screen.line.pop();
                }
                Key::Space => {
                    typed_space = true;
                    if screen.line.chars().count() < LINE_MAX {
                        screen.line.push(' ');
                    }
                }
                Key::Character(t) => {
                    for ch in t.chars().filter(|c| !c.is_control()) {
                        if screen.line.chars().count() < LINE_MAX {
                            screen.line.push(ch);
                        }
                    }
                }
                _ => {}
            }
        }
        let went_on = keys.just_pressed(KeyCode::Enter) || (keys.just_pressed(KeyCode::Space) && !typed_space);
        let close = keys.just_pressed(KeyCode::Escape) || (keys.just_pressed(KeyCode::Backspace) && !typed_backspace);
        keys.reset_all();
        if went_on || close {
            screen.save_answers();
            if close {
                screen.open = false;
                screen.just_changed = true;
            } else {
                let (page, cursor, _) = step(screen.page, screen.cursor, Press::Choose);
                screen.page = page;
                screen.cursor = cursor;
            }
        }
        return;
    }
    let pressed = [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
        (KeyCode::Space, Press::Choose),
        (KeyCode::Enter, Press::Choose),
        (KeyCode::Escape, Press::Back),
        (KeyCode::Backspace, Press::Back),
        (KeyCode::ShiftLeft, Press::Back),
    ]
    .into_iter()
    .find(|(k, _)| keys.just_pressed(*k));
    keys.reset_all();
    let Some((_, p)) = pressed else { return };
    if screen.page == Page::Kind && p == Press::Choose {
        screen.kind = Some(screen.cursor);
        screen.save_answers();
    }
    let (page, cursor, then) = step(screen.page, screen.cursor, p);
    screen.page = page;
    screen.cursor = cursor;
    match then {
        Then::Stay => {}
        Then::OpenFolder => open_folder(screen),
        Then::Send => send(screen),
        Then::Close => {
            screen.save_answers();
            screen.open = false;
            screen.just_changed = true;
        }
    }
}

/// Draws the screen in the menus' look (RP-7).
pub(super) fn draw(mut c: Commands, mut screen: ResMut<ReportScreen>, fonts: Option<Res<ui_tokens::Fonts>>, icons: Option<Res<ui_icons::Icons>>, pad: Res<gamepad::Pad>) {
    use ui_parts as parts;
    use ui_tokens as t;
    let screen = &mut *screen;
    if !screen.open {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let pad_ui = pad.shows_pad();
    let state = format!("{:?} {} {:?} {} {pad_ui} {}", screen.page, screen.cursor, screen.kind, screen.line, screen.sending);
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let kit = parts::Kit { fonts: &fonts, icons: &icons, mock: false };
    use bevy::input::gamepad::GamepadButton as Gb;
    let (ok, back) = if pad_ui { (pad.name(Gb::South), pad.name(Gb::East)) } else { (prompt_keys::OK, prompt_keys::BACK) };
    let (question, help, prompts): (&str, String, Vec<(&str, &str)>) = match screen.page {
        Page::Kind => ("WHAT KIND OF PROBLEM?", format!("Saved in reports\\{}. Nothing is sent by itself.", screen.stamp), vec![(ok, "OK"), (back, "KEEP AS IT IS")]),
        Page::Line => (
            "ADD A LINE (YOU MAY LEAVE IT EMPTY)",
            if pad_ui { "Type on the keyboard if you like, or go on.".to_string() } else { format!("Type what happened, up to {LINE_MAX} letters.") },
            if pad_ui { vec![(ok, "GO ON"), (back, "KEEP AS IT IS")] } else { vec![("Enter", "GO ON"), ("Esc", "KEEP AS IT IS")] },
        ),
        Page::Done if screen.sending => (
            "IN YOUR BROWSER: PASTE, THEN SEND",
            "The report's text is copied. Paste it into THE REPORT, and drag picture.png onto ANYTHING TO ADD.".to_string(),
            vec![(ok, "OK"), (back, "CLOSE")],
        ),
        Page::Done => (
            "THE REPORT IS SAVED",
            format!("In reports\\{} beside your saves. SEND IT opens the project's page in your browser; nothing is sent by itself.", screen.stamp),
            vec![(ok, "OK"), (back, "CLOSE")],
        ),
    };
    let page = screen.page;
    let cursor = screen.cursor;
    let shown = if screen.line.is_empty() { "-".to_string() } else { format!("{}_", screen.line) };
    let root = c
        .spawn((Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, GlobalZIndex(t::MENU_Z + 20)))
        .with_children(|root| {
            parts::dim(root);
            parts::panel(root, Node { width: px(t::DIALOG_W + 120.), flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD)), row_gap: px(t::PANEL_ROW_GAP), ..default() }, |b| {
                b.spawn(kit.text(t::ROW_NAME, "REPORT A PROBLEM", t::INK));
                b.spawn(kit.text(t::BODY, question, t::INK));
                match page {
                    Page::Kind => {
                        for (i, k) in KINDS.iter().enumerate() {
                            parts::panel_button(b, &kit, k, i == cursor, t::Accent::Flame);
                        }
                    }
                    Page::Line => {
                        b.spawn(kit.text(t::BODY, shown.clone(), t::INK));
                    }
                    Page::Done => {
                        for (i, k) in DONE_CHOICES.iter().enumerate() {
                            parts::panel_button(b, &kit, k, i == cursor, t::Accent::Flame);
                        }
                    }
                }
            });
            parts::help_line(root, &kit, &help);
            parts::prompt_bar(root, &kit, &prompts);
        })
        .id();
    screen.root = Some(root);
}

pub(super) use fr3d_app_base::{GameLog, game_log};
use fr3d_app_base::log_line;

/// The engine's own log (warnings, errors and its info lines, as its filter lets through) into the same
/// store, beside the screen output Bevy already writes.
pub(super) fn log_layer(_app: &mut App) -> Option<bevy::log::BoxedLayer> {
    Some(Box::new(Tee))
}
/// The engine's log as Bevy's own formatter writes it (its default layer, unchanged), handed to the game's log writer instead of written
/// in the system that logged (log_out.rs): a write to standard error never waits in a frame.
pub(super) fn fmt_layer(_app: &mut App) -> Option<bevy::log::BoxedFmtLayer> {
    Some(Box::new(bevy::log::tracing_subscriber::fmt::Layer::default().with_writer(|| EventText(Vec::new()))))
}
/// One formatted event, given to the log writer whole when the formatter is done with it.
struct EventText(Vec<u8>);
impl std::io::Write for EventText {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Drop for EventText {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            firered_native_prototype::log_out::text(String::from_utf8_lossy(&self.0).into_owned());
        }
    }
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
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-report-test-{}", firered_native_prototype::test_run_id()));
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

    /// RP-7, RP-8: A walks kinds -> line -> DONE; DONE's A opens the folder or closes; B closes anywhere.
    #[test]
    fn the_screen_goes_kind_line_done_and_b_always_closes() {
        assert_eq!(step(Page::Kind, 0, Press::Up), (Page::Kind, KINDS.len() - 1, Then::Stay));
        assert_eq!(step(Page::Kind, 2, Press::Choose), (Page::Line, 0, Then::Stay));
        assert_eq!(step(Page::Line, 0, Press::Choose), (Page::Done, 0, Then::Stay));
        assert_eq!(step(Page::Done, 0, Press::Choose), (Page::Done, 0, Then::Send));
        assert_eq!(step(Page::Done, 1, Press::Choose), (Page::Done, 1, Then::OpenFolder));
        assert_eq!(step(Page::Done, 2, Press::Choose), (Page::Done, 2, Then::Close));
        for page in [Page::Kind, Page::Line, Page::Done] {
            assert_eq!(step(page, 0, Press::Back).2, Then::Close);
        }
        assert!(KINDS.iter().chain(DONE_CHOICES.iter()).all(|k| !k.chars().any(|c| c.is_ascii_lowercase())), "choices in capitals (D-185)");
        let text = "FireRed Reforged 3D: a report of a problem\n\nKind: not chosen yet\n\nVersion: 0.8.0\n";
        let out = with_answers(text, Some(1), "  fell through the bridge ");
        assert!(out.contains("Kind: STUCK OR CANNOT GO ON\nThe player's line: fell through the bridge\n"), "{out}");
        assert!(with_answers(text, None, "").contains("Kind: not chosen\n"));
    }

    /// RP-11 and RP test 3: SEND IT's address holds the form, a title and the four facts, escaped, and nothing
    /// a player typed or any path; the worst case stays well under 2,000 letters.
    #[test]
    fn the_address_holds_four_facts_and_nothing_personal() {
        let a = send_address(Some(1), "0.7.4", "abc123", "Route 1 & VIRIDIAN CITY/Pok\u{e9}mon Center 1F");
        assert!(a.starts_with("https://github.com/navyas321/firered-reforged-3d/issues/new?template=problem.yml&title="), "{a}");
        let query = a.split('?').nth(1).unwrap();
        let names: Vec<&str> = query.split('&').map(|p| p.split('=').next().unwrap()).collect();
        assert_eq!(names, ["template", "title", "kind", "version", "build", "place"], "{a}");
        assert!(query.contains("kind=STUCK%20OR%20CANNOT%20GO%20ON") && query.contains("version=0.7.4") && query.contains("build=abc123"), "{a}");
        assert!(query.contains("place=Route%201%20%26%20VIRIDIAN%20CITY%2FPok%C3%A9mon%20Center%201F"), "{a}");
        // Only letters, digits, - _ . ~ and % escapes after the "=" of each part: no space, quote, & or # slips in.
        for part in query.split('&') {
            let value = part.split_once('=').unwrap().1;
            assert!(value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%".contains(&b)), "{part}");
        }
        let longest = send_address(Some(1), "10.20.30", &"f".repeat(40), &"W".repeat(120));
        assert!(longest.len() < 2000, "{}", longest.len());
        assert_eq!(send_address(None, "1", "b", "X"), send_address(Some(5), "1", "b", "X"), "no kind chosen reads as SOMETHING ELSE");
    }

    /// The address SEND IT and REPORT A PROBLEM open names the issue form by its file and fills fields of it: every query name is `template` (the
    /// form's file, which exists), `title` (the form has a title) or the id of one of its inputs, so a form whose field is renamed fails here, not
    /// on a player's first report.
    #[test]
    fn every_field_of_the_address_is_one_of_the_issue_forms() {
        let form_path = &std::path::Path::new(firered_native_prototype::REPO_ROOT).join(".github/ISSUE_TEMPLATE/problem.yml");
        let form = std::fs::read_to_string(form_path).expect("the issue form .github/ISSUE_TEMPLATE/problem.yml");
        let ids: Vec<&str> = form.lines().filter_map(|l| l.trim().strip_prefix("id: ")).collect();
        let a = send_address(Some(0), "1.2.3", "abc", "ROUTE 1");
        let query = a.split('?').nth(1).unwrap();
        for part in query.split('&') {
            let (name, value) = part.split_once('=').unwrap();
            match name {
                "template" => assert!(form_path.with_file_name(value).exists(), "the form {value} is not in .github/ISSUE_TEMPLATE"),
                "title" => assert!(form.lines().any(|l| l.starts_with("title:")), "the form has no title"),
                _ => assert!(ids.contains(&name), "the address fills {name}, which no input of the form has (inputs: {ids:?})"),
            }
        }
        assert!(a.starts_with(SEND_PAGE));
    }

    /// RP-4: the rules in plain words, as OPTION names them.
    #[test]
    fn the_rules_read_as_option_names_them() {
        use firered_native_prototype::core::Rules;
        assert_eq!(rules_words(Rules::modern()), "MODERN");
        assert_eq!(rules_words(Rules::firered()), "FIRERED ORIGINAL");
        let mut r = Rules::modern();
        r.remember_moves = !r.remember_moves;
        let w = rules_words(r);
        assert!(w.starts_with("CUSTOM (from MODERN: MOVE MEMORY "), "{w}");
        assert!(!w.contains('{') && !w.contains("Rules"), "{w}");
        let mut a = Rules::modern();
        a.abilities = Some(false);
        assert_eq!(rules_words(a), "CUSTOM (from MODERN: ABILITIES FIRERED)");
        assert!(windows_version().starts_with("Windows"));
    }

    /// An `eprintln!` written in a module of the program (not in the base package) is in the store the report reads: the program's `eprintln!` is the base
    /// package's, through `#[macro_use] extern crate`.
    #[test]
    fn an_eprintln_in_the_program_reaches_the_report_store() {
        eprintln!("report test: a line from the program {}", 7);
        assert!(game_log().lines().iter().any(|l| l == "report test: a line from the program 7"));
    }
    /// The error line of a settings file that cannot be written reaches the report of a problem: the game's `eprintln!` (the base package's) puts
    /// it in the store, and the report text built from that store (as `press` builds it) carries it.
    #[test]
    fn a_failed_save_of_the_settings_is_in_the_report_text() {
        let wanted = "Cannot save prototype settings: ";
        let count = |lines: &[String]| lines.iter().filter(|l| l.starts_with(wanted)).count();
        let before = count(&game_log().lines());
        // A folder where the file should be: the write fails.
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-save-fails-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        crate::Preferences::load(dir.clone()).save();
        let lines = game_log().lines();
        assert!(count(&lines) > before, "the failed save wrote no line to the log");
        let facts = Facts {
            version: "v".into(),
            when: "w".into(),
            place: "p".into(),
            open: "o".into(),
            rules: "r".into(),
            settings: String::new(),
            device: "d".into(),
            screen: "s".into(),
            imports: Vec::new(),
            lines: lines.clone(),
        };
        let report = text(&facts);
        let failed: Vec<&String> = lines.iter().filter(|l| l.starts_with(wanted)).collect();
        for line in failed {
            assert!(report.lines().any(|r| r == line.as_str()), "the report lacks the line {line:?}");
        }
    }
}
