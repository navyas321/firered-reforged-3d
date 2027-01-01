//! Day and night (0.20.0, design TIME-day-and-night.md, decisions TD-1 to TD-16).
//!
//! FireRed has no clock and no night: its world is always midday (facts F-1 to F-5). This is the project's own rule, a Modern one.
//! This file holds everything that is arithmetic and no picture, so it runs without a window: the three ways to keep time (TD-1),
//! the game's clock and how it moves (TD-2, TD-4), the hour of the day for each way, the day's bands (TD-3), and the light the
//! hour gives: where the sun or moon stands and its colour (TD-6), the ambient light and the floor under it (TD-8), the sky, the
//! haze and the cloud dome's tint (TD-7). The scene (daynight_scene.rs) only writes these numbers onto the one sun, the one
//! ambient light, the clear colour, the haze and the dome.
//!
//! Colours are sRGB triples (0 to 1). Directions point from the ground to the light.
use serde::{Deserialize, Serialize};

/// Seconds in a game day.
pub const DAY: u32 = 86_400;
/// TD-2: one game day lasts an hour of play (the clock runs 24 times as fast as the player's time).
pub const PLAY_SECONDS_PER_DAY: f32 = 3600.;
/// How many seconds of the game's day pass in one second of play.
pub const GAME_PER_PLAY: f32 = DAY as f32 / PLAY_SECONDS_PER_DAY;
/// TD-4: a new game starts at ten in the morning.
pub const NEW_GAME_AT: u32 = 10 * 3600;
/// Serde's default for a save made before the cycle (save format 2): ten in the morning.
pub fn new_game_time() -> u32 {
    NEW_GAME_AT
}
/// The hour ALWAYS DAY shows: the sun at the top of its path, exactly the light the game had before the cycle.
pub const NOON: f32 = 12.5;

/// TD-1: the three ways to keep time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayNight {
    /// The game's own clock: one day to an hour of play, saved with the game (Modern's setting).
    GameTime,
    /// The PC's clock.
    PcClock,
    /// FireRed's: always midday, the sun never moves (FireRed original's setting).
    AlwaysDay,
}

impl DayNight {
    /// The row's value as OPTION shows it.
    pub fn label(self) -> &'static str {
        match self {
            Self::GameTime => "GAME TIME",
            Self::PcClock => "PC CLOCK",
            Self::AlwaysDay => "ALWAYS DAY",
        }
    }
    /// One step on the row: GAME TIME, PC CLOCK, ALWAYS DAY, and round again.
    pub fn next(self) -> Self {
        match self {
            Self::GameTime => Self::PcClock,
            Self::PcClock => Self::AlwaysDay,
            Self::AlwaysDay => Self::GameTime,
        }
    }
    /// One step the other way.
    pub fn previous(self) -> Self {
        self.next().next()
    }
    /// Whether the game's own clock moves under this setting.
    pub fn runs_game_clock(self) -> bool {
        self == Self::GameTime
    }
}

/// Moves the game's clock by `play_dt` seconds of play (TD-2): `spare` keeps the part of a game second not yet counted, so no
/// frame's length is lost. A pause of more than a second (a load) counts as one second.
pub fn advance(day_time: &mut u32, spare: &mut f32, play_dt: f32) {
    let dt = play_dt.clamp(0., 1.);
    *spare += dt * GAME_PER_PLAY;
    let whole = spare.floor();
    *spare -= whole;
    *day_time = ((u64::from(*day_time) + whole as u64) % u64::from(DAY)) as u32;
}

/// The hour (0 up to 24, with the minutes as a fraction) the world is lit by, for a way of keeping time. `game` is the game's
/// clock in seconds, `pc` the PC's local time of day in seconds.
pub fn hour(mode: DayNight, game: u32, pc: u32) -> f32 {
    match mode {
        DayNight::GameTime => (game % DAY) as f32 / 3600.,
        DayNight::PcClock => (pc % DAY) as f32 / 3600.,
        DayNight::AlwaysDay => NOON,
    }
}

/// TD-13: the hour the rules of TD-12 (Eevee's evolutions, the visitors) read: ALWAYS DAY under Modern follows the PC's clock, so a
/// look setting never closes the Pokédex; the other two ways read their own.
pub fn rules_hour(mode: DayNight, modern: bool, game: u32, pc: u32) -> f32 {
    match mode {
        DayNight::AlwaysDay if modern => hour(DayNight::PcClock, game, pc),
        _ => hour(mode, game, pc),
    }
}

/// The day's bands (TD-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Dawn,
    Day,
    Dusk,
    Night,
}

/// TD-3: dawn 05:00 to 07:00, day to 18:00, dusk to 20:00, night after.
pub fn phase(hour: f32) -> Phase {
    let h = hour.rem_euclid(24.);
    if (5. ..7.).contains(&h) {
        Phase::Dawn
    } else if (7. ..18.).contains(&h) {
        Phase::Day
    } else if (18. ..20.).contains(&h) {
        Phase::Dusk
    } else {
        Phase::Night
    }
}

