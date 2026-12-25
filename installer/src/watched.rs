//! Reading one of the player's files. It is never given up by itself (a slow disk or a cloud folder that still brings bytes is not stuck) and it never
//! holds up the thread that asked: it runs on its own thread, its bytes are counted as they come, the player can stop it at any moment, and when none has
//! come for a while the file is named.

use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long no byte has to come before the line says Setup is waiting. It changes only the words.
pub const QUIET: Duration = Duration::from_secs(10);

/// The most asked for at once, so that the count moves while a large piece is read.
const PIECE: usize = 64 * 1024;

/// Reads into `buf` until it is full or the source ends, counting what came in `come`. Returns how much of `buf` was filled.
pub fn fill(source: &mut impl Read, buf: &mut [u8], come: &AtomicU64) -> std::io::Result<usize> {
    let mut got = 0;
    while got < buf.len() {
        let end = buf.len().min(got + PIECE);
        match source.read(&mut buf[got..end]) {
            Ok(0) => break,
            Ok(n) => {
                got += n;
                come.fetch_add(n as u64, Ordering::Relaxed);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(got)
}

/// A read under way on its own thread.
pub struct Watched<T> {
    done: mpsc::Receiver<T>,
    come: Arc<AtomicU64>,
    seen: u64,
    since: Instant,
}

impl<T: Send + 'static> Watched<T> {
    /// `read` is given the counter its bytes go to. A read that never returns is left behind with its thread.
    pub fn start(read: impl FnOnce(&AtomicU64) -> T + Send + 'static) -> Self {
        let (tx, done) = mpsc::channel();
        let come = Arc::new(AtomicU64::new(0));
        let count = come.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read(&count));
        });
        Self { done, come, seen: 0, since: Instant::now() }
    }

    /// The result, waited for no longer than `wait`: None while it is still being read, Err when the read broke off.
    pub fn done(&self, wait: Duration) -> Result<Option<T>, ()> {
        match self.done.recv_timeout(wait) {
            Ok(value) => Ok(Some(value)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(()),
        }
    }

    pub fn bytes(&self) -> u64 {
        self.come.load(Ordering::Relaxed)
    }

    /// The line for the player: how much has come, or, when nothing has for `quiet`, that Setup waits for the file.
    pub fn line(&mut self, name: &str, quiet: Duration) -> String {
        let bytes = self.bytes();
        if bytes != self.seen {
            (self.seen, self.since) = (bytes, Instant::now());
        }
        if self.since.elapsed() >= quiet {
            format!("Waiting for {name}: nothing has come from it for a while. Stop goes on without it.")
        } else {
            format!("Reading {name}: {:.1} MB so far.", bytes as f64 / f64::from(1 << 20))
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One byte every 30 ms, `0` of them in all.
    pub(crate) struct Slow(pub u32);
    impl Read for Slow {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0 == 0 {
                return Ok(0);
            }
            std::thread::sleep(Duration::from_millis(30));
            self.0 -= 1;
            buf[0] = 7;
            Ok(1)
        }
    }

    #[test]
    fn a_source_that_delivers_slowly_for_long_is_read_to_its_end() {
        let mut read = Watched::start(|come| {
            let mut buf = [0u8; 100];
            fill(&mut Slow(80), &mut buf, come).map(|n| n as u64)
        });
        let began = Instant::now();
        let got = loop {
            if let Some(got) = read.done(Duration::from_millis(50)).unwrap() {
                break got.unwrap();
            }
            // (2 s of quiet against a byte every 30 ms: at 500 ms a loaded machine's stall read as a source gone quiet)
            let line = read.line("slow.gba", Duration::from_secs(2));
            assert!(line.starts_with("Reading slow.gba"), "bytes still come: {line}");
        };
        assert!(began.elapsed() > Duration::from_secs(2), "longer than the quiet time, and not given up");
        assert_eq!((got, read.bytes()), (80, 80));
    }
}
