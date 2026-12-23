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
/// The buttons under the line (RP-8, RP-11): F8, the kind, SEND IT are three presses.
pub(super) const SEND_CHOICES: [&str; 3] = ["SEND IT", "OPEN THE FOLDER", "CLOSE"];
/// The project's page for a new report (RP-11): a form in the repository, `.github/ISSUE_TEMPLATE/problem.yml`.
pub(super) const SEND_PAGE: &str = "https://github.com/navyas321/firered-reforged-3d/issues/new";

/// The longest address opened: Windows cuts one near 2,083 letters.
pub(super) const ADDRESS_MAX: usize = 2000;

/// A value in the address: spaces as "+" (shorter), everything else but letters, digits and - _ . ~ escaped.
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b' ' => "+".to_string(),
            b if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// The address SEND IT opens (RP-11): the form with its title, four facts and the report filled in, so that it can
/// be submitted as it opens. The report is `head` (cut at its end when it is too long by itself) and then as many of `newest`, from the
/// last one back, as fit.
pub(super) fn send_address(kind: Option<usize>, version: &str, build: &str, map: &str, head: &str, newest: &[&str]) -> String {
    // The form asks for the report: it is never left empty.
    let head = if head.is_empty() { "No report text was saved." } else { head };
    let kind = kind.and_then(|k| KINDS.get(k)).copied().unwrap_or("SOMETHING ELSE");
    let mut out = format!(
        "{SEND_PAGE}?template=problem.yml&title={}&kind={}&version={}&build={}&place={}&report=",
        enc(&format!("{kind}: {map}")),
        enc(kind),
        enc(version),
        enc(build),
        enc(map)
    );
    for c in head.chars() {
        let one = enc(c.encode_utf8(&mut [0; 4]));
        if out.len() + one.len() > ADDRESS_MAX {
            return out;
        }
        out.push_str(&one);
    }
    let mut room = ADDRESS_MAX.saturating_sub(out.len());
    let mut fit = Vec::new();
    for line in newest.iter().rev() {
        let one = format!("%0A{}", enc(line));
        if one.len() > room {
            break;
        }
        room -= one.len();
        fit.push(one);
    }
    out.extend(fit.into_iter().rev());
    out
}