// ---- the mark (TD-14) ---------------------------------------------------------------------------------------------------

/// The small mark beside the place name: no digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Sun,
    Moon,
}

/// Whether the sun is up at an hour (06:00 to 19:00, the middle of dawn and of dusk): what the mark, and Eevee's two evolutions (TD-12), call day.
pub fn is_day(hour: f32) -> bool {
    (SUNRISE..SUNSET).contains(&hour.rem_euclid(24.))
}

/// TD-14: a sun while the sun is up, a moon the rest of the day; none under ALWAYS DAY (FireRed has no hour to show).
pub fn mark(mode: DayNight, hour: f32) -> Option<Mark> {
    if mode == DayNight::AlwaysDay {
        return None;
    }
    Some(if is_day(hour) { Mark::Sun } else { Mark::Moon })
}

// ---- the bed (TD-5) -------------------------------------------------------------------------------------------------------

/// TD-5: the bed at home lets the player rest until morning or until night, and heals nothing. Morning is 07:00 (the day's band
/// begins, TD-3) and night 20:00 (the night band begins).
pub const MORNING_AT: u32 = 7 * 3600;
pub const NIGHT_AT: u32 = 20 * 3600;

/// What the bed offers now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    UntilMorning,
    UntilNight,
}

/// The one question the bed asks: in the day (07:00 to 20:00) it offers to rest until night, at night until morning. Only the game's own
/// clock can be rested through: under PC CLOCK the hour is the PC's and under ALWAYS DAY there is none, so the bed offers nothing.
pub fn bed_offer(mode: DayNight, day_time: u32) -> Option<Rest> {
    if !mode.runs_game_clock() {
        return None;
    }
    Some(if (MORNING_AT..NIGHT_AT).contains(&(day_time % DAY)) { Rest::UntilNight } else { Rest::UntilMorning })
}

/// The game's time after the rest: the next 20:00 or the next 07:00 (the offer is always for the next one, so no day is skipped).
pub fn rest_until(rest: Rest) -> u32 {
    match rest {
        Rest::UntilMorning => MORNING_AT,
        Rest::UntilNight => NIGHT_AT,
    }
}

// ---- the light ------------------------------------------------------------------------------------------------------------

/// The sun's illuminance in the game before the cycle (and at noon now), and the ambient light's brightness.
pub const SUN_ILLUMINANCE: f32 = 3400.;
pub const AMBIENT_BRIGHTNESS: f32 = 350.;
/// The moon's illuminance: a cool, weaker light (TD-6).
pub const MOON_ILLUMINANCE: f32 = 700.;
/// TD-8, the owner's guess to set from pictures (A-76): people, Pokémon, paths, doors and signs keep at least this part of their
/// daylight brightness at the darkest hour.
pub const FLOOR: f32 = 0.55;
/// How much of a directional light's illuminance reaches a surface, on average (a lit side's cosine): the same weights the
/// daylight sum uses, so that daylight is exactly the game's old light.
const FACING: f32 = 0.8;
/// The direct light's part of a surface's brightness for an illuminance (a directional light is lit / pi).
fn direct(illuminance: f32) -> f32 {
    illuminance / std::f32::consts::PI * FACING
}
/// What a surface is lit by at noon: the sun and the ambient light.
const DAYLIGHT: f32 = AMBIENT_BRIGHTNESS + SUN_ILLUMINANCE / std::f32::consts::PI * FACING;

/// The hours the sun is up: it rises at 06:00 and sets at 19:00, the middle of dawn and of dusk (TD-3, TD-6).
const SUNRISE: f32 = 6.;
const SUNSET: f32 = 19.;
/// How high the sun and the moon climb (radians): the sun's is the old fixed sun's own height (24 above the ground, 14.1 across).
const SUN_PEAK: f32 = 1.038;
const MOON_PEAK: f32 = 0.87;
/// The lowest a body is drawn above the ground, so shadows are long and never flat.
const LOWEST: f32 = 0.07;
/// The direction round the compass (angle in the ground plane, x east, z south) of the sun at the top of its path, as the old fixed
/// sun stood, and how far the path swings over the whole day (150 degrees: it rises toward the east-south-east and sets toward the west-north-west).
const NOON_AZIMUTH: f32 = 2.356_194_5;
const SWING: f32 = 2.618;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Where a body on its path stands: `t` is how far along it is (0 rising, 1 setting).
fn on_path(t: f32, peak: f32) -> ([f32; 3], f32) {
    let t = t.clamp(0., 1.);
    let elevation = (peak * (std::f32::consts::PI * t).sin()).max(LOWEST);
    let azimuth = NOON_AZIMUTH + SWING * (t - 0.5);
    let flat = elevation.cos();
    ([flat * azimuth.cos(), elevation.sin(), flat * azimuth.sin()], elevation)
}

