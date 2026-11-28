//! `--model-load-probe <out.json>` (BL-2866 R5, decision D-14), hidden and silent: measures what loading
//! the Let's Go Pokémon models costs.
//! - request to ready for every model, one at a time (average and worst), each drawn the moment it is
//!   ready, and the longest frame while it first appears;
//! - process memory with 0, 8, 32 and all models loaded;
//! - memory after entering each of the six roaming maps twice, with the game's own model cache
//!   (team always, the map's wild kinds warmed one per frame, 32 kept).
use super::*;
use std::path::PathBuf;
use std::time::Instant;

/// Working set and private bytes of this process, in MB (Windows; zero elsewhere).
pub(super) fn memory_mb() -> (f64, f64) {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct Counters {
            cb: u32,
            page_fault_count: u32,
            peak_working_set: usize,
            working_set: usize,
            quota_peak_paged: usize,
            quota_paged: usize,
            quota_peak_non_paged: usize,
            quota_non_paged: usize,
            pagefile: usize,
            peak_pagefile: usize,
        }
        unsafe extern "system" {
            fn GetCurrentProcess() -> isize;
            fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
        }
        let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
        // SAFETY: GetCurrentProcess returns a pseudo-handle; the struct is the documented
        // PROCESS_MEMORY_COUNTERS layout and cb says its size.
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        if ok != 0 {
            return (c.working_set as f64 / 1e6, c.pagefile as f64 / 1e6);
        }
    }
    (0., 0.)
}

const MAPS: [&str; 6] = ["route1", "route2", "route3", "route4", "route22", "viridian_forest"];

#[derive(Resource, Default)]
pub(super) struct Probe {
    out: Option<PathBuf>,
    keys: Vec<String>,
    index: usize,
    held: Vec<Handle<bevy::gltf::Gltf>>,
    requested: Option<Instant>,
    shown: Option<Entity>,
    /// Frames since the current model was drawn, and the longest of those frames.
    watch: u32,
    worst_frame_ms: f64,
    /// The longest of the first frames of each model, in load order (D-14 / D-31 numbers).
    first_frames: Vec<f64>,
    current_worst: f64,
    load_ms: Vec<(String, f64)>,
    memory: Vec<(String, f64, f64)>,
    settle: f32,
    maps_done: usize,
    phase: u8,
}

