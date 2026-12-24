//! FireRed's intro film as numbers (src/intro.c; D-1662): its 14 shots and their frames, the songs, the moments things happen and the paths
//! things take, in FireRed's own pixels and frames (60 a second). Nothing here draws.

/// The star's jingle (intro.c 1174) and the fight's song (:1341).
pub const MUS_GAME_FREAK: u16 = 321;
pub const MUS_INTRO_FIGHT: u16 = 277;

pub struct FilmShot {
    pub frames: u32,
}

/// Shots 1 to 14: the notice (916), the bars (1139), the star (1169), the name (1195), the logo (1232), the grass (1299), the two wide
/// (1435), the two close (1488), they come in (1560), the cry (1747), the swipe (2125), two hops (1785), the leap (2733), white and black (1829).
pub const SHOTS: [FilmShot; 14] = {
    const fn s(frames: u32) -> FilmShot {
        FilmShot { frames }
    }
    [s(162), s(8), s(121), s(190), s(190), s(38), s(68), s(61), s(60), s(122), s(110), s(65), s(120), s(95)]
};
/// How long the white of shot 6 takes to go.
pub const WHITE_GOES: u32 = 9;
/// The title left alone this long plays the film again (title_screen.c 435).
pub const REPLAY_AFTER: u32 = 2700;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Cry,
    /// NIDORINO leaves his place (the crouch before the jump back).
    Recoil,
    Swipe,
    HopBack,
    Leap,
    Grow,
    Black,
}

pub const LENGTH: u32 = {
    let (mut n, mut k) = (0, 0);
    while k < SHOTS.len() {
        n += SHOTS[k].frames;
        k += 1;
    }
    n
};

/// The first frame of shot `n` (1 to 14).
pub fn start_of(n: usize) -> u32 {
    SHOTS[..n - 1].iter().map(|s| s.frames).sum()
}

/// The shot shown at `frame`, 1 to 14; None once the film is over.
pub fn shot_at(frame: u32) -> Option<usize> {
    (1..=SHOTS.len()).find(|&n| frame < start_of(n) + SHOTS[n - 1].frames)
}

/// The song the film has asked for by `frame`: each start ends the one before it (both are on FireRed's one music player).
pub fn song_at(frame: u32) -> Option<u16> {
    if frame >= LENGTH || frame < start_of(3) {
        None
    } else if frame < start_of(6) + WHITE_GOES {
        Some(MUS_GAME_FREAK)
    } else {
        Some(MUS_INTRO_FIGHT)
    }
}

const CUES: [Cue; 7] = [Cue::Cry, Cue::Recoil, Cue::Swipe, Cue::HopBack, Cue::Leap, Cue::Grow, Cue::Black];

pub fn cue_frame(cue: Cue) -> u32 {
    match cue {
        Cue::Cry => start_of(10) + 41,
        // The swipe's flag stands at the 14th frame of GENGAR's pause (16 back, then this), the claws 6 frames after it.
        Cue::Recoil => start_of(11) + 30,
        Cue::Swipe => start_of(11) + 36,
        Cue::HopBack => start_of(12) + 17,
        // 18 frames of shaking, 40 held in the crouch.
        Cue::Leap => start_of(13) + 58,
        Cue::Grow => start_of(14) + 12,
        Cue::Black => start_of(14) + 29,
    }
}

/// What happens at exactly `frame`.
pub fn cues_at(frame: u32) -> Option<Cue> {
    CUES.into_iter().find(|&c| cue_frame(c) == frame)
}

/// NIDORINO's x in shot 9: sixteenths of a pixel, one slower each frame from the 40th (intro.c 2393, 2405).
pub fn nidorino_enters(frame: u32) -> f32 {
    let (mut x, mut speed) = (0u32, (180u32 << 4) / 52);
    for t in 1..=frame {
        if t >= 40 && speed > 1 {
            speed -= 1;
        }
        x += speed;
        if x >> 4 >= 180 {
            return 180.;
        }
    }
    (x >> 4) as f32
}

