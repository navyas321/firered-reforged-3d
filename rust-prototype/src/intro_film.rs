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

pub const LENGTH: u32 = 0;
pub fn shot_at(_frame: u32) -> Option<usize> { None }
pub fn song_at(_frame: u32) -> Option<u16> { None }
pub fn cue_frame(_cue: Cue) -> u32 { 0 }
pub fn cues_at(_frame: u32) -> Option<Cue> { None }
pub fn nidorino_enters(_frame: u32) -> f32 { 0. }
pub fn gengar_enters(_frame: u32) -> f32 { 0. }
pub fn leap(_frame: u32) -> (f32, f32) { (0., 0.) }
pub fn star(_frame: u32) -> Option<(f32, f32)> { None }
pub fn replay_due(_idle_frames: u32) -> bool { false }
pub fn plays_at_start(_seen: bool, _test_run: bool, _launcher_flag: bool) -> bool { false }

#[cfg(test)]
mod tests {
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
    fn the_title_left_alone_for_2700_frames_plays_it() {
        assert!(!replay_due(2699));
        assert!(replay_due(2700));
    }

    #[test]
    fn a_test_run_never_sees_it() {
        assert!(plays_at_start(false, false, false), "an install's first start");
        assert!(!plays_at_start(true, false, false), "once");
        assert!(!plays_at_start(false, true, false) && !plays_at_start(false, false, true));
    }
}
