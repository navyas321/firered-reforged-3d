//! The game's log lines are written off the frame (stutter, 12-14: the play test's spike records BUG-72b2df22, BUG-d7801fc5 and 17 more).
//! Every line the game prints to its standard error is handed to one writer thread, which writes it; no system of the game waits for the
//! disk. The play test sends the game's standard error to a file (run-smoke.ps1, `RedirectStandardError`), and on a PC whose disk was
//! saturated a write to it blocked for up to seconds inside the system that printed it: of the 64 frames over 500 ms in which
//! `hold_textures` printed its parts line (the play test's runs, 12-05 to 12-14), 46 spent over half their time writing that one line
//! (4,995 ms of a 5,003 ms frame); the frames of `build_ahead`, `build_ahead_border` and `build_ahead_scenery` over 500 ms did at most
//! 16 ms of their own work before their one line; `letsgo_swap`'s 4,502 ms frame wrote six lines about a second apart. Standard error is one
//! file for every thread, so one blocked write held every thread that printed after it. A player's game has no standard error (a windowed
//! program): the writer writes nowhere there, as std's `eprintln!` did.
//!
//! Until `start` (and in every other program and test of the workspace) a line is written at once, by std's `eprintln!` (so a test's
//! output capture still sees it). After it: lines are written in the order they were given, a batch at a time; `flush` waits for every
//! line given before it (the game's panic hook, every exit and the end of `main` call it, so a game that ends leaves its last lines); the
//! queue holds at most `MOST` lines, past which a new line waits for room, as every line waited for a blocked disk before.
use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// Lines the queue holds before a new line waits for room (about 5 MB of the game's lines; a 14-minute leg writes about 200 KB).
pub const MOST: usize = 50_000;
/// How long a flush waits for the lines given before it. A disk that blocks longer loses the rest at an exit; before the writer, the game
/// itself waited that long in a frame.
pub const FLUSH_WAIT: Duration = Duration::from_secs(30);

#[derive(Default)]
struct State {
    /// Text waiting to be written, each piece whole lines (ending in a newline).
    lines: VecDeque<String>,
    /// Pieces given so far, and pieces written so far (`flush` waits for the second to reach the first as it was when it was called).
    given: u64,
    done: u64,
}

/// One writer thread and the queue it writes from.
pub struct Writer {
    state: Mutex<State>,
    /// Something was queued (the writer wakes).
    queued: Condvar,
    /// The writer took the queue (room for a waiting line) or wrote it out (a flush may be over).
    moved: Condvar,
    most: usize,
}

