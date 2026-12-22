//! The two ways into a TEACHY TV lesson's battle (teachy_tv.c TeachyTvPrepBattle: B_TRANSITION_WHITE_BARS_FADE for BATTLE, B_TRANSITION_SLICE for the others),
//! as battle_transition.c plays them. Each is a timeline of its own, written here exactly as the C's tasks step it (one step a frame, 60 a second at the game's
//! speed) so a test can say what is on the screen on every frame; `update` shows the frame over the field's picture, as battle_blur.rs shows the blur.
//!
//! SLICE (Task_Slice, 2293-2361): the picture's rows alternate. The odd rows slide left and show only up to 240 - x, the even rows slide right and show from x
//! (x is `tEffectX`: it grows by the speed's high byte each frame, the speed starting at 256 and growing by an acceleration that doubles to 128 while the speed is
//! under 0x1000), until x reaches 240; then FadeScreenBlack (16 frames, one step each).
//! WHITE BARS (Task_WhiteBarsFade, 2402-2540): six bars of 27 rows (the last 25), each starting after its own delay {0, 9, 15, 6, 12, 3} frames. A bar's window
//! edge runs from the right edge to the left by 24 pixels a frame and, to the right of the edge, the picture is lightened by `fade >> 8`, the fade growing by 192 a
//! frame to 16 << 8; a bar is done when its edge is at 0 and the fade full. When all six are done the screen is all white (BlendPalettes), and `bldY` darkens it to
//! black by 480/256 a frame until it passes 16 (FadeScreenBlack then).
use super::display::SceneTarget;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

/// The picture's size in FireRed's pixels.
pub const WIDTH: u32 = 240;
pub const HEIGHT: u32 = 160;
/// Frames of FadeScreenBlack (BeginNormalPaletteFade(PALETTES_ALL, 0, 0, 16, RGB_BLACK): one step a frame).
pub const BLACK_FRAMES: u32 = 16;
/// Frames the battle takes to lift out of the black (the battle's own fade in; battle_blur::LIFT_FRAMES).
pub const LIFT_FRAMES: u32 = 20;

// ---------------------------------------------------------------- SLICE

/// `tEffectX` after each frame's Slice_Main call (frame 0 is the first call), up to and including the frame it reaches the picture's width.
pub fn slice_xs() -> Vec<u32> {
    let (mut x, mut speed, mut accel) = (0u32, 1u32 << 8, 1u32);
    let mut out = Vec::new();
    loop {
        x += speed >> 8;
        if x > WIDTH {
            x = WIDTH;
        }
        if speed <= 0xFFF {
            speed += accel;
        }
        if accel < 128 {
            accel <<= 1;
        }
        out.push(x);
        if x >= WIDTH {
            return out;
        }
    }
}

/// What row `row` of the picture shows when the slice is `x` pixels in (Slice_Main's two buffers): how far the picture is moved (negative: left) and the pixels
/// of the screen it is shown on (`from..to`, the rest being the black the window leaves). Odd rows: moved left by x, shown up to 240 - x. Even rows: moved right by x,
/// shown from x.
pub fn slice_row(row: u32, x: u32) -> (i32, u32, u32) {
    if row & 1 == 1 { (-(x as i32), 0, WIDTH - x) } else { (x as i32, x, WIDTH) }
}

/// The slice's whole look on frame `f` of the transition: (the slide in pixels, how black the screen is 0 to 1). The slide holds at 240 through the fade.
pub fn slice_at(f: u32) -> (u32, f32) {
    let xs = slice_xs();
    let n = xs.len() as u32;
    let x = if f < n { xs[f as usize] } else { WIDTH };
    let dark = if f < n { 0. } else { (((f - n) + 1) as f32 / BLACK_FRAMES as f32).min(1.) };
    (x, dark)
}

/// The frame the slice ends (the battle then lifts out of the black).
pub fn slice_end() -> u32 {
    slice_xs().len() as u32 + BLACK_FRAMES
}

// ----------------------------------------------------------- WHITE BARS

