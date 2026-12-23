//! BL-3081: the graphics device lost in the first second of a start (on this PC: nvlddmkm 13 "SKEDCHECK05_LOCAL_
//! MEMORY_TOTAL_SIZE failed" in the same second, under load). wgpu tells nobody of a lost device and its default
//! handler for an uncaptured error panics with the message only (Bevy sets neither): here both are written down
//! first, with their kind and the milliseconds since the game started.
//!
//! The cause is not shown yet (D-237). What a loss does:
//! - a test run, at any time: it ends at once with the plain line and exit code 3: run-smoke fails the run, named, and never starts it
//!   again (12-08: a loss is a fault with its evidence). A test run's result after a loss is no result; going on, the errors that follow
//!   can end in an abort Windows never finishes under low memory (12-08: two team-smokes sat 'not responding' for two hours after a loss
//!   and a failed allocation);
//! - a game in a hidden window, in its first ten seconds: the same;
//! - a player's game, or a hidden one later: it ends as it did in 0.7.2, after the lines above. The game does not
//!   start itself again (0.7.3's restart, D-216, is taken out).
//!
//! gpu-device-lost-under-load (12-08): at a loss, and once a minute while the game runs, the game's own graphics memory, its budget
//! and the game instances running are logged (`memory_line`).
use bevy::prelude::*;
use bevy::render::renderer::RenderDevice;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

// The hidden test switch (a test flag) is named in the shared types' TEST_FLAGS: it is defined there (crate split step 1).
pub use crate::FORCE;
/// A hidden window's losses later than this end as a player's do.
const EARLY_MS: u128 = 10_000;
/// The exit code of a game ended by a lost device.
pub const EXIT_LOST: i32 = 3;

struct Start {
    at: Instant,
    test: bool,
    hidden: bool,
}
static START: OnceLock<Start> = OnceLock::new();
/// Set once a loss is being handled: other threads' panics stay quiet while this one ends the game.
static ENDING: AtomicBool = AtomicBool::new(false);
/// Set by the uncaptured-error callback just before it panics with the stop text: the swap chain guard (`gpu_surface`) must not take that
/// panic for a surface fault, because it can fire inside the guarded acquire.
static ERROR_STOP: AtomicBool = AtomicBool::new(false);

/// Marks the game's start, first thing in main: whether it is a test run (main's `test_run`) and whether its
/// window was started hidden.
pub fn mark_start(test: bool) {
    let _ = START.set(Start { at: Instant::now(), test, hidden: started_hidden() });
}

pub fn since_start() -> u128 {
    START.get().map_or(0, |s| s.at.elapsed().as_millis())
}

/// What a lost device does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnLoss {
    /// A test run or a hidden window in its first seconds: end with exit code 3.
    EndTest,
    /// A player's game, or later: as it was in 0.7.2 (the errors that follow end the game).
    AsBefore,
}

/// The decision as a pure function: the milliseconds since start, whether it is a test run, whether its window started hidden.
pub fn decide(ms: u128, test: bool, hidden: bool) -> OnLoss {
    if test || (hidden && ms <= EARLY_MS) { OnLoss::EndTest } else { OnLoss::AsBefore }
}

/// Whether the uncaptured-error callback has started stopping the game with an error's text.
pub fn error_stop() -> bool {
    ERROR_STOP.load(Ordering::SeqCst)
}

/// Whether another thread is ending the game for a lost device (main's panic hook stays quiet then).
pub fn ending() -> bool {
    ENDING.load(Ordering::SeqCst)
}

/// A lost device (or the test switch): log it, then do what `decide` says.
fn on_loss(reason: &str) {
    let ms = since_start();
    eprintln!("[gpu] device lost at {ms} ms: {reason}");
    // The numbers of the moment (gpu-device-lost-under-load): this game's graphics memory, its budget, the game instances running.
    let memory = memory_line();
    eprintln!("[gpu] memory at the loss, {ms} ms: {memory}");
    // Kept in crash-log.txt too, before the game ends (a windowed game's standard error is seen by nobody).
    firered_native_prototype::crash_log::record("graphics device lost", &format!("{ms} ms after the start: {reason}; memory: {memory}"));
    let Some(start) = START.get() else { return };
    if decide(ms, start.test, start.hidden) == OnLoss::EndTest {
        end(&format!("BL-3081: device lost at {ms} ms; ended (test run)"));
    }
}

