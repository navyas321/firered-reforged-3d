//! FireRed's cable trade as a table of frames (trade_scene.c DoTradeAnim_Cable, D-567): the states in FireRed's order, each with
//! the number of frames the C gives it (60 a second), and from the table alone what is on the screen at a moment: the Pokemon
//! and the balls on the stage (`stage`), the cable part with the GBA, the link-mon glows and the crossing pictures (`cable`), which
//! of FireRed's four lines is up (`line`) and the sounds at their frames (`cues`). Positions are the GBA screen's pixels (240 by
//! 160); the screens that draw them scale that box to the window.
//!
//! The frame counts, with the C's lines:
//! - STATE_MON_SLIDE_IN: bg2hofs 180 to 0, 3 a frame = 60 (and STATE_START's own frame); STATE_SEND_MSG 1; STATE_BYE_BYE waits 80
//!   (timer == 80); the release ball (pokeball.c SpriteCB_TradePokeball: delay 20, then SpriteCB_TradePokeballSendOff: the
//!   battler-return affine animation, data.c sAffineAnim_Battler_Return 18 + 15 = 33 frames, and the ball's own 10-frame closing
//!   animation) = 63; SpriteCB_BouncingPokeballDepart 44 frames of sTradeBallVerticalVelocityTable, SpriteCB_BouncingPokeballDepartEnd
//!   20 frames of waiting and 23 of rising = 87 (it then sets the state to 14).
//! - Each fade (BeginNormalPaletteFade 0 to 16) is 16 steps and the frame that sees it end: 17.
//! - STATE_GBA_ZOOM_OUT: bg2Zoom 0x400 to 0x100 in steps of 0x34 = 15; STATE_GBA_FLASH_SEND waits timer > 20 = 21; the flash
//!   (sAnim_GbaScreen_Long: 7 frames of 2 ticks, looped 8 times) = 112; STATE_PAN_AWAY_GBA bg1vofs 348 to 316 = 32;
//!   STATE_LINK_MON_TRAVEL_OUT 316 to 166, 2 a frame = 75; STATE_LINK_MON_TRAVEL_OFFSCREEN y 80 to -8, 2 a frame = 45.
//! - The crossing: the two link mons rise and fall 3 a frame from y 170 and -10 to a y2 of -90 (17 frames under the fade, 13 more),
//!   3 frames of white blends, the two pictures move 3 a frame until the player's y2 < -222 (75), the link mons leave 3 a frame to
//!   y2 -222 (44).
//! - The arrival: the fade 17 and the fade back in (18 with the state that makes the glow), the glow comes down 3 a frame to y 64
//!   (28), the pan back 166 to 316 (75), the glow's end and a 10-frame wait (11), the GBA to the centre 316 to 348 (32), the flash
//!   113, the zoom in 0x80 to 0x400 (18), two fades (17 and 17).
//! - The ball arrives (y -8 to 74, 4 a frame = 21; then sTradeBallVerticalVelocityTable from index 22 to 108 = 86), the new Pokemon is
//!   released (2 frames and 20 of the release ball's delay), "sent over" waits 61 frames for the cry (STATE_DELAY_FOR_MON_ANIM), the cry
//!   (72 frames, the length of a cry), STATE_TAKE_CARE_OF_MON 250 frames (the fanfare at frame 10), and 60 frames after "Take good
//!   care", then A (STATE_END_LINK_TRADE).

/// FireRed's frames a second.
pub(super) const FPS: f32 = 60.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Beat {
    Slide,
    Msg,
    Bye,
    Release,
    Depart,
    FadeOut1,
    FadeIn1,
    ZoomOut,
    FlashWait,
    Flash,
    Pan,
    TravelOut,
    Offscreen,
    FadeOut2,
    FadeIn2,
    Enter,
    Blend,
    Pics,
    Exit,
    FadeOut3,
    Arriving,
    TravelIn,
    PanBack,
    Settle,
    Center,
    FlashRecv,
    ZoomIn,
    FadeOut4,
    FadeIn4,
    // Let's Go's scene (Mode::Lets): a short hold on "Bye-bye", the fade to the scene, its three parts.
    Hold,
    Dim,
    Send,
    Travel,
    Arrive,
    Fall,
    Bounce,
    Show,
    NewMsg,
    WaitCry,
    Fanfare,
    After,
}

