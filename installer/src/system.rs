//! Windows integration: folders, free space, shortcuts, the Add/Remove Programs entry,
//! and starting programs without flashing a console window.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const APP_NAME: &str = "FireRed Reforged 3D";
pub const GAME_EXE: &str = "FireRed Reforged 3D.exe";
pub const SETUP_EXE: &str = "Setup.exe";
pub const ICON_FILE: &str = "FireRed Reforged 3D.ico";
/// What every own key of a test or proof run (`Registry::named`) starts with; never inside the real Uninstall key.
pub const PROBE_PREFIX: &str = r"Software\FR3DSetupTest-";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\FireRedReforged3D";
/// The Add/Remove Programs entry's own value for when the installed game's commit was made (D-234).
const MADE_VALUE: &str = "FireRedMade";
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

/// The memory the PC can still give a program (physical and page file together), in bytes: what the importer reads (par.py).
pub fn free_memory() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a zeroed MEMORYSTATUSEX with its length set is what the call asks for.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then_some(status.ullAvailPageFile)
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
    // The folder must end at a path boundary: "...\FireRed Reforged 3D" must not match
    // "...\FireRed Reforged 3D 2". Stored strings end in '\' (a file inside) or a NUL.
    let bounded = |hay: &str| {
        hay.match_indices(&needle).any(|(at, _)| matches!(hay[at + needle.len()..].chars().next(), Some('\\') | Some('\0')))
    };
    bounded(&wide_at(0)) || bounded(&wide_at(1)) || bounded(&as_ansi)
}

/// Every shortcut setup may create, so uninstall removes exactly these.
pub fn shortcut_paths() -> Vec<PathBuf> {
    shortcut_paths_in(start_menu_dir().as_deref(), desktop_dir().as_deref())
}

/// The same places under the given Start menu and Desktop folders.
pub fn shortcut_paths_in(start: Option<&Path>, desk: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(start) = start {
        out.push(start.join(format!("{APP_NAME}.lnk")));
        out.push(start.join(format!("{APP_NAME} Setup.lnk")));
    }
    if let Some(desk) = desk {
        out.push(desk.join(format!("{APP_NAME}.lnk")));
    }
    out
}

/// Where the Add/Remove Programs entry lives (a key under HKEY_CURRENT_USER). A player's run builds it from `UNINSTALL_KEY`
/// (`Registry::real`). A test or proof run names its own key with `--register-as <name>` (`Registry::named`: always under
/// `PROBE_PREFIX`, never the player's Uninstall key), so it runs the real registration code and leaves the player's entry alone.
/// No environment value can name a key. Every read of the entry (`installed`, `installed_made`) and the removal of it goes through
/// the same `Registry`, so a run with its own key never reads or deletes the player's entry either.
#[derive(Clone, Debug)]
pub struct Registry {
    key: String,
}

impl Registry {
    pub fn real() -> Self {
        Self { key: UNINSTALL_KEY.to_string() }
    }

    /// The own key of a test or proof run (`--register-as <name>`): `Software\FR3DSetupTest-<name>`. A name that is empty or holds anything
    /// but letters, digits, `.`, `_` and `-` is refused by name (a name with a backslash would reach another key).
    pub fn named(name: &str) -> Result<Self, String> {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
            return Err(format!("--register-as \"{name}\": a name is letters, digits, '.', '_' and '-' only"));
        }
        Ok(Self { key: format!("{PROBE_PREFIX}{name}") })
    }

    pub fn register(&self, dir: &Path, version: &str, made: u64, size_kb: u64) -> Result<(), String> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&self.key).map_err(|e| e.to_string())?;
        let setup = dir.join(SETUP_EXE);
        let quoted = format!("\"{}\"", setup.display());
        let set = |name: &str, value: &str| key.set_value(name, &value.to_string()).map_err(|e| e.to_string());
        set("DisplayName", APP_NAME)?;
        set("DisplayVersion", version)?;
        set(MADE_VALUE, &made.to_string())?;
        set("Publisher", APP_NAME)?;
        set("InstallLocation", &dir.to_string_lossy())?;
        set("DisplayIcon", &dir.join(ICON_FILE).to_string_lossy())?;
        set("UninstallString", &format!("{quoted} --uninstall"))?;
        set("ModifyPath", &quoted)?;
        key.set_value("EstimatedSize", &(size_kb.min(u32::MAX as u64) as u32)).map_err(|e| e.to_string())?;
        key.set_value("NoRepair", &1u32).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