fn end(line: &str) {
    ENDING.store(true, Ordering::SeqCst);
    eprintln!("{line}");
    firered_native_prototype::log_out::exit(EXIT_LOST);
}

/// The adapter the game draws with (PCI vendor and device ids, wgpu's AdapterInfo): the one whose memory is read.
static ADAPTER: OnceLock<(u32, u32)> = OnceLock::new();

/// gpu-device-lost-under-load (12-08: K04 lost its device three times on Route 4, twice with no driver reset): what the game's
/// graphics memory was. One line: this process's use of the adapter's own memory and the budget the OS gives it (DXGI
/// QueryVideoMemoryInfo, the local segment group), the same for the shared system memory it uses (non-local), and how many game
/// instances run now (`instances`). The OS keeps these per process whatever the drawing API (WDDM's video memory manager).
pub fn memory_line() -> String {
    let instances = instances().map_or_else(|e| format!("not counted ({e})"), |n| n.to_string());
    match ADAPTER.get() {
        None => format!("not read (no adapter yet); game instances running {instances}"),
        Some(&(vendor, device)) => match video_memory(vendor, device) {
            Ok([(own, budget), (shared_own, shared_budget)]) => format!(
                "own {} MiB of a budget of {} MiB (the adapter's memory), own {} MiB of {} MiB (shared system memory); game instances running {instances}",
                own >> 20,
                budget >> 20,
                shared_own >> 20,
                shared_budget >> 20
            ),
            Err(e) => format!("not read ({e}); game instances running {instances}"),
        },
    }
}

/// [(use, budget) of the local segment group, (use, budget) of the non-local one], in bytes, for this process on the adapter with these ids.
#[cfg(windows)]
fn video_memory(vendor: u32, device: u32) -> Result<[(u64, u64); 2], String> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIFactory1};
    use windows::core::Interface;
    // SAFETY: plain DXGI calls on objects this function owns; every out-pointer is a local of the right type.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| format!("CreateDXGIFactory1: {e}"))?;
        let mut i = 0;
        loop {
            // DXGI_ERROR_NOT_FOUND after the last adapter; any other error is said.
            let adapter = match factory.EnumAdapters1(i) {
                Ok(a) => a,
                Err(e) if e.code() == windows::Win32::Graphics::Dxgi::DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(format!("EnumAdapters1({i}): {e}")),
            };
            i += 1;
            let desc = adapter.GetDesc1().map_err(|e| format!("GetDesc1: {e}"))?;
            if desc.VendorId != vendor || desc.DeviceId != device {
                continue;
            }
            let adapter: IDXGIAdapter3 = adapter.cast().map_err(|e| format!("IDXGIAdapter3: {e}"))?;
            let mut out = [(0, 0); 2];
            for (slot, group) in out.iter_mut().zip([DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL]) {
                let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                adapter.QueryVideoMemoryInfo(0, group, &mut info).map_err(|e| format!("QueryVideoMemoryInfo: {e}"))?;
                *slot = (info.CurrentUsage, info.Budget);
            }
            return Ok(out);
        }
    }
    Err(format!("no DXGI adapter with vendor {vendor:#x} device {device:#x}"))
}
#[cfg(not(windows))]
fn video_memory(_vendor: u32, _device: u32) -> Result<[(u64, u64); 2], String> {
    Err("read on Windows only".into())
}

/// The name each running game holds (`mark_instance`), by its process id.
fn instance_name(pid: u32) -> String {
    format!("Local\\FireRedReforged3D-game-{pid}")
}

/// This game's own mark (`mark_instance`): the handle kept for the life of the process, or why the OS refused it.
#[cfg(windows)]
static MARK: OnceLock<Result<usize, String>> = OnceLock::new();

/// Marks this process as a running game: a named object the OS removes when the process ends, so `instances` counts exactly the games
/// that run (whatever their exe is called: an install's, a test run's game.exe, a build folder's). A mark the OS refuses is said at once,
/// and every count after it says it cannot be trusted (#754 review: a silent failure gave a wrong count with no sign).
#[cfg(windows)]
pub fn mark_instance() {
    use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows::Win32::System::Memory::{CreateFileMappingW, PAGE_READWRITE};
    use windows::core::HSTRING;
    MARK.get_or_init(|| {
        let name = HSTRING::from(instance_name(std::process::id()));
        // SAFETY: a one-byte mapping backed by the paging file; the handle is kept for the life of the process (never closed).
        let mark = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 1, &name) }.map(|h| h.0 as usize).map_err(|e| format!("CreateFileMappingW: {e}"));
        if let Err(e) = &mark {
            eprintln!("[gpu] this game's instance mark failed ({e}): the count of game instances leaves it out");
        }
        mark
    });
}
#[cfg(not(windows))]
pub fn mark_instance() {}