/// How the trade is shown: FireRed's own cable part (drawn from plain shapes), or Let's Go's trade scene (`trade_scene.rs`, imported at Setup
/// from the player's own Let's Go files) in its place. The lines, the cries, the change and the wait for A are FireRed's either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Fire,
    Lets,
}

/// Let's Go's sequence sd9130_trade at 60 frames a second (the importer writes these into trade.json and `trade_scene` refuses a file that
/// says otherwise): where each of its three parts starts and where it ends, and the frame the new Pokemon stands out of its ball.
pub(super) const SCENE_FIRST: u32 = 5;
pub(super) const TRAVEL_AT: u32 = 335;
pub(super) const ARRIVE_AT: u32 = 625;
pub(super) const SCENE_LAST: u32 = 1095;
/// The frame of the arrival the new Pokemon is out of its ball (the ball's change effect starts at 801 and the jingle plays at 824).
pub(super) const OUT_AT: u32 = 860;

/// Let's Go's version: FireRed's first three states (the slide in and the two lines), a hold on "Bye-bye", the fade into the scene, the
/// scene's three parts, then FireRed's lines for the new Pokemon (the scene goes on under them and holds its last frame).
const LETS: [(Beat, u32); 12] = [
    (Beat::Slide, 61),
    (Beat::Msg, 1),
    (Beat::Bye, 80),
    (Beat::Hold, 40),
    (Beat::Dim, 17),
    (Beat::Send, TRAVEL_AT - SCENE_FIRST),
    (Beat::Travel, ARRIVE_AT - TRAVEL_AT),
    (Beat::Arrive, OUT_AT - ARRIVE_AT),
    (Beat::NewMsg, 61),
    (Beat::WaitCry, 72),
    (Beat::Fanfare, 250),
    (Beat::After, 60),
];

const fn table(m: Mode) -> &'static [(Beat, u32)] {
    match m {
        Mode::Fire => &BEATS,
        Mode::Lets => &LETS,
    }
}

/// Every state with its frames, in FireRed's order.
const BEATS: [(Beat, u32); 36] = [
    (Beat::Slide, 61),
    (Beat::Msg, 1),
    (Beat::Bye, 80),
    (Beat::Release, 63),
    (Beat::Depart, 87),
    (Beat::FadeOut1, 17),
    (Beat::FadeIn1, 17),
    (Beat::ZoomOut, 15),
    (Beat::FlashWait, 21),
    (Beat::Flash, 112),
    (Beat::Pan, 32),
    (Beat::TravelOut, 75),
    (Beat::Offscreen, 45),
    (Beat::FadeOut2, 17),
    (Beat::FadeIn2, 17),
    (Beat::Enter, 13),
    (Beat::Blend, 3),
    (Beat::Pics, 75),
    (Beat::Exit, 44),
    (Beat::FadeOut3, 17),
    (Beat::Arriving, 18),
    (Beat::TravelIn, 28),
    (Beat::PanBack, 75),
    (Beat::Settle, 11),
    (Beat::Center, 32),
    (Beat::FlashRecv, 113),
    (Beat::ZoomIn, 18),
    (Beat::FadeOut4, 17),
    (Beat::FadeIn4, 17),
    (Beat::Fall, 21),
    (Beat::Bounce, 86),
    (Beat::Show, 22),
    (Beat::NewMsg, 61),
    (Beat::WaitCry, 72),
    (Beat::Fanfare, 250),
    (Beat::After, 60),
];

/// The frame a state starts at.
pub(super) const fn start_frame(m: Mode, b: Beat) -> u32 {
    let t = table(m);
    let mut i = 0;
    let mut at = 0;
    while i < t.len() {
        if t[i].0 as u8 == b as u8 {
            return at;
        }
        at += t[i].1;
        i += 1;
    }
    at
}

