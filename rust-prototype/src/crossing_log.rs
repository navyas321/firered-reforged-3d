//! BUG-24511ded (card crossing-spans): where the time of a map crossing goes, as one line per frame from `BEFORE` frames before the crossing
//! frame F to `AFTER` frames after it (`[XFRAME]`), beside the `[S1]` and `[SPANS]` lines of `presentation::rebuild`. Logging only: nothing
//! here changes what the game does. A line has the frame's wall time, the time of the four systems a crossing runs (`rebuild`, `keep_scenes`,
//! `release_pieces`, the `settle_scene` observer), the scene spawner's own time (scene instantiation: the node trees copied to entities) with
//! the scenes and nodes it made ready, the mesh and image assets held (count and bytes), the render world's upload state (`GpuUploads`) and
//! the drawn set's scene files still loading at the last `keep_scenes` ask. See fixer2-runs/crossing-pause-read.md.
use bevy::prelude::*;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

pub const BEFORE: i64 = 2;
pub const AFTER: i64 = 30;

/// One frame's numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub frame_ms: f32,
    pub rebuild: f32,
    pub keep_scenes: f32,
    pub release_pieces: f32,
    pub settle: f32,
    pub spawn_ms: f32,
    pub scenes_ready: usize,
    pub nodes: usize,
    pub meshes: usize,
    pub mesh_bytes: u64,
    pub images: usize,
    pub image_bytes: u64,
    pub busy: bool,
    pub held_back: usize,
    pub unprepared: usize,
    pub unmade: usize,
    pub pending: usize,
}

impl Row {
    /// A system's time of this frame, by name (the names `presentation::Slow` gives); other names are not kept.
    pub fn note(&mut self, name: &str, ms: f32) {
        match name {
            "rebuild" => self.rebuild += ms,
            "keep_scenes" => self.keep_scenes += ms,
            "release_pieces" => self.release_pieces += ms,
            "settle" => self.settle += ms,
            _ => {}
        }
    }
}

/// The text of one `[XFRAME]` line: `k` is the frame's place against the crossing (-2 .. 30; 0 is the frame that changed the map).
pub fn line(map: &str, k: i64, r: &Row) -> String {
    let k = if k == 0 { "0".to_string() } else { format!("{k:+}") };
    format!(
        "[XFRAME] {map} k={k} frame={:.2} rebuild={:.2} keep_scenes={:.2} release_pieces={:.2} settle={:.2} spawn={:.2} scenes_ready={} nodes={} \
         meshes={}/{}B images={}/{}B upload_busy={} held_back={} unprepared={} unmade={} pending={}",
        r.frame_ms, r.rebuild, r.keep_scenes, r.release_pieces, r.settle, r.spawn_ms, r.scenes_ready, r.nodes, r.meshes, r.mesh_bytes, r.images,
        r.image_bytes, u8::from(r.busy), r.held_back, r.unprepared, r.unmade, r.pending
    )
}

/// The last frames, and the crossing window once one is armed.
#[derive(Default)]
pub struct Window {
    before: VecDeque<Row>,
    armed: Option<(String, i64)>,
}

impl Window {
    /// The frame that is over. Returns the lines to print for it.
    pub fn end_frame(&mut self, row: Row) -> Vec<String> {
        let mut out = Vec::new();
        if let Some((map, k)) = self.armed.take() {
            if k == 0 {
                // the window opens: the rows kept before the crossing frame, then the crossing frame itself
                let n = self.before.len() as i64;
                for (i, r) in self.before.iter().enumerate() {
                    out.push(line(&map, i as i64 - n, r));
                }
            }
            out.push(line(&map, k, &row));
            if k < AFTER {
                self.armed = Some((map, k + 1));
            }
        }
        self.before.push_back(row);
        while self.before.len() > BEFORE as usize {
            self.before.pop_front();
        }
        out
    }
    /// The frame in progress changed the map (a crossing) into `map`: its row and the `BEFORE` rows before it are printed when it ends.
    pub fn arm(&mut self, map: &str) {
        self.armed = Some((map.to_string(), 0));
    }
    pub fn active(&self) -> bool {
        self.armed.is_some()
    }
}

struct State {
    window: Window,
    cur: Row,
    last: Option<Instant>,
    spawn_from: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut g = STATE.lock().ok()?;
    let s = g.get_or_insert_with(|| State { window: Window::default(), cur: Row::default(), last: None, spawn_from: None });
    Some(f(s))
}

/// A guarded system ran for `ms` (called from `presentation::Slow`).
pub fn note_system(name: &str, ms: f32) {
    with(|s| s.cur.note(name, ms));
}
/// `keep_scenes` counted the drawn set's scene files still on their way.
pub fn note_pending(n: usize) {
    with(|s| s.cur.pending = n);
}
/// A scene's instance is ready (`settle_scene`): its entities.
pub fn note_scene_ready(nodes: usize) {
    with(|s| {
        s.cur.scenes_ready += 1;
        s.cur.nodes += nodes;
    });
}
/// `rebuild` changed the map by a border crossing.
pub fn arm(map: &str) {
    with(|s| s.window.arm(map));
}
pub fn active() -> bool {
    with(|s| s.window.active()).unwrap_or(false)
}
/// The scene spawner's schedule is about to run / has run: its time is the frame's scene instantiation.
pub fn spawn_start() {
    with(|s| s.spawn_from = Some(Instant::now()));
}
pub fn spawn_end() {
    with(|s| {
        if let Some(t) = s.spawn_from.take() {
            s.cur.spawn_ms += t.elapsed().as_secs_f32() * 1000.;
        }
    });
}