/// How much of the sun's direct light there is (0 to 1): it comes in over the morning and goes over the evening.
pub fn sun_amount(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.);
    smooth(SUNRISE, SUNRISE + 1.5, h) * (1. - smooth(SUNSET - 1.5, SUNSET, h))
}
/// How much of the moon's (0 to 1): the evening after the sun has gone, and the night until dawn.
pub fn moon_amount(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.);
    if h >= 12. { smooth(SUNSET, SUNSET + 1.5, h) } else { 1. - smooth(4.5, SUNRISE, h) }
}
/// D-562: the colour of the light that fills a room's way out: warm by day, dim blue at night, between across dawn and dusk.
pub fn exit_light(hour: f32) -> [f32; 3] {
    const DAY: [f32; 3] = [1., 0.93, 0.72];
    const NIGHT: [f32; 3] = [0.10, 0.14, 0.30];
    let t = daylight(hour);
    [0, 1, 2].map(|i| NIGHT[i] + (DAY[i] - NIGHT[i]) * t)
}
/// How much the day's own light is on (0 to 1): the bands of TD-3, dawn 5 to 7 in, dusk 18 to 20 out.
fn daylight(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.);
    smooth(5., 7., h) * (1. - smooth(18., 20., h))
}

/// The sky's colours through the day: (hour, sky, haze, the cloud dome's tint). The day's own are the game's colours before the
/// cycle (FIELD_SKY, the haze of presentation.rs `map_light`, an untinted dome). Pale at dawn, blue, orange at dusk, deep blue at
/// night (TD-7); the haze takes the sky's colour at each hour.
/// The day's own sky (the game's FIELD_SKY, 137 201 225) and haze (170 214 235), the same numbers the game had before the cycle.
pub const DAY_SKY: [f32; 3] = [137. / 255., 201. / 255., 225. / 255.];
pub const DAY_HAZE: [f32; 3] = [170. / 255., 214. / 255., 235. / 255.];
const KEYS: [(f32, [f32; 3], [f32; 3], [f32; 3]); 10] = [
    (0., [0.02, 0.03, 0.09], [0.04, 0.06, 0.14], [0.10, 0.14, 0.34]),
    (4.5, [0.02, 0.03, 0.09], [0.04, 0.06, 0.14], [0.10, 0.14, 0.34]),
    (5.75, [0.62, 0.62, 0.80], [0.70, 0.68, 0.80], [0.80, 0.76, 0.96]),
    (7., DAY_SKY, DAY_HAZE, [1., 1., 1.]),
    (18., DAY_SKY, DAY_HAZE, [1., 1., 1.]),
    // Dusk starts at 18:00, and the blue has to reach the orange of 19:00 through a lilac and a rose: straight between the two the sky is a flat
    // grey-beige at 18:30 (0.73, 0.65, 0.59), which the 12-21 reel showed on the Sevii islands as no dusk at all.
    (18.3, [0.70, 0.60, 0.86], [0.76, 0.70, 0.90], [0.90, 0.78, 0.98]),
    (18.6, [0.92, 0.62, 0.62], [0.94, 0.72, 0.68], [1., 0.70, 0.62]),
    (19., [0.93, 0.52, 0.30], [0.95, 0.66, 0.46], [1., 0.62, 0.42]),
    (20., [0.25, 0.20, 0.42], [0.28, 0.24, 0.45], [0.38, 0.32, 0.62]),
    (21.5, [0.02, 0.03, 0.09], [0.04, 0.06, 0.14], [0.10, 0.14, 0.34]),
];
fn keyed(hour: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let h = hour.rem_euclid(24.);
    let last = KEYS[KEYS.len() - 1];
    if h >= last.0 {
        return (last.1, last.2, last.3);
    }
    let at = KEYS.iter().rposition(|k| k.0 <= h).unwrap_or(0);
    let (a, b) = (KEYS[at], KEYS[at + 1]);
    let t = (h - a.0) / (b.0 - a.0);
    (mix(a.1, b.1, t), mix(a.2, b.2, t), mix(a.3, b.3, t))
}

/// Everything the hour decides about the light and the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub hour: f32,
    /// Where the light that casts the shadows stands (the sun, or the moon at night), a unit vector from the ground to it.
    pub light_dir: [f32; 3],
    pub light_colour: [f32; 3],
    pub light_illuminance: f32,
    pub ambient_colour: [f32; 3],
    pub ambient_brightness: f32,
    /// What is drawn where the map has nothing, and the distance haze (TD-7).
    pub sky: [f32; 3],
    pub haze: [f32; 3],
    /// The cloud dome's tint, and the one number the dome and the models are both scaled by: the dome is drawn at this fraction of
    /// its daylight level, the lights at the level that gives the models this fraction of their daylight brightness (never under
    /// `FLOOR`), so the sky and the models dim together.
    pub dome_tint: [f32; 3],
    pub brightness: f32,
    /// The moon's night, not the sun's day.
    pub moon: bool,
    /// How much of the stars shows (TD-7, 0 to 1): none by day, fading in across dusk (18:30 to 20:30) and out across dawn (04:30 to
    /// 06:30). The dome shader draws them; they are not art.
    pub stars: f32,
}