impl Registry {
    /// Every value of this key as text (name, type, bytes), in the order Windows lists them; None when the key does not exist.
    /// A test reads the player's own key with it before and after a run that registers under its own key.
    pub fn snapshot(&self) -> Option<Vec<String>> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(&self.key) {
            Ok(key) => key,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => panic!("the key {} cannot be opened: {e}", self.key),
        };
        Some(key.enum_values().map(|v| {
            let (name, value) = v.expect("a value of the key can be read");
            format!("{name} = {:?} {:?}", value.vtype, value.bytes)
        }).collect())
    }

    pub fn for_test(name: &str) -> Self {
        Self::named(name).expect("a test key must be its own")
    }

    pub fn exists(&self) -> bool {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(&self.key).is_ok()
    }

    /// Deletes the throwaway key (only a key made by `for_test`).
    pub fn delete(&self) {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        assert!(self.key.starts_with(PROBE_PREFIX), "only a test key is deleted: {}", self.key);
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.key);
    }
}

impl Registry {
    /// Removes this entry (the player's, or a probe's own).
    pub fn unregister(&self) {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.key);
    }

    /// The existing installation this entry names, if any: (folder, version).
    pub fn installed(&self) -> Option<(PathBuf, String)> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&self.key).ok()?;
        let dir: String = key.get_value("InstallLocation").ok()?;
        let version: String = key.get_value("DisplayVersion").unwrap_or_default();
        let dir = PathBuf::from(dir);
        looks_installed(&dir).then_some((dir, version))
    }

    /// When the installed game's commit was made, as the setup that installed it wrote it down: 0 for an install
    /// made by a setup older than D-234 (none of them wrote it). None when `dir` is not the install this entry names.
    pub fn installed_made(&self, dir: &Path) -> Option<u64> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&self.key).ok()?;
        let registered: String = key.get_value("InstallLocation").ok()?;
        let tidy = |p: &str| p.trim_end_matches(['\\', '/']).to_lowercase();
        if tidy(&registered) != tidy(&dir.to_string_lossy()) {
            return None;
        }
        let made: String = key.get_value(MADE_VALUE).unwrap_or_default();
        Some(made.trim().parse().unwrap_or(0))
    }
}

/// True when `candidate` (this setup) is a newer release than `installed` ("0.3.0" vs "0.2.0";
/// "-dev..." suffixes are ignored). A beta ("1.0.1-beta.2", after 1.0.0) comes before its stable ("1.0.1") and after the beta before it.
/// Never offers an older setup as an "update".
pub fn version_newer(candidate: &str, installed: &str) -> bool {
    let parse = |v: &str| -> Option<(u32, u32, u32, u32)> {
        let v = v.trim();
        let core = v.split(['-', '+']).next()?;
        // A beta is below the stable of its number, by its N; anything else (none, "-dev...") counts as the stable.
        let beta = v.split_once("-beta.").and_then(|(_, n)| n.split(['-', '+']).next()?.parse::<u32>().ok()).unwrap_or(u32::MAX);
        let mut parts = core.split('.').map(|p| p.parse::<u32>().ok());
        Some((parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0), beta))
    };
    matches!((parse(candidate), parse(installed)), (Some(c), Some(i)) if c > i)
}

/// One GitHub release as the update check reads it: its tag ("v1.0.1-beta.2" or "1.0.0"), whether GitHub marks it a
/// prerelease (every beta after 1.0.0 is, see publish_tested.sh) and whether it is still a draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub prerelease: bool,
    pub draft: bool,
}

/// "v1.0.1-beta.2" -> "1.0.1-beta.2": the number `version_newer` reads.
pub fn tag_version(tag: &str) -> &str {
    tag.trim().trim_start_matches(['v', 'V'])
}

/// The release a "new version" line names: the newest stable one (what GitHub's releases/latest names), or, when the
/// player turned betas on, the newest of any kind. A draft is never offered, a prerelease only with betas on, and a
/// tag that is no version is skipped. The order is `version_newer`'s: 1.1.0-beta.2 is older than 1.1.0 and newer than
/// 1.0.3.
pub fn newest_release(releases: &[Release], betas: bool) -> Option<&Release> {
    releases
        .iter()
        .filter(|r| !r.draft && (betas || !r.prerelease) && version_newer(tag_version(&r.tag), "0.0.0-beta.0"))
        .fold(None, |best: Option<&Release>, r| match best {
            Some(b) if !version_newer(tag_version(&r.tag), tag_version(&b.tag)) => Some(b),
            _ => Some(r),
        })
}

/// True when the folder's config.ini has `betas = on` (a row on Setup's options page, off by default; "betas=on"
/// is the same). Any other value, or no row, is off.
pub fn betas_in(dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(dir.join("config.ini")) else { return false };
    text.lines().filter_map(|l| l.split_once('=')).any(|(k, v)| k.trim() == "betas" && v.trim().eq_ignore_ascii_case("on"))
}

/// What this setup is to the installed game (D-234).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// The same game or an older one: Play, and Repair for who wants the files copied again.
    Nothing,
    /// A higher version number.
    Newer,
    /// The same number, made later: a release published again under its number.
    SameNumber,
    /// The installed version was withdrawn (WITHDRAWN) and this lower number took its place.
    Replaces,
}