/// Whether process `pid` holds the mark `mark_instance` makes. A process with no mark (ERROR_FILE_NOT_FOUND) is no game; any other error is said.
#[cfg(windows)]
fn marked(pid: u32) -> Result<bool, String> {
    use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND};
    use windows::Win32::System::Memory::{FILE_MAP_READ, OpenFileMappingW};
    use windows::core::HSTRING;
    // SAFETY: a mapping handle opened and closed here.
    unsafe {
        match OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(instance_name(pid))) {
            Ok(h) => {
                CloseHandle(h).map_err(|e| format!("CloseHandle: {e}"))?;
                Ok(true)
            }
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(false),
            Err(e) => Err(format!("OpenFileMappingW({pid}): {e}")),
        }
    }
}

/// How many game instances run now, this one included: the processes holding the name `mark_instance` gives.
#[cfg(windows)]
fn instances() -> Result<usize, String> {
    use windows::Win32::Foundation::ERROR_NO_MORE_FILES;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    use windows::core::Owned;
    if let Some(Err(e)) = MARK.get() {
        return Err(format!("this game's own mark failed ({e})"));
    }
    // SAFETY: a process snapshot walked with a correctly sized entry, and handles closed once looked at. The snapshot is held as `Owned`, which
    // closes it on every way out, an error's included (review of #754: each early return left it open, once a minute for the game's life).
    unsafe {
        let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|e| format!("CreateToolhelp32Snapshot: {e}"))?);
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut n = 0;
        // The walk ends on ERROR_NO_MORE_FILES; any other error is said.
        let step = |r: windows::core::Result<()>| match r {
            Ok(()) => Ok(true),
            Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => Ok(false),
            Err(e) => Err(format!("Process32: {e}")),
        };
        let mut more = step(Process32FirstW(*snap, &mut entry))?;
        while more {
            n += usize::from(marked(entry.th32ProcessID)?);
            more = step(Process32NextW(*snap, &mut entry))?;
        }
        Ok(n)
    }
}
#[cfg(not(windows))]
fn instances() -> Result<usize, String> {
    Err("counted on Windows only".into())
}

/// Update: the memory line once a minute of the game's run (the first at the end of its first minute), so a loss has the numbers before it.
pub fn memory_minute(mut logged: Local<u128>) {
    let minute = since_start() / 60_000;
    if minute > *logged {
        *logged = minute;
        eprintln!("[gpu] memory at {} ms: {}", since_start(), memory_line());
    }
}

/// Startup: our handlers on the render device.
pub fn watch(device: Option<Res<RenderDevice>>, adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>) {
    mark_instance();
    match adapter {
        Some(info) => {
            if ADAPTER.set((info.vendor, info.device)).is_err() {
                eprintln!("[gpu] the adapter was already set: the watch started twice");
            }
        }
        None => eprintln!("[gpu] no RenderAdapterInfo: the game's graphics memory cannot be read"),
    }
    let Some(device) = device else { return };
    let device = device.wgpu_device();
    device.set_device_lost_callback(|reason, message| on_loss(&format!("{reason:?}: {message}")));
    device.on_uncaptured_error(Box::new(|error| {
        // wgpu::Error's variant (OutOfMemory, Validation, Internal) is the first word of its Debug form.
        let kind = firered_native_prototype::surface_guard::error_kind(&format!("{error:?}")).to_string();
        eprintln!("[gpu] first uncaptured error at {} ms ({kind}): {error}", since_start());
        // In the first seconds the loss callback may be about to end the game: give it a moment.
        if since_start() <= EARLY_MS {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if ending() {
                loop {
                    std::thread::park();
                }
            }
        }
        // An error nobody asked for ends the game at the first one, by name (a validation error is a fault of the game's own pass or shader:
        // it must not run on, 28,000 times, until memory is gone): the stop text names the kind, the time and wgpu's whole text of the error.
        let text = firered_native_prototype::surface_guard::uncaptured_stop_text(&error, since_start());
        firered_native_prototype::crash_log::record("graphics error (the game stops)", &text);
        ERROR_STOP.store(true, Ordering::SeqCst);
        panic!("{text}");
    }));
}