/// The end of every frame (`Last`): the mesh and image assets are counted only while a crossing window is open.
pub fn frame_end(meshes: Res<Assets<Mesh>>, images: Res<Assets<Image>>, uploads: Option<Res<super::gpu_uploads::GpuUploads>>) {
    let Some(lines) = with(|s| {
        let now = Instant::now();
        s.cur.frame_ms = s.last.map_or(0., |t| now.duration_since(t).as_secs_f32() * 1000.);
        s.last = Some(now);
        if s.window.active() {
            s.cur.meshes = meshes.len();
            s.cur.mesh_bytes = meshes.iter().map(|(_, m)| m.attributes().map(|(_, v)| v.get_bytes().len() as u64).sum::<u64>() + m.indices().map_or(0, |i| i.len() as u64 * 4)).sum();
            s.cur.images = images.len();
            s.cur.image_bytes = images.iter().map(|(_, i)| i.data.as_ref().map_or(0, |d| d.len() as u64)).sum();
        }
        if let Some(u) = uploads.as_deref() {
            s.cur.busy = u.busy;
            s.cur.held_back = u.held_back;
            s.cur.unprepared = u.unprepared;
            s.cur.unmade = u.unmade;
        }
        let row = std::mem::take(&mut s.cur);
        s.window.end_frame(row)
    }) else {
        return;
    };
    for l in lines {
        eprintln!("{l}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(i: usize) -> Row {
        Row { frame_ms: 16.0 + i as f32, rebuild: 1.5, ..Row::default() }
    }

    #[test]
    fn a_system_time_lands_in_its_column_and_other_names_are_not_kept() {
        let mut r = Row::default();
        r.note("rebuild", 12.5);
        r.note("keep_scenes", 0.25);
        r.note("release_pieces", 3.0);
        r.note("settle", 4.0);
        r.note("animate", 99.0);
        assert_eq!((r.rebuild, r.keep_scenes, r.release_pieces, r.settle), (12.5, 0.25, 3.0, 4.0));
        r.note("rebuild", 1.5);
        assert_eq!(r.rebuild, 14.0, "a system that runs twice in a frame adds up");
    }

    #[test]
    fn the_line_has_the_map_the_place_in_the_window_and_every_column() {
        let r = Row {
            frame_ms: 41.25, rebuild: 12.5, keep_scenes: 0.5, release_pieces: 1.0, settle: 2.0, spawn_ms: 7.75, scenes_ready: 3, nodes: 120,
            meshes: 40, mesh_bytes: 2048, images: 9, image_bytes: 4096, busy: true, held_back: 5, unprepared: 2, unmade: 1, pending: 4,
        };
        assert_eq!(
            line("route1", 1, &r),
            "[XFRAME] route1 k=+1 frame=41.25 rebuild=12.50 keep_scenes=0.50 release_pieces=1.00 settle=2.00 spawn=7.75 scenes_ready=3 nodes=120 \
             meshes=40/2048B images=9/4096B upload_busy=1 held_back=5 unprepared=2 unmade=1 pending=4"
        );
        assert!(line("route1", -2, &r).contains(" k=-2 ") && line("route1", 0, &r).contains(" k=0 ") && line("route1", 30, &r).contains(" k=+30 "));
    }

    #[test]
    fn nothing_is_printed_until_a_crossing_arms_the_window() {
        let mut w = Window::default();
        for i in 0..10 {
            assert!(w.end_frame(row(i)).is_empty());
        }
        assert!(!w.active());
    }

    #[test]
    fn the_window_is_the_two_frames_before_the_crossing_to_thirty_after() {
        let mut w = Window::default();
        for i in 0..5 {
            w.end_frame(row(i));
        }
        w.arm("route1");
        assert!(w.active());
        let mut out = Vec::new();
        for i in 5..60 {
            out.extend(w.end_frame(row(i)));
        }
        assert_eq!(out.len(), (BEFORE + 1 + AFTER) as usize, "k = -2 ..= +30, one line each");
        assert!(out[0].contains(" k=-2 ") && out[0].contains("frame=19.00"), "the first is the second frame before: {}", out[0]);
        assert!(out[2].contains(" k=0 ") && out[2].contains("frame=21.00"), "the crossing frame is the one in progress when armed: {}", out[2]);
        assert!(out.last().unwrap().contains(" k=+30 "));
        assert!(out.iter().all(|l| l.starts_with("[XFRAME] route1 ")));
        assert!(!w.active(), "the window closes after k = 30");
        assert!(w.end_frame(row(99)).is_empty());
    }

    #[test]
    fn a_crossing_with_less_than_two_frames_behind_it_starts_where_the_rows_begin() {
        let mut w = Window::default();
        w.end_frame(row(0));
        w.arm("viridian");
        let mut out = Vec::new();
        for i in 1..40 {
            out.extend(w.end_frame(row(i)));
        }
        assert!(out[0].contains(" k=-1 "), "{}", out[0]);
        assert_eq!(out.len(), (1 + 1 + AFTER) as usize);
    }

    #[test]
    fn a_second_crossing_inside_the_window_restarts_it_on_the_new_map() {
        let mut w = Window::default();
        for i in 0..3 {
            w.end_frame(row(i));
        }
        w.arm("a");
        let mut out = Vec::new();
        for i in 3..8 {
            out.extend(w.end_frame(row(i)));
        }
        w.arm("b");
        for i in 8..60 {
            out.extend(w.end_frame(row(i)));
        }
        let b: Vec<&String> = out.iter().filter(|l| l.contains("] b k=")).collect();
        assert_eq!(b.len(), (BEFORE + 1 + AFTER) as usize);
        assert!(out.iter().filter(|l| l.contains("] a k=")).all(|l| !l.contains(" k=+30 ")), "the first window did not run to its end");
    }
}