/// The releases that were published and then withdrawn, each as (version, made before): an install of that
/// version made before that moment is one of them, and Setup offers a lower number in its place. The first
/// 0.7.3 only worked around a fault (D-227) and 0.7.2 was published again in its place (D-234). Its Setup wrote
/// no date (0), so "before 1" names it and nothing else: the owner has a new 0.7.3 published later (D-238), whose
/// installs carry a date and are never called withdrawn.
pub const WITHDRAWN: &[(&str, u64)] = &[("0.7.3", 1)];

impl Offer {
    pub fn name(self) -> &'static str {
        match self {
            Offer::Nothing => "Nothing",
            Offer::Newer => "Newer",
            Offer::SameNumber => "SameNumber",
            Offer::Replaces => "Replaces",
        }
    }
}

/// `setup` and `installed` are (version, when its commit was made). A higher number is an update, as it always
/// was. A lower number is an update only over a release on WITHDRAWN: never on its date alone, so a later patch
/// of an older line is not offered to a newer game, and "was withdrawn" is never said of a release that was
/// not. The same number is an update when this setup was made later; an install with no date (0) was made by a
/// setup older than any that carries one, and a setup with no date offers only what its number says.
pub fn offer(setup: (&str, u64), installed: (&str, u64)) -> Offer {
    if version_newer(setup.0, installed.0) {
        Offer::Newer
    } else if version_newer(installed.0, setup.0) {
        let withdrawn = WITHDRAWN.iter().any(|(version, before)| *version == installed.0.trim() && installed.1 < *before);
        if withdrawn { Offer::Replaces } else { Offer::Nothing }
    } else if setup.1 > installed.1 {
        Offer::SameNumber
    } else {
        Offer::Nothing
    }
}

/// The install this setup acts on (BL-2893 N5): the folder it runs from when that is an install (the copy
/// of Setup kept in each game folder, run from the Start menu), else the one Add/Remove Programs names.
/// Two copies of the game each keep their own Setup, and each acts on its own folder.
pub fn installed_for(exe_dir: Option<&Path>, registered: Option<(PathBuf, String)>, own_version: &str) -> Option<(PathBuf, String)> {
    let tidy = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    let same = |a: &Path, b: &Path| tidy(a) == tidy(b);
    match exe_dir.filter(|d| looks_installed(d)) {
        Some(here) => match registered {
            Some((r, v)) if same(&r, here) => Some((r, v)),
            _ => Some((here.to_path_buf(), own_version.to_string())),
        },
        None => registered,
    }
}

/// The fullscreen choice a folder's config.ini holds (BL-2893 N6), if it has one: a folder kept by "Keep
/// my save and settings" keeps it on a new install.
pub fn fullscreen_in(dir: &Path) -> Option<bool> {
    config_value(dir, "fullscreen").map(|v| v.trim() == "1")
}

/// Whether Setup's fullscreen box starts ticked (D-1271): what the installed game's config.ini says (an update keeps what the
/// player had, a saved 0 stays a window), and ticked when there is no such line (a first install), as the game itself starts.
pub fn fullscreen_default(installed: Option<&Path>) -> bool {
    installed.and_then(fullscreen_in).unwrap_or(true)
}

/// An install folder counts while it has the game or setup's marker: a removal that stopped
/// halfway (a file in use) may already have deleted the exe, and the player must still be able
/// to finish it from Add/Remove Programs.
fn looks_installed(dir: &Path) -> bool {
    dir.join(GAME_EXE).exists() || dir.join(MARKER).exists()
}

/// A Windows job object that ends every program in it when it is closed, which Windows also does
/// when setup itself is ended in Task Manager. Each helper (hactool, Python and the scripts Python
/// starts) runs in one, so a cancel or a killed setup never leaves one running and writing files.
pub struct ProcessTree(windows_sys::Win32::Foundation::HANDLE);