/// How much of the evening's warmth is on the ambient light (0 to 1): it rises from 17:45 and is gone by 19:36, with the light of the sun going down. Without it the
/// ambient light stayed the day's white to 19:00 and the grass was day-green at 18:30 (the 12-21 reel's sevii-dusk), the sky orange and the ground not.
const DUSK_AMBIENT: [f32; 3] = [1., 0.80, 0.66];
fn dusk_amount(h: f32) -> f32 {
    smooth(17.75, 18.6, h) * (1. - smooth(18.8, 19.6, h))
}

/// The light of an hour (TD-6, TD-7, TD-8).
pub fn look_at(hour: f32) -> Look {
    let h = hour.rem_euclid(24.);
    let (sun, moon) = (sun_amount(h), moon_amount(h));
    let sun_up = (SUNRISE..SUNSET).contains(&h);
    // Which body casts the shadows: the sun between its rising and its setting, else the moon on its own path (19:00 to 06:00).
    let (dir, elevation) = if sun_up {
        on_path((h - SUNRISE) / (SUNSET - SUNRISE), SUN_PEAK)
    } else {
        let into = if h >= 12. { h - SUNSET } else { h + 24. - SUNSET };
        on_path(into / (24. - SUNSET + SUNRISE), MOON_PEAK)
    };
    let warm = mix([1., 0.60, 0.35], [1., 0.97, 0.9], smooth(0., 0.6, elevation));
    let cold = [0.62, 0.72, 1.];
    let colour = if sun_up { warm } else { cold };
    let illuminance = SUN_ILLUMINANCE * sun + MOON_ILLUMINANCE * moon;
    let glow = daylight(h);
    let brightness = FLOOR + (1. - FLOOR) * glow;
    // The ambient light makes up what the direct light leaves of the level the models are held to.
    let ambient = (brightness * DAYLIGHT - direct(illuminance)).clamp(200., 700.);
    let (sky, haze, dome_tint) = keyed(h);
    Look {
        hour: h,
        light_dir: dir,
        light_colour: colour,
        light_illuminance: illuminance,
        ambient_colour: mix(mix([0.62, 0.70, 1.], [1., 1., 1.], glow), DUSK_AMBIENT, dusk_amount(h) * 0.8),
        ambient_brightness: ambient,
        sky,
        haze,
        dome_tint,
        brightness,
        moon: !sun_up,
        stars: if h < 12. { 1. - smooth(4.5, 6.5, h) } else { smooth(18.5, 20.5, h) },
    }
}

/// The light the game had before the cycle, which ALWAYS DAY keeps exactly.
pub fn fixed_day() -> Look {
    look_at(NOON)
}

/// TD-10: rooms and caves are lit the same at every hour, by their own lamps: the day's light, white, whatever the hour.
pub fn indoors() -> Look {
    Look { light_colour: [1., 1., 1.], ..fixed_day() }
}

/// What a surface is lit by at this hour, against what it is lit by at noon (1.0): the number the floor of TD-8 holds above
/// `FLOOR` for the models, worked out from the same weights the lights are set by.
pub fn model_brightness(look: &Look) -> f32 {
    (look.ambient_brightness + direct(look.light_illuminance)) / DAYLIGHT
}

/// What the ground is lit by at this hour (its own light on a surface facing up: the ambient light and the direct light times the
/// cosine of its height), as a brightness, against what it is lit by at noon (1.0). The scene's ground, grass and paths are lit by the
/// lights themselves, whatever the floor.
pub fn ground_brightness(look: &Look) -> f32 {
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let lit = |l: &Look| luma(l.ambient_colour) * l.ambient_brightness + luma(l.light_colour) * l.light_illuminance / std::f32::consts::PI * l.light_dir[1].max(0.);
    lit(look) / lit(&look_at(NOON)).max(1.)
}

#[cfg(test)]
mod tests {
    /// The ground is lit warm at dusk: at 18:30 the ambient light has more red than blue (the reel showed day-green grass under an orange sky), and at noon and at
    /// 23:00 it is as it was (white, then cold).
    #[test]
    fn the_ambient_light_is_warm_at_dusk() {
        let a = look_at(18.5).ambient_colour;
        assert!(a[0] - a[2] >= 0.15, "not warm at 18:30: {a:?}");
        assert_eq!(look_at(12.).ambient_colour, [1., 1., 1.]);
        let night = look_at(23.).ambient_colour;
        assert!(night[2] > night[0] + 0.2, "night is cold: {night:?}");
    }

    /// The sky never goes grey between day and dusk (the 12-21 reel at 18:30: a flat pale grey sky): every sky colour from 18:00 to 19:00 keeps its colour,
    /// and it is warm (more red than blue) from 18:30 on.
    #[test]
    fn the_dusk_sky_is_never_grey() {
        let mut h = 18.0f32;
        while h <= 19.0 {
            let s = look_at(h).sky;
            let (hi, lo) = (s[0].max(s[1]).max(s[2]), s[0].min(s[1]).min(s[2]));
            assert!(hi - lo >= 0.15, "grey at {h}: {s:?}");
            if h >= 18.5 {
                assert!(s[0] > s[2], "not warm at {h}: {s:?}");
            }
            h += 0.05;
        }
    }