/// The scroll of GENGAR's picture in shot 9, px: 4 a frame, a sixteenth less each frame from the 40th move (intro.c 2249).
pub fn gengar_enters(frame: u32) -> f32 {
    let (mut scroll, mut speed) = (0x1800u32, 0x400u32);
    for moves in 1..=frame {
        if moves >= 40 && speed > 16 {
            speed -= 16;
        }
        scroll += speed;
        if scroll >= 0xEF00 {
            return 239.;
        }
    }
    scroll as f32 / 256.
}

/// The leap's (px toward GENGAR, px up), `frame`s after NIDORINO leaves the ground (intro.c 2752): slowing, and ending at the arc's top.
pub fn leap(frame: u32) -> (f32, f32) {
    let (mut t, mut speed) = (0u32, 36u32);
    for _ in 0..frame {
        t += speed;
        if speed > 12 {
            speed -= 1;
        }
        if t >> 4 > 63 {
            return (64., 48.);
        }
    }
    let along = t >> 4;
    // (gSineTable is 256 to the circle and 256 high; the jump's height is 3/16 of it)
    let up = ((along as f32 * std::f32::consts::TAU / 256.).sin() * 256.).floor() * 3. / 16.;
    (along as f32, up.floor())
}

/// The star's place in shot 3, FireRed's screen px; None once it is past the left edge (intro.c 2282).
pub fn star(frame: u32) -> Option<(f32, f32)> {
    let x = 248. - 6. * frame as f32;
    let wave = ((frame * 48 / 16 + 64) as f32 * std::f32::consts::TAU / 256.).sin() * 8.;
    (x >= -8.).then_some((x, 55. + frame as f32 + wave.floor()))
}

/// The notice of shot 1: how much of it shows (in over 9 frames, held to the 140th, out by the shot's end).
pub fn notice_alpha(frame: u32) -> f32 {
    let end = SHOTS[0].frames;
    if frame >= end {
        0.
    } else {
        (frame as f32 / 9.).min(1.).min((end - frame) as f32 / (end - 140) as f32)
    }
}

/// The share of the screen's height each black bar covers: the whole of it between them in shot 1, a band opening in shot 2, 32 of
/// FireRed's 160 lines from then on (intro.c 1139).
pub fn bar(frame: u32) -> f32 {
    const BAR: f32 = 32. / 160.;
    let open = frame.saturating_sub(start_of(2)) as f32 / SHOTS[1].frames as f32;
    if frame < start_of(2) { 0.5 } else { 0.5 - (0.5 - BAR) * open.min(1.) }
}

/// The name, in FireRed's maker's name's place: 96 frames in from the 40th of shot 4, held, out over 40 in shot 5 (intro.c 1195, 1232).
pub fn name_alpha(frame: u32) -> f32 {
    let (in_from, out_from) = (start_of(4) + 40, start_of(6) - 61);
    if frame >= out_from {
        1. - ((frame - out_from) as f32 / 40.).min(1.)
    } else {
        (frame.saturating_sub(in_from) as f32 / 96.).min(1.)
    }
}

/// The small lights: behind the star as it flies, and from the 30th frame of its shot where the name will be. -> (x, y, how bright), FireRed px.
pub fn sparkles(frame: u32) -> Vec<(f32, f32, f32)> {
    let mut out = Vec::new();
    let Some(at) = frame.checked_sub(start_of(3)).filter(|_| frame < start_of(6)) else { return out };
    // One every 4 frames of the star's flight, falling half a pixel a frame, gone in 24.
    for born in (0..43).step_by(4) {
        if let (Some(age @ 0..24), Some((x, y))) = (at.checked_sub(born), star(born)) {
            out.push((x, y + age as f32 * 0.5, 1. - age as f32 / 24.));
        }
    }
    // One every 5 frames along the name's place, until the name is whole.
    for k in 0..40 {
        if let Some(age @ 0..30) = at.checked_sub(30 + k * 5) {
            out.push((60. + (k * 37 % 120) as f32, 76. + (k * 7 % 13) as f32, 1. - age as f32 / 30.));
        }
    }
    out
}

