//! Windows integration: folders, free space, shortcuts, the Add/Remove Programs entry,
//! and starting programs without flashing a console window.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const APP_NAME: &str = "FireRed Reforged 3D";
pub const GAME_EXE: &str = "FireRed Reforged 3D.exe";
pub const SETUP_EXE: &str = "Setup.exe";
pub const ICON_FILE: &str = "FireRed Reforged 3D.ico";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\FireRedReforged3D";
/// CREATE_NO_WINDOW: helper programs run with no console window popping up.
pub const NO_WINDOW: u32 = 0x0800_0000;

pub fn hidden(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    cmd.creation_flags(NO_WINDOW);
    cmd
}

fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
    let mut raw: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: SHGetKnownFolderPath writes a CoTaskMem-allocated, NUL-terminated wide string.
    unsafe {
        let hr = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut raw);
        if hr != 0 || raw.is_null() {
            if !raw.is_null() {
                CoTaskMemFree(raw as _);
            }
            return None;
        }
        let len = (0..).take_while(|&i| *raw.add(i) != 0).count();
        let path = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
        CoTaskMemFree(raw as _);
        Some(PathBuf::from(path))
    }
}

pub fn desktop_dir() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop)
}

pub fn start_menu_dir() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Programs)
}

pub fn default_install_dir() -> PathBuf {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_UserProgramFiles)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs")))
        .unwrap_or_else(|| PathBuf::from(r"C:\Games"))
        .join(APP_NAME)
}

/// Free bytes on the drive that holds `path` (or its nearest existing parent).
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        probe = probe.parent()?.to_path_buf();
    }
    let wide: Vec<u16> = probe.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: valid NUL-terminated path and an out-pointer to a u64.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

pub fn shortcut(lnk: &Path, target: &Path, args: &str, icon: &Path, description: &str) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut link = mslnk::ShellLink::new(target).map_err(|e| e.to_string())?;
    link.set_working_dir(target.parent().map(|p| p.to_string_lossy().into_owned()));
    if !args.is_empty() {
        link.set_arguments(Some(args.into()));
    }
    link.set_icon_location(Some(icon.to_string_lossy().into_owned()));
    link.set_name(Some(description.into()));
    link.create_lnk(lnk).map_err(|e| e.to_string())
}

/// True when the shortcut at `lnk` targets something inside `dir`, so removing or replacing it
/// never touches a shortcut that belongs to another copy of the game. (.lnk files store the target
/// path as UTF-16 and/or the ANSI code page; both are searched, case-insensitively.)
pub fn shortcut_points_into(lnk: &Path, dir: &Path) -> bool {
    let Ok(bytes) = std::fs::read(lnk) else { return false };
    // The working folder and icon path are stored as UTF-16 strings, which may start at an odd
    // offset, so both alignments are decoded.
    let needle = dir.to_string_lossy().to_lowercase();
    let wide_at = |start: usize| {
        let units: Vec<u16> = bytes.get(start..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units).to_lowercase()
    };
    let as_ansi = String::from_utf8_lossy(&bytes).to_lowercase();
    wide_at(0).contains(&needle) || wide_at(1).contains(&needle) || as_ansi.contains(&needle)
}

/// Every shortcut setup may create, so uninstall removes exactly these.
pub fn shortcut_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(start) = start_menu_dir() {
        out.push(start.join(format!("{APP_NAME}.lnk")));
        out.push(start.join(format!("{APP_NAME} Setup.lnk")));
    }
    if let Some(desk) = desktop_dir() {
        out.push(desk.join(format!("{APP_NAME}.lnk")));
    }
    out
}