pub const NUM_BARS: usize = 6;
/// WHITE_BAR_HEIGHT: 1 + 160 / 6 rows; the last bar (the main sprite) is two rows shorter, so the six cover the 160 rows.
pub const BAR_HEIGHT: u32 = 1 + HEIGHT / NUM_BARS as u32;
pub const START_DELAYS: [u32; NUM_BARS] = [0, 9, 15, 6, 12, 3];
const FADE_TARGET: u32 = 16 << 8;

/// One bar as the transition holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar { pub top: u32, pub rows: u32, pub edge: u32, pub level: u32 }

/// The white bars' state on a frame: every bar (a bar not started yet has its edge at the picture's right and level 0), whether all six are gone (the screen
/// is white), and the darkening `bldY` of the last phase (0 until it begins).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarsLook { pub bars: Vec<Bar>, pub white: bool, pub bld_y: u32, pub black: bool }

/// The transition step by step: frame 0 is WhiteBarsFade_Init, frame 1 StartBars (the bars' first callbacks run on that frame, after the task), then WaitBars
/// until the counter of finished bars reaches six, one frame for the switch to the blend, then End each frame (`counter += 480; bldY = counter >> 8`, over 16:
/// FadeScreenBlack). Tasks run before the sprites in a frame. Returns the look on each frame up to the one FadeScreenBlack begins on.
pub fn bars_timeline() -> Vec<BarsLook> {
    #[derive(Clone, Copy)]
    struct Sprite { y: u32, x: i32, fade: u32, delay: u32, main: bool, finished: bool, alive: bool, shown_x: u32, shown_level: u32 }
    let mut sprites: Vec<Sprite> = Vec::new();
    let mut counter = 0u32;
    let (mut state, mut blend_counter) = (0u32, 0u32);
    let mut out = Vec::new();
    let mut bld_y = 0u32;
    let mut white = false;
    for frame in 0u32.. {
        let mut black = false;
        // the task
        match state {
            0 => state = 1,
            1 => {
                for i in 0..NUM_BARS {
                    sprites.push(Sprite { y: i as u32 * BAR_HEIGHT, x: WIDTH as i32, fade: 0, delay: START_DELAYS[i], main: i == NUM_BARS - 1, finished: false, alive: true, shown_x: WIDTH, shown_level: 0 });
                }
                state = 2;
            }
            2 => {
                if counter >= NUM_BARS as u32 {
                    white = true;
                    state = 3;
                }
            }
            3 => state = 4,
            _ => {
                blend_counter += 480;
                bld_y = blend_counter >> 8;
                if bld_y > 16 {
                    black = true;
                }
            }
        }
        // the sprites, in the order they were made
        if state >= 1 {
            for s in sprites.iter_mut().filter(|s| s.alive) {
                if s.delay > 0 {
                    s.delay -= 1;
                    continue;
                }
                // (the callback writes this frame's row values first, the ones the screen shows, then steps)
                s.shown_x = s.x.max(0) as u32;
                s.shown_level = s.fade >> 8;
                if s.x == 0 && s.fade == FADE_TARGET {
                    s.finished = true;
                }
                s.x -= 24;
                s.fade += 192;
                if s.x < 0 {
                    s.x = 0;
                }
                if s.fade > FADE_TARGET {
                    s.fade = FADE_TARGET;
                }
                if s.finished && (!s.main || counter > 4) {
                    counter += 1;
                    s.alive = false;
                }
            }
        }
        out.push(BarsLook {
            bars: sprites.iter().map(|s| Bar { top: s.y, rows: if s.main { BAR_HEIGHT - 2 } else { BAR_HEIGHT }, edge: s.shown_x, level: s.shown_level }).collect(),
            white,
            bld_y: bld_y.min(16),
            black,
        });
        if black {
            return out;
        }
    }
    out
}

/// The frame the white bars end (the battle then lifts out of the black).
pub fn bars_end() -> u32 {
    bars_timeline().len() as u32 + BLACK_FRAMES
}

// --------------------------------------------------------------- drawing