/// The hidden measurement switch of BL-3081's arm C: GPU preprocessing stays on, but every camera draws without
/// indirect draws (`NoIndirectDrawing`, bevy_render view/mod.rs 722: GpuPreprocessingMode::PreprocessingOnly, no
/// GPU culling), to see whether the fault needs the culling pass or the whole preprocessing pass.
pub const NO_INDIRECT: &str = "--no-indirect-drawing";
/// PostUpdate, with NO_INDIRECT only: each new camera gets NoIndirectDrawing before its first extraction.
pub fn no_indirect_drawing(mut commands: Commands, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands.entity(camera).insert(bevy::render::view::NoIndirectDrawing);
    }
}

/// The hidden measurement switch `--log-pipelines` (BL-3081): one error-output line per compute pipeline when the
/// pipeline cache first holds it ("queued") and when its GPU object exists ("made"), with the milliseconds since
/// start, its index and label. A lead names a driver fault where a second compute pipeline makes a dispatch of the
/// first lose the device; this counts how many there are and when, in every arm.
pub const LOG_PIPELINES: &str = "--log-pipelines";
pub struct PipelineLog;
impl Plugin for PipelineLog {
    fn build(&self, app: &mut App) {
        if !std::env::args().any(|a| a == LOG_PIPELINES) {
            return;
        }
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.add_systems(bevy::render::Render, log_compute_pipelines);
        }
    }
}
fn log_compute_pipelines(cache: Res<bevy::render::render_resource::PipelineCache>, mut seen: Local<Vec<u8>>) {
    use bevy::render::render_resource::{CachedPipelineState, PipelineDescriptor};
    for (i, pipeline) in cache.pipelines().enumerate() {
        let PipelineDescriptor::ComputePipelineDescriptor(descriptor) = &pipeline.descriptor else { continue };
        if seen.len() <= i {
            seen.resize(i + 1, 0);
        }
        let made = matches!(pipeline.state, CachedPipelineState::Ok(_));
        let label = descriptor.label.as_deref().unwrap_or("?");
        if seen[i] == 0 {
            seen[i] = 1;
            eprintln!("[gpu] compute pipeline {i} queued at {} ms: {label}", since_start());
        }
        if seen[i] == 1 && made {
            seen[i] = 2;
            eprintln!("[gpu] compute pipeline {i} made at {} ms: {label}", since_start());
        }
        if let CachedPipelineState::Err(e) = &pipeline.state {
            if seen[i] != 3 {
                seen[i] = 3;
                eprintln!("[gpu] compute pipeline {i} failed at {} ms: {label}: {e}", since_start());
            }
        }
    }
}

/// The hidden test switch (`--force-device-loss-at-ms N`): fires the lost-device path once at N ms.
pub fn force(args: Res<Forced>) {
    if let Some(at) = args.0 {
        if since_start() >= at && !ending() {
            on_loss("forced by --force-device-loss-at-ms");
        }
    }
}
/// The moment the test switch fires, if given.
#[derive(Resource, Default)]
pub struct Forced(pub Option<u128>);