impl ProcessTree {
    /// Puts a just-started program in a new job; its own children join it as they start.
    /// None if Windows refuses (the caller then falls back to ending the program alone).
    pub fn adopt(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::*;
        // SAFETY: plain Win32 calls on a handle this function owns and a live child's handle.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            ) != 0
                && AssignProcessToJobObject(job, child.as_raw_handle() as _) != 0;
            if !ok {
                CloseHandle(job);
                return None;
            }
            Some(Self(job))
        }
    }

    /// What the programs in the job have done so far: the processor time they have used (100 ns units) and the
    /// bytes they have written. Either one moving is a step that is still working (Setup's no-progress rule).
    pub fn activity(&self) -> (u64, u64) {
        use windows_sys::Win32::System::JobObjects::*;
        // SAFETY: the query fills a zeroed struct of the size given, on a job handle valid until drop.
        unsafe {
            let mut info: JOBOBJECT_BASIC_AND_IO_ACCOUNTING_INFORMATION = std::mem::zeroed();
            let ok = QueryInformationJobObject(
                self.0,
                JobObjectBasicAndIoAccountingInformation,
                &mut info as *mut _ as *mut _,
                std::mem::size_of_val(&info) as u32,
                std::ptr::null_mut(),
            ) != 0;
            if ok {
                let cpu = (info.BasicInfo.TotalUserTime as u64).wrapping_add(info.BasicInfo.TotalKernelTime as u64);
                (cpu, info.IoInfo.WriteTransferCount.wrapping_add(info.IoInfo.WriteOperationCount))
            } else {
                (0, 0)
            }
        }
    }

    /// Ends every program in the job and waits (up to two seconds each) until they have really
    /// exited, so the files they held can be deleted. The job's own process count drops to zero
    /// before that, so each program is waited on by its handle.
    pub fn kill(&self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::*;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        // JOBOBJECT_BASIC_PROCESS_ID_LIST: two u32 counts (one usize here) then the ids.
        let mut list = [0usize; 129];
        // SAFETY: self.0 is a valid job handle until drop; the query fills a buffer of the size
        // given; each opened process handle is closed after the wait.
        unsafe {
            let listed = QueryInformationJobObject(
                self.0,
                JobObjectBasicProcessIdList,
                list.as_mut_ptr() as *mut _,
                std::mem::size_of_val(&list) as u32,
                std::ptr::null_mut(),
            ) != 0;
            let count = if listed { (list[0] >> 32) as usize } else { 0 };
            let handles: Vec<_> = list[1..=count.min(128)]
                .iter()
                .map(|&pid| OpenProcess(PROCESS_SYNCHRONIZE, 0, pid as u32))
                .filter(|h| !h.is_null())
                .collect();
            TerminateJobObject(self.0, 1);
            for h in handles {
                WaitForSingleObject(h, 2000);
                CloseHandle(h);
            }
        }
    }
}

impl Drop for ProcessTree {
    fn drop(&mut self) {
        // SAFETY: closing the job handle this struct owns; this also ends anything still in it.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// True while the installed game (or anything else) holds `exe` open.
/// Why `exe` cannot be opened for writing (the system's own answer), None when it can or is not there.
pub fn exe_held(exe: &Path) -> Option<String> {
    if !exe.exists() {
        return None;
    }
    std::fs::OpenOptions::new().write(true).open(exe).err().map(|e| e.to_string())
}

pub fn in_use(exe: &Path) -> bool {
    exe.exists() && std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

/// A running exe can't delete itself: once THIS process has exited (however long the player keeps
/// the window open), a hidden helper deletes `file`, then `dir` if nothing else is left in it.
pub fn delete_after_exit(file: &Path, dir: &Path) {
    let quote = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500; \
         Remove-Item -LiteralPath '{file}' -Force -ErrorAction SilentlyContinue; \
         if (-not (Get-ChildItem -LiteralPath '{dir}' -Force -ErrorAction SilentlyContinue)) \
         {{ Remove-Item -LiteralPath '{dir}' -Force -ErrorAction SilentlyContinue }}",
        pid = std::process::id(),
        file = quote(file),
        dir = quote(dir)
    );
    let _ = hidden("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .current_dir(std::env::temp_dir())
        .spawn();
}

/// Name of the file setup writes into the game folder: marks the folder as ours and lists the
/// top-level files and folders setup installed, so uninstall removes exactly those.
pub const MARKER: &str = ".fr3d-install";
/// Every file the payload put in the game folder, one relative path a line (BL-2891): the next update
/// removes the ones its own payload no longer has.
pub const FILE_LIST: &str = ".fr3d-files";
/// BL-3107: in the game folder while setup installs or updates it, holding the time it began (seconds since 1970).
/// The game reads it at start and does not run (the game's setup_marker.rs has the same name); setup removes it
/// when it ends, done or failed, and the game ignores one older than an hour (a setup that was killed).
pub const UPDATING: &str = ".fr3d-updating";

/// The player's own settings and saves (kept on request when uninstalling): the saves, the autosave, each save's
/// previous file, and the folder `old saves` the game moved older versions' copies into (D-281, V3-6).
pub fn is_save_file(name: &str) -> bool {
    name == "config.ini"
        || name == "old saves"
        || (name.starts_with("native-state") && (name.ends_with(".json") || name.ends_with(".bak")))
}

/// Files setup itself adds besides the game files.
pub fn is_setup_file(name: &str) -> bool {
    name == SETUP_EXE || name == "setup-log.txt" || name == MARKER || name == FILE_LIST || name == UPDATING || name == ".fr3d-running" || name == ".fr3d-last-log" || name == ".setup-work" || name == crate::romfs_cache::FOLDER || name == crate::choices::FILE
}

/// True when `dir` can take an install: missing, empty, an existing install, or only the save and
/// setup files a "keep my save" uninstall leaves behind.
pub fn folder_is_ours_or_empty(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return true };
    if dir.join(GAME_EXE).exists() || dir.join(MARKER).exists() {
        return true;
    }
    entries.flatten().all(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        is_save_file(&name) || is_setup_file(&name)
    })
}

/// Only one setup runs at a time (two would share the work folder). Returns false when another
/// copy is already running; the guard lives for the rest of the process.
pub fn single_instance() -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\FireRedReforged3DSetup".encode_utf16().chain(Some(0)).collect();
    // SAFETY: valid NUL-terminated name; the handle is intentionally kept open until exit.
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !(handle.is_null() || GetLastError() == ERROR_ALREADY_EXISTS)
    }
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