    use super::*;

    /// TD-2: an hour of play is one day; the clock keeps every frame's part and wraps at midnight.
    #[test]
    fn an_hour_of_play_is_a_day() {
        let (mut t, mut spare) = (NEW_GAME_AT, 0.);
        for _ in 0..(3600 * 60) {
            advance(&mut t, &mut spare, 1. / 60.);
        }
        let off = (i64::from(t) - i64::from(NEW_GAME_AT)).abs();
        assert!(off <= 60, "an hour of play at 60 frames a second comes round to ten again within a minute of game time: {t}");
        let (mut t, mut spare) = (DAY - 10, 0.);
        advance(&mut t, &mut spare, 1.);
        assert_eq!(t, 14, "midnight wraps: 24 game seconds in a second of play");
        let (mut t, mut spare) = (0, 0.);
        advance(&mut t, &mut spare, 600.);
        assert_eq!(t, 24, "a long pause counts as one second");
    }

    /// TD-2: about 40 minutes of light and 20 of night in the hour.
    #[test]
    fn forty_minutes_of_light_and_twenty_of_night() {
        let light: f32 = (0..3600).filter(|s| !matches!(phase(*s as f32 * 24. / 3600.), Phase::Night)).count() as f32 / 60.;
        assert!((36. ..=43.).contains(&light), "{light} minutes of dawn, day and dusk");
    }

    /// TD-3 and TD-4: the bands, and the hour each way of keeping time reads; ALWAYS DAY never moves.
    #[test]
    fn the_bands_and_the_hour_of_each_setting() {
        assert_eq!([4.99, 5., 6.9, 7., 17.9, 18., 19.9, 20., 0.].map(phase), [Phase::Night, Phase::Dawn, Phase::Dawn, Phase::Day, Phase::Day, Phase::Dusk, Phase::Dusk, Phase::Night, Phase::Night]);
        assert_eq!(hour(DayNight::GameTime, NEW_GAME_AT, 3 * 3600), 10.);
        assert_eq!(hour(DayNight::PcClock, NEW_GAME_AT, 3 * 3600), 3.);
        for game in [0, NEW_GAME_AT, 23 * 3600] {
            assert_eq!(hour(DayNight::AlwaysDay, game, 3 * 3600), NOON);
        }
        // TD-13: ALWAYS DAY under Modern gives the rules the PC's hour; under FireRed original there are no such rules to read.
        assert_eq!(rules_hour(DayNight::AlwaysDay, true, NEW_GAME_AT, 3 * 3600), 3.);
        assert_eq!(rules_hour(DayNight::GameTime, true, NEW_GAME_AT, 3 * 3600), 10.);
        let mut mode = DayNight::GameTime;
        for _ in 0..3 {
            assert_eq!(mode.next().previous(), mode);
            mode = mode.next();
        }
        assert_eq!(mode, DayNight::GameTime);
    }

    /// The old fixed light is what ALWAYS DAY and the middle of the day give, to the number.
    #[test]
    fn midday_is_the_light_the_game_had() {
        let day = fixed_day();
        let old = [-10_f32, 24., 10.];
        let len = (old[0] * old[0] + old[1] * old[1] + old[2] * old[2]).sqrt();
        for i in 0..3 {
            assert!((day.light_dir[i] - old[i] / len).abs() < 0.01, "axis {i}: {:?}", day.light_dir);
        }
        assert_eq!(day.light_illuminance, 3400.);
        assert!((day.ambient_brightness - 350.).abs() < 0.01 && (day.brightness - 1.).abs() < 1e-6);
        assert_eq!(day.sky, DAY_SKY);
        assert!((day.light_colour[0] - 1.).abs() < 1e-6 && (day.light_colour[1] - 0.97).abs() < 0.01 && (day.light_colour[2] - 0.9).abs() < 0.01);
        assert_eq!(day.dome_tint, [1., 1., 1.]);
        assert_eq!(look_at(14.).sky, day.sky, "the whole day is that sky");
        assert_eq!(indoors().light_colour, [1., 1., 1.]);
        assert_eq!(indoors().ambient_brightness, day.ambient_brightness, "a room is the same at every hour");
    }