const fn total_frames(m: Mode) -> u32 {
    let t = table(m);
    let mut i = 0;
    let mut at = 0;
    while i < t.len() {
        at += t[i].1;
        i += 1;
    }
    at
}

/// Where a state starts, in seconds.
pub(super) const fn start(m: Mode, b: Beat) -> f32 {
    start_frame(m, b) as f32 / FPS
}

/// Where the last line stands waiting for A, in seconds.
pub(super) const fn end_at(m: Mode) -> f32 {
    total_frames(m) as f32 / FPS
}

/// The state `secs` into the scene and how many frames into it (the last state goes on for ever).
pub(super) fn beat_at(m: Mode, secs: f32) -> (Beat, f32) {
    let frame = (secs.max(0.) * FPS).min(total_frames(m) as f32 - 0.001);
    let mut at = 0.;
    for (b, n) in table(m) {
        if frame < at + *n as f32 {
            return (*b, frame - at);
        }
        at += *n as f32;
    }
    (Beat::After, 0.)
}

/// Let's Go's frame of its sequence `secs` into a Let's Go trade (held at its last frame once the scene is over; before it, the first).
pub(super) fn scene_frame(secs: f32) -> f32 {
    (SCENE_FIRST as f32 + secs * FPS - start_frame(Mode::Lets, Beat::Send) as f32).clamp(SCENE_FIRST as f32, SCENE_LAST as f32)
}

/// The black over the stage in a Let's Go trade (0 clear, 1 black): it fades in over the hold's end and out again as the scene opens.
pub(super) fn fade(secs: f32) -> f32 {
    let (beat, f) = beat_at(Mode::Lets, secs);
    match beat {
        Beat::Dim => (f / 17.).clamp(0., 1.),
        Beat::Send => 1. - (f / 17.).clamp(0., 1.),
        _ => 0.,
    }
}

fn ramp(x: f32, from: f32, to: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0., 1.)
}

/// sTradeBallVerticalVelocityTable (trade_scene.c).
const VELOCITY: [i32; 108] = [
    0, 0, 1, 0, 1, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, -4, -4, -4, -3, -3, -3, -3, -2, -2, -2, -2, -1, -1, -1, -1, 0, -1, 0, -1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3,
    3, 3, 4, 4, 4, 4, -4, -3, -3, -2, -2, -1, -1, -1, 0, -1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1, 1, 2, 2, 3, 3, 4, -4, -3, -2, -1, -1, -1, 0, 0, 0, 0, 1, 0, 1, 1, 2, 3,
];

/// The sum of the table's entries from `from` for `n` of them (a ball's y2 moved by that many frames).
fn velocity_sum(from: usize, n: usize) -> i32 {
    VELOCITY.iter().skip(from).take(n).sum()
}

/// What the stage shows: the Pokemon sent (old) and the one that comes (new), each by its size against its own, its whiteness and,
/// for the old one, its place against the middle in GBA pixels (x to the right, y down); the two balls by their size (0 to 1), centre
/// in GBA pixels and whiteness; and a glow's brightness.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct StageView {
    pub old_size: f32,
    pub old_white: f32,
    pub old_dx: f32,
    pub old_dy: f32,
    pub new_size: f32,
    pub new_white: f32,
    pub glow: f32,
    /// The player's ball and the other ball: (size, x, y, white).
    pub balls: [(f32, f32, f32, f32); 2],
    pub focus_new: bool,
}