/// The folders of the made world whose files are named by their content and only ever replaced, never written in place (make_zone.write): a
/// work copy may hold the game's own file under its name, and replacing it leaves the game's as it was.
pub const LINKED: [&str; 2] = ["pieces", "pictures"];

/// `from` (the game's made world) as `to` (the importer's work copy): the files of the `LINKED` folders by a second name, not a second copy
/// (every update copied them all, minutes, though an update changes a few), everything else copied. Where a name cannot be made (another
/// drive, a drive without them) the file is copied.
pub fn copy_world(from: &Path, to: &Path) -> std::io::Result<()> {
    copy_world_with(from, to, &|a, b| std::fs::hard_link(a, b))
}

/// `copy_world` with the second name made by `link`.
fn copy_world_with(from: &Path, to: &Path, link: &dyn Fn(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if !entry.file_type()?.is_dir() {
            std::fs::copy(entry.path(), &dest)?;
        } else if LINKED.iter().any(|name| entry.file_name() == *name) {
            link_dir(&entry.path(), &dest, link)?;
        } else {
            copy_dir(&entry.path(), &dest)?;
        }
    }
    Ok(())
}

fn link_dir(from: &Path, to: &Path, link: &dyn Fn(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            link_dir(&entry.path(), &dest, link)?;
            continue;
        }
        // (an earlier name there is taken away first: copying onto it would write into the file it names)
        match std::fs::remove_file(&dest) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        if link(&entry.path(), &dest).is_err() {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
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
    #[test]
    fn where_no_second_name_can_be_made_the_content_files_are_copied() {
        let t = crate::testdir::TestDir::new("copy-world-no-link");
        let (game, work) = (t.path().join("game"), t.path().join("work"));
        for name in ["pieces/a.glb", "pictures/sub/b.ktx2", "index.json"] {
            std::fs::create_dir_all(game.join(name).parent().unwrap()).unwrap();
            std::fs::write(game.join(name), name).unwrap();
        }
        let refused = |_: &std::path::Path, _: &std::path::Path| Err(std::io::Error::other("another drive"));
        super::copy_world_with(&game, &work, &refused).unwrap();
        for name in ["pieces/a.glb", "pictures/sub/b.ktx2", "index.json"] {
            assert_eq!(std::fs::read_to_string(work.join(name)).unwrap(), name, "{name}");
            // a copy of its own: written in place, the game's stays
            std::fs::write(work.join(name), "made").unwrap();
            assert_eq!(std::fs::read_to_string(game.join(name)).unwrap(), name, "{name}");
        }
    }
    #[test]
    fn the_world_s_work_copy_names_the_content_files_and_copies_the_rest() {
        let t = crate::testdir::TestDir::new("copy-world");
        let (game, work) = (t.path().join("game"), t.path().join("work"));
        for (name, text) in [("pieces/a.glb", "piece"), ("pictures/b.ktx2", "picture"), ("zones/c.json", "zone"), ("index.json", "index")] {
            std::fs::create_dir_all(game.join(name).parent().unwrap()).unwrap();
            std::fs::write(game.join(name), text).unwrap();
        }
        super::copy_world(&game, &work).unwrap();
        super::copy_world(&game, &work).unwrap();
        let read = |top: &std::path::Path, name: &str| std::fs::read_to_string(top.join(name)).unwrap();
        for name in ["pieces/a.glb", "pictures/b.ktx2", "zones/c.json", "index.json"] {
            assert_eq!(read(&game, name), read(&work, name), "{name}");
        }
        // what the importer writes in place in its copy leaves the game's own file as it was
        for name in ["zones/c.json", "index.json"] {
            std::fs::write(work.join(name), "made").unwrap();
            assert_ne!(read(&game, name), "made", "{name}");
        }
        // a content file replaced, as the maker writes one, leaves the game's as it was
        std::fs::write(work.join("part"), "new").unwrap();
        std::fs::rename(work.join("part"), work.join("pieces/a.glb")).unwrap();
        assert_eq!(read(&game, "pieces/a.glb"), "piece");
        // and it is the game's own file under a second name, not a copy of it
        std::fs::write(work.join("pictures/b.ktx2"), "same file").unwrap();
        assert_eq!(read(&game, "pictures/b.ktx2"), "same file");
    }
    use super::*;

    #[test]
    fn a_run_names_its_own_key_with_a_plain_name_only_and_never_the_players() {
        let own = Registry::named("proof-0.19.4_a").expect("a plain name is a key");
        assert_eq!(own.key, r"Software\FR3DSetupTest-proof-0.19.4_a");
        assert_ne!(own.key, Registry::real().key);
        for bad in ["", "a b", r"..\Uninstall\FireRedReforged3D", "a/b", r"x\y", "caf\u{e9}"] {
            assert!(Registry::named(bad).is_err(), "{bad:?} must be refused by name");
        }
    }

    fn release(tag: &str, prerelease: bool) -> Release {
        Release { tag: tag.into(), prerelease, draft: false }
    }

    #[test]
    fn a_stable_install_is_offered_stable_releases_and_betas_on_offers_the_newest_of_any_kind() {
        let all = [release("v1.0.3", false), release("v1.1.0-beta.1", true), release("v1.1.0-beta.2", true), release("v1.0.2", false)];
        assert_eq!(newest_release(&all, false).map(|r| r.tag.as_str()), Some("v1.0.3"));
        assert_eq!(newest_release(&all, true).map(|r| r.tag.as_str()), Some("v1.1.0-beta.2"));
        // The stable of a number is newer than its own betas, whatever order GitHub lists them in.
        let later = [release("v1.1.0", false), release("v1.1.0-beta.2", true), release("v1.0.3", false)];
        assert_eq!(newest_release(&later, true).map(|r| r.tag.as_str()), Some("v1.1.0"));
        assert_eq!(newest_release(&later, false).map(|r| r.tag.as_str()), Some("v1.1.0"));
        // A draft is never offered; a tag that is no version is skipped; nothing to offer is None.
        let mut draft = release("v2.0.0", false);
        draft.draft = true;
        assert_eq!(newest_release(&[draft, release("nightly", false), release("1.0.0", false)], true).map(|r| r.tag.as_str()), Some("1.0.0"));
        assert_eq!(newest_release(&[release("v1.0.0-beta.1", true)], false), None);
        assert_eq!(newest_release(&[], true), None);
    }

    #[test]
    fn a_beta_is_older_than_its_stable_and_newer_than_the_stable_before() {
        assert!(version_newer("1.1.0", "1.1.0-beta.2"));
        assert!(version_newer("1.1.0-beta.2", "1.0.3"));
        assert!(!version_newer("1.1.0-beta.2", "1.1.0"));
        assert_eq!(tag_version("v1.1.0-beta.2"), "1.1.0-beta.2");
    }

    #[test]
    fn betas_are_off_unless_config_ini_says_on() {
        let dir = std::env::temp_dir().join(format!("fr3d-betas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!betas_in(&dir), "no config.ini: off");
        for (text, want) in [("fullscreen=1\n", false), ("betas = on\n", true), ("betas=on\n", true), ("betas=off\n", false), ("betas=\n", false)] {
            std::fs::write(dir.join("config.ini"), text).unwrap();
            assert_eq!(betas_in(&dir), want, "{text:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// VERSION is the one number: Setup's own (built from it), the game's Cargo.toml and Setup's Cargo.toml agree.
    #[test]
    fn version_cargo_and_setup_agree() {
        let version = include_str!("../../VERSION").trim();
        assert_eq!(env!("CARGO_PKG_VERSION"), version, "Setup's Cargo.toml");
        let game = include_str!("../../rust-prototype/Cargo.toml");
        let line = game.lines().find(|l| l.trim_start().starts_with("version")).expect("the game's version line");
        assert_eq!(line.split('"').nth(1), Some(version), "the game's Cargo.toml");
    }

    /// D-234: the owner had 0.7.2 published again under its number and 0.7.3 withdrawn. Each install that is
    /// out there must be offered the update by the setup that carries a date, and by no other.
    #[test]
    fn a_later_setup_is_an_update_whatever_the_numbers_say() {
        let later = 1_764_460_000;
        // A higher number, as always, with or without dates.
        assert_eq!(offer(("0.7.2", later), ("0.7.1", 0)), Offer::Newer);
        assert_eq!(offer(("0.8.0", 0), ("0.7.2", later)), Offer::Newer);
        // The first 0.7.2 (no date) under the 0.7.2 published again.
        assert_eq!(offer(("0.7.2", later), ("0.7.2", 0)), Offer::SameNumber);
        // The withdrawn first 0.7.3 (its Setup wrote no date) under it: by the list.
        assert_eq!(offer(("0.7.2", later), ("0.7.3", 0)), Offer::Replaces);
        // The new 0.7.3 the owner has published after it (D-238) carries a date: it is not the withdrawn one,
        // and 0.7.2 is never offered over it.
        assert_eq!(offer(("0.7.2", later), ("0.7.3", later + 9)), Offer::Nothing);
        // That new 0.7.3's own Setup: an update to the first 0.7.3 (same number, made later), to 0.7.2
        // published again and to the first 0.7.2 (a higher number), and nothing more once installed.
        assert_eq!(offer(("0.7.3", later + 9), ("0.7.3", 0)), Offer::SameNumber);
        assert_eq!(offer(("0.7.3", later + 9), ("0.7.2", later)), Offer::Newer);
        assert_eq!(offer(("0.7.3", later + 9), ("0.7.2", 0)), Offer::Newer);
        assert_eq!(offer(("0.7.3", later + 9), ("0.7.3", later + 9)), Offer::Nothing);
        // A higher number that was not withdrawn is never replaced, however late the lower one was made: a
        // patch of an older line built after 0.8.0 is not an update to 0.8.0 (the build session's review).
        assert_eq!(offer(("0.7.4", later), ("0.8.0", later - 100)), Offer::Nothing);
        assert_eq!(offer(("0.7.4", later), ("0.8.0", 0)), Offer::Nothing);
        // Itself, once installed: nothing more to offer.
        assert_eq!(offer(("0.7.2", later), ("0.7.2", later)), Offer::Nothing);
        // An older setup never calls itself an update: the first 0.7.2's file over the new one, an old
        // file over a newer number, and a setup with no date against the same number.
        assert_eq!(offer(("0.7.2", 0), ("0.7.2", later)), Offer::Nothing);
        assert_eq!(offer(("0.7.2", later - 5), ("0.7.2", later)), Offer::Nothing);
        assert_eq!(offer(("0.7.2", later - 5), ("0.8.0", later)), Offer::Nothing);
        // A version Windows holds no number for (an entry damaged by hand): the date still decides.
        assert_eq!(offer(("0.7.2", later), ("", 0)), Offer::SameNumber);
        assert_eq!(offer(("0.7.2", 0), ("", 0)), Offer::Nothing);
    }

    /// BL-2893: Setup acts on its own folder; the fullscreen choice comes from the chosen folder.
    #[test]
    fn setup_acts_on_its_own_copy_and_reads_its_folder_s_fullscreen() {
        let guard = crate::testdir::TestDir::new("ownfolder");
        let a = guard.path().join("A");
        let b = guard.path().join("B");
        for d in [&a, &b] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join(MARKER), "x\n").unwrap();
        }
        let registered = Some((b.clone(), "0.6.0".to_string()));
        // Started from copy A's folder: copy A, at this setup's version, not the registered copy B.
        assert_eq!(installed_for(Some(&a), registered.clone(), "0.7.0"), Some((a.clone(), "0.7.0".into())));
        // Started from B's folder: B as registered, with its registered version.
        assert_eq!(installed_for(Some(&b), registered.clone(), "0.7.0"), registered);
        // Started from a download folder: the registered install.
        assert_eq!(installed_for(Some(guard.path()), registered.clone(), "0.7.0"), registered);
        std::fs::write(a.join("config.ini"), "[Prototype]\nfullscreen=1\n").unwrap();
        assert_eq!(fullscreen_in(&a), Some(true));
        assert_eq!(fullscreen_in(&b), None);
    }

    /// D-1271: Setup's fullscreen box starts ticked on a first install and on a folder whose config.ini has no fullscreen line;
    /// an update keeps what the player had (a saved 0 stays unticked).
    #[test]
    fn the_fullscreen_box_starts_ticked_and_an_update_keeps_the_players_choice() {
        let guard = crate::testdir::TestDir::new("fsdefault");
        let d = guard.path().to_path_buf();
        assert!(fullscreen_default(None), "a first install: ticked");
        assert!(fullscreen_default(Some(&d)), "a folder with no config.ini: ticked");
        std::fs::write(d.join("config.ini"), "[Prototype]\nmusic=1\n").unwrap();
        assert!(fullscreen_default(Some(&d)), "a config.ini with no fullscreen line: ticked");
        std::fs::write(d.join("config.ini"), "[Prototype]\nfullscreen=0\n").unwrap();
        assert!(!fullscreen_default(Some(&d)), "the player's own window stays");
        std::fs::write(d.join("config.ini"), "[Prototype]\nfullscreen=1\n").unwrap();
        assert!(fullscreen_default(Some(&d)));
    }

    #[test]
    fn config_lines_are_replaced_or_added() {
        let guard = crate::testdir::TestDir::new("config");
        let dir = guard.path().to_path_buf();
        std::fs::write(dir.join("config.ini"), "[Prototype]\nmusic=0\nthird_person=1\n").unwrap();
        set_config(&dir, "music", "1").unwrap();
        set_config(&dir, "fullscreen", "1").unwrap();
        let text = std::fs::read_to_string(dir.join("config.ini")).unwrap();
        assert_eq!(text, "[Prototype]\nmusic=1\nthird_person=1\nfullscreen=1\n");
        assert_eq!(config_value(&dir, "fullscreen").as_deref(), Some("1"));
    }

    #[test]
    fn shortcuts_of_another_install_are_left_alone() {
        let guard = crate::testdir::TestDir::new("lnk");
        let dir = guard.path().to_path_buf();
        let mine = dir.join("Mine FireRed Reforged 3D");
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(mine.join(GAME_EXE), b"MZ").unwrap();
        let lnk = dir.join("game.lnk");
        shortcut(&lnk, &mine.join(GAME_EXE), "", &mine.join(ICON_FILE), "Play").unwrap();
        assert!(shortcut_points_into(&lnk, &mine));
        assert!(shortcut_points_into(&lnk, Path::new(&mine.to_string_lossy().to_uppercase())));
        assert!(!shortcut_points_into(&lnk, &dir.join("Other FireRed Reforged 3D")));
        assert!(!shortcut_points_into(&dir.join("missing.lnk"), &mine));
        // A sibling folder whose name only starts with ours is not ours.
        let longer = dir.join("Mine FireRed Reforged 3D 2");
        std::fs::create_dir_all(&longer).unwrap();
        std::fs::write(longer.join(GAME_EXE), b"MZ").unwrap();
        let other = dir.join("other.lnk");
        shortcut(&other, &longer.join(GAME_EXE), "", &longer.join(ICON_FILE), "Play").unwrap();
        assert!(!shortcut_points_into(&other, &mine));
        assert!(shortcut_points_into(&other, &longer));
    }

    #[test]
    fn a_folder_left_by_keep_my_save_can_take_the_game_again() {
        let guard = crate::testdir::TestDir::new("folder");
        let dir = guard.path().to_path_buf();
        assert!(folder_is_ours_or_empty(&dir.join("not-there-yet")), "missing folder");
        assert!(folder_is_ours_or_empty(&dir), "empty folder");
        for f in ["config.ini", "native-state.json", "native-state.recovery.json", "native-state.bak", "native-state.reset-1.bak", "native-state-2.json", "native-state-3.json", "Setup.exe", "setup-log.txt"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        // The folder the game moved older versions' copies into (V3-6) is the player's too.
        std::fs::create_dir_all(dir.join("old saves")).unwrap();
        assert!(folder_is_ours_or_empty(&dir), "save + setup files only");
        std::fs::write(dir.join("holiday.jpg"), b"x").unwrap();
        assert!(!folder_is_ours_or_empty(&dir), "someone else's files");
        std::fs::write(dir.join(MARKER), b"data\n").unwrap();
        assert!(folder_is_ours_or_empty(&dir), "marked as ours");
    }

    #[test]
    fn a_half_removed_install_is_still_found() {
        let guard = crate::testdir::TestDir::new("half");
        let dir = guard.path().to_path_buf();
        assert!(!looks_installed(&dir), "empty folder");
        std::fs::write(dir.join(MARKER), b"assets\n").unwrap();
        assert!(looks_installed(&dir), "exe already deleted, marker kept");
        std::fs::remove_file(dir.join(MARKER)).unwrap();
        std::fs::write(dir.join(GAME_EXE), b"x").unwrap();
        assert!(looks_installed(&dir), "exe only");
    }

    /// cmd starts ping, which holds the output file open: once the job ends, nothing does.
    fn helper_with_a_child(out: &Path) -> (std::process::Child, Option<ProcessTree>) {
        let mut cmd = hidden("cmd.exe");
        cmd.raw_arg(format!("/c ping -n 600 127.0.0.1 > \"{}\"", out.display()));
        let child = cmd.spawn().unwrap();
        let tree = ProcessTree::adopt(&child);
        // (ping's first words in the file say its child is up and holds it: waited for, not counted)
        let started = std::time::Instant::now();
        while std::fs::metadata(out).map_or(0, |m| m.len()) == 0 && started.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(std::fs::remove_file(out).is_err(), "the helper's child holds the file");
        (child, tree)
    }

    /// Windows ends a closed job's programs in its own time, seconds late on a PC short of memory: the bound is far above
    /// that and only a file that stays held fails.
    fn deletable_soon(file: &Path) -> bool {
        let asked = std::time::Instant::now();
        while std::fs::remove_file(file).is_err() {
            if asked.elapsed() > std::time::Duration::from_secs(60) {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        true
    }

    #[test]
    fn cancelling_a_helper_ends_the_programs_it_started() {
        let guard = crate::testdir::TestDir::new("job-kill");
        let out = guard.path().join("held.txt");
        let (mut child, tree) = helper_with_a_child(&out);
        tree.as_ref().expect("job object").kill();
        assert!(child.try_wait().unwrap().is_some(), "helper ended");
        assert!(std::fs::remove_file(&out).is_ok(), "its child ended too");
    }

    #[test]
    fn a_killed_setup_takes_its_helpers_with_it() {
        // Windows closes a dead process's handles; dropping the job is the same event.
        let guard = crate::testdir::TestDir::new("job-drop");
        let out = guard.path().join("held.txt");
        let (mut child, tree) = helper_with_a_child(&out);
        drop(tree.expect("job object"));
        assert!(deletable_soon(&out), "helper's child ended");
        let _ = child.wait();
    }
}