const SHADER: Handle<Shader> = uuid_handle!("2b7e4c91-5d0a-4e68-8f13-6a9c0d3e7b25");

pub(crate) const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

@group(1) @binding(0) var<uniform> slide: vec4<f32>;
@group(1) @binding(1) var scene: texture_2d<f32>;
@group(1) @binding(2) var scene_sampler: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // slide.x: pixels the rows are slid (of 240); slide.y: 1 while the slice is drawn (0: a material built only to warm its pipeline, nothing).
    if (slide.y <= 0.0) {
        return vec4<f32>(0.0);
    }
    let row = i32(floor(in.uv.y * 160.0));
    let px = in.uv.x * 240.0;
    var u = in.uv.x;
    var shown = true;
    if ((row & 1) == 1) {
        u = in.uv.x + slide.x / 240.0;
        shown = px < 240.0 - slide.x;
    } else {
        u = in.uv.x - slide.x / 240.0;
        shown = px >= slide.x;
    }
    if (!shown) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return textureSampleLevel(scene, scene_sampler, vec2<f32>(u, in.uv.y), 0.0);
}
"#;

/// The field's picture with its rows slid (battle_transition.c Slice_Main).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct SliceMaterial {
    #[uniform(0)]
    slide: Vec4,
    #[texture(1)]
    #[sampler(2)]
    scene: Handle<Image>,
}

impl UiMaterial for SliceMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "battle_wipes.wgsl"));
}

/// A transition under way: which, the seconds in, and the nodes it shows.
#[derive(Resource, Default)]
pub(super) struct Wipe {
    running: Option<Running>,
    /// A lesson's battle was on the frame before (the transition begins on the first frame it is).
    was: bool,
    /// Transitions begun so far, by kind (for the smokes).
    pub slices: u32,
    pub bars: u32,
}

struct Running {
    slice: bool,
    t: f64,
    nodes: Vec<Entity>,
    material: Option<Handle<SliceMaterial>>,
}

impl Wipe {
    /// The darkness now, 0 to 1 (0 when none is running): what the battle's own lift waits under.
    pub fn dark(&self) -> f32 {
        self.running.as_ref().map_or(0., |r| look_dark(r.slice, frame_of(r.t)))
    }
}

fn frame_of(t: f64) -> u32 {
    (t * 60.) as u32
}

fn look_dark(slice: bool, f: u32) -> f32 {
    let (end, dark) = if slice {
        (slice_end(), slice_at(f).1)
    } else {
        let tl = bars_timeline();
        let end = tl.len() as u32 + BLACK_FRAMES;
        let n = tl.len() as u32;
        (end, if f < n { 0. } else { (((f - n) + 1) as f32 / BLACK_FRAMES as f32).min(1.) })
    };
    if f < end {
        dark
    } else {
        (1. - (f - end) as f32 / LIFT_FRAMES as f32).clamp(0., 1.)
    }
}