impl Probe {
    pub fn new(out: Option<PathBuf>) -> Self {
        Self { out, ..default() }
    }
    fn snap(&mut self, label: &str) {
        let (ws, private) = memory_mb();
        self.memory.push((label.into(), ws, private));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut c: Commands,
    mut probe: ResMut<Probe>,
    time: Res<Time>,
    server: Res<AssetServer>,
    catalog: Res<models::Catalog>,
    cache: Res<models::ModelCache>,
    mut s: ResMut<Simulation>,
    roots: Query<&models::Character>,
    mut exit: MessageWriter<AppExit>,
) {
    let probe = &mut *probe;
    let Some(out) = probe.out.clone() else { return };
    probe.settle += time.delta_secs();
    match probe.phase {
        // Settle, then the baseline.
        0 => {
            if probe.settle > 3. {
                probe.keys = catalog.pokemon_keys();
                probe.snap("0 models");
                // The cache first, in a fresh process; then every model one at a time.
                probe.phase = 3;
            }
        }
        // One model at a time: request, wait until it and its parts are loaded, draw it, watch frames.
        1 => {
            if let Some(e) = probe.shown {
                let ready = roots.get(e).is_ok_and(|r| r.ready);
                if ready {
                    probe.watch += 1;
                    let ms = time.delta_secs_f64() * 1000.;
                    probe.worst_frame_ms = probe.worst_frame_ms.max(ms);
                    probe.current_worst = probe.current_worst.max(ms);
                    if probe.watch >= 3 {
                        let worst = std::mem::take(&mut probe.current_worst);
                        probe.first_frames.push(worst);
                        c.entity(e).despawn();
                        probe.shown = None;
                        probe.index += 1;
                        let n = probe.index;
                        if n == 8 || n == 32 {
                            probe.snap(&format!("{n} models"));
                        }
                    }
                }
                return;
            }
            let Some(key) = probe.keys.get(probe.index).cloned() else {
                probe.settle = 0.;
                probe.phase = 2;
                return;
            };
            match probe.requested {
                None => {
                    probe.requested = Some(Instant::now());
                    probe.held.push(server.load(catalog.path(&key)));
                }
                Some(t0) => {
                    let handle = probe.held.last().expect("requested");
                    if server.is_loaded_with_dependencies(handle.id()) {
                        probe.load_ms.push((key.clone(), t0.elapsed().as_secs_f64() * 1000.));
                        probe.requested = None;
                        probe.watch = 0;
                        probe.shown = Some(models::spawn(&mut c, &catalog, &key, models::Role::Sheet, Vec3::new(-400., 0., -400.)));
                    } else if t0.elapsed().as_secs() > 20 {
                        probe.load_ms.push((key.clone(), f64::INFINITY));
                        probe.requested = None;
                        probe.index += 1;
                    }
                }
            }
        }
        // All loaded: the last memory reading, then the report.
        2 => {
            if probe.settle > 1. {
                let n = probe.held.len();
                probe.snap(&format!("{n} models (on top of the cache)"));
                probe.phase = 4;
            }
        }
        // The six roaming maps twice, through the game's own cache.
        3 => {
            if probe.settle < 2.5 {
                return;
            }
            if probe.maps_done > 0 {
                let map = MAPS[(probe.maps_done - 1) % MAPS.len()];
                let label = format!("cache after {map} (pass {}), {} held", (probe.maps_done - 1) / MAPS.len() + 1, cache.held());
                probe.snap(&label);
            }
            if probe.maps_done == MAPS.len() * 2 {
                probe.maps_done += 1;
                probe.settle = 0.;
                probe.phase = 1;
                return;
            }
            if probe.maps_done > MAPS.len() * 2 {
                return;
            }
            let map = MAPS[probe.maps_done % MAPS.len()];
            let spawn = s.world.map(map).spawn;
            s.place(map, spawn, None);
            probe.maps_done += 1;
            probe.settle = 0.;
        }
        4 => {
            let mut v = probe.first_frames.clone();
            v.sort_by(f64::total_cmp);
            let at = |q: f64| v.get(((v.len() as f64 - 1.) * q).round() as usize).copied().unwrap_or(0.);
            let first_appearance = serde_json::json!({
                "first_model": probe.first_frames.first(), "median": at(0.5), "p95": at(0.95),
                "over_8ms": v.iter().filter(|ms| **ms > 8.).count(), "models": v.len(),
            });
            let loads: Vec<f64> = probe.load_ms.iter().map(|(_, ms)| *ms).filter(|ms| ms.is_finite()).collect();
            let failed: Vec<&str> = probe.load_ms.iter().filter(|(_, ms)| !ms.is_finite()).map(|(k, _)| k.as_str()).collect();
            let worst = probe.load_ms.iter().filter(|(_, ms)| ms.is_finite()).max_by(|a, b| a.1.total_cmp(&b.1));
            let json = serde_json::json!({
                "models": probe.load_ms.len(),
                "load_ms_average": loads.iter().sum::<f64>() / loads.len().max(1) as f64,
                "load_ms_worst": worst.map(|(k, ms)| serde_json::json!([k, ms])),
                "failed_to_load": failed,
                "longest_frame_while_a_model_first_appears_ms": probe.worst_frame_ms,
                "first_appearance_frame_ms": first_appearance,
                "memory_mb": probe.memory.iter().map(|(l, ws, p)| serde_json::json!({"when": l, "working_set": ws, "private": p})).collect::<Vec<_>>(),
                "load_ms": probe.load_ms.iter().map(|(k, ms)| serde_json::json!([k, ms])).collect::<Vec<_>>(),
            });
            let _ = std::fs::write(&out, serde_json::to_string_pretty(&json).unwrap_or_default());
            println!("model load probe: written");
            exit.write(AppExit::Success);
            probe.phase = 5;
        }
        _ => {}
    }
}