pub(super) fn stage(m: Mode, secs: f32) -> StageView {
    let (beat, f) = beat_at(m, secs);
    let mut v = StageView { old_size: 1., new_white: 1., ..default_view() };
    if m == Mode::Lets {
        // The stage's part of a Let's Go trade is the slide in and the wait; the scene covers it from the fade on.
        match beat {
            Beat::Slide => v.old_dx = -180. + 3. * f.min(60.),
            Beat::Msg | Beat::Bye | Beat::Hold | Beat::Dim => {}
            Beat::Send | Beat::Travel | Beat::Arrive => v.old_size = 0.,
            _ => {
                v.old_size = 0.;
                v.focus_new = true;
                v.new_size = 1.;
                v.new_white = 0.;
            }
        }
        return v;
    }
    let past = |b: Beat| secs * FPS >= start_frame(m, b) as f32;
    match beat {
        Beat::Slide => v.old_dx = -180. + 3. * f.min(60.),
        Beat::Release => {
            // The ball is on the stage from the frame it is made; after its 20 frames of delay the Pokemon is taken in.
            v.balls[0] = (1., 0., 32. - 80., 0.);
            let taken = ramp(f, 20., 53.);
            v.old_size = 1. - taken;
            v.old_white = taken;
            v.old_dy = -0.375 * (f - 20.).clamp(0., 33.);
            v.glow = 0.5 * (1. - (f - 36.).abs() / 16.).clamp(0., 1.);
        }
        Beat::Depart => {
            v.old_size = 0.;
            // Falls with the table (44 frames), waits 20, rises 23 frames.
            let y = if f < 44. {
                32. + velocity_sum(0, f as usize) as f32
            } else if f < 64. {
                32. + velocity_sum(0, 44) as f32
            } else {
                32. + velocity_sum(0, 44) as f32 - velocity_sum(0, (f - 64.) as usize) as f32
            };
            v.balls[0] = (1., 0., y - 80., ramp(f, 44., 87.));
            v.old_size = 0.;
        }
        Beat::Fall | Beat::Bounce | Beat::Show => {
            v.old_size = 0.;
            v.focus_new = true;
            let (y, white) = match beat {
                Beat::Fall => (-8. + 4. * f, 1. - ramp(f, 1., 17.)),
                Beat::Bounce => (74. + velocity_sum(22, f as usize) as f32, 0.),
                _ => (74. + velocity_sum(22, 64) as f32, 0.),
            };
            v.balls[1] = if beat == Beat::Show && f >= 2. { (0., 0., 0., 0.) } else { (1., 0., y - 80., white) };
            if beat == Beat::Show {
                // CreatePokeballSpriteToReleaseMon: the release ball waits 20 frames, then the Pokemon comes out white.
                let out = ramp(f, 2., 22.);
                v.new_size = out;
                v.new_white = 1. - ramp(f, 2., 22.);
                v.glow = 0.6 * (1. - (f - 6.).abs() / 14.).clamp(0., 1.);
            }
        }
        Beat::NewMsg | Beat::WaitCry | Beat::Fanfare | Beat::After => {
            v.old_size = 0.;
            v.focus_new = true;
            v.new_size = 1.;
            v.new_white = 0.;
        }
        _ => {}
    }
    if past(Beat::Depart) && !past(Beat::Fall) {
        v.old_size = 0.;
    }
    if past(Beat::Fall) {
        v.focus_new = true;
        v.old_size = 0.;
    }
    v
}

fn default_view() -> StageView {
    StageView { old_size: 0., old_white: 0., old_dx: 0., old_dy: 0., new_size: 0., new_white: 0., glow: 0., balls: [(0., 0., 0., 0.); 2], focus_new: false }
}