/// The white over the picture: the grass comes out of it, cuts to it at its 30th frame, and the two wide come out of it.
pub fn white(frame: u32) -> f32 {
    let (grass, wide) = (start_of(6), start_of(7));
    let out = |from: u32| (1. - (frame - from) as f32 / 9.).max(0.);
    if frame < grass {
        0.
    } else if frame < grass + 30 {
        out(grass)
    } else if frame < wide {
        1.
    } else {
        out(wide)
    }
}
/// The black the film ends in.
pub fn black(frame: u32) -> f32 {
    (frame.saturating_sub(cue_frame(Cue::Black)) as f32 / 5.).min(1.)
}
/// How white the sky behind the two has turned, while NIDORINO leaps.
pub fn behind_white(frame: u32) -> f32 {
    (frame.saturating_sub(cue_frame(Cue::Leap) + 30) as f32 / 24.).min(1.)
}
/// How far NIDORINO stands from its place, FireRed px: (toward GENGAR, up).
pub fn nidorino_off(frame: u32) -> (f32, f32) {
    let (hops, jump) = (cue_frame(Cue::HopBack), cue_frame(Cue::Leap));
    if frame < hops {
        return (0., 0.);
    }
    // Two hops back of 12 px, 8 frames in the air each, one after the other.
    let (mut toward, mut up) = (0., 0.);
    for k in 0..2 {
        let t = ((frame - hops).saturating_sub(8 * k)).min(8) as f32 / 8.;
        toward -= 12. * t;
        up += 32. * t * (1. - t);
    }
    if frame >= jump {
        let (x, y) = leap(frame - jump);
        (toward, up) = (toward + x, up + y);
    }
    (toward, up)
}
/// How far to the right of their places the two stand while they come in: (GENGAR, NIDORINO), FireRed px.
pub fn slid(frame: u32) -> (f32, f32) {
    match frame.checked_sub(start_of(9)) {
        Some(t) if frame < start_of(10) => (239. - gengar_enters(t), nidorino_enters(t) - 180.),
        _ => (0., 0.),
    }
}

/// The film's own camera for a frame, in the stage's metres: (eye, look, lens degrees). None: the battle's own view, and every frame
/// where there is no stage.
pub fn camera(frame: u32, stage: bool) -> Option<([f32; 3], [f32; 3], f32)> {
    let (grass, wide, close, come) = (start_of(6), start_of(7), start_of(8), start_of(9));
    if !stage || frame < grass || frame >= come {
        None
    } else if frame < wide {
        // Low among the grass, pushing in over 8 frames from the 20th.
        let push = (frame.saturating_sub(grass + 20) as f32 / 8.).min(1.);
        Some(([0., 0.3, 4.5 - 1.5 * push], [0., 0.3, -8.], 35.))
    } else if frame < close {
        // From the side, GENGAR at the left; the eye trucks so that the trees slide behind them.
        let z = -1.1 + 1.6 * (frame - wide) as f32 / 60.;
        Some(([7.5, 0.9, z], [0., 0.7, z], 30.))
    } else if frame < close + 30 {
        let up = 0.15 * (frame - close) as f32 / 30.;
        Some(([0., 1. + up, -0.4], [0., 0.9 + up, 1.6], 30.))
    } else {
        let down = 0.15 * (frame - close - 30) as f32 / 30.;
        Some(([0., 0.8 - down, -0.2], [0., 0.7 - down, -2.2], 30.))
    }
}

/// How far in the eye has pushed at the end (0 to 1, over 8 frames).
pub fn push_in(frame: u32) -> f32 {
    (frame.saturating_sub(cue_frame(Cue::Grow)) as f32 / 8.).min(1.)
}

/// Where the clump of grass that crosses the front of shot 9 is: -1 at the left edge to 1 at the right; None while there is none.
pub fn tuft(frame: u32) -> Option<f32> {
    let t = frame.checked_sub(start_of(9) + 16).filter(|&t| t < 49)?;
    Some(1.4 - 2.9 * t as f32 / 48.)
}