    /// TD-6: the sun rises in the east, stands to the south at noon and sets in the west; its shadows are longest at the ends of the
    /// day; its light is warm at the ends and the moon's is cool and weaker.
    #[test]
    fn the_sun_crosses_the_sky() {
        let (dawn, noon, dusk) = (look_at(6.2), look_at(12.5), look_at(18.8));
        assert!(dawn.light_dir[0] > 0.3, "east at dawn: {:?}", dawn.light_dir);
        assert!(dusk.light_dir[0] < -0.3, "west at dusk: {:?}", dusk.light_dir);
        assert!(noon.light_dir[1] > dawn.light_dir[1] && noon.light_dir[1] > dusk.light_dir[1], "highest at noon");
        assert!(dawn.light_dir[1] < 0.3 && dusk.light_dir[1] < 0.3, "low at the ends: long shadows");
        let n = |l: &Look| l.light_dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        for h in 0..96 {
            assert!((n(&look_at(h as f32 / 4.)) - 1.).abs() < 1e-4, "a unit vector at {h}");
        }
        assert!(dusk.light_colour[2] < noon.light_colour[2] - 0.2, "warm at dusk");
        let night = look_at(1.);
        assert!(night.moon && night.light_colour[2] > night.light_colour[0], "a cool moon");
        assert!(night.light_illuminance < 0.25 * noon.light_illuminance, "a weaker one");
        assert!(look_at(12.).light_illuminance == 3400. && !look_at(12.).moon);
    }

    /// TD-8: at no hour are the models lit under the floor; and the light never jumps from one minute to the next.
    #[test]
    fn night_stays_readable_and_the_light_never_jumps() {
        let mut worst = f32::MAX;
        let mut last = look_at(0.);
        for m in 1..=1440 {
            let look = look_at(m as f32 / 60.);
            let b = model_brightness(&look);
            worst = worst.min(b);
            assert!(b >= FLOOR - 0.02, "{} models at {b} of their daylight", look.hour);
            assert!((look.brightness - last.brightness).abs() < 0.02, "brightness jumps at {}", look.hour);
            assert!((look.light_illuminance - last.light_illuminance).abs() < 200., "light jumps at {}", look.hour);
            assert!((look.ambient_brightness - last.ambient_brightness).abs() < 30., "ambient jumps at {}", look.hour);
            for i in 0..3 {
                assert!((look.sky[i] - last.sky[i]).abs() < 0.05 && (look.haze[i] - last.haze[i]).abs() < 0.05, "sky jumps at {}", look.hour);
            }
            last = look;
        }
        assert!(worst < 0.9, "night is darker than day: {worst}");
    }

    /// TD-7: pale at dawn, blue by day, orange at dusk, deep blue at night; the haze is the sky's colour at every hour.
    #[test]
    fn the_sky_runs_through_its_colours() {
        let (night, dawn, day, dusk) = (look_at(2.).sky, look_at(5.75).sky, look_at(12.).sky, look_at(19.).sky);
        let luma = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        assert!(luma(night) < 0.1 && night[2] > night[0], "deep blue: {night:?}");
        assert!(dusk[0] > dusk[2] + 0.4, "orange at dusk: {dusk:?}");
        assert!(day[2] > day[0] && luma(day) > 0.6);
        assert!(dawn[0] > night[0] && luma(dawn) > luma(night));
        for h in 0..24 {
            let look = look_at(h as f32);
            for i in 0..3 {
                assert!((look.haze[i] - look.sky[i]).abs() < 0.2, "the haze takes the sky's colour at {h}");
            }
        }
    }

    /// TD-7: no stars by day, all of them at midnight, fading in across dusk and out across dawn.
    #[test]
    fn the_stars_come_out_at_dusk_and_go_at_dawn() {
        assert_eq!([6.5, 12., 18.5].map(|h| look_at(h).stars), [0., 0., 0.]);
        assert_eq!([20.5, 23., 0., 3., 4.5].map(|h| look_at(h).stars), [1., 1., 1., 1., 1.]);
        let (a, b, c) = (look_at(19.).stars, look_at(19.5).stars, look_at(20.).stars);
        assert!(0. < a && a < b && b < c && c < 1., "{a} {b} {c}");
        assert!(look_at(5.).stars > look_at(5.5).stars && look_at(5.5).stars > 0.);
    }

    /// TD-14: the mark is the sun between its rising and setting, the moon after, nothing under ALWAYS DAY.
    #[test]
    fn the_mark_is_a_sun_by_day_and_a_moon_at_night() {
        assert_eq!([5.9, 6., 12.5, 18.9, 19., 23., 0.].map(|h| mark(DayNight::GameTime, h)), [Some(Mark::Moon), Some(Mark::Sun), Some(Mark::Sun), Some(Mark::Sun), Some(Mark::Moon), Some(Mark::Moon), Some(Mark::Moon)]);
        assert_eq!(mark(DayNight::PcClock, 12.), Some(Mark::Sun));
        assert_eq!(mark(DayNight::AlwaysDay, 2.), None);
    }

    /// TD-5: the bed offers night in the day and morning at night, and only under GAME TIME; the rest lands on 20:00 or 07:00.
    #[test]
    fn the_bed_offers_the_next_night_or_morning() {
        assert_eq!(bed_offer(DayNight::GameTime, NEW_GAME_AT), Some(Rest::UntilNight));
        assert_eq!(bed_offer(DayNight::GameTime, 7 * 3600), Some(Rest::UntilNight));
        assert_eq!(bed_offer(DayNight::GameTime, 20 * 3600 - 1), Some(Rest::UntilNight));
        assert_eq!(bed_offer(DayNight::GameTime, 20 * 3600), Some(Rest::UntilMorning));
        assert_eq!(bed_offer(DayNight::GameTime, 3 * 3600), Some(Rest::UntilMorning));
        assert_eq!(bed_offer(DayNight::PcClock, NEW_GAME_AT), None);
        assert_eq!(bed_offer(DayNight::AlwaysDay, 3 * 3600), None);
        assert_eq!((phase(rest_until(Rest::UntilNight) as f32 / 3600.), phase(rest_until(Rest::UntilMorning) as f32 / 3600.)), (Phase::Night, Phase::Day));
    }