/// Whether the game was started with its window hidden (STARTUPINFO's SW_HIDE, as the test runner starts it).
#[cfg(windows)]
fn started_hidden() -> bool {
    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        x: u32,
        y: u32,
        x_size: u32,
        y_size: u32,
        x_count_chars: u32,
        y_count_chars: u32,
        fill_attribute: u32,
        flags: u32,
        show_window: u16,
        reserved2_size: u16,
        reserved2: *mut u8,
        std_input: *mut std::ffi::c_void,
        std_output: *mut std::ffi::c_void,
        std_error: *mut std::ffi::c_void,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStartupInfoW(info: *mut StartupInfoW);
    }
    // SAFETY: GetStartupInfoW fills a caller-owned STARTUPINFOW; every field is plain data or a pointer we never read.
    let mut info: StartupInfoW = unsafe { std::mem::zeroed() };
    info.cb = std::mem::size_of::<StartupInfoW>() as u32;
    unsafe { GetStartupInfoW(&mut info) };
    const STARTF_USESHOWWINDOW: u32 = 1;
    const SW_HIDE: u16 = 0;
    info.flags & STARTF_USESHOWWINDOW != 0 && info.show_window == SW_HIDE
}
#[cfg(not(windows))]
fn started_hidden() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two tests below share this process's mark and its adapter (the line one writes holds the count the other changes): they run
    /// one at a time (review of #754: the count read after the line raced the mark).
    #[cfg(windows)]
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// D-237: a test run ends at once at a loss, whenever it comes (exit code 3); a hidden window in its first ten seconds too; a
    /// player's game never starts itself again (0.7.3's restart is out) and ends as it did in 0.7.2.
    #[test]
    fn a_lost_device_ends_a_test_at_once_and_never_restarts() {
        assert_eq!(decide(1_330, true, false), OnLoss::EndTest);
        assert_eq!(decide(2_096_235, true, false), OnLoss::EndTest, "a team-smoke's loss 35 minutes in (12-08)");
        assert_eq!(decide(10_000, false, true), OnLoss::EndTest);
        assert_eq!(decide(10_001, false, true), OnLoss::AsBefore);
        assert_eq!(decide(1_330, false, false), OnLoss::AsBefore);
        assert_eq!(decide(60_000, false, false), OnLoss::AsBefore);
    }

    /// gpu-device-lost-under-load: a game marks itself running and the count of games sees it (this test process is one); the memory
    /// line names the instances in every case, and before the adapter is known says it read no memory.
    #[test]
    #[cfg(windows)]
    fn a_running_game_is_counted_and_the_memory_line_names_the_instances() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        // Only this test marks the test process, so its mark is new here. The PC's other games start and end as they like, so the
        // count of all of them says nothing about this one: this process is asked about by its own id.
        assert!(MARK.get().is_none(), "the test process was marked before the test");
        assert!(!marked(std::process::id()).unwrap(), "no mark before the game makes one");
        mark_instance();
        assert!(marked(std::process::id()).unwrap(), "this game's own mark");
        assert!(instances().unwrap() >= 1, "the walk over the processes finds at least this one");
        let line = memory_line();
        assert!(line.contains("game instances running "), "{line}");
    }

    /// gpu-device-lost-under-load: the numbers themselves. The machine's first DXGI adapter (a Windows CI runner always has one, WARP at
    /// least), matched by its PCI ids as the game matches wgpu's adapter, gives this process's use and budget for both segment groups.
    #[test]
    #[cfg(windows)]
    fn the_adapter_s_memory_is_read_by_its_ids() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
        // SAFETY: plain DXGI calls on objects this test owns.
        let desc = unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().expect("a DXGI factory");
            factory.EnumAdapters1(0).expect("an adapter").GetDesc1().expect("its description")
        };
        let read = video_memory(desc.VendorId, desc.DeviceId);
        assert!(read.is_ok(), "{read:?}");
        // A budget is given in one segment group at least (a card's own memory, or the system memory a software adapter uses).
        let [(_, budget), (_, shared_budget)] = read.unwrap();
        assert!(budget > 0 || shared_budget > 0, "no budget read: {budget} / {shared_budget}");
        assert!(video_memory(desc.VendorId ^ 0xffff, desc.DeviceId).is_err(), "no adapter has other ids");
        // The line the game writes once the adapter is known (`watch` sets it from wgpu's adapter; this test from the same ids): every
        // number in its place, and the instance count the count itself gives.
        // Before the adapter is known the line says so (only this test sets it, so it is not known yet here).
        let unread = memory_line();
        assert!(unread.starts_with("not read (no adapter yet)"), "{unread}");
        ADAPTER.set((desc.VendorId, desc.DeviceId)).expect("only this test sets the adapter");
        // The line's figure is held to the count only when no game started or ended around it.
        let (mut before, mut line, mut after) = (0, String::new(), 1);
        for _ in 0..50 {
            before = instances().unwrap();
            line = memory_line();
            after = instances().unwrap();
            if before == after {
                break;
            }
        }
        let shape: String = line.split(|c: char| c.is_ascii_digit()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("N");
        assert_eq!(
            shape,
            "own N MiB of a budget of N MiB (the adapter's memory), own N MiB of N MiB (shared system memory); game instances running ",
            "{line}"
        );
        assert_eq!(before, after, "games started or ended through 50 reads");
        assert!(line.ends_with(&format!("game instances running {before}")), "{line}");
    }
}
