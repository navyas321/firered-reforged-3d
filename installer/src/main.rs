//! FireRed Reforged 3D setup: one program that installs the game and imports the player's own
//! game files (FireRed ROM, Let's Go NSPs + keys) through a first-time setup window.
//!
//! Command line (for Windows' Add/Remove Programs and for automated tests):
//!   --uninstall                 open straight on the remove page
//!   --unattended                no window: install (or uninstall) and write a JSON result
//!     --dir <folder> --rom <gba> --letsgo <nsp> --update <nsp> --keys <prod.keys>
//!     --no-shortcuts --no-register --register-as <name> --fullscreen --keep-save --result <json>
//!       --register-as: a test or proof run writes (and reads, and removes) its own Add/Remove Programs entry,
//!       HKCU\Software\FR3DSetupTest-<name>, never the player's; only with --unattended
//!   --payload <zip>             use this zip instead of the data appended to the exe

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod choices;
mod notes;
mod files;
mod frfont;
mod watched;
mod install;
mod goes_on;
mod payload;
mod romfs_cache;
mod pictures;
mod system;
mod ui;

use std::path::PathBuf;

/// Tests get a fresh temp folder each, deleted when the test ends (pass or fail).
#[cfg(test)]
pub mod testdir {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    pub struct TestDir(PathBuf);
    impl TestDir {
        pub fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("fr3d-{tag}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        pub fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// Raw 64x64 RGBA icon generated from the game's flame icon (assets/icon-64.rgba).
pub fn icon() -> Option<(Vec<u8>, u32, u32)> {
    let bytes = include_bytes!("../assets/icon-64.rgba");
    (bytes.len() == 64 * 64 * 4).then(|| (bytes.to_vec(), 64, 64))
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    // A test or proof run names its own Add/Remove Programs entry; every other run uses the player's.
    let registry = match (flag("--register-as"), arg_value(&args, "--register-as")) {
        (true, None) => {
            install::trail("--register-as needs a name after it");
            std::process::exit(2);
        }
        (true, Some(_)) if !flag("--unattended") => {
            install::trail("--register-as is for an unattended run only");
            std::process::exit(2);
        }
        (true, Some(name)) => match system::Registry::named(&name) {
            Ok(r) => r,
            Err(e) => {
                install::trail(&e);
                std::process::exit(2);
            }
        },
        (false, _) => system::Registry::real(),
    };
    let source = match payload::Source::locate(arg_value(&args, "--payload").map(PathBuf::from)) {
        Ok(s) => s,
        Err(_) => return,
    };
    // Pictures of every page, in a window that is never shown; installs nothing (SETUP-new-look.md L3).
    if let Some(dir) = arg_value(&args, "--pictures") {
        let viewport = eframe::egui::ViewportBuilder::default().with_inner_size([900.0, 640.0]).with_visible(false);
        let options = eframe::NativeOptions { viewport, ..Default::default() };
        let pictures = Some(PathBuf::from(&dir));
        let _ = eframe::run_native("FireRed Reforged 3D Setup", options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, source, false, pictures)))));
        // Exit 3 when a page drew wider than its panel (L3's overflow check), so a script can fail on it.
        let list: serde_json::Value = std::fs::read_to_string(PathBuf::from(&dir).join("setup-pictures.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let wide = list["overflow"].as_array().is_none_or(|o| !o.is_empty());
        std::process::exit(if wide { 3 } else { 0 });
    }
    // One setup at a time: two would share (and wipe) the same work folder.
    if !system::single_instance() {
        if flag("--unattended") {
            std::process::exit(2);
        }
        let _ = rfd::MessageDialog::new()
            .set_title("FireRed Reforged 3D Setup")
            .set_description("FireRed Reforged 3D Setup is already open. Finish or close that window first.")
            .show();
        return;
    }
    install::trail_start(if flag("--unattended") { "unattended" } else { "window" });
    // Clean up after a setup that was killed or lost power mid-import (temporary game data, keys).
    install::trail("removing what an earlier setup left");
    install::sweep_leftovers(&registry);
    install::trail("ready");
    if flag("--unattended") {
        std::process::exit(unattended(&args, source, &registry));
    }
    let uninstall = flag("--uninstall");
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("FireRed Reforged 3D Setup")
        .with_inner_size([900.0, 640.0])
        .with_min_inner_size([780.0, 560.0]);
    if let Some((rgba, width, height)) = icon() {
        viewport = viewport.with_icon(eframe::egui::IconData { rgba, width, height });
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let opened = eframe::run_native(
        "FireRed Reforged 3D Setup",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, source, uninstall, None)))),
    );
    // No usable graphics (a basic display driver, some remote sessions): say so instead of
    // closing without a word.
    if opened.is_err() {
        let _ = rfd::MessageDialog::new()
            .set_title("FireRed Reforged 3D Setup")
            .set_description("Setup couldn't open its window. Update your graphics driver, then try again.")
            .show();
    }
}