pub fn register_uninstall(dir: &Path, version: &str, size_kb: u64) -> Result<(), String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINSTALL_KEY).map_err(|e| e.to_string())?;
    let setup = dir.join(SETUP_EXE);
    let quoted = format!("\"{}\"", setup.display());
    let set = |name: &str, value: &str| key.set_value(name, &value.to_string()).map_err(|e| e.to_string());
    set("DisplayName", APP_NAME)?;
    set("DisplayVersion", version)?;
    set("Publisher", APP_NAME)?;
    set("InstallLocation", &dir.to_string_lossy())?;
    set("DisplayIcon", &dir.join(ICON_FILE).to_string_lossy())?;
    set("UninstallString", &format!("{quoted} --uninstall"))?;
    set("ModifyPath", &quoted)?;
    key.set_value("EstimatedSize", &(size_kb.min(u32::MAX as u64) as u32)).map_err(|e| e.to_string())?;
    key.set_value("NoRepair", &1u32).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn unregister_uninstall() {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY);
}

/// The existing installation, if any: (folder, version).
pub fn installed() -> Option<(PathBuf, String)> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(UNINSTALL_KEY).ok()?;
    let dir: String = key.get_value("InstallLocation").ok()?;
    let version: String = key.get_value("DisplayVersion").unwrap_or_default();
    let dir = PathBuf::from(dir);
    dir.join(GAME_EXE).exists().then_some((dir, version))
}

/// True while the installed game (or anything else) holds `exe` open.
pub fn in_use(exe: &Path) -> bool {
    exe.exists() && std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

/// Deletes `dir` a moment after this process exits (a running exe can't delete itself).
pub fn delete_after_exit(dir: &Path) {
    let script = format!("ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display());
    let _ = hidden("cmd.exe").arg("/C").raw_arg(script).current_dir(std::env::temp_dir()).spawn();
}

/// Deletes one file (this running setup) a moment after this process exits.
pub fn delete_file_after_exit(file: &Path) {
    let script = format!("ping -n 3 127.0.0.1 >nul & del /f /q \"{}\"", file.display());
    let _ = hidden("cmd.exe").arg("/C").raw_arg(script).current_dir(std::env::temp_dir()).spawn();
}

pub fn launch_game(dir: &Path) -> Result<(), String> {
    Command::new(dir.join(GAME_EXE)).current_dir(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => folder_size(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .sum()
}

pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut bytes = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            bytes += copy_dir(&entry.path(), &dest)?;
        } else {
            bytes += std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(bytes)
}

/// Sets `key=value` in the game's config.ini, adding the line when missing.
pub fn set_config(dir: &Path, key: &str, value: &str) -> Result<(), String> {
    let path = dir.join("config.ini");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "[Prototype]\n".into());
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| {
            if l.trim_start().starts_with(&format!("{key}=")) {
                found = true;
                format!("{key}={value}")
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(format!("{key}={value}"));
    }
    let tmp = path.with_extension("ini.tmp");
    std::fs::write(&tmp, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

pub fn config_value(dir: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("config.ini")).ok()?;
    text.lines().find_map(|l| l.trim().strip_prefix(&format!("{key}=")).map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_lines_are_replaced_or_added() {
        let dir = std::env::temp_dir().join(format!("fr3d-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.ini"), "[Prototype]\nmusic=0\nthird_person=1\n").unwrap();
        set_config(&dir, "music", "1").unwrap();
        set_config(&dir, "fullscreen", "1").unwrap();
        let text = std::fs::read_to_string(dir.join("config.ini")).unwrap();
        assert_eq!(text, "[Prototype]\nmusic=1\nthird_person=1\nfullscreen=1\n");
        assert_eq!(config_value(&dir, "fullscreen").as_deref(), Some("1"));
    }

    #[test]
    fn shortcuts_of_another_install_are_left_alone() {
        let dir = std::env::temp_dir().join(format!("fr3d-lnk-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mine = dir.join("Mine FireRed Reforged 3D");
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(mine.join(GAME_EXE), b"MZ").unwrap();
        let lnk = dir.join("game.lnk");
        shortcut(&lnk, &mine.join(GAME_EXE), "", &mine.join(ICON_FILE), "Play").unwrap();
        assert!(shortcut_points_into(&lnk, &mine));
        assert!(shortcut_points_into(&lnk, Path::new(&mine.to_string_lossy().to_uppercase())));
        assert!(!shortcut_points_into(&lnk, &dir.join("Other FireRed Reforged 3D")));
        assert!(!shortcut_points_into(&dir.join("missing.lnk"), &mine));
    }
}