/// The cable part's picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Art {
    /// Nothing but black (and what the black covers).
    None,
    /// The GBA's screen magnified `mag` times (BG2's affine zoom), flashing `flash`.
    Close { mag: f32, flash: f32 },
    /// The GBA at the bottom of the cable scrolled `scroll` pixels down the screen; the cable's plug (its y), the link-mon glow (its y)
    /// and the GBA's flash.
    Map { scroll: f32, plug: Option<f32>, glow: Option<f32>, flash: f32 },
    /// The close-up of the cable: the glows (x, y) rising and falling, the two pictures (x, y) crossing, the white blend.
    Cross { glows: [(f32, f32); 2], pics: Option<[(f32, f32); 2]>, white: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cable {
    /// The black that fades over everything (0 none, 1 all black).
    pub cover: f32,
    pub art: Art,
}

/// The flash of the GBA's screen at `f` frames into it (sAnim_GbaScreen_*: the frames 0, 32, 64, 96, 64, 32, 0 of 2 ticks).
fn flash_at(f: f32) -> f32 {
    let step = ((f / 2.) as usize) % 7;
    [0., 1., 2., 3., 2., 1., 0.][step] / 3.
}

/// The cable part at `secs`; None where the stage shows by itself.
pub(super) fn cable(m: Mode, secs: f32) -> Option<Cable> {
    if m == Mode::Lets {
        return None;
    }
    let (beat, f) = beat_at(m, secs);
    let out = |f: f32| (f / 16.).clamp(0., 1.);
    let inn = |f: f32| 1. - (f / 16.).clamp(0., 1.);
    let map = |scroll: f32, plug: Option<f32>, glow: Option<f32>, flash: f32| Art::Map { scroll, plug, glow, flash };
    let c = |cover: f32, art: Art| Some(Cable { cover, art });
    match beat {
        Beat::FadeOut1 => c(out(f), Art::None),
        Beat::FadeIn1 => c(inn(f), Art::Close { mag: 8., flash: 0. }),
        Beat::ZoomOut => c(0., Art::Close { mag: 8. - 0.40625 * f, flash: 0. }),
        Beat::FlashWait => c(0., map(0., None, None, 0.)),
        Beat::Flash => c(0., map(0., None, None, flash_at(f))),
        Beat::Pan => c(0., map(f, (f >= 20.).then(|| 65. + (f - 20.).min(10.)), None, 0.)),
        Beat::TravelOut => c(0., map(32. + 2. * f, None, Some(80.), 0.)),
        Beat::Offscreen => c(0., map(182., None, Some(80. - 2. * f), 0.)),
        Beat::FadeOut2 => c(out(f), map(182., None, None, 0.)),
        Beat::FadeIn2 => c(inn(f), Art::Cross { glows: [(111., 170. - 3. * f), (129., -10. + 3. * f)], pics: None, white: 0. }),
        Beat::Enter => c(0., Art::Cross { glows: [(111., 170. - 3. * (17. + f)), (129., -10. + 3. * (17. + f))], pics: None, white: 0. }),
        Beat::Blend => c(0., Art::Cross { glows: [(111., 80.), (129., 80.)], pics: None, white: if f as u32 % 2 == 0 { 1. } else { 0. } }),
        Beat::Pics => c(0., Art::Cross { glows: [(111., 80.), (129., 80.)], pics: Some([(60., 192. - 3. * f), (180., -32. + 3. * f)]), white: 0. }),
        Beat::Exit => c(0., Art::Cross { glows: [(111., 80. - 3. * f), (129., 80. + 3. * f)], pics: None, white: 0. }),
        Beat::FadeOut3 => c(out(f), Art::None),
        Beat::Arriving => c(inn(f - 1.), map(182., None, Some(-20.), 0.)),
        Beat::TravelIn => c(0., map(182., None, Some(-20. + 3. * f), 0.)),
        Beat::PanBack => c(0., map(182. - 2. * f, None, Some(64.), 0.)),
        Beat::Settle => c(0., map(32., None, None, 0.)),
        Beat::Center => c(0., map(32. - f, (f >= 12.).then(|| 65. - (f - 12.).min(10.)), None, 0.)),
        Beat::FlashRecv => c(0., map(0., None, None, flash_at(f))),
        Beat::ZoomIn => c(0., Art::Close { mag: 1. + 0.40625 * f, flash: 0. }),
        Beat::FadeOut4 => c(out(f), Art::Close { mag: 8., flash: 0. }),
        Beat::FadeIn4 => c(inn(f), Art::None),
        _ => None,
    }
}

/// FireRed's four lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Nothing,
    WillBeSent,
    ByeBye,
    SentOver,
    TakeCare,
}

pub(super) fn line(m: Mode, secs: f32) -> Line {
    match beat_at(m, secs).0 {
        Beat::Slide => Line::Nothing,
        Beat::Msg | Beat::Bye => Line::WillBeSent,
        Beat::Release | Beat::Depart | Beat::FadeOut1 | Beat::Hold | Beat::Dim => Line::ByeBye,
        Beat::NewMsg | Beat::WaitCry | Beat::Fanfare => Line::SentOver,
        Beat::After => Line::TakeCare,
        _ => Line::Nothing,
    }
}