/// The clump's own piece: a tuft of the grass arena's (`btl_N_grass`), by its mesh's name, and how tall it stands before the lens (metres).
pub const TUFT_MESH: &str = "addgrass_15_01";
pub const TUFT_TALL: f32 = 0.45;
/// That piece's box, in its file's units (constants: the loaded mesh's bytes may be gone from the main world by the time the film asks).
pub const TUFT_BOX: ([f32; 3], [f32; 3]) = ([-1185.49, 0., -1527.68], [-881.93, 154.4, -1283.82]);

/// The arena's tuft lies far from its file's own zero, in the file's units. -> (the scale that makes it TUFT_TALL, where to set it so
/// that the middle of its box is on the clump's place).
pub fn tuft_fit(min: [f32; 3], max: [f32; 3]) -> (f32, [f32; 3]) {
    let scale = TUFT_TALL / (max[1] - min[1]).max(1e-3);
    (scale, std::array::from_fn(|k| -(min[k] + max[k]) / 2. * scale))
}

/// The dust NIDORINO throws up as it lands and slides: seven pairs. -> (the puff's number, its age in seconds).
pub fn puffs(frame: u32) -> Vec<(u32, f32)> {
    // 5 frames of crouch and 16 in the air, then a pair every other frame; a puff lives 0.7 s (field_fx's dust).
    let lands = cue_frame(Cue::Recoil) + 21;
    (0..14).filter_map(|k| frame.checked_sub(lands + 2 * (k / 2)).map(|age| (k, age as f32 / 60.)).filter(|(_, age)| *age <= 0.7)).collect()
}

/// How far up GENGAR's bob has it, FireRed px: once each 30 frames from shot 9, held while it swipes.
pub fn bob(frame: u32) -> f32 {
    match frame.checked_sub(start_of(9)) {
        Some(t) if !(start_of(11)..start_of(12)).contains(&frame) => 2. * (t as f32 * std::f32::consts::PI / 30.).sin().abs(),
        _ => 0.,
    }
}

pub fn replay_due(idle_frames: u32) -> bool {
    idle_frames >= REPLAY_AFTER
}

/// The frames `--film-stills` asks for, in the film's order.
pub fn stills_asked(list: &str) -> Vec<u32> {
    let mut at: Vec<u32> = list.split(',').filter_map(|f| f.trim().parse().ok()).collect();
    at.sort_unstable();
    at
}

/// The first frame asked for that the film has reached, taken off the list.
pub fn still_due(left: &mut Vec<u32>, frame: u32) -> Option<u32> {
    left.first().is_some_and(|&at| at <= frame).then(|| left.remove(0))
}

