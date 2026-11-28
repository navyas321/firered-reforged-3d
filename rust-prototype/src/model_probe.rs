//! `--model-load-probe <out.json>` (BL-2866 R5, decision D-14), hidden and silent: measures what loading
//! the Let's Go Pokémon models costs.
//! - request to ready for every model, one at a time (average and worst);
//! - its first frames really shown in the main view, next to the player (D-35): every other kind is
//!   first warmed (drawn once tiny under the ground, as the game does), the others are shown cold. The
//!   longest of the first three frames per kind, as median and 95th percentile for each group, and the
//!   longest frame of the warming draw itself. Target: warmed kinds under 8 ms. For reference, the same
//!   kind's longest of frames 8-10 (drawing it, nothing new), and the longest of three frames with no
//!   model on screen between kinds (this PC's own frame-to-frame noise);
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
    /// The longest of the first three frames each kind is shown in the main view: cold, or after a
    /// warming draw (D-35); and the longest frame of each warming draw.
    cold_shown: Vec<f64>,
    warmed_shown: Vec<f64>,
    warm_draw: Vec<f64>,
    steady: Vec<f64>,
    baseline: Vec<f64>,
    first_worst: f64,
    quiet: u8,
    /// The warming draw in progress, frames left before showing.
    warming: Option<Entity>,
    gap: u8,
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
    placed: Query<(&models::Character, &GlobalTransform)>,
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
            let ms = time.delta_secs_f64() * 1000.;
            // In the main view, a step from the player (or where the player would be).
            let near_player = placed
                .iter()
                .find(|(r, _)| r.is_player())
                .map_or(Vec3::ZERO, |(_, t)| t.translation())
                + Vec3::new(1.5, 0., 0.);
            // A warming draw: two frames once ready, then it goes and the kind is shown 30 frames later.
            if let Some(e) = probe.warming {
                if roots.get(e).is_ok_and(|r| r.ready) {
                    probe.watch += 1;
                    probe.current_worst = probe.current_worst.max(ms);
                    if probe.watch >= 2 {
                        let worst = std::mem::take(&mut probe.current_worst);
                        probe.warm_draw.push(worst);
                        c.entity(e).despawn();
                        probe.warming = None;
                        probe.gap = 30;   // half a second: in the game a warmed kind appears later still
                    }
                }
                return;
            }
            if probe.gap > 0 {
                probe.gap -= 1;
                if probe.gap == 0 {
                    let key = probe.keys[probe.index].clone();
                    probe.watch = 0;
                    probe.shown = Some(models::spawn(&mut c, &catalog, &key, models::Role::Shown, near_player));
                }
                return;
            }
            if let Some(e) = probe.shown {
                let ready = roots.get(e).is_ok_and(|r| r.ready);
                if ready {
                    probe.watch += 1;
                    if probe.watch <= 3 {
                        probe.worst_frame_ms = probe.worst_frame_ms.max(ms);
                        probe.current_worst = probe.current_worst.max(ms);
                    }
                    if probe.watch == 3 {
                        probe.first_worst = std::mem::take(&mut probe.current_worst);
                    }
                    if probe.watch >= 8 {
                        probe.current_worst = probe.current_worst.max(ms);
                    }
                    if probe.watch >= 10 {
                        let steady = std::mem::take(&mut probe.current_worst);
                        probe.steady.push(steady);
                        let worst = probe.first_worst;
                        c.entity(e).despawn();
                        probe.shown = None;
                        probe.quiet = 0;
                        if probe.index % 2 == 0 {
                            probe.warmed_shown.push(worst);
                        } else {
                            probe.cold_shown.push(worst);
                        }
                        probe.index += 1;
                        let n = probe.index;
                        if n == 8 || n == 32 {
                            probe.snap(&format!("{n} models"));
                        }
                    }
                }
                return;
            }
            // Between kinds: three frames to let the last one go, then three with nothing new (noise).
            if probe.requested.is_none() && probe.quiet < 6 {
                probe.quiet += 1;
                if probe.quiet > 3 {
                    probe.current_worst = probe.current_worst.max(ms);
                }
                if probe.quiet == 6 {
                    let worst = std::mem::take(&mut probe.current_worst);
                    probe.baseline.push(worst);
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
                        probe.current_worst = 0.;
                        if probe.index % 2 == 0 {
                            // Warmed first, as the game does (D-34/D-35).
                            probe.warming = Some(models::spawn_warm(&mut c, &catalog, &key, near_player));
                        } else {
                            probe.shown = Some(models::spawn(&mut c, &catalog, &key, models::Role::Shown, near_player));
                        }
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
            let stats = |frames: &[f64]| {
                let mut v = frames.to_vec();
                v.sort_by(f64::total_cmp);
                let at = |q: f64| v.get(((v.len() as f64 - 1.) * q).round() as usize).copied().unwrap_or(0.);
                serde_json::json!({
                    "median": at(0.5), "p95": at(0.95), "worst": v.last(),
                    "over_8ms": v.iter().filter(|ms| **ms > 8.).count(), "kinds": v.len(),
                })
            };
            let warmed = stats(&probe.warmed_shown);
            let target_met = warmed["median"].as_f64().unwrap_or(f64::MAX) < 8. && warmed["p95"].as_f64().unwrap_or(f64::MAX) < 8.;
            let loads: Vec<f64> = probe.load_ms.iter().map(|(_, ms)| *ms).filter(|ms| ms.is_finite()).collect();
            let failed: Vec<&str> = probe.load_ms.iter().filter(|(_, ms)| !ms.is_finite()).map(|(k, _)| k.as_str()).collect();
            let worst = probe.load_ms.iter().filter(|(_, ms)| ms.is_finite()).max_by(|a, b| a.1.total_cmp(&b.1));
            let json = serde_json::json!({
                "models": probe.load_ms.len(),
                "load_ms_average": loads.iter().sum::<f64>() / loads.len().max(1) as f64,
                "load_ms_worst": worst.map(|(k, ms)| serde_json::json!([k, ms])),
                "failed_to_load": failed,
                "longest_frame_while_a_model_first_appears_ms": probe.worst_frame_ms,
                "first_shown_in_main_view_frame_ms": {
                    "warmed_first": warmed,
                    "cold": stats(&probe.cold_shown),
                    "warmed_under_8ms_target_met": target_met,
                },
                "warming_draw_frame_ms": stats(&probe.warm_draw),
                "same_kind_frames_8_to_10_ms": stats(&probe.steady),
                "no_new_model_3_frames_ms": stats(&probe.baseline),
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
