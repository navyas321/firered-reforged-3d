//! `--pc-smoke --actor-scenes` (0.12.0, B-17), hidden and silent: A on a PC runs FireRed's own script, played by the player's own keys
//! through the game's real input (the key table, the field's update, the lists' repeat), start to end.
//!
//! Pass 1, the Pokemon Center's PC (Viridian City; the POKeDEX had and the game cleared, so the list has all five rows: the two flags
//! are the only things set by hand, and five POTIONs in the PC for a count to ask about): the screen flickers on, "booted up the PC", the
//! menu is asked. Every row is picked: 1 the storage (the boxes screen; B closes it), 2 the player's PC (the item storage: WITHDRAW
//! three of five, DEPOSIT two, TURN OFF), 3 PROF. OAK's PC (NO to the rating: its line, and back), 4 the HALL OF FAME (its stand-in
//! line, and the PC turns itself off as the Hall's own exit does).
//!
//! Pass 2, RED at the bedroom's PC (the cell below the sign whose script is the PC's, facing it): A, the same item storage with
//! the same keys, TURN OFF, and the bedroom's own shut-down script has run (the screen dark). Then the game is saved to a file with
//! the items stored, the PC's items are changed in the running game, and the file is loaded back into it: the stored items are the ones saved.
//!
//! Pictures pc-1-menu.png (the screen lit, the five rows), pc-2-boxes.png, pc-3-off.png and, of the item storage, pc-4-items-top.png,
//! pc-5-items-withdraw.png (the PC's list), pc-6-items-count.png (the quantity asked) and pc-7-items-deposited.png; the result to
//! pc-smoke-result.json; exit 1 on failure.
use super::{boxes_screen::BoxesScreen, field_screen, persistence, Simulation};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use firered_native_prototype::core::Slot;
use firered_native_prototype::{Cell, NORTH};
use std::path::PathBuf;

const MAP: &str = "viridian_center";
/// Before the Center's PC (the cell below it, facing north: lib.rs's own test of A on a PC).
const AT_PC: Cell = Cell(11, 2);
/// FLAG_SYS_POKEDEX_GET and FLAG_SYS_GAME_CLEAR: the two things the list's rows depend on that a new game lacks.
const FLAGS: [u16; 2] = [0x829, 0x82c];
/// The rows picked, in order (the last, the HALL OF FAME, ends the visit).
const PLAN: [usize; 4] = [0, 1, 2, 3];

/// The player's PC, played by keys: (the key, the picture taken just before it). ITEM STORAGE, WITHDRAW ITEM, the POTION, WITHDRAW, up
/// twice (three), A; the line read; B (CANCEL); down, DEPOSIT ITEM, the POTION, up once (two), A, the line read; B, B, B (TURN OFF).
const ITEM_STEPS: [(KeyCode, Option<usize>); 18] = [
    (KeyCode::Space, Some(3)),
    (KeyCode::Space, None),
    (KeyCode::Space, Some(4)),
    (KeyCode::Space, None),
    (KeyCode::ArrowUp, None),
    (KeyCode::ArrowUp, None),
    (KeyCode::Space, Some(5)),
    (KeyCode::Space, None),
    (KeyCode::Escape, None),
    (KeyCode::ArrowDown, None),
    (KeyCode::Space, None),
    (KeyCode::Space, None),
    (KeyCode::ArrowUp, None),
    (KeyCode::Space, None),
    (KeyCode::Space, Some(6)),
    (KeyCode::Escape, None),
    (KeyCode::Escape, None),
    (KeyCode::Escape, None),
];

#[derive(Resource, Default)]
pub(super) struct PcSmoke {
    result: Option<PathBuf>,
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    started: bool,
    begun: bool,
    running: bool,
    last_press: u32,
    /// Which pass (0 the Center, 1 the bedroom), which of PLAN is next, and the frames the first menu and the boxes have stood.
    pass: u8,
    step: usize,
    menu_t: Option<u32>,
    boxes_t: Option<u32>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    taken: [bool; 7],
    /// The item storage's steps taken in this pass, and whether the screen has been checked dark after the visit.
    item_i: usize,
    dark_done: bool,
    lit_seen: bool,
    boxes_seen: bool,
    lines: Vec<String>,
    done: bool,
    finish_at: Option<u32>,
    /// The pass 2 start: the frame it began.
    pass_t: u32,
}

const SHOTS: [&str; 7] = ["pc-1-menu", "pc-2-boxes", "pc-3-off", "pc-4-items-top", "pc-5-items-withdraw", "pc-6-items-count", "pc-7-items-deposited"];
const GAP: u32 = 16;
const LIMIT: u32 = 80_000;