/// Every start of the game opens on the film (D-1669); a test run, and a run that asks for the title (`--launcher`), never does.
pub fn plays_at_start(test_run: bool, launcher_flag: bool) -> bool {
    !test_run && !launcher_flag
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clump_is_the_arenas_own_tuft_stood_before_the_lens() {
        // (the file's own box of addgrass_15_01)
        let (min, max) = ([-1185.49, 0., -1527.68], [-881.93, 154.4, -1283.82]);
        let (scale, at) = super::tuft_fit(min, max);
        assert!((154.4 * scale - super::TUFT_TALL).abs() < 1e-4, "{scale}");
        for k in 0..3 {
            assert!(((min[k] + max[k]) / 2. * scale + at[k]).abs() < 1e-4, "{k}: {at:?}");
        }
    }

    use super::*;

    #[test]
    fn the_fight_s_song_starts_as_the_grass_shot_s_white_goes_and_the_star_s_with_the_star() {
        let start = |n: usize| (1..n).map(|k| SHOTS[k - 1].frames).sum::<u32>();
        assert_eq!(song_at(start(3) - 1), None, "nothing under the notice and the bars");
        assert_eq!(song_at(start(3)), Some(MUS_GAME_FREAK));
        assert_eq!(song_at(start(6) + WHITE_GOES - 1), Some(MUS_GAME_FREAK));
        assert_eq!(song_at(start(6) + WHITE_GOES), Some(MUS_INTRO_FIGHT));
        assert_eq!(song_at(LENGTH - 1), Some(MUS_INTRO_FIGHT));
        assert_eq!(song_at(LENGTH), None);
    }

    #[test]
    fn the_film_is_14_shots_and_about_24_seconds() {
        assert_eq!(SHOTS.len(), 14);
        assert_eq!(LENGTH, SHOTS.iter().map(|s| s.frames).sum::<u32>());
        assert!((1380..=1440).contains(&LENGTH), "{LENGTH}");
        assert_eq!((shot_at(0), shot_at(SHOTS[0].frames), shot_at(LENGTH - 1), shot_at(LENGTH)), (Some(1), Some(2), Some(14), None));
        for cue in [Cue::Cry, Cue::Swipe, Cue::Recoil, Cue::HopBack, Cue::Leap, Cue::Grow, Cue::Black] {
            let at = cue_frame(cue);
            assert_eq!(cues_at(at), Some(cue), "{cue:?}");
        }
        assert_eq!(shot_at(cue_frame(Cue::Cry)), Some(10));
        assert_eq!((shot_at(cue_frame(Cue::Recoil)), shot_at(cue_frame(Cue::Swipe))), (Some(11), Some(11)));
        assert!(cue_frame(Cue::Recoil) < cue_frame(Cue::Swipe), "he is on his way as the claws come (intro.c 2167)");
        assert_eq!(shot_at(cue_frame(Cue::Leap)), Some(13));
        assert_eq!(shot_at(cue_frame(Cue::Black)), Some(14));
    }

    #[test]
    fn the_two_come_in_in_55_and_57_frames() {
        // NIDORINO from the left edge to x 180 (intro.c 2393 and 2405).
        assert_eq!(nidorino_enters(0), 0.);
        assert!(nidorino_enters(54) < 180. && nidorino_enters(55) == 180. && nidorino_enters(90) == 180.);
        // GENGAR's picture scrolls from 24 px to 239 px, so it comes from the right (intro.c 2249).
        assert_eq!(gengar_enters(0), 24.);
        assert!(gengar_enters(56) < 239. && gengar_enters(57) == 239. && gengar_enters(90) == 239.);
    }

    #[test]
    fn the_leap_ends_at_its_top_64_px_toward_and_48_up_after_61_frames() {
        assert_eq!(leap(0), (0., 0.));
        assert!(leap(60).0 < 64.);
        assert_eq!(leap(61), (64., 48.));
        assert_eq!(leap(200), (64., 48.), "it hangs there");
    }

    #[test]
    fn the_star_is_off_the_left_edge_after_43_frames() {
        assert_eq!(star(0).map(|s| s.0), Some(248.));
        assert!(star(42).is_some());
        assert_eq!(star(43), None);
    }

    #[test]
    fn the_star_is_off_the_left_edge_after_43_frames_and_the_name_is_whole_96_frames_after_it_begins() {
        assert_eq!(star(43), None);
        let name = start_of(4) + 40;
        assert_eq!((name_alpha(name), name_alpha(name + 96), name_alpha(start_of(6))), (0., 1., 0.));
        assert!((name_alpha(name + 48) - 0.5).abs() < 0.01);
        assert_eq!((notice_alpha(0), notice_alpha(100), notice_alpha(start_of(2))), (0., 1., 0.));
        assert!(bar(0) == 0.5 && (bar(start_of(3)) - 0.2).abs() < 1e-6);
        assert!(!sparkles(start_of(3) + 10).is_empty() && !sparkles(start_of(3) + 90).is_empty() && sparkles(start_of(6)).is_empty());
    }

    #[test]
    fn the_fight_comes_out_of_white_and_ends_in_black_with_the_two_where_fire_red_has_them() {
        let (grass, wide, come) = (start_of(6), start_of(7), start_of(9));
        assert_eq!((white(grass), white(grass + 9), white(grass + 30), white(wide), white(wide + 9)), (1., 0., 1., 1., 0.));
        assert_eq!((black(cue_frame(Cue::Black)), black(cue_frame(Cue::Black) + 5), black(LENGTH - 1)), (0., 1., 1.));
        assert_eq!(slid(come), (215., -180.));
        assert_eq!((slid(come + 58), slid(wide)), ((0., 0.), (0., 0.)));
        assert_eq!(nidorino_off(start_of(12)), (0., 0.));
        assert_eq!(nidorino_off(start_of(13)), (-24., 0.), "two hops back");
        assert_eq!(nidorino_off(cue_frame(Cue::Leap) + 61), (40., 48.), "and it hangs at the leap's top");
        assert_eq!((behind_white(cue_frame(Cue::Leap)), behind_white(cue_frame(Cue::Black))), (0., 1.));
    }

    /// Without Let's Go's arenas there is no camera to move: the flat pictures hold where they stand.
    #[test]
    fn without_arenas_the_film_s_camera_shots_are_holds() {
        assert!((0..LENGTH).all(|f| camera(f, false).is_none()));
        for shot in [6, 7, 8] {
            assert!(camera(start_of(shot), true).is_some(), "shot {shot}");
        }
        assert!(camera(start_of(9), true).is_none(), "the battle's own view from here");
        let (gengar, nidorino) = (camera(start_of(8), true).unwrap().1, camera(start_of(8) + 30, true).unwrap().1);
        assert!(gengar[2] > 0. && nidorino[2] < 0., "one face, then the other: {gengar:?} {nidorino:?}");
    }

    #[test]
    fn a_clump_of_grass_crosses_the_front_from_the_16th_frame_and_is_gone_after_49() {
        let come = start_of(9);
        assert_eq!((tuft(come + 15), tuft(come + 65)), (None, None));
        let (a, b) = (tuft(come + 16).unwrap(), tuft(come + 64).unwrap());
        assert!(a > 1. && b < -1., "right across and out: {a} {b}");
    }

    #[test]
    fn seven_pairs_of_dust_puffs_follow_the_landing() {
        let lands = cue_frame(Cue::Recoil) + 21;
        assert!(puffs(lands - 1).is_empty());
        assert_eq!(puffs(lands).len(), 2, "one pair");
        assert_eq!(puffs(lands + 13).len(), 14, "seven pairs along the slide");
        assert!(puffs(lands + 80).is_empty(), "and they are gone");
    }

    #[test]
    fn gengar_bobs_every_30_frames_from_where_it_comes_in_and_holds_while_it_swipes() {
        let come = start_of(9);
        assert_eq!((bob(come - 1), bob(come)), (0., 0.));
        assert!(bob(come + 15) > 1. && bob(come + 30) < 0.01 && bob(come + 45) > 1.);
        assert!((start_of(11)..start_of(12)).all(|f| bob(f) == 0.));
    }

    #[test]
    fn the_title_left_alone_for_2700_frames_plays_it() {
        assert!(!replay_due(2699));
        assert!(replay_due(2700));
    }

    /// D-1669 (the owner): the film plays at every start of the game, not only an install's first.
    #[test]
    fn a_second_start_plays_it_again() {
        assert!(plays_at_start(false, false), "every start of a player's");
    }

    /// `--film-stills`: each frame asked for is taken once, the first time the film is at or past it.
    #[test]
    fn each_still_is_taken_once_at_its_frame() {
        let mut left = stills_asked("877,190,1305,nonsense");
        assert_eq!(left, [190, 877, 1305]);
        assert_eq!(still_due(&mut left, 189), None);
        assert_eq!((still_due(&mut left, 192), still_due(&mut left, 193)), (Some(190), None));
        assert_eq!((still_due(&mut left, 1400), still_due(&mut left, 1401), still_due(&mut left, 1402)), (Some(877), Some(1305), None));
    }

    #[test]
    fn a_test_run_never_sees_it() {
        assert!(!plays_at_start(true, false) && !plays_at_start(false, true));
    }
}