/// The sounds, each at its frame (from the start of the scene).
pub(super) fn cues(m: Mode) -> Vec<(u32, &'static str)> {
    if m == Mode::Lets {
        // Let's Go's frames of the sequence, as sd9130_trade.bseq names its moments (the ball's change at 130, the ball leaving the stage,
        // the arrival, its landing and bounce, its opening and the jingle of the new Pokemon at 824), in FireRed's own sounds.
        let at = |frame: u32| start_frame(m, Beat::Send) + frame - SCENE_FIRST;
        return vec![
            (at(130), "SE_BALL_TRADE"),
            (at(250), "SE_WARP_OUT"),
            (at(ARRIVE_AT + 20), "SE_WARP_IN"),
            (at(ARRIVE_AT + 70), "SE_BALL_BOUNCE_1"),
            (at(ARRIVE_AT + 100), "SE_BALL_BOUNCE_2"),
            (at(801), "SE_BALL_OPEN"),
        ];
    }
    let at = |b: Beat, f: u32| start_frame(m, b) + f;
    let mut v = vec![
        // The ball's delay is 20 frames and its send-off plays SE_BALL_TRADE on its 11th frame.
        (at(Beat::Release, 31), "SE_BALL_TRADE"),
        (at(Beat::Depart, 22), "SE_BALL_BOUNCE_1"),
        (at(Beat::Depart, 44), "SE_M_MEGA_KICK"),
        (at(Beat::ZoomIn, 0), "SE_M_SAND_ATTACK"),
        (at(Beat::FadeIn2, 17), "SE_WARP_OUT"),
        // The player's picture passes the screen's top (y2 < -160) at its 51st frame.
        (at(Beat::Pics, 51), "SE_WARP_IN"),
        (at(Beat::Fall, 21), "SE_BALL_BOUNCE_1"),
        (at(Beat::Bounce, 44), "SE_BALL_BOUNCE_2"),
        (at(Beat::Bounce, 70 - 22), "SE_BALL_BOUNCE_3"),
        (at(Beat::Bounce, 85 - 22), "SE_BALL_BOUNCE_4"),
        (at(Beat::Show, 22), "SE_BALL_OPEN"),
    ];
    // The link mon's glow (SpriteCB_LinkMonGlow) plays SE_BALL every 10 frames while it exists; the GBA's screen flash
    // (SpriteCB_GbaScreen) SE_M_MINIMIZE every 15.
    for (from, to) in [(Beat::TravelOut, Beat::FadeOut2), (Beat::Arriving, Beat::Settle)] {
        let mut f = start_frame(m, from) + 10;
        while f < start_frame(m, to) {
            v.push((f, "SE_BALL"));
            f += 10;
        }
    }
    for (from, to) in [(Beat::Flash, Beat::Pan), (Beat::FlashRecv, Beat::ZoomIn)] {
        let mut f = start_frame(m, from) + 15;
        while f < start_frame(m, to) {
            v.push((f, "SE_M_MINIMIZE"));
            f += 15;
        }
    }
    v.sort_by_key(|c| c.0);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Mode = Mode::Fire;

    /// The frames the C gives, as its own constants say, add up: the table is in FireRed's order and FireRed's counts.
    #[test]
    fn the_table_is_the_states_in_order() {
        assert_eq!(start_frame(F, Beat::Msg), 61);
        // STATE_BYE_BYE waits 80 frames; the release ball is made then.
        assert_eq!(start_frame(F, Beat::Release) - start_frame(F, Beat::Bye), 80);
        // "Take good care" stands from 250 frames after the cry's wait and waits 60 frames, then A.
        assert_eq!(total_frames(F) - start_frame(F, Beat::After), 60);
        assert_eq!(BEATS[BEATS.len() - 1].0, Beat::After);
        assert!(end_at(F) > 15. && end_at(F) < 40., "{}", end_at(F));
    }

    #[test]
    fn the_lines_come_in_firereds_order_and_the_cable_part_has_none() {
        let seq: Vec<Line> = (0..(end_at(F) * 60.) as u32).map(|f| line(F, f as f32 / 60.)).fold(Vec::new(), |mut v, l| {
            if v.last() != Some(&l) {
                v.push(l);
            }
            v
        });
        assert_eq!(seq, vec![Line::Nothing, Line::WillBeSent, Line::ByeBye, Line::Nothing, Line::SentOver, Line::TakeCare]);
    }

    #[test]
    fn the_cable_part_covers_only_its_states_and_ends_black_to_stage() {
        assert!(cable(F, start(F, Beat::Bye)).is_none());
        assert!(cable(F, start(F, Beat::FadeOut1)).is_some_and(|c| c.cover == 0.));
        let last_black = cable(F, start(F, Beat::FadeOut1) + 16. / 60.).unwrap();
        assert!(last_black.cover > 0.99);
        assert!(cable(F, start(F, Beat::Fall)).is_none());
        // The two glows cross: one starts below the screen, the other above, and they meet at the middle.
        let Some(Cable { art: Art::Cross { glows, .. }, .. }) = cable(F, start(F, Beat::Blend)) else { panic!("no crossing") };
        assert!((glows[0].1 - 80.).abs() < 0.01 && (glows[1].1 - 80.).abs() < 0.01);
    }

    #[test]
    fn the_ball_falls_42_pixels_bounces_back_and_leaves() {
        // sTradeBallVerticalVelocityTable's first 22 entries sum to 42, the next 22 to -38: the depart's net 4.
        assert_eq!(velocity_sum(0, 22), 42);
        assert_eq!(velocity_sum(0, 44), 4);
        let low = stage(F, start(F, Beat::Depart) + 22. / 60.).balls[0].2;
        assert!((low - (32. + 42. - 80.)).abs() < 0.01, "{low}");
    }

    /// Let's Go's trade: the scene's own frames line up with the states (the hold, the fade, three parts at 5, 335 and 625), the lines come in
    /// FireRed's order with none in the scene, and the black is over the stage exactly where the scene takes over.
    #[test]
    fn lets_gos_trade_runs_the_scene_between_firereds_lines() {
        let m = Mode::Lets;
        assert_eq!(scene_frame(start(m, Beat::Send)), SCENE_FIRST as f32);
        assert_eq!(scene_frame(start(m, Beat::Travel)), TRAVEL_AT as f32);
        assert_eq!(scene_frame(start(m, Beat::Arrive)), ARRIVE_AT as f32);
        assert_eq!(scene_frame(start(m, Beat::NewMsg)), OUT_AT as f32);
        assert_eq!(scene_frame(end_at(m)), SCENE_LAST as f32);
        let seq: Vec<Line> = (0..(end_at(m) * 60.) as u32).map(|f| line(m, f as f32 / 60.)).fold(Vec::new(), |mut v, l| {
            if v.last() != Some(&l) {
                v.push(l);
            }
            v
        });
        assert_eq!(seq, vec![Line::Nothing, Line::WillBeSent, Line::ByeBye, Line::Nothing, Line::SentOver, Line::TakeCare]);
        assert!(cable(m, start(m, Beat::Send)).is_none());
        assert_eq!((fade(start(m, Beat::Dim) - 0.01), fade(start(m, Beat::Send) - 0.001) > 0.99, fade(start(m, Beat::Send) + 0.5)), (0., true, 0.));
        let c = cues(m);
        assert!(c.windows(2).all(|w| w[0].0 <= w[1].0) && c.last().is_some_and(|l| l.0 < total_frames(m)));
    }

    #[test]
    fn the_cues_are_in_the_table_and_in_order() {
        let c = cues(F);
        assert!(c.windows(2).all(|w| w[0].0 <= w[1].0));
        assert!(c.last().is_some_and(|l| l.0 < total_frames(F)));
        assert!(c.iter().any(|(_, n)| *n == "SE_WARP_IN") && c.iter().filter(|(_, n)| *n == "SE_M_MINIMIZE").count() > 10);
    }
}