/// What `--no-shortcuts` asks of a window-less run: (start menu, desktop, leave the existing shortcuts alone).
/// With the flag Setup adds none and leaves the existing ones alone (it used to delete its own, as an unticked box does).
fn shortcut_choice(args: &[String]) -> (bool, bool, bool) {
    let shortcuts = !args.iter().any(|a| a == "--no-shortcuts");
    (shortcuts, shortcuts, !shortcuts)
}

#[cfg(test)]
mod shortcut_choice_tests {
    use super::shortcut_choice;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn no_shortcuts_on_the_command_line_leaves_the_existing_ones_alone() {
        assert_eq!(shortcut_choice(&args(&["setup.exe", "--unattended", "--no-shortcuts"])), (false, false, true));
    }

    #[test]
    fn without_the_flag_setup_makes_both_shortcuts() {
        assert_eq!(shortcut_choice(&args(&["setup.exe", "--unattended"])), (true, true, false));
    }
}

/// Window-less install/uninstall for tests. Writes `{ "ok": bool, "parts": [...] }` and returns
/// the exit code (0 only when every requested part worked).
fn unattended(args: &[String], source: payload::Source, registry: &system::Registry) -> i32 {
    let flag = |name: &str| args.iter().any(|a| a == name);
    let dir = arg_value(args, "--dir").map(PathBuf::from).unwrap_or_else(system::default_install_dir);
    let result_path = arg_value(args, "--result").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("fr3d-setup-result.json"));
    // `causes` is each part's own `cause` (the last error line of the helper that stopped it, empty when none did), by part; a part with one gets a
    // "cause" field in the result, so what stopped Setup is in the file and not only in the log.
    // What the update could not add again (set once the plan is made): the result names it beside the parts (BUG-6d8abaac, 1.2.1's update).
    let not_added: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
    let write_with = |ok: bool, parts: Vec<(String, String, String)>, causes: Vec<String>| {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
        let items: Vec<String> = parts
            .iter()
            .enumerate()
            .map(|(i, (t, st, m))| {
                let cause = causes.get(i).filter(|c| !c.is_empty()).map_or(String::new(), |c| format!(",\"cause\":\"{}\"", esc(c)));
                format!("{{\"part\":\"{}\",\"state\":\"{}\",\"message\":\"{}\"{cause}}}", esc(t), esc(st), esc(m))
            })
            .collect();
        let _ = std::fs::write(&result_path, format!("{{\"ok\":{ok},\"dir\":\"{}\",\"parts\":[{}]{}}}\n", esc(&dir.to_string_lossy()), items.join(","), choices::not_added_json(&not_added.borrow())));
        i32::from(!ok)
    };
    let write = |ok: bool, parts: Vec<(String, String, String)>| write_with(ok, parts, Vec::new());
    // --status: every imported group's state against the recipe table; changes nothing.
    if flag("--status") {
        let states = notes::status(&dir);
        // The line Setup's FireRed and Let's Go rows show for an import made by an older version (D-45).
        let lines = serde_json::json!({"FireRed": notes::stale_line(&states, "FireRed"), "Let's Go": notes::stale_line(&states, "Let's Go")});
        let groups: Vec<serde_json::Value> = states
            .into_iter()
            .map(|(r, state, recipe)| {
                // "lacks": the ids of the table's rows the import was not made by; "have" and "current" are the frozen numbers.
                let lacks: Vec<String> = match &state {
                    notes::State::CanBeImproved(rows) => rows.iter().map(|row| row.id.clone()).collect(),
                    _ => Vec::new(),
                };
                serde_json::json!({"group": r.group, "from": r.from, "state": state.name(), "have": recipe, "current": r.recipe, "adds": state.adds(), "lacks": lacks})
            })
            .collect();
        // What this setup offers the game in `dir` (D-234), when `dir` is the install Windows names.
        let update = match (registry.installed_made(&dir), registry.installed(), source.open()) {
            (Some(installed_made), Some((_, installed_version)), Ok(mut a)) => {
                let (version, made) = (payload::version(&mut a), payload::made(&mut a));
                let offer = system::offer((&version, made), (&installed_version, installed_made));
                serde_json::json!({"offer": offer.name(), "setup": {"version": version, "made": made}, "installed": {"version": installed_version, "made": installed_made}})
            }
            _ => serde_json::Value::Null,
        };
        let _ = std::fs::write(&result_path, serde_json::to_string_pretty(&serde_json::json!({"ok": true, "dir": dir, "groups": groups, "rows": lines, "update": update})).unwrap_or_default());
        return 0;
    }
    if flag("--uninstall") {
        return match install::uninstall(&dir, flag("--keep-save"), registry) {
            Ok(()) => write(true, vec![("Remove".into(), "Done".into(), String::new())]),
            Err(e) => write(false, vec![("Remove".into(), "Failed".into(), e)]),
        };
    }
    let rom = match arg_value(args, "--rom").map(|p| files::identify_rom(&PathBuf::from(p))) {
        Some(Err(e)) => return write(false, vec![("FireRed file".into(), "Failed".into(), e)]),
        other => other.and_then(Result::ok),
    };
    let letsgo = match (arg_value(args, "--letsgo"), arg_value(args, "--keys")) {
        (None, None) => None,
        (None, Some(_)) if arg_value(args, "--bdsp").is_some() => None,
        (Some(game), Some(keys)) => {
            let game = files::identify_nsp(&PathBuf::from(game));
            let update = arg_value(args, "--update").map(|u| files::identify_nsp(&PathBuf::from(u)));
            let keys = files::identify_keys(&PathBuf::from(keys));
            match (game, update.transpose(), keys) {
                (Ok(game), Ok(update), Ok(keys)) => Some(install::LetsGo { game, update, keys }),
                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return write(false, vec![("Let's Go files".into(), "Failed".into(), e)]),
            }
        }
        _ => return write(false, vec![("Let's Go files".into(), "Failed".into(), "--letsgo and --keys go together".into())]),
    };
    // Brilliant Diamond (0.20.0): --bdsp <game.nsp> [--bdsp-update <update.nsp>], with the same --keys file as Let's Go.
    let bdsp = match (arg_value(args, "--bdsp"), arg_value(args, "--keys")) {
        (None, _) => None,
        (Some(_), None) => return write(false, vec![("Brilliant Diamond or Shining Pearl files".into(), "Failed".into(), "--bdsp needs --keys".into())]),
        (Some(game), Some(keys)) => {
            let game = files::identify_nsp(&PathBuf::from(game));
            let update = arg_value(args, "--bdsp-update").map(|u| files::identify_nsp(&PathBuf::from(u)));
            let keys = files::identify_keys(&PathBuf::from(keys));
            match (game, update.transpose(), keys) {
                (Ok(game), Ok(update), Ok(keys)) => match install::Bdsp::checked(game, update, keys) {
                    Ok(bd) => Some(bd),
                    Err(e) => return write(false, vec![("Brilliant Diamond or Shining Pearl files".into(), "Failed".into(), e)]),
                },
                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return write(false, vec![("Brilliant Diamond or Shining Pearl files".into(), "Failed".into(), e)]),
            }
        }
    };
    // Its models join Let's Go's (the game reads the models folder only when Let's Go's are there): Let's Go comes first.
    if bdsp.is_some() && letsgo.is_none() && !dir.join("assets/models/slice-models.json").is_file() {
        return write(false, vec![("Brilliant Diamond or Shining Pearl files".into(), "Failed".into(), "Brilliant Diamond or Shining Pearl adds to Let's Go's models: add Let's Go too (or first)".into())]);
    }
    let (start_menu, desktop, leave_shortcuts) = shortcut_choice(args);
    let plan = install::Plan {
        dir: dir.clone(),
        start_menu,
        desktop,
        leave_shortcuts,
        // A test or proof run never writes the player's own Add/Remove Programs entry.
        register: !flag("--no-register"),
        registry: registry.clone(),
        rom,
        letsgo,
        bdsp,
        // D-424: files handed to a window-less run make only what is not current for them (handing the same files
        // again makes nothing); `--again` asks for the whole import once more, as choosing a file in the window does.
        again: install::Again { firered: flag("--again"), letsgo: flag("--again"), bdsp: flag("--again") },
        fullscreen: flag("--fullscreen").then_some(true),
        source,
        not_added_again: Vec::new(),
    };
    // D-58: what an update can add again from the files Setup remembers, as the window does.
    let (plan, missing) = choices::with_remembered(plan);
    *not_added.borrow_mut() = missing;
    let job = install::start(plan, || {});
    // A run whose helper makes no progress AT ALL for STALL (no new line, no file written, no processor time used) is
    // ended with a message instead of waiting for ever (BL-2936). A long step that keeps working is never ended.
    const STALL: std::time::Duration = std::time::Duration::from_secs(30 * 60);
    // A helper that spins or writes in a loop and prints nothing does not count as working for ever: three times the
    // limit with no new line of output ends it too.
    const STALL_SILENT: std::time::Duration = std::time::Duration::from_secs(90 * 60);
    let parts_now = || -> Vec<(String, String, String)> {
        let s = job.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        s.parts.iter().map(|p| (p.title.clone(), format!("{:?}", p.state), p.message.clone())).collect()
    };
    let causes_now = || -> Vec<String> {
        let s = job.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        s.parts.iter().map(|p| p.cause.clone()).collect()
    };
    match install::watch(&job.status, STALL, STALL_SILENT, std::time::Duration::from_millis(250)) {
        None => {
            let parts = parts_now();
            let ok = parts.iter().all(|(_, state, _)| state == "Done");
            write_with(ok, parts, causes_now())
        }
        Some((doing, silent, printed_nothing)) => {
            let minutes = silent.as_secs() / 60;
            // The first limit: nothing at all happened. The second: the helper kept busy but printed nothing.
            let what = if printed_nothing { "printed nothing" } else { "made no progress" };
            install::trail(&format!("{what} for {minutes} minutes while {doing}; ended"));
            let parts: Vec<_> = parts_now()
                .into_iter()
                .map(|(t, st, m)| if st == "Running" { (t, "Failed".into(), format!("Setup {what} for {minutes} minutes while {doing}.")) } else { (t, st, m) })
                .collect();
            // Cancelled, so the helper ends and the job removes its own work folder; whatever is still left goes too.
            job.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
            // A step that does not look at the cancel (a copy into the game's folder) may still be reading the work
            // folder: then it is left for the next start's sweep, never removed from under it.
            if install::wait_finished(&job.status, std::time::Duration::from_secs(60)) {
                install::sweep_leftovers(registry);
            }
            write(false, parts)
        }
    }
}