pub(super) fn update(
    mut c: Commands,
    mut wipe: ResMut<Wipe>,
    battle: Res<super::battle_screen::Screen>,
    time: Res<Time<Real>>,
    p: Res<super::Preferences>,
    scene: Res<SceneTarget>,
    mut materials: ResMut<Assets<SliceMaterial>>,
    mut fills: Query<&mut BackgroundColor>,
    mut nodes: Query<&mut Node>,
) {
    let kind = battle.lesson.as_ref().and_then(|l| super::teachy_tv::transition(l.run.lesson));
    let now = battle.active && kind.is_some();
    if now && !wipe.was && wipe.running.is_none() {
        let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
        let z = super::ui_tokens::MENU_Z - 2;
        let mut made = Vec::new();
        let mut material = None;
        if kind == Some(super::teachy_tv::Transition::Slice) {
            wipe.slices += 1;
            let m = materials.add(SliceMaterial { slide: Vec4::new(0., 1., 0., 0.), scene: scene.0.clone() });
            made.push(c.spawn((MaterialNode(m.clone()), full.clone(), GlobalZIndex(z))).id());
            material = Some(m);
        } else {
            wipe.bars += 1;
            for _ in 0..NUM_BARS {
                made.push(c.spawn((Node { position_type: PositionType::Absolute, ..default() }, BackgroundColor(Color::WHITE.with_alpha(0.)), GlobalZIndex(z))).id());
            }
            made.push(c.spawn((full.clone(), BackgroundColor(Color::WHITE.with_alpha(0.)), GlobalZIndex(z + 1))).id());
        }
        // the black every transition ends in, over all of it
        made.push(c.spawn((full, BackgroundColor(Color::BLACK.with_alpha(0.)), GlobalZIndex(z + 2))).id());
        wipe.running = Some(Running { slice: kind == Some(super::teachy_tv::Transition::Slice), t: 0., nodes: made, material });
    }
    wipe.was = now;
    let Some(r) = wipe.running.as_mut() else { return };
    r.t += f64::from(time.delta_secs()) * f64::from(p.game_speed.max(1));
    let f = frame_of(r.t);
    let slice = r.slice;
    let end = if slice { slice_end() } else { bars_end() } + LIFT_FRAMES;
    if f >= end {
        for e in &r.nodes {
            c.entity(*e).despawn();
        }
        wipe.running = None;
        return;
    }
    let black = *r.nodes.last().unwrap();
    if let Ok(mut fill) = fills.get_mut(black) {
        fill.0 = Color::BLACK.with_alpha(look_dark(slice, f));
    }
    if slice {
        if let Some(m) = r.material.as_ref().and_then(|h| materials.get_mut(h)) {
            m.slide = Vec4::new(slice_at(f).0 as f32, 1., 0., 0.);
        }
    } else {
        let tl = bars_timeline();
        let look = &tl[(f as usize).min(tl.len() - 1)];
        for (i, bar) in look.bars.iter().enumerate() {
            let e = r.nodes[i];
            if let Ok(mut node) = nodes.get_mut(e) {
                node.left = percent(bar.edge as f32 / WIDTH as f32 * 100.);
                node.width = percent((WIDTH - bar.edge) as f32 / WIDTH as f32 * 100.);
                node.top = percent(bar.top as f32 / HEIGHT as f32 * 100.);
                node.height = percent(bar.rows as f32 / HEIGHT as f32 * 100.);
            }
            if let Ok(mut fill) = fills.get_mut(e) {
                fill.0 = Color::WHITE.with_alpha((bar.level as f32 / 16.).min(1.));
            }
        }
        // the whole screen white once the six are gone (BlendPalettes), then darkened by bldY to black
        if let Ok(mut fill) = fills.get_mut(r.nodes[NUM_BARS]) {
            fill.0 = Color::WHITE.with_alpha(if look.white { 1. - (look.bld_y as f32 / 16.).min(1.) } else { 0. });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slice_Main's speed and acceleration, worked by hand: the speed (high byte = pixels this frame) climbs 256, 257, 259, 263, 271, 287, 319, 383, 511 (the
    /// acceleration doubling 1 to 128), then by 128 a frame.
    #[test]
    fn the_slice_slides_by_the_c_speed_and_ends_on_the_pictures_width() {
        let xs = slice_xs();
        assert_eq!(&xs[..12], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 13, 16], "{xs:?}");
        assert_eq!(xs[17], 43);
        assert_eq!(*xs.last().unwrap(), WIDTH);
        assert!(xs.windows(2).all(|w| w[0] <= w[1]) && xs.iter().filter(|x| **x == WIDTH).count() == 1, "it ends on the first frame it reaches the width");
    }

    /// Odd rows slide left and show to 240 - x, even rows slide right and show from x (Slice_Main: i & 1).
    #[test]
    fn the_slices_rows_alternate() {
        assert_eq!(slice_row(0, 40), (40, 40, 240));
        assert_eq!(slice_row(1, 40), (-40, 0, 200));
        assert_eq!(slice_row(159, 240), (-240, 0, 0));
        assert_eq!(slice_row(158, 240), (240, 240, 240));
    }

    /// After the slide the screen goes to black in the 16 frames of FadeScreenBlack, and the battle is out of it by the lift's end.
    #[test]
    fn the_slice_then_fades_to_black_in_sixteen_frames() {
        let n = slice_xs().len() as u32;
        assert_eq!(slice_at(0), (1, 0.));
        assert_eq!(slice_at(n - 1), (WIDTH, 0.));
        assert_eq!(slice_at(n), (WIDTH, 1. / 16.));
        assert_eq!(slice_at(n + 15).1, 1.);
        assert_eq!(slice_end(), n + 16);
        assert_eq!(look_dark(true, slice_end() + LIFT_FRAMES / 2), 0.5);
        assert_eq!(look_dark(true, slice_end() + LIFT_FRAMES), 0.);
    }

    /// Six bars of 27 rows, the last of 25, cover the 160 rows exactly.
    #[test]
    fn six_bars_cover_the_picture() {
        assert_eq!(BAR_HEIGHT, 27);
        let first = &bars_timeline()[1];
        assert_eq!(first.bars.len(), NUM_BARS);
        assert_eq!(first.bars.iter().map(|b| b.rows).sum::<u32>(), HEIGHT);
        assert_eq!(first.bars.iter().map(|b| b.top).collect::<Vec<_>>(), vec![0, 27, 54, 81, 108, 135]);
        assert_eq!(first.bars[5].rows, 25);
    }

    /// A bar starts after its delay, its edge goes left by 24 a frame and its fade up by 192 (level = fade >> 8).
    #[test]
    fn a_bar_runs_to_the_left_edge_and_to_full_white_on_the_cs_numbers() {
        let tl = bars_timeline();
        // frame 1 is StartBars: the sprites' first callback runs on it; the bar with delay 0 writes its first row values (edge 240, level 0) and steps, the others count down
        assert_eq!((tl[1].bars[0].edge, tl[1].bars[0].level), (240, 0));
        assert_eq!((tl[2].bars[0].edge, tl[2].bars[0].level), (216, 0));
        assert_eq!((tl[3].bars[0].edge, tl[3].bars[0].level), (192, 1), "192 * 2 = 384 >> 8");
        assert_eq!((tl[4].bars[0].edge, tl[4].bars[0].level), (168, 2));
        // the bar of delay 9 writes its first values on frame 10
        assert_eq!((tl[9].bars[1].edge, tl[10].bars[1].edge, tl[11].bars[1].edge), (240, 240, 216));
        // (frame 0 has no bars yet: the first bar is read where there is one; the test indexed `bars[0]` on every frame and panicked on frame 0)
        let first = |l: &BarsLook| l.bars.first().copied();
        let b0 = tl.iter().filter_map(first).find(|b| b.edge == 0).unwrap();
        assert_eq!(b0.edge, 0);
        let full = tl.iter().position(|l| first(l).is_some_and(|b| b.level == 16)).unwrap();
        assert!(full > tl.iter().position(|l| first(l).is_some_and(|b| b.edge == 0)).unwrap(), "the edge reaches the left in 10 steps, the fade needs 22");
    }

    /// The bars are all gone when the last of them finishes (the main bar waits for the other five), the screen is then white, and the last phase darkens it by
    /// 480 / 256 a frame: bldY 1, 3, 5, 7, 9, 11, 13, 15, 16 (clamped), and the frame it passes 16 begins FadeScreenBlack.
    #[test]
    fn the_bars_end_white_then_darken_to_black() {
        let tl = bars_timeline();
        let w = tl.iter().position(|l| l.white).unwrap();
        assert!(tl[w - 1].bars.iter().all(|b| b.level <= 16) && !tl[w - 1].white);
        let ys: Vec<u32> = tl.iter().filter(|l| l.white && l.bld_y > 0).map(|l| l.bld_y).collect();
        assert_eq!(ys, vec![1, 3, 5, 7, 9, 11, 13, 15, 16, 16], "{ys:?}");
        assert!(tl.last().unwrap().black && tl.iter().filter(|l| l.black).count() == 1);
        assert_eq!(bars_end(), tl.len() as u32 + BLACK_FRAMES);
    }
}