impl PcSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[pc-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

fn held(slots: &[Slot], item: u16) -> u16 {
    slots.iter().filter(|s| s.item == item).map(|s| s.quantity).sum()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<PcSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    boxes: Res<BoxesScreen>,
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::Escape] {
        keys.release(k);
    }
    let shot = |sm: &mut PcSmoke, c: &mut Commands, n: usize| {
        if !sm.taken[n] {
            sm.taken[n] = true;
            crate::flat_check::shoot_screen(c, path.with_file_name(format!("{}.png", SHOTS[n])));
            sm.shots.push(format!("{}.png", SHOTS[n]));
        }
    };
    if let Some((_, pages, i)) = &s.game.dialogue {
        if let Some(line) = pages.get(*i).map(|l| l.replace('\n', " ").to_lowercase()) {
            if sm.lines.last() != Some(&line) {
                sm.lines.push(line);
            }
        }
    }
    if sm.frames > LIMIT {
        let (step, waiting, pass, item) = (sm.step, field.waiting_on(), sm.pass, sm.item_i);
        sm.check("the visit finishes in time", false, format!("stopped in pass {pass} at row step {step}, item step {item}: waiting {waiting} {:?}", sm.lines.last()));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    sm.lit_seen |= field.pc.lit();
    sm.boxes_seen |= boxes.open;
    let here = if sm.pass == 0 { MAP } else { "bedroom" };
    let idle = !field.active() && !field.entering() && s.game.map == here && s.game.dialogue.is_none() && !s.game.script_locked && s.game.pending_script.is_none() && !boxes.blocks_field();
    let ready = sm.frames >= sm.last_press + GAP;
    let potion = session.data.ids["ITEM_POTION"];
    let press = |sm: &mut PcSmoke, keys: &mut ButtonInput<KeyCode>, k: KeyCode| {
        keys.press(k);
        sm.last_press = sm.frames;
    };
    // The player's visit begins: the two flags, five POTIONs in the PC, the cell before the PC, A.
    if !sm.started {
        if sm.t == 10 {
            for f in FLAGS {
                session.state.events.flag_set(f);
            }
            session.state.pc_items = vec![Slot::default(); firered_native_prototype::core::PC_ITEMS_COUNT];
            session.state.pc_items[0] = Slot { item: potion, quantity: 5 };
        }
        if sm.t == 20 {
            s.place(MAP, AT_PC, Some(NORTH));
        }
        if sm.t > 300 && idle {
            sm.started = true;
        }
        return;
    }
    // The item storage, in either pass: the steps, each after the screen has had time to draw; a picture first where the step has one.
    if field.item_pc_active() {
        if ready && sm.item_i < ITEM_STEPS.len() {
            let (key, picture) = ITEM_STEPS[sm.item_i];
            match picture.filter(|n| !sm.taken[*n]) {
                Some(n) => {
                    shot(sm, &mut c, n);
                    sm.last_press = sm.frames + 24;
                }
                None => {
                    press(sm, &mut keys, key);
                    sm.item_i += 1;
                }
            }
        }
        return;
    }
    if sm.pass == 1 {
        // The bedroom's PC: RED at the cell below its sign, A, the keys above, TURN OFF; then the shut-down script has run.
        let at = s.world.map("bedroom").signs.iter().find(|x| x.script.ends_with("_EventScript_PC")).map(|x| x.at).unwrap_or(Cell(1, 1));
        sm.pass_t += 1;
        if sm.pass_t == 20 {
            s.place("bedroom", Cell(at.0, at.1 + 1), Some(NORTH));
        }
        if sm.pass_t < 300 {
            return;
        }
        let reading = s.game.dialogue.is_some();
        if ready && (reading || (idle && !sm.begun)) {
            sm.begun |= idle;
            press(sm, &mut keys, KeyCode::Space);
        }
        if sm.begun && sm.item_i == ITEM_STEPS.len() && idle && sm.pass_t > 400 {
            let (bag, pc) = (held(&session.state.bag.pockets[0], potion), held(&session.state.pc_items, potion));
            sm.check("the bedroom's PC: three taken out, two of three stored again, TURN OFF", bag == 2 && pc == 3, format!("bag {bag} pc {pc}"));
            sm.check("the bedroom's shut-down script has run: the screen is dark", !field.pc.lit(), String::new());
            // Saved with the items stored; the running game's PC changed; the file loaded into it: what was saved is what it holds.
            let dir = path.with_file_name("pc-smoke-saves");
            let _ = std::fs::create_dir_all(&dir);
            let file = super::files::path(&dir, super::files::Slot::Manual(1));
            session.save_for_test(Some(file.clone()));
            let saved = session.state.pc_items.clone();
            match session.save_now(&s.game) {
                Ok(_) => {
                    session.state.pc_items = vec![Slot::default(); firered_native_prototype::core::PC_ITEMS_COUNT];
                    let ether = session.data.ids["ITEM_ETHER"];
                    session.state.pc_items[0] = Slot { item: ether, quantity: 7 };
                    session.state.pc_items[1] = Slot { item: potion, quantity: 9 };
                    let sim = &mut *s;
                    *session = persistence::Session::open(file, true, &mut sim.game, &sim.world);
                    let loaded = session.state.pc_items.clone();
                    sm.check("saved with the items stored, loaded into a running game that held other stored items: they are the saved ones", loaded.iter().map(|x| (x.item, x.quantity)).eq(saved.iter().map(|x| (x.item, x.quantity))), format!("saved {:?} loaded {:?}", &saved[..3], &loaded[..3]));
                }
                Err(e) => sm.check("the game saves", false, e),
            }
            sm.check("every picture was taken", sm.taken.iter().all(|t| *t), format!("{:?}", sm.taken));
            finish(sm, &path, &session, &mut exit);
        }
        return;
    }
    if let Some(at) = sm.finish_at {
        // Pass 1 is over: the screen is dark, one picture of it, the checks; then the bedroom.
        if sm.t >= at && !sm.dark_done {
            sm.dark_done = true;
            sm.check("the screen is dark after the HALL OF FAME's exit", !field.pc.lit(), String::new());
            shot(&mut *sm, &mut c, 2);
        }
        if sm.t >= at + 120 {
            let said = |part: &str| sm.lines.iter().filter(|l| l.contains(part)).count();
            let (hall, oak) = (said("hall of fame is not"), said("closed link to prof. oak"));
            sm.check("the HALL OF FAME said it is not built, and the PC turned off", hall == 1, format!("{:?}", sm.lines));
            sm.check("PROF. OAK's PC was accessed and its NO closed the link", oak == 1, format!("{:?}", sm.lines));
            sm.check("the screen had been lit and the boxes were open", sm.lit_seen && sm.boxes_seen, format!("{} {}", sm.lit_seen, sm.boxes_seen));
            sm.check("every row of the list was picked", sm.step == PLAN.len(), format!("{}", sm.step));
            let (bag, pc) = (held(&session.state.bag.pockets[0], potion), held(&session.state.pc_items, potion));
            sm.check("the Center's PC: three taken out, two of three stored again", sm.item_i == ITEM_STEPS.len() && bag == 1 && pc == 4, format!("steps {} bag {bag} pc {pc}", sm.item_i));
            // On to the bedroom.
            sm.pass = 1;
            sm.item_i = 0;
            sm.begun = false;
            sm.running = false;
            sm.finish_at = None;
            sm.last_press = sm.frames + 40;
        }
        return;
    }
    if boxes.blocks_field() {
        // The storage: a moment for its picture, then B.
        let at = *sm.boxes_t.get_or_insert(sm.t);
        if sm.t == at + 80 {
            shot(sm, &mut c, 1);
        }
        if sm.t > at + 160 && ready {
            press(sm, &mut keys, KeyCode::Escape);
        }
        return;
    }
    sm.boxes_t = None;
    if field.wants_choice() {
        let Some(list) = field.choice() else { return };
        if list.rows.len() == 5 {
            let me = session.state.player_name().to_string();
            let names: Vec<&str> = list.rows.iter().map(|r| r.left.as_str()).collect();
            if sm.menu_t.is_none() {
                sm.check("the PC menu has all five rows", names == ["SOMEONE'S PC", &format!("{me}'s PC"), "PROF. OAK's PC", "HALL OF FAME", "LOG OFF"], format!("{names:?}"));
            }
            let at = *sm.menu_t.get_or_insert(sm.t);
            // The flicker is 42 frames of the game's sixty a second: about 170 of the run's.
            if sm.t == at + 260 {
                sm.check("the screen is lit once it has flickered on", field.pc.lit(), String::new());
                shot(sm, &mut c, 0);
            }
            if sm.t > at + 300 && ready && sm.step < PLAN.len() {
                if list.cursor() < PLAN[sm.step] {
                    press(sm, &mut keys, KeyCode::ArrowDown);
                } else {
                    press(sm, &mut keys, KeyCode::Space);
                    sm.step += 1;
                    if sm.step == PLAN.len() {
                        sm.running = true;
                    }
                }
            }
        } else if ready {
            // OAK's "have the POKeDEX rated?": NO (B).
            press(sm, &mut keys, KeyCode::Escape);
        }
        return;
    }
    let reading = s.game.dialogue.is_some();
    if ready && (reading || (idle && !sm.begun)) {
        sm.begun |= idle;
        press(sm, &mut keys, KeyCode::Space);
    }
    // The last row ends the visit: the script is over and the field idle again.
    if sm.running && idle && sm.begun && sm.t > 100 {
        sm.finish_at = Some(sm.t);
    }
}

fn finish(sm: &mut PcSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 10;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("pc smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.done = true;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