impl Writer {
    /// A writer that writes to `sink` on a thread of its own, holding at most `most` pieces before a new one waits.
    pub fn spawn(sink: impl Write + Send + 'static, most: usize) -> std::io::Result<Arc<Writer>> {
        let w = Arc::new(Writer { state: Mutex::new(State::default()), queued: Condvar::new(), moved: Condvar::new(), most: most.max(1) });
        let me = w.clone();
        std::thread::Builder::new().name("log-out".into()).spawn(move || me.run(sink))?;
        Ok(w)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Queues `text` (whole lines, each ending in a newline) and returns; it waits only while the queue is full.
    pub fn put(&self, text: String) {
        let mut s = self.lock();
        while s.lines.len() >= self.most {
            s = self.moved.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        s.lines.push_back(text);
        s.given += 1;
        self.queued.notify_one();
    }

    /// The writer thread: takes everything queued, writes it in one go, and says so.
    fn run(&self, mut sink: impl Write) {
        let mut s = self.lock();
        loop {
            while s.lines.is_empty() {
                s = self.queued.wait(s).unwrap_or_else(|e| e.into_inner());
            }
            let upto = s.given;
            let batch: Vec<String> = s.lines.drain(..).collect();
            self.moved.notify_all();
            drop(s);
            let mut out = String::with_capacity(batch.iter().map(String::len).sum());
            for piece in &batch {
                out.push_str(piece);
            }
            // A write that fails is dropped, as std's `eprintln!` on a closed standard error is (a windowed game has none).
            let _ = sink.write_all(out.as_bytes());
            let _ = sink.flush();
            s = self.lock();
            s.done = upto;
            self.moved.notify_all();
        }
    }

    /// Waits until every piece given before the call is written, or `within` passes (false then).
    pub fn flush(&self, within: Duration) -> bool {
        let until = Instant::now() + within;
        let mut s = self.lock();
        let target = s.given;
        while s.done < target {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            s = self.moved.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }
}

/// The game's writer, to its standard error (`start`).
static GAME: OnceLock<Arc<Writer>> = OnceLock::new();

/// Starts the writer of the game's standard error (main.rs, first thing). Only the game calls it; a second call does nothing. When the
/// thread cannot be made, lines stay written at once.
pub fn start() {
    if GAME.get().is_none() {
        if let Ok(w) = Writer::spawn(std::io::stderr(), MOST) {
            let _ = GAME.set(w);
        }
    }
}

/// One line of standard error (the game's `eprintln!`, the simulation's too): to the writer once it is started, else at once.
pub fn line(text: String) {
    match GAME.get() {
        Some(w) => {
            let mut t = text;
            t.push('\n');
            w.put(t);
        }
        None => ::std::eprintln!("{text}"),
    }
}

/// Text as it is (the engine's formatted log events end their own lines).
pub fn text(text: String) {
    match GAME.get() {
        Some(w) => w.put(text),
        None => ::std::eprint!("{text}"),
    }
}

/// Waits (at most `FLUSH_WAIT`) until every line given before the call is written; at once when the writer is not started.
pub fn flush() -> bool {
    GAME.get().is_none_or(|w| w.flush(FLUSH_WAIT))
}

/// `std::process::exit`, after the lines given before it are written (`flush`).
pub fn exit(code: i32) -> ! {
    flush();
    std::process::exit(code)
}

/// Flushes when it is dropped: `main` holds one, so every way out of it leaves the game's last lines written.
pub struct FlushOnDrop;
impl Drop for FlushOnDrop {
    fn drop(&mut self) {
        flush();
    }
}

#[cfg(test)]
mod tests {
    use super::Writer;
    use std::io::Write;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// A sink whose writes wait until the test lets each one through (a disk that does not take the write), keeping what was written.
    struct Stuck {
        gate: mpsc::Receiver<()>,
        out: Arc<Mutex<Vec<u8>>>,
        writes: mpsc::Sender<()>,
    }
    impl Write for Stuck {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            let _ = self.writes.send(());
            let _ = self.gate.recv();
            self.out.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn stuck(most: usize) -> (Arc<Writer>, mpsc::Sender<()>, mpsc::Receiver<()>, Arc<Mutex<Vec<u8>>>) {
        let (open, gate) = mpsc::channel();
        let (writes, started) = mpsc::channel();
        let out = Arc::new(Mutex::new(Vec::new()));
        let w = Writer::spawn(Stuck { gate, out: out.clone(), writes }, most).unwrap();
        (w, open, started, out)
    }
    const LONG: Duration = Duration::from_secs(20);

    /// 12-14's records: a system that printed waited for the disk. Through the writer, the frame's lines are given back at once while the
    /// disk holds the write, then all are written, in the order given, and a flush waits for them.
    #[test]
    fn a_frame_s_lines_never_wait_for_a_disk_that_holds_the_write() {
        let (w, open, started, out) = stuck(1000);
        w.put("first\n".into());
        started.recv_timeout(LONG).expect("the writer took the first line");
        // The disk holds that write. The frame's next lines are given back without waiting for it.
        let frame = {
            let w = w.clone();
            std::thread::spawn(move || {
                for i in 0..200 {
                    w.put(format!("line {i}\n"));
                }
            })
        };
        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            frame.join().unwrap();
            let _ = done.send(());
        });
        finished.recv_timeout(LONG).expect("200 lines given while the disk held the write, none waiting for it");
        assert!(!w.flush(Duration::from_millis(50)), "the lines are not written while the disk holds the write");
        // The disk takes the writes again: everything is written, in the order given.
        for _ in 0..2 {
            let _ = open.send(());
        }
        assert!(w.flush(LONG), "a flush waits for every line given before it");
        let text = String::from_utf8(out.lock().unwrap().clone()).unwrap();
        let want: String = std::iter::once("first\n".to_string()).chain((0..200).map(|i| format!("line {i}\n"))).collect();
        assert_eq!(text, want);
    }

    /// The queue is bounded: past `most` pieces a new line waits for room (as every line waited for a blocked disk before), and goes
    /// in as soon as the writer takes the queue.
    #[test]
    fn a_full_queue_makes_a_new_line_wait_for_room() {
        let (w, open, started, out) = stuck(2);
        w.put("a\n".into());
        started.recv_timeout(LONG).expect("the writer took the first line");
        w.put("b\n".into());
        w.put("c\n".into());
        let (done, finished) = mpsc::channel();
        {
            let w = w.clone();
            std::thread::spawn(move || {
                w.put("d\n".into());
                let _ = done.send(());
            });
        }
        assert!(finished.recv_timeout(Duration::from_millis(200)).is_err(), "a third waiting line waits for room");
        let _ = open.send(());
        finished.recv_timeout(LONG).expect("the writer took the queue: the line goes in");
        let _ = open.send(());
        let _ = open.send(());
        assert!(w.flush(LONG));
        assert_eq!(String::from_utf8(out.lock().unwrap().clone()).unwrap(), "a\nb\nc\nd\n");
    }

    /// A flush with nothing given is over at once; one past its time says so (an exit then goes on: the game never hangs on its log).
    #[test]
    fn a_flush_is_over_at_once_with_nothing_given_and_says_when_its_time_ran_out() {
        let (w, open, started, _) = stuck(10);
        assert!(w.flush(Duration::ZERO), "nothing given: nothing to wait for");
        w.put("x\n".into());
        started.recv_timeout(LONG).unwrap();
        assert!(!w.flush(Duration::from_millis(20)), "the write is held: the flush's time runs out");
        let _ = open.send(());
        assert!(w.flush(LONG));
    }
}