    /// The setting's names and the save's spelling.
    #[test]
    fn the_setting_is_saved_by_name() {
        assert_eq!(serde_json::to_string(&DayNight::PcClock).unwrap(), "\"pc_clock\"");
        assert_eq!(serde_json::from_str::<DayNight>("\"always_day\"").unwrap(), DayNight::AlwaysDay);
        assert_eq!(DayNight::GameTime.label(), "GAME TIME");
        assert!(DayNight::GameTime.runs_game_clock() && !DayNight::PcClock.runs_game_clock() && !DayNight::AlwaysDay.runs_game_clock());
    }

    /// D-562: the light in a way out is warm and bright by day, dim and blue at night, and eases between across dawn and dusk.
    #[test]
    fn the_light_in_a_way_out_follows_the_hour() {
        let (noon, night, dusk) = (exit_light(12.), exit_light(0.), exit_light(19.));
        assert!(noon[0] > 0.95 && noon[0] > noon[2], "warm by day: {noon:?}");
        assert!(night[2] > night[0] && night[0] < 0.2, "dim blue at night: {night:?}");
        assert!(dusk[0] < noon[0] && dusk[0] > night[0], "between at dusk: {dusk:?}");
    }
}

/// The light of a made zone's room.
pub fn room_light(look: Look) -> Look {
    // Ours, a first setting, not Let's Go's: its lights are white and give no strength; the split is the one that leaves a turned face its colour and a soft shadow.
    let lit = look.ambient_brightness + direct(look.light_illuminance);
    let ambient = ROOM_EVEN * lit;
    Look { ambient_brightness: ambient, light_illuminance: (lit - ambient) * std::f32::consts::PI / FACING, ..look }
}

/// How much of a made room's light reaches a face whatever way it is turned.
const ROOM_EVEN: f32 = 0.72;

#[cfg(test)]
mod room_light_tests {
    use super::*;

    /// BUG-11729a3a: Let's Go's rooms are bright and even, with a small soft shadow; ours had nearly black side walls. Most of a made
    /// room's light reaches every face, and a floor is as bright as it was.
    #[test]
    fn a_made_rooms_light_is_even_and_as_bright() {
        let (before, room) = (indoors(), room_light(indoors()));
        assert!((model_brightness(&room) - model_brightness(&before)).abs() < 0.01, "a floor keeps its brightness");
        let away = room.ambient_brightness / (room.ambient_brightness + direct(room.light_illuminance));
        assert!((0.65..0.8).contains(&away), "a face turned from the lamp keeps most of it, and a shadow still shows: {away}");
    }
}

/// The share of full light a cave is drawn at: measured on Let's Go's own captures of Mt. Moon 1F and B2F (no file of its gives it).
pub const CAVE_LEVEL: f32 = 0.3;

/// The level of a dim cave under its black haze (haze.json: clear to 8 cells of depth, black at 19, the picture's top edge at
/// 18): the haze takes a third at RED's depth, 11.8 cells, so he is lit 0.295, as CAVE_LEVEL lit him, the floor before him lighter
/// and the floor behind him darker, as Let's Go's caves are (BUG-5e1a7c86, D-2352).
pub const CAVE_CLEAR: f32 = 0.45;

/// The share of full light of a place: `said` is its zone file's `light_level`, which marks a dim place (the amount is the game's,
/// `cave_level`, which the reader of the zone file lays over it),
/// and `closed_over` is whether it lies under a roof or under the ground (a cave zone under the open sky is not dimmed). `hazed`:
/// the zone's black haze is on the camera now.
pub fn place_level(said: Option<f32>, closed_over: bool, on_arena: bool, hazed: bool) -> f32 {
    // (a battle on an arena of its own is lit as every arena is; one fought on the map keeps the map's light)
    if on_arena || !closed_over || !said.is_some_and(|level| level < 1.) {
        1.
    } else if hazed {
        CAVE_CLEAR
    } else {
        said.unwrap_or(CAVE_LEVEL).max(CAVE_LEVEL)
    }
}

/// CERULEAN CAVE's own, measured on Let's Go's stills (BUG-5e1a7ca6): under its blue haze 0.3 left its floor half as light as theirs.
const CERULEAN_LEVEL: f32 = 0.75;