/// The address for a report's text as report.txt holds it, scrubbed again (the player's own line was typed after
/// the first scrub): the kind, the line, version, when, where, open, rules, controls, screen, then the newest lines.
#[allow(clippy::too_many_arguments)]
pub(super) fn report_address(kind: Option<usize>, version: &str, build: &str, map: &str, report: &str, game: &Path, user_folder: Option<&str>, user: Option<&str>, pc: Option<&str>) -> String {
    const HEAD: [&str; 9] = ["Kind: ", "The player's line: ", "Version: ", "When: ", "Where: ", "Open: ", "Rules: ", "Controls: ", "Screen: "];
    let report = scrub(report, game, user_folder, user, pc);
    let head: Vec<&str> = report.lines().take_while(|l| !l.starts_with("Game files brought in")).filter(|l| HEAD.iter().any(|h| l.starts_with(h))).collect();
    let newest: Vec<&str> = report.lines().skip_while(|l| !l.starts_with("The game's last ")).collect();
    send_address(kind, version, build, map, &head.join("\n"), &newest.get(1..).unwrap_or_default())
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

/// The screen's rule (RP-7, RP-8): on the kinds, A picks one and goes to the line; under the line, A takes the
/// highlighted button, SEND IT first; on the last page A closes. B at any point closes, keeping the report.
pub(super) fn step(page: Page, cursor: usize, p: Press) -> (Page, usize, Then) {
    let n = match page {
        Page::Kind => KINDS.len(),
        Page::Line => SEND_CHOICES.len(),
        Page::Done => 1,
    };
    match (page, p) {
        (_, Press::Back) => (page, cursor, Then::Close),
        (_, Press::Up) => (page, (cursor + n - 1) % n, Then::Stay),
        (_, Press::Down) => (page, (cursor + 1) % n, Then::Stay),
        (Page::Kind, Press::Choose) => (Page::Line, 0, Then::Stay),
        (Page::Line, Press::Choose) if cursor == 0 => (Page::Done, 0, Then::Send),
        (Page::Line, Press::Choose) if cursor == 1 => (Page::Line, cursor, Then::OpenFolder),
        (Page::Line, Press::Choose) => (Page::Line, cursor, Then::Close),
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
    /// SEND IT put picture.png and report.txt on the clipboard: the last page says Ctrl+V attaches them.
    pub files: bool,
    /// Windows took no address (no browser is set up): the last page says so.
    pub unopened: bool,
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

/// With a seam set: the address, the text and the files' names go to `report-smoke-<who>-*` in its folder, and
/// nothing is opened or copied. True when it took them.
fn deliver_to_seam(who: &str, address: &str, text: &str, files: &[PathBuf]) -> bool {
    let Some(dir) = SEND_SEAM.get() else { return false };
    let names: Vec<String> = files.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    for (what, holds) in [("address", address.to_string()), ("text", text.to_string()), ("files", names.join("\n"))] {
        let _ = std::fs::write(dir.join(format!("report-smoke-{who}-{what}.txt")), holds);
    }
    true
}

fn version_and_build() -> (&'static str, &'static str) {
    (env!("CARGO_PKG_VERSION"), option_env!("FIRERED_BUILD").unwrap_or("local"))
}

/// The file beside the report that holds the address SEND IT opened: for a PC where no page came up (no browser, no network).
const PAGE_FILE: &str = "report-page.txt";

/// The files (else the text) on the clipboard and the form in the browser. Says (whether the files got there, whether Windows took the address).
/// Whether a page then came up is the browser's: the game makes no network call (RP-12).
fn open_form(address: &str, files: &[PathBuf], text: &str) -> (bool, bool) {
    let copied = copy_files(files);
    if !copied {
        copy_text(text);
    }
    (copied, open_address(address))
}

/// Windows opens the address in the player's browser; false when it has none to open it with.
#[cfg(windows)]
fn open_address(address: &str) -> bool {
    use std::ffi::c_void;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(window: *mut c_void, verb: *const u16, file: *const u16, args: *const u16, folder: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    const SHOW: i32 = 1;
    // SAFETY: both strings end in a zero and live through the call; the other pointers may be null.
    let code = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(address).as_ptr(), std::ptr::null(), std::ptr::null(), SHOW) };
    // ShellExecute's answer: over 32 is done, anything else an error (31: nothing opens this).
    code > 32
}
#[cfg(not(windows))]
fn open_address(_address: &str) -> bool {
    false
}

/// What the last page says: the heading and the line under it.
pub(super) fn done_text(unopened: bool, files: bool, stamp: &str) -> (&'static str, String) {
    if unopened {
        return ("NO BROWSER OPENED", format!("Your report is saved in reports\\{stamp}. Open the address in {PAGE_FILE} there in a browser."));
    }
    let picture = if files { "Ctrl+V in ANYTHING TO ADD attaches the picture".to_string() } else { format!("You may drag picture.png from reports\\{stamp} onto ANYTHING TO ADD") };
    ("IN YOUR BROWSER: PRESS SUBMIT", format!("You need a GitHub account. {picture}. Offline? {PAGE_FILE} there keeps the page for later."))
}

/// SEND IT (RP-11): opens the project's form in the browser with everything filled in, and puts picture.png and
/// report.txt on the clipboard for a player who wants them attached. The state file is never copied. The game
/// itself sends nothing (RP-12): the player submits in the browser, or does not. A test run only records.
fn send(screen: &mut ReportScreen) {
    let (version, build) = version_and_build();
    let game = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let dir = std::path::absolute(&screen.dir).unwrap_or_else(|_| screen.dir.clone());
    let text = std::fs::read_to_string(dir.join(FILES[1])).unwrap_or_default();
    let env = |name| std::env::var(name).ok();
    let address = report_address(screen.kind, version, build, &screen.map, &text, &game, env("USERPROFILE").as_deref(), env("USERNAME").as_deref(), env("COMPUTERNAME").as_deref());
    let files: Vec<PathBuf> = FILES[..2].iter().map(|f| dir.join(f)).filter(|f| f.exists()).collect();
    let _ = std::fs::write(dir.join(PAGE_FILE), &address);
    if deliver_to_seam("ingame", &address, &text, &files) || test_run(&std::env::args().collect::<Vec<_>>()) {
        screen.files = true;
        screen.sent.push(address);
        return;
    }
    let (copied, opened) = open_form(&address, &files, &text);
    screen.files = copied;
    screen.unopened = !opened;
}

/// REPORT A PROBLEM on the launcher after a run that did not end by itself: the project's form opens with the crash
/// log's newest entry filled in (nothing personal, RP-6), and the crash text's file goes on the clipboard. The game
/// makes no network call (RP-12); a test run only records. Returns the address and whether Windows took it.
pub(super) fn send_crash(game_folder: &Path) -> Option<(String, bool)> {
    const WHERE: &str = "the game closed unexpectedly";
    let (version, build) = version_and_build();
    let latest = |n| {
        scrub(
            &firered_native_prototype::crash_log::latest_entries(game_folder, n),
            game_folder,
            std::env::var("USERPROFILE").ok().as_deref(),
            std::env::var("USERNAME").ok().as_deref(),
            std::env::var("COMPUTERNAME").ok().as_deref(),
        )
    };
    let text = latest(2);
    let address = send_address(None, version, build, WHERE, latest(1).trim(), &[]);
    let dir = std::path::absolute(game_folder).unwrap_or_else(|_| game_folder.to_path_buf());
    let file = dir.join("crash-report.txt");
    let files = if std::fs::write(&file, &text).is_ok() { vec![file] } else { Vec::new() };
    let _ = std::fs::write(dir.join(PAGE_FILE), &address);
    if deliver_to_seam("launcher", &address, &text, &files) || test_run(&std::env::args().collect::<Vec<_>>()) {
        return Some((address, true));
    }
    let (_, opened) = open_form(&address, &files, &text);
    Some((address, opened))
}

/// The clipboard's list of files (CF_HDROP): DROPFILES (where the names start, a point, two yes/no words, the last
/// saying the names are wide), each name ended by a zero, and one zero more.
fn drop_list(files: &[PathBuf]) -> Vec<u8> {
    let mut out: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    for f in files {
        out.extend(f.to_string_lossy().encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    out.extend([0, 0]);
    out
}

fn copy_files(files: &[PathBuf]) -> bool {
    const FILE_DROP: u32 = 15;
    !files.is_empty() && set_clipboard(FILE_DROP, &drop_list(files))
}

fn copy_text(text: &str) -> bool {
    const UNICODE_TEXT: u32 = 13;
    set_clipboard(UNICODE_TEXT, &text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>())
}

/// Bytes onto the Windows clipboard in a format. Says whether they got there.
#[cfg(windows)]
fn set_clipboard(format: u32, bytes: &[u8]) -> bool {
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
    // SAFETY: the block is as long as `bytes`, is written while locked, and belongs to the clipboard once
    // SetClipboardData has taken it; it is freed here only when it was not taken.
    unsafe {
        let memory = GlobalAlloc(MOVEABLE, bytes.len());
        if memory.is_null() {
            return false;
        }
        let to = GlobalLock(memory) as *mut u8;
        if to.is_null() {
            GlobalFree(memory);
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len());
        GlobalUnlock(memory);
        // Another program may hold the clipboard for a moment: asked for ten times over 200 ms.
        if !(0..10).any(|_| {
            let got = OpenClipboard(std::ptr::null_mut()) != 0;
            if !got {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            got
        }) {
            GlobalFree(memory);
            return false;
        }
        EmptyClipboard();
        let taken = !SetClipboardData(format, memory).is_null();
        CloseClipboard();
        if !taken {
            GlobalFree(memory);
        }
        taken
    }
}
#[cfg(not(windows))]
fn set_clipboard(_format: u32, _bytes: &[u8]) -> bool {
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
    // Under the line the keyboard types and the arrows pick the button; Enter presses it and Esc keeps the report as
    // it is. A controller's A (Space with no letter typed) presses it, its B (Backspace with no key typed) keeps it.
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
        let choose = keys.just_pressed(KeyCode::Enter) || (keys.just_pressed(KeyCode::Space) && !typed_space);
        let close = keys.just_pressed(KeyCode::Escape) || (keys.just_pressed(KeyCode::Backspace) && !typed_backspace);
        let pressed = if close {
            Some(Press::Back)
        } else if choose {
            Some(Press::Choose)
        } else if keys.just_pressed(KeyCode::ArrowUp) {
            Some(Press::Up)
        } else if keys.just_pressed(KeyCode::ArrowDown) {
            Some(Press::Down)
        } else {
            None
        };
        keys.reset_all();
        if let Some(p) = pressed {
            act(screen, p);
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
    act(screen, p);
}

/// One press: the screen's rule and what it leads to.
fn act(screen: &mut ReportScreen, p: Press) {
    let (page, cursor, then) = step(screen.page, screen.cursor, p);
    screen.page = page;
    screen.cursor = cursor;
    match then {
        Then::Stay => {}
        Then::OpenFolder => open_folder(screen),
        Then::Send => {
            screen.save_answers();
            send(screen);
        }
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
    let state = format!("{:?} {} {:?} {} {pad_ui} {}", screen.page, screen.cursor, screen.kind, screen.line, screen.files);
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
            "SEND IT opens the project's report page with everything filled in. Nothing is sent before you press Submit there.".to_string(),
            if pad_ui { vec![(ok, "OK"), (back, "KEEP AS IT IS")] } else { vec![("Enter", "OK"), ("Esc", "KEEP AS IT IS")] },
        ),
        Page::Done => {
            let (heading, help) = done_text(screen.unopened, screen.files, &screen.stamp);
            (heading, help, vec![(ok, "OK"), (back, "CLOSE")])
        }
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
                        for (i, k) in SEND_CHOICES.iter().enumerate() {
                            parts::panel_button(b, &kit, k, i == cursor, t::Accent::Flame);
                        }
                    }
                    Page::Done => {
                        parts::panel_button(b, &kit, "CLOSE", true, t::Accent::Flame);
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
    fn the_last_page_says_what_happened_and_where_the_report_is() {
        let (heading, help) = done_text(true, true, "2026-12-22-2100");
        assert_eq!(heading, "NO BROWSER OPENED", "no browser is set up");
        assert!(help.contains("reports\\2026-12-22-2100") && help.contains(PAGE_FILE), "{help}");
        let (heading, help) = done_text(false, false, "2026-12-22-2100");
        assert_eq!(heading, "IN YOUR BROWSER: PRESS SUBMIT");
        assert!(help.contains("picture.png from reports\\2026-12-22-2100"), "the clipboard was held: {help}");
        assert!(help.contains("Offline?") && help.contains(PAGE_FILE), "no network: {help}");
        assert!(done_text(false, true, "s").1.contains("Ctrl+V"));
    }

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

    /// RP-7, RP-8: A walks kinds -> line, where SEND IT is under the cursor; its A sends; B closes anywhere.
    #[test]
    fn the_screen_goes_kind_line_done_and_b_always_closes() {
        assert_eq!(step(Page::Kind, 0, Press::Up), (Page::Kind, KINDS.len() - 1, Then::Stay));
        assert_eq!(step(Page::Kind, 2, Press::Choose), (Page::Line, 0, Then::Stay));
        assert_eq!(step(Page::Line, 0, Press::Choose), (Page::Done, 0, Then::Send));
        assert_eq!(step(Page::Line, 1, Press::Choose), (Page::Line, 1, Then::OpenFolder));
        assert_eq!(step(Page::Line, 2, Press::Choose), (Page::Line, 2, Then::Close));
        assert_eq!(step(Page::Line, 0, Press::Up), (Page::Line, 2, Then::Stay));
        assert_eq!(step(Page::Done, 0, Press::Choose), (Page::Done, 0, Then::Close));
        for page in [Page::Kind, Page::Line, Page::Done] {
            assert_eq!(step(page, 0, Press::Back).2, Then::Close);
        }
        assert!(KINDS.iter().chain(SEND_CHOICES.iter()).all(|k| !k.chars().any(|c| c.is_ascii_lowercase())), "choices in capitals (D-185)");
        let text = "FireRed Reforged 3D: a report of a problem\n\nKind: not chosen yet\n\nVersion: 0.8.0\n";
        let out = with_answers(text, Some(1), "  fell through the bridge ");
        assert!(out.contains("Kind: STUCK OR CANNOT GO ON\nThe player's line: fell through the bridge\n"), "{out}");
        assert!(with_answers(text, None, "").contains("Kind: not chosen\n"));
    }

    /// A made-up report.txt as `press` and `save_answers` leave it.
    fn made_report(lines: usize) -> String {
        let facts = Facts {
            version: "1.4.1 (build abc123)".into(),
            when: "2026-12-22 20.00.00".into(),
            place: "ROUTE 1 (Route1), tile 3, 4, facing north".into(),
            open: "the field".into(),
            rules: "MODERN".into(),
            settings: "volume = 5\n".into(),
            device: "keyboard and mouse".into(),
            screen: "1920 x 1080".into(),
            imports: vec![("FireRed".into(), true)],
            lines: (0..lines).map(|i| format!("log line {i} of the game")).collect(),
        };
        with_answers(&text(&facts), Some(1), "fell through C:\\Users\\Somebody by Somebody")
    }

    /// RP-11 (changed on purpose 12-22: the address now holds the report itself, so the form can be submitted as it
    /// opens; it used to hold four facts alone, in `the_address_holds_four_facts_and_nothing_personal`). The address holds the form, a title, the four facts and the report:
    /// kind, the player's line, version, when, where, open, rules, controls, screen and the game's newest lines, as many
    /// as fit in 2,000 letters; spaces are "+"; nothing personal.
    #[test]
    fn the_address_holds_the_report_and_nothing_personal() {
        let game = Path::new(r"C:\Users\Somebody\Games\FireRed");
        let a = report_address(Some(1), "0.7.4", "abc123", "Route 1 & VIRIDIAN CITY/Pok\u{e9}mon Center 1F", &made_report(200), game, Some(r"C:\Users\Somebody"), Some("Somebody"), None);
        assert!(a.starts_with("https://github.com/navyas321/firered-reforged-3d/issues/new?template=problem.yml&title="), "{a}");
        let query = a.split('?').nth(1).unwrap();
        let names: Vec<&str> = query.split('&').map(|p| p.split('=').next().unwrap()).collect();
        assert_eq!(names, ["template", "title", "kind", "version", "build", "place", "report"], "{a}");
        assert!(query.contains("kind=STUCK+OR+CANNOT+GO+ON&version=0.7.4&build=abc123&place=Route+1+%26+VIRIDIAN+CITY%2FPok%C3%A9mon+Center+1F&"), "{a}");
        for part in query.split('&') {
            let value = part.split_once('=').unwrap().1;
            assert!(value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%+".contains(&b)), "{part}");
        }
        assert!(a.len() <= ADDRESS_MAX && a.len() > ADDRESS_MAX - 80, "{}", a.len());
        let report = query.split_once("&report=").unwrap().1;
        for want in ["Kind%3A+STUCK", "The+player%27s+line%3A+fell+through+%3Cuser+folder%3E", "Version%3A+1.4.1", "When%3A+2026", "Where%3A+ROUTE+1", "Open%3A+the+field", "Rules%3A+MODERN", "Controls%3A+keyboard", "Screen%3A+1920", "log+line+199+of"] {
            assert!(report.contains(want), "{want} is not in {report}");
        }
        assert!(!a.contains("Somebody"), "{a}");
        assert!(!report.contains("log+line+0+of") && !report.contains("volume"), "{report}");
        assert!(report.find("log+line+198+of").unwrap() < report.find("log+line+199+of").unwrap(), "oldest first");
        // The longest names, and a crash entry longer than the room for it: still within the limit, cut at the end.
        let longest = send_address(Some(1), "10.20.30", &"f".repeat(40), &"W".repeat(120), &"long line\n".repeat(400), &[]);
        assert!(longest.len() <= ADDRESS_MAX, "{}", longest.len());
        assert!(longest.contains("&report=long+line%0A"), "{longest}");
        assert_eq!(send_address(None, "1", "b", "X", "r", &[]), send_address(Some(5), "1", "b", "X", "r", &[]), "no kind chosen reads as SOMETHING ELSE");
    }

    /// The clipboard's file list (CF_HDROP): a 20-byte header that says the names are wide, each name ended by a zero,
    /// one more zero at the end.
    #[test]
    fn the_clipboard_gets_a_list_of_files() {
        let bytes = drop_list(&[PathBuf::from(r"C:\a\picture.png"), PathBuf::from(r"C:\a\report.txt")]);
        assert_eq!(&bytes[..4], &20u32.to_le_bytes());
        assert_eq!(&bytes[16..20], &1u32.to_le_bytes());
        let wide: Vec<u16> = bytes[20..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(String::from_utf16(&wide).unwrap(), "C:\\a\\picture.png\0C:\\a\\report.txt\0\0");
    }

    /// The address SEND IT and REPORT A PROBLEM open names the issue form by its file and fills fields of it: every query name is `template` (the
    /// form's file, which exists), `title` (the form has a title) or the id of one of its inputs, so a form whose field is renamed fails here, not
    /// on a player's first report.
    #[test]
    fn every_field_of_the_address_is_one_of_the_issue_forms() {
        let form_path = &std::path::Path::new(firered_native_prototype::REPO_ROOT).join(".github/ISSUE_TEMPLATE/problem.yml");
        let form = std::fs::read_to_string(form_path).expect("the issue form .github/ISSUE_TEMPLATE/problem.yml");
        let ids: Vec<&str> = form.lines().filter_map(|l| l.trim().strip_prefix("id: ")).collect();
        let a = send_address(Some(0), "1.2.3", "abc", "ROUTE 1", "Kind: SOUND", &[]);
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
        // Every box the form requires is filled, so that it submits as it opens; also with no report text at all.
        let mut id = "";
        let mut required = Vec::new();
        for l in form.lines().map(str::trim) {
            if let Some(i) = l.strip_prefix("id: ") {
                id = i;
            } else if l == "required: true" {
                required.push(id);
            }
        }
        assert!(required.contains(&"report"), "{required:?}");
        let empty = send_address(None, "1.2.3", "abc", "ROUTE 1", "", &[]);
        for name in required {
            let value = empty.split_once(&format!("&{name}=")).map(|(_, v)| v.split('&').next().unwrap_or_default());
            assert!(value.is_some_and(|v| !v.is_empty()), "the required box {name} is not filled: {empty}");
        }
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
