//! The sound device: the one place sound reaches Windows (W-3, Z2). Windows PCM playback only; the mixing, the
//! fanfare rule, the cries and the volumes are `firered_native_prototype::sound` and are tested without a device.
//!
//! The device is opened only through `Device::open`, which needs a `SoundGate`, and only `SoundGate::check` makes
//! one: no sound in a test run, while the window is hidden, or while it does not have focus, whatever the command
//! line says (the owner streams this PC). A window that is hidden or loses focus closes the device; the song keeps
//! its place in the mixer and goes on from there. Every sound of the game goes through here: the music, the effects,
//! the fanfares and the cries, mixed into one stream.
use super::music::SoundGate;
use super::*;
use firered_native_prototype::sound::{OUT_RATE, Sounds};
use std::sync::atomic::{AtomicUsize, Ordering};

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(handle: *mut isize, device: u32, format: *const WaveFormat, callback: usize, instance: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(handle: isize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutWrite(handle: isize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutReset(handle: isize) -> u32;
    fn waveOutUnprepareHeader(handle: isize, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutClose(handle: isize) -> u32;
}
/// Windows' WAVEFORMATEX (18 bytes there; the two bytes of padding here are never read).
#[repr(C)]
struct WaveFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_sec: u32,
    block: u16,
    bits: u16,
    extra: u16,
}
/// Windows' WAVEHDR: one stretch of samples handed to the sound device.
#[repr(C)]
struct WaveHeader {
    data: *mut u8,
    len: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut WaveHeader,
    reserved: usize,
}
const HEADER_SIZE: u32 = std::mem::size_of::<WaveHeader>() as u32;
/// WAVEHDR flags: the device has finished with the stretch; the stretch has been prepared.
const DONE: u32 = 1;
const PREPARED: u32 = 2;
/// Six stretches of 1024 frames (31 ms) are kept in the device's queue: about 190 ms behind the game.
const BUFFERS: usize = 6;
const BUFFER_FRAMES: usize = 1024;

/// How many times a device was opened in this process; a test run's number is 0 (see the test below).
pub(super) static OPENED: AtomicUsize = AtomicUsize::new(0);

/// The default sound device with a ring of stretches that `pump` keeps filled from the mixer.
struct Device {
    handle: isize,
    headers: Box<[WaveHeader; BUFFERS]>,
    /// The samples each header points at; they stay where they are until the device is closed.
    samples: Vec<Box<[i16]>>,
    /// The stretch to hand over next (they finish in the order they were handed over).
    next: usize,
}
// Only `SoundPlayer` holds one, and only the sound systems touch it.
unsafe impl Send for Device {}
unsafe impl Sync for Device {}

impl Device {
    /// The only place a device is opened; needs the gate like every sound (see the top of this file).
    fn open(_gate: &SoundGate) -> Option<Self> {
        let format = WaveFormat { tag: 1, channels: 2, rate: OUT_RATE, bytes_per_sec: OUT_RATE * 4, block: 4, bits: 16, extra: 0 };
        let mut handle = 0;
        // The default device, no callback.
        if unsafe { waveOutOpen(&mut handle, u32::MAX, &format, 0, 0, 0) } != 0 {
            return None;
        }
        OPENED.fetch_add(1, Ordering::Relaxed);
        let mut samples: Vec<Box<[i16]>> = (0..BUFFERS).map(|_| vec![0i16; BUFFER_FRAMES * 2].into_boxed_slice()).collect();
        let headers: Vec<WaveHeader> = samples
            .iter_mut()
            .map(|b| WaveHeader { data: b.as_mut_ptr().cast(), len: (BUFFER_FRAMES * 4) as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0 })
            .collect();
        let headers: Box<[WaveHeader; BUFFERS]> = headers.try_into().ok()?;
        // From here `Drop` closes the device and hands everything back, also when a step below fails.
        let mut device = Device { handle, headers, samples, next: 0 };
        for i in 0..BUFFERS {
            let header: *mut WaveHeader = &mut device.headers[i];
            // Silence first: the ring starts full, so the game never waits for the device.
            if unsafe { waveOutPrepareHeader(handle, header, HEADER_SIZE) != 0 || waveOutWrite(handle, header, HEADER_SIZE) != 0 } {
                return None;
            }
        }
        Some(device)
    }
    /// Fills every stretch the device has finished with from the mixer, in the order they were handed over.
    fn pump(&mut self, sounds: &mut Sounds) {
        for _ in 0..BUFFERS {
            let i = self.next;
            let header: *mut WaveHeader = &mut self.headers[i];
            // The device sets the flag from its own thread.
            if unsafe { std::ptr::read_volatile(&raw const (*header).flags) } & DONE == 0 {
                return;
            }
            let buffer = &mut self.samples[i];
            buffer.fill(0);
            sounds.render(buffer);
            if unsafe { waveOutWrite(self.handle, header, HEADER_SIZE) } != 0 {
                return;
            }
            self.next = (i + 1) % BUFFERS;
        }
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            // Reset stops the sound at once and hands every stretch back.
            waveOutReset(self.handle);
            for i in 0..BUFFERS {
                let header: *mut WaveHeader = &mut self.headers[i];
                if std::ptr::read_volatile(&raw const (*header).flags) & PREPARED != 0 {
                    waveOutUnprepareHeader(self.handle, header, HEADER_SIZE);
                }
            }
            waveOutClose(self.handle);
        }
    }
}

/// The game's sound: the logic (`Sounds`, tested without a device) and the device behind the gate.
#[derive(Resource)]
pub(super) struct SoundPlayer {
    pub sounds: Sounds,
    device: Option<Device>,
    /// A test run: nothing is ever opened.
    pub silent: bool,
    /// Frames to wait before trying to open the device again after it failed.
    retry: u32,
    /// How a device is opened: `Device::open`; a test swaps in a layer that counts the opens.
    opener: fn(&SoundGate) -> Option<Device>,
}
impl SoundPlayer {
    pub fn new(dir: PathBuf, silent: bool) -> Self {
        Self { sounds: Sounds::new(Some(dir)), device: None, silent, retry: 0, opener: Device::open }
    }
    /// Whether a device is open (it never is in a test run or a hidden window).
    pub fn device_open(&self) -> bool {
        self.device.is_some()
    }
}

pub(super) use firered_native_prototype::sound::take_asked;

/// A hook asked for by a screen's own logic (firered_native_prototype::sound::ask). Under test this thread keeps its own list too
/// (`asked_here`), since tests run side by side and the shared queue is not theirs alone.
pub(super) fn ask(hook: &'static str) {
    #[cfg(test)]
    ASKED_HERE.with(|q| q.borrow_mut().push(hook));
    firered_native_prototype::sound::ask(hook);
}
#[cfg(test)]
thread_local! {
    static ASKED_HERE: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// What this test's own thread has asked for through `ask`, emptied.
#[cfg(test)]
pub(super) fn take_asked_here() -> Vec<&'static str> {
    ASKED_HERE.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

/// The game's clock reaches the sound player: its timers, the duplicate rule's frame and the OPTION rows.
pub(super) fn advance(time: Res<Time>, p: Res<Preferences>, mut sound: ResMut<SoundPlayer>) {
    sound.sounds.music_volume = p.music_volume;
    sound.sounds.sound_volume = p.sound_volume;
    sound.sounds.advance(f64::from(time.delta_secs()));
    for hook in take_asked() {
        sound.sounds.hook(hook);
    }
}

/// Makes the sound device follow the window: open (behind the gate) while it is shown and in front, closed
/// otherwise. What cannot be heard is not mixed.
pub(super) fn output(window: Single<&Window, With<PrimaryWindow>>, mut sound: ResMut<SoundPlayer>, mut capture: Option<ResMut<super::reel::SoundCapture>>) {
    // A take with `--sound` (reel.rs): the mixer is rendered by the take's own fixed step into a file, never to a device.
    if let Some(capture) = capture.as_deref_mut().filter(|c| c.active() && sound.silent) {
        let mut block = vec![0i16; capture.block() * 2];
        sound.sounds.render(&mut block);
        capture.keep(&block);
        return;
    }
    follow(&mut sound, window.visible, window.focused);
}

fn follow(sound: &mut SoundPlayer, visible: bool, focused: bool) {
    let Some(gate) = SoundGate::check(sound.silent, visible, focused) else {
        sound.device = None;
        sound.sounds.silence();
        return;
    };
    if sound.device.is_none() {
        if sound.retry > 0 {
            sound.retry -= 1;
        } else {
            sound.device = (sound.opener)(&gate);
            if sound.device.is_none() {
                sound.retry = 300;
            }
        }
    }
    let SoundPlayer { sounds, device, .. } = sound;
    match device {
        Some(d) => d.pump(sounds),
        None => sounds.silence(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static FAKE_OPENS: AtomicUsize = AtomicUsize::new(0);
    /// The device layer a test swaps in: counts the opens and has no device.
    fn counting_opener(_gate: &SoundGate) -> Option<Device> {
        FAKE_OPENS.fetch_add(1, Ordering::Relaxed);
        None
    }

    /// Z2 (b), on the player itself: with the device layer swapped for one that counts opens, a test run, a hidden window
    /// and a window without focus open none, however long a fanfare plays; the same player in a shown, focused window
    /// does ask for one (so the count can move), and the real device layer is never touched.
    #[test]
    fn a_hidden_or_test_run_opens_no_sound_device() {
        let real_before = OPENED.load(Ordering::Relaxed);
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-device-{}", firered_native_prototype::test_run_id()));
        for (silent, visible, focused) in [(true, true, true), (true, false, false), (false, false, true), (false, true, false), (false, false, false)] {
            let mut sound = SoundPlayer::new(dir.clone(), silent);
            sound.opener = counting_opener;
            sound.sounds.effect("SE_SELECT");
            sound.sounds.fanfare(heal());
            for _ in 0..120 {
                sound.sounds.advance(1.0 / 60.0);
                follow(&mut sound, visible, focused);
                assert!(!sound.device_open());
            }
            // The game's clock goes on without a device: 120 of the fanfare's 160 sixtieths are counted.
            assert!(sound.sounds.fanfare_waiting() && sound.sounds.frames60 == 120);
        }
        assert_eq!(FAKE_OPENS.load(Ordering::Relaxed), 0, "a device was asked for in a test run or a hidden window");
        // The control: a player's shown, focused window asks (the swapped layer answers with no device).
        let mut sound = SoundPlayer::new(dir.to_path_buf(), false);
        sound.opener = counting_opener;
        follow(&mut sound, true, true);
        assert_eq!(FAKE_OPENS.load(Ordering::Relaxed), 1);
        assert_eq!(OPENED.load(Ordering::Relaxed), real_before, "the real device layer was opened");
    }

    pub(super) fn heal() -> u16 {
        firered_native_prototype::sound::song_number("MUS_HEAL").unwrap()
    }

    /// Z2 (a): in the game's source, only this file reaches the sound device; in it the only call of Windows' open is
    /// inside `Device::open`, which takes a `SoundGate`, and `Device::open` is called from nowhere but `SoundPlayer::new`'s
    /// opener, which `follow` calls with the gate `SoundGate::check` made. The search reads the production text only (what
    /// comes before this test module), so these lines cannot count themselves; a new place that opens a device, in any
    /// file of src, fails here.
    #[test]
    fn only_this_module_reaches_the_sound_device_and_only_behind_the_gate() {
        let production = |text: &str| text.split("mod tests {").next().unwrap().to_string();
        let src = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("src");
        let mut files = 0;
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join(d)).unwrap()).flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            files += 1;
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let text = production(&std::fs::read_to_string(&path).unwrap());
            if name == "sound_device.rs" {
                continue;
            }
            for call in ["waveOut", "PlaySoundW", "PlaySound(", "sndPlaySound", "mciSend", "winmm", "Device::open"] {
                assert!(!text.contains(call), "{name} reaches the sound device ({call}) outside sound_device.rs");
            }
        }
        assert!(files > 30, "the search found the source ({files} files)");
        let here = production(&std::fs::read_to_string(src.join("sound_device.rs")).unwrap());
        assert_eq!(here.matches("waveOutOpen(&mut").count(), 1, "one place opens a device");
        let open = here.find("fn open(_gate: &SoundGate)").expect("the one place that opens takes a gate");
        let next_fn = here[open + 10..].find("
    fn ").map_or(here.len(), |i| open + 10 + i);
        assert!(here[open..next_fn].contains("waveOutOpen(&mut"), "the open call is inside Device::open");
        assert_eq!(here.matches("opener: Device::open").count(), 1, "Device::open is handed out in one place");
        assert_eq!(here.matches("(sound.opener)(&gate)").count(), 1, "and called in one place, with the gate");
        let follow = here.find("fn follow(").unwrap();
        assert!(here[follow..].find("SoundGate::check(").unwrap() < here[follow..].find("(sound.opener)(&gate)").unwrap(), "the gate is checked first");
    }
}