/// The share of full light a dimmed place is drawn at, by its zone: each cave's as measured on Let's Go's own pictures, MT. MOON's
/// for one not measured.
pub fn cave_level(zone: &str) -> f32 {
    if zone.starts_with("t004d01") {
        CERULEAN_LEVEL
    } else if zone.starts_with("r011d01") {
        1. // DIGLETT'S CAVE: the ground under its sand haze is as light as daylight (BUG-5e1a7c88)
    } else {
        CAVE_LEVEL
    }
}

#[cfg(test)]
mod place_tests {
    /// BUG-5e1a7ca6: CERULEAN CAVE's three floors under their haze are as light as Let's Go's (second reader 12-31 18:10, the floor's
    /// light at depths 10, 11.8, 14 and 16), reckoned by depth (D-2354); the other dim places keep theirs.
    #[test]
    fn cerulean_cave_s_floor_is_as_light_as_lets_gos() {
        use super::{cave_level, place_level, CAVE_LEVEL};
        let rows: serde_json::Value = serde_json::from_str(include_str!("../tools/letsgo/world/haze.json")).expect("the haze rows");
        // (ours at 0.3 of full, where no haze lies yet: depth 10, measured on program 127)
        const FLOOR_AT_CAVE_LEVEL: f32 = 0.042;
        for zone in ["t004d0101", "t004d0102", "t004d0103"] {
            let level = place_level(Some(cave_level(zone)), true, false, false);
            let row = &rows["zones"][zone];
            let figure = |k: &str| row[k].as_f64().expect("a figure") as f32;
            let (near, far, density) = (figure("near"), figure("far"), figure("density"));
            let linear = |i: usize| (row["colour"][i].as_f64().expect("a colour") as f32 + 0.055).powf(2.4) / 1.055_f32.powf(2.4);
            let haze = 0.2126 * linear(0) + 0.7152 * linear(1) + 0.0722 * linear(2);
            for (depth, low, high) in [(10., 0.125, 0.131), (11.8, 0.141, 0.161), (14., 0.177, 0.189), (16., 0.204, 0.246)] {
                let k = ((depth - near) / ((far - near) / density)).clamp(0., 1.);
                let light = FLOOR_AT_CAVE_LEVEL / CAVE_LEVEL * level * (1. - k) + haze * k;
                assert!((low * 0.9..=high * 1.1).contains(&light), "{zone} at {depth}: {light}");
            }
        }
        // BUG-5e1a7c88: DIGLETT'S CAVE is at full light under a pale sand haze of light 0.19 or more (ours 0.032 at 0.3 with the haze off).
        for zone in ["r011d0101", "r011d0102", "r011d0103"] {
            assert_eq!(place_level(Some(cave_level(zone)), true, false, false), 1., "{zone}");
        }
        let row = &rows["zones"]["r011d0101"];
        let figure = |k: &str| row[k].as_f64().expect("a figure") as f32;
        let (near, far, density) = (figure("near"), figure("far"), figure("density"));
        let linear = |i: usize| (row["colour"][i].as_f64().expect("a colour") as f32 + 0.055).powf(2.4) / 1.055_f32.powf(2.4);
        let haze = 0.2126 * linear(0) + 0.7152 * linear(1) + 0.0722 * linear(2);
        assert!(haze >= 0.19, "the sand's own light: {haze}");
        for (depth, theirs) in [(10., 0.124), (11.8, 0.140), (14., 0.160), (15.2, 0.189)] {
            let k = ((depth - near) / ((far - near) / density)).clamp(0., 1.);
            let light = 0.032 / CAVE_LEVEL * (1. - k) + haze * k;
            assert!((theirs * 0.9..=theirs * 1.1).contains(&light), "DIGLETT'S CAVE at {depth}: {light} against {theirs}");
        }
        for zone in ["r020d0101", "tanoby_key", "navel_rock_1f", "dotted_hole_1f", "r004d0101"] {
            assert_eq!(cave_level(zone), CAVE_LEVEL, "{zone}");
        }
        assert_eq!(place_level(Some(cave_level("t004d0101")), false, false, false), 1., "under the sky");
    }

    #[test]
    fn a_cave_s_level_is_the_games_number() {
        use super::{place_level, CAVE_CLEAR, CAVE_LEVEL};
        assert_eq!(place_level(Some(0.3), true, false, false), CAVE_LEVEL);
        assert_eq!(place_level(Some(0.05), true, false, false), CAVE_LEVEL);      // the file's amount is not used
        // (under the black haze the light at RED's depth along the view, 11.8 cells, is as good as CAVE_LEVEL's: the haze runs from 8 to 19)
        assert_eq!(place_level(Some(0.3), true, false, true), CAVE_CLEAR);
        assert!((CAVE_CLEAR * (19.0 - 11.8) / (19.0 - 8.0) - 0.295).abs() < 0.001 && (0.295 - CAVE_LEVEL).abs() < 0.01);
        for hazed in [false, true] {
            assert_eq!([place_level(Some(0.3), false, false, hazed), place_level(None, true, false, hazed), place_level(Some(1.0), true, false, hazed), place_level(Some(0.3), true, true, hazed)], [1.0; 4]);
        }
    }
}
