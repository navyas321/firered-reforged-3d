//! The field's weather (field_weather.c, the map header's `weather`): what FireRed really uses, and what each kind does here.
//!
//! The census of the pinned FireRed (every map.json header, every `setweather` in the scripts):
//!
//! | kind | maps | what it does |
//! |---|---|---|
//! | WEATHER_NONE | 333 | nothing |
//! | WEATHER_SUNNY | 66 | nothing a player sees (the sun is the game's own light) |
//! | WEATHER_SHADE | 7: Viridian Forest, Pokemon Mansion 1F 2F 3F B1F, Berry Forest, Navel Rock summit | every colour of the map's palettes goes through gamma shift 3 (`shade_channel`) |
//! | WEATHER_FOG_HORIZONTAL | 19: Pokemon Tower 3F to 7F, Lost Cave rooms 1 to 14 | a layer of 20 fog sprites scrolls across the screen, alpha blended 12/16 over 8/16 (`fog_*`) |
//! | rain, sandstorm, ash, hail, thunderstorm | none | no map has them, and no script sets them |
//!
//! `setweather 0 / doweather` is called once, on Navel Rock's summit as HO-OH comes down: it clears the summit's shade.
//! FireRed starts a battle in the weather of the map only for rain and sandstorm (battle_util.c, ABILITYEFFECT_SWITCH_IN_WEATHER, which reads
//! GetCurrentWeather); no map has either, so no battle starts in weather (`battle_weather` is the rule, and the census test proves it never applies).

pub const NONE: &str = "WEATHER_NONE";
pub const SUNNY: &str = "WEATHER_SUNNY";
pub const SHADE: &str = "WEATHER_SHADE";
pub const FOG: &str = "WEATHER_FOG_HORIZONTAL";
/// WEATHER_SHADE's gamma index (UpdateWeatherGammaShift / SetWeather: `gammaIndex = 3`).
pub const SHADE_GAMMA_INDEX: u32 = 3;

/// One colour channel (0 to 31) of a normal palette through the shade: BuildGammaShiftTables (field_weather.c 261-326), first table, entry
/// `SHADE_GAMMA_INDEX - 1` (ApplyGammaShift, 449-451): the channel less a sixteenth of itself three times, in 8.8 fixed point.
pub fn shade_channel(c: u8) -> u8 {
    let (mut v4, v5) = (u32::from(c) << 8, (u32::from(c) << 8) / 16);
    for _ in 0..SHADE_GAMMA_INDEX {
        v4 = v4.wrapping_sub(v5) & 0xFFFF;
    }
    (v4 >> 8) as u8
}

/// BuildGammaShiftTables (field_weather.c 262-330): one entry of one gamma table, for a channel `c` (0 to 31). `alt` is the second table
/// (`altGammaShifts`, v0 == 1: v5 = 0, 285-289); the first (`gammaShifts`) takes a sixteenth of the channel per step. Entries 0 to 2 are the three
/// subtractions (291-295: for the alt table v5 is 0, so they are the channel itself); entries 3 to 18 climb toward 0x1f00 by a sixteenth of the
/// way each (296-326: below channel 12 each step gives back half of what it climbed past the third entry's value).
pub fn gamma_shift(alt: bool, entry: usize, c: u8) -> u8 {
    assert!(entry < 19 && c < 32, "gamma table entry {entry} channel {c}");
    let mut v4: u16 = u16::from(c) << 8;
    let v5: u16 = if alt { 0 } else { v4 / 16 };
    for e in 0..=2 {
        v4 = v4.wrapping_sub(v5);
        if e == entry {
            return (v4 >> 8) as u8;
        }
    }
    let v9 = v4;
    let v11 = ((0x1f00u32 - u32::from(v4)) >> 4) as u16;
    let mut value = 0;
    for _ in 3..=entry {
        v4 = v4.wrapping_add(v11);
        if c < 12 {
            let dunno = v4.wrapping_sub(v9) as i16;
            if dunno > 0 {
                v4 = v4.wrapping_sub((dunno as u16) >> 1);
            }
        }
        value = ((v4 >> 8) as u8).min(0x1f);
    }
    value
}

/// What a gamma table does to a displayed colour at gamma index `index`: ApplyGammaShift (field_weather.c 442-475) uses table entry
/// `index - 1`, and this game's weathers reach only 0 to 3 (SHADE's target; `Gamma` never passes it), the three subtraction entries. Entry
/// `e` of the normal table is `c * (256 - 16 * (e + 1)) / 256` of the channel `c` (291-295: v5 = v4 / 16 taken off e + 1 times), so index 3
/// keeps 208/256; the `>> 8` that follows only truncates to the GBA's 5-bit channel, which the game's colours do not have. The alt table,
/// which the object palettes use (sBasePaletteGammaTypes 93-125: GAMMA_ALT), takes off v5 = 0 (285-289): the channel itself, 1.
pub fn shade_factor_of(alt: bool, index: u32) -> f32 {
    assert!(index <= SHADE_GAMMA_INDEX, "gamma index {index}: this game's weathers reach 0 to {SHADE_GAMMA_INDEX}");
    if alt {
        return 1.;
    }
    (256 - 16 * index) as f32 / 256.
}

/// The normal table's factor (`shade_factor_of(false, index)`).
pub fn shade_factor(index: u32) -> f32 {
    shade_factor_of(false, index)
}

/// Which table a palette takes (sBasePaletteGammaTypes, field_weather.c 93-125, and the object palette slots of event_object_movement.h
/// 10-21). The map's own palettes (BG 0 to 12) are NORMAL; every object event's palette (the player, the four NPC slots and the special NPC)
/// is GAMMA_ALT. (The reflection palettes are NORMAL; this game draws no reflections.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    /// A map's tiles (the ground, buildings, trees, water, door mats): the normal table.
    World,
    /// An object event's own palette (the player, an NPC, the special NPC, a following Pokemon): the alt table.
    Actor,
}

impl Palette {
    pub fn table_is_alt(self) -> bool {
        matches!(self, Palette::Actor)
    }
}

/// UpdateWeatherGammaShift (field_weather.c 330-350): the palettes' gamma index steps one toward its target every `step_delay` frames: the
/// shade's own (Shade_InitVars: target 3, delay 20) when it goes towards the shade, and None_Init's (target 0, delay 0: a step every frame, so
/// the shade is gone in 3 frames) when a `setweather 0` / `doweather` clears it. On a map's own entry the shade is already at 3
/// (FadeInScreenWithWeather: `gammaIndex = 3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gamma {
    pub index: u32,
    pub target: u32,
    counter: u32,
    /// The `gammaStepDelay` the current weather's init set (Shade_InitVars 20, None_Init 0).
    delay: u32,
}

impl Gamma {
    /// Shade_InitVars's `gammaStepDelay`.
    pub const SHADE_STEP_DELAY: u32 = 20;
    /// None_Init's `gammaStepDelay`.
    pub const NONE_STEP_DELAY: u32 = 0;
    /// The state on entering a map: shade (3) or none (0), already there.
    pub fn entered(shaded: bool) -> Self {
        let n = if shaded { SHADE_GAMMA_INDEX } else { 0 };
        Self { index: n, target: n, counter: 0, delay: if shaded { Self::SHADE_STEP_DELAY } else { Self::NONE_STEP_DELAY } }
    }
    /// One frame: the target moves with the map's weather, and the index one step toward it when its time comes.
    pub fn frame(&mut self, shaded: bool) {
        let target = if shaded { SHADE_GAMMA_INDEX } else { 0 };
        if target != self.target {
            // A new weather's init (Shade_InitVars / None_Init) sets its target and delay, and the counter starts again (field_weather.c 228).
            self.target = target;
            self.delay = if shaded { Self::SHADE_STEP_DELAY } else { Self::NONE_STEP_DELAY };
            self.counter = 0;
        }
        if self.index == self.target {
            return;
        }
        self.counter += 1;
        if self.counter >= self.delay {
            self.counter = 0;
            if self.index < self.target {
                self.index += 1;
            } else {
                self.index -= 1;
            }
        }
    }
    /// What a world palette's colours are multiplied by now (the normal table).
    pub fn factor(&self) -> f32 {
        shade_factor(self.index)
    }
    /// The same for a palette of the given kind: an actor's is the alt table's (1 at every index this game reaches).
    pub fn factor_of(&self, palette: Palette) -> f32 {
        shade_factor_of(palette.table_is_alt(), self.index)
    }
}

/// The fog's blend: Weather_SetBlendCoeffs / Weather_SetTargetBlendCoeffs / Weather_UpdateBlend (field_weather.c 966-1013): BLDALPHA's `eva` (the
/// fog) and `evb` (what is behind it), in sixteenths, stepping toward the target on alternate updates, one update every `delay + 1` frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FogBlend {
    pub eva: u8,
    pub evb: u8,
    target: (u8, u8),
    delay: u32,
    frame_counter: u32,
    update_counter: u32,
}

impl Default for FogBlend {
    fn default() -> Self {
        Self { eva: 0, evb: 16, target: (0, 16), delay: 0, frame_counter: 0, update_counter: 0 }
    }
}

impl FogBlend {
    /// The delay both of the fog's fades use (FogHorizontal_Main and FogHorizontal_Finish: 3).
    pub const DELAY: u32 = 3;
    /// Weather_SetBlendCoeffs (966-973): the blend is this at once, and its target too.
    pub fn set(&mut self, eva: u8, evb: u8) {
        (self.eva, self.evb, self.target) = (eva, evb, (eva, evb));
    }
    /// Weather_SetTargetBlendCoeffs (975-982): the blend goes toward `target`, its counters from 0.
    pub fn aim(&mut self, target: (u8, u8), delay: u32) {
        (self.target, self.delay, self.frame_counter, self.update_counter) = (target, delay, 0, 0);
    }
    /// Weather_UpdateBlend (984-1013), one call: a step toward the target when its frame comes (eva on the odd updates, evb on the even
    /// ones); true once the blend is at its target.
    pub fn update(&mut self) -> bool {
        if (self.eva, self.evb) == self.target {
            return true;
        }
        self.frame_counter += 1;
        if self.frame_counter > self.delay {
            self.frame_counter = 0;
            self.update_counter += 1;
            let (value, goal) = if self.update_counter & 1 == 1 { (&mut self.eva, self.target.0) } else { (&mut self.evb, self.target.1) };
            if *value < goal {
                *value += 1;
            } else if *value > goal {
                *value -= 1;
            }
        }
        (self.eva, self.evb) == self.target
    }
}

/// The horizontal fog's part of the weather task (field_weather.c 222-243 Task_WeatherMain; field_weather_effects.c 1308-1384), one game frame
/// at a time:
/// - on a map's arrival (`entered`: StartWeather leaves no fog sprites, then ResumeMap's weather init runs `FogHorizontal_InitAll`) the fog is
///   made on the spot: InitVars, then FogHorizontal_Main over and over in the one frame until its blend is in, so the player arrives in the
///   full fog (12/16 over 8/16), the scroll moved on by those calls; a map without fog has no layer. Leaving a map is a new arrival: the fog
///   is gone with the old map, no fade.
/// - on the map, a script's `doweather` changes the weather asked for (SetNextWeather): from the fog, FogHorizontal_Finish fades it out
///   frame by frame and takes the sprites away; to the fog, its InitVars, then FogHorizontal_Main fades it in.
/// `fogHScrollOffset` goes on by one every 4 of these calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fog {
    pub blend: FogBlend,
    /// `fogHScrollOffset`.
    pub scroll: i32,
    scroll_counter: u32,
    /// `currWeather` and `nextWeather` are the fog.
    curr: bool,
    next: bool,
    init_step: u8,
    finish_step: u8,
    /// `fogHSpritesCreated`: the layer is there to draw.
    sprites: bool,
}

impl Fog {
    /// A map's arrival in `foggy` weather or not (FogHorizontal_InitAll, field_weather_effects.c 1323-1328, while `weatherGfxLoaded` is not set).
    pub fn entered(foggy: bool) -> Self {
        let mut f = Self { curr: foggy, next: foggy, ..Self::default() };
        if foggy {
            f.init_vars();
            while f.init_step < 2 {
                f.main();
            }
        }
        f
    }
    /// One frame of Task_WeatherMain for the fog, the weather asked for being the fog (`foggy`) or not.
    pub fn frame(&mut self, foggy: bool) {
        if foggy != self.next {
            // SetNextWeather (field_weather.c 174-188): the fog asked for again while it is still leaving starts its InitVars again.
            if foggy && self.curr {
                self.init_vars();
            }
            self.next = foggy;
            self.finish_step = 0;
        }
        if self.curr != self.next {
            // The weather in force finishes first (None_Finish, Shade_Finish and Sunny_Finish end at once), then the next one's InitVars.
            if !(self.curr && self.finish()) {
                if self.next {
                    self.init_vars();
                }
                self.curr = self.next;
            }
        } else if self.curr {
            self.main();
        }
    }
    /// The layer is drawn.
    pub fn shown(&self) -> bool {
        self.sprites
    }
    fn scroll_on(&mut self) {
        self.scroll_counter += 1;
        if self.scroll_counter > 3 {
            self.scroll_counter = 0;
            self.scroll += 1;
        }
    }
    /// FogHorizontal_InitVars (1308-1321).
    fn init_vars(&mut self) {
        self.init_step = 0;
        if !self.sprites {
            (self.scroll, self.scroll_counter) = (0, 0);
            self.blend.set(0, 16);
        }
    }
    /// FogHorizontal_Main (1330-1356).
    fn main(&mut self) {
        self.scroll_on();
        match self.init_step {
            0 => {
                self.sprites = true;
                self.blend.aim(FOG_BLEND, FogBlend::DELAY);
                self.init_step = 1;
            }
            1 => {
                if self.blend.update() {
                    self.init_step = 2;
                }
            }
            _ => {}
        }
    }
    /// FogHorizontal_Finish (1358-1384): true while it is still going.
    fn finish(&mut self) -> bool {
        self.scroll_on();
        match self.finish_step {
            0 => {
                self.blend.aim((0, 16), FogBlend::DELAY);
                self.finish_step = 1;
            }
            1 => {
                if self.blend.update() {
                    self.finish_step = 2;
                }
            }
            2 => {
                self.sprites = false;
                self.finish_step = 3;
            }
            _ => return false,
        }
        true
    }
}

/// The fog picture's texel (0 to 63 each way) at screen pixel `(x, y)` of FireRed's 240 by 160: the 20 sprites are 64 by 64 copies of one
/// picture on a lattice that starts at the layer's `pos_x` and the camera's `offset_y`, wrapping at 320 across and 256 down, which are whole
/// numbers of copies, so the picture repeats every 64 from there.
pub fn fog_texel(x: i32, y: i32, pos_x: i32, offset_y: i32) -> (i32, i32) {
    ((x - pos_x).rem_euclid(64), (y - (offset_y & 0xFF)).rem_euclid(64))
}

/// FogHorizontal_Main / Weather_SetTargetBlendCoeffs(12, 8, 3): the fog sprite shows 12/16 of itself over 8/16 of what is behind it.
pub const FOG_BLEND: (u8, u8) = (12, 8);
/// FogHorizontal_Main: the scroll goes on by one pixel every this many frames.
pub const FOG_SCROLL_FRAMES: u32 = 4;
/// NUM_FOG_HORIZONTAL_SPRITES: 5 columns of 64 by 64 sprites in 4 rows (CreateFogHorizontalSprites), the same picture each.
pub const FOG_COLUMNS: usize = 5;
pub const FOG_ROWS: usize = 4;

/// FogHorizontalSpriteCallback: the left edge (screen pixels of FireRed's 240 by 160) of the fog sprite in `column`, when the layer is
/// at `pos_x` (`fog_pos_x`): its centre `pos_x + 32 + column * 64`, taken round to the left once it passes 272 (the 320 pixels of five columns).
pub fn fog_left(pos_x: i32, column: usize) -> i32 {
    let mut centre = pos_x + 32 + column as i32 * 64;
    if centre >= 272 {
        centre -= 320;
    }
    centre - 32
}

/// The layer's `fogHScrollPosX`: the camera's sprite offset less the scroll, kept to a byte (`& 0xFF`). The offset is the player as he is
/// drawn, so between two of FireRed's pixels it is a part of one: the byte is kept the same way (a remainder of 256, never negative).
pub fn fog_pos_x(sprite_offset_x: f32, scroll: i32) -> f32 {
    (sprite_offset_x - scroll as f32).rem_euclid(256.)
}

/// The camera's y offset as FogHorizontalSpriteCallback takes it (`y2 = (u8)gSpriteCoordOffsetY`): kept to a byte as `fog_pos_x` is.
pub fn fog_offset_y(sprite_offset_y: f32) -> f32 {
    sprite_offset_y.rem_euclid(256.)
}

/// The top edge of the fog sprite in `row`, for the camera's sprite offset y (`y2 = (u8)gSpriteCoordOffsetY`): the OAM wraps at 256, so a sprite
/// that reaches past it shows again at the top.
pub fn fog_top(sprite_offset_y: i32, row: usize) -> i32 {
    let top = (row as i32 * 64 + (sprite_offset_y & 0xFF)) & 0xFF;
    if top >= 192 {
        top - 256
    } else {
        top
    }
}

/// TranslateWeatherNum (field_weather_util.c 68-91) for the kinds this game has (include/constants/weather.h: 0 NONE, 2 SUNNY, 6 FOG_HORIZONTAL,
/// 11 SHADE; the census above: no map and no script uses another). Any other number is a weather this game does not draw: an error that names
/// it, never a quiet WEATHER_NONE (FireRed's `default:`), so a script that asks for one is seen at once.
pub fn translate(kind: u16) -> Result<&'static str, String> {
    match kind {
        0 => Ok(NONE),
        2 => Ok(SUNNY),
        6 => Ok(FOG),
        11 => Ok(SHADE),
        k => Err(format!("weather {k} is not one this game draws (it has 0 NONE, 2 SUNNY, 6 FOG_HORIZONTAL, 11 SHADE)")),
    }
}

/// The weather the map is in now: the header's, unless a script has set another (`weather_set`, `setweather`'s kind, checked by `translate`
/// when it was set: one that does not translate stops here).
pub fn current(header: &str, weather_set: Option<u16>) -> &str {
    match weather_set {
        Some(k) => translate(k).unwrap_or_else(|e| panic!("the script weather in force: {e}")),
        None => header,
    }
}

/// The map is in the shade (the light of its forest, Mansion and summit is darker).
pub fn shaded(header: &str, weather_set: Option<u16>) -> bool {
    current(header, weather_set) == SHADE
}

/// A fog drifts across the map.
pub fn foggy(header: &str, weather_set: Option<u16>) -> bool {
    current(header, weather_set) == FOG
}

/// The weather a battle starts in on a map of this weather (battle_util.c: rain, thunderstorm, downpour start rain; sandstorm starts sandstorm).
pub fn battle_weather(header: &str) -> Option<&'static str> {
    match header {
        "WEATHER_RAIN" | "WEATHER_RAIN_THUNDERSTORM" | "WEATHER_DOWNPOUR" => Some("rain"),
        "WEATHER_SANDSTORM" => Some("sandstorm"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The census, from the made world: only these four kinds, on exactly these maps; so no battle starts in weather and nothing else needs building.
    #[test]
    fn firered_uses_four_weathers_and_only_shade_and_fog_change_the_look() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let mut seen = std::collections::BTreeMap::<&str, Vec<&str>>::new();
        for m in &world.maps {
            seen.entry(m.weather.as_str()).or_default().push(m.id.as_str());
        }
        let kinds: Vec<&str> = seen.keys().copied().collect();
        assert!(kinds.iter().all(|k| [NONE, SUNNY, SHADE, FOG].contains(k)), "a weather the census does not know: {kinds:?}");
        let shaded: Vec<&str> = seen.get(SHADE).cloned().unwrap_or_default();
        for want in ["viridian_forest", "pokemon_mansion", "navel_rock_summit", "berry_forest"] {
            assert!(shaded.iter().any(|m| m.contains(want)), "{want} is in the shade: {shaded:?}");
        }
        assert_eq!(shaded.len(), 7, "{shaded:?}");
        let fog = seen.get(FOG).cloned().unwrap_or_default();
        assert!(fog.iter().any(|m| m.contains("pokemon_tower")) && fog.iter().any(|m| m.contains("lost_cave")), "{fog:?}");
        assert_eq!(fog.len(), 19, "{fog:?}");
        assert!(world.maps.iter().all(|m| battle_weather(&m.weather).is_none()), "no map starts a battle in weather");
    }

    /// `setweather 0` clears the shade until the player leaves; a header that is not shade is never shaded; fog is read as the header says.
    #[test]
    fn a_script_can_clear_the_shade_and_nothing_else_is_shaded() {
        assert!(shaded(SHADE, None) && !shaded(SHADE, Some(0)));
        assert!(!shaded(SUNNY, None) && !shaded(NONE, None) && !shaded(FOG, None));
        assert!(foggy(FOG, None) && !foggy(SHADE, None));
        assert_eq!(battle_weather("WEATHER_RAIN"), Some("rain"));
        assert_eq!(battle_weather("WEATHER_SANDSTORM"), Some("sandstorm"));
        assert_eq!(battle_weather(SHADE), None);
    }

    /// The shade is field_weather.c's own table: each channel keeps 208/256 (the three subtractions of a sixteenth, in 8.8), and no channel grows;
    /// the gamma index steps toward the shade every 20 frames and away from it every frame (None_Init's delay 0), and a map is entered at its own.
    #[test]
    fn the_shade_is_the_gamma_table_of_index_three_and_clears_in_three_frames() {
        assert_eq!((0..32).map(shade_channel).collect::<Vec<_>>(), (0..32u32).map(|c| (c * 208 / 256) as u8).collect::<Vec<_>>());
        assert_eq!((shade_channel(31), shade_channel(16), shade_channel(1)), (25, 13, 0));
        assert_eq!((shade_factor(0), shade_factor(1), shade_factor(3)), (1., 240. / 256., 208. / 256.));
        let mut g = Gamma::entered(true);
        assert_eq!((g.index, g.factor()), (3, 208. / 256.));
        // HO-OH clears the summit's shade (setweather 0 / doweather: None_Init, delay 0): 3, 2, 1, 0, a step every frame.
        let seen: Vec<u32> = (0..5).map(|_| { g.frame(false); g.index }).collect();
        assert_eq!(seen, [2, 1, 0, 0, 0]);
        // Going into the shade is Shade_InitVars's: a step every 20 frames.
        let mut seen = vec![];
        for _ in 0..70 {
            g.frame(true);
            seen.push(g.index);
        }
        assert_eq!((seen[18], seen[19], seen[38], seen[39], seen[58], seen[59], seen[69]), (0, 1, 1, 2, 2, 3, 3));
        assert_eq!(Gamma::entered(false).factor(), 1.);
    }

    /// The alt table (field_weather.c 285-296) is the channel itself for its first three entries, so an object event's palette is not shaded
    /// at gamma index 3; the normal table is not. The ported tables agree with the factors before the 5-bit truncation, and entry 3 on climbs
    /// toward full (0x1f).
    #[test]
    fn the_alt_table_leaves_the_actors_unshaded_and_the_world_takes_the_normal_one() {
        for c in 0..32u8 {
            for e in 0..3 {
                assert_eq!(gamma_shift(true, e, c), c, "alt entry {e} channel {c}");
                assert_eq!(u32::from(gamma_shift(false, e, c)), u32::from(c) * (256 - 16 * (e as u32 + 1)) / 256, "normal entry {e} channel {c}");
            }
            assert_eq!(gamma_shift(false, 2, c), shade_channel(c));
            for e in 3..19 {
                assert!(gamma_shift(true, e, c) >= gamma_shift(true, e - 1, c) && gamma_shift(true, e, c) <= 0x1f, "alt entry {e} channel {c}");
            }
        }
        assert_eq!(gamma_shift(true, 18, 20), 0x1f, "a channel of 20 climbs to full at the last entry");
        let g = Gamma::entered(true);
        assert_eq!((g.factor_of(Palette::World), g.factor_of(Palette::Actor)), (208. / 256., 1.));
        // The factors are the tables' own entries before the truncation to 5 bits: floor(31 * factor) is the entry, for each of the 3 indexes.
        for index in 1..=SHADE_GAMMA_INDEX {
            for c in 0..32u8 {
                assert_eq!((f32::from(c) * shade_factor_of(false, index)).floor() as u8, gamma_shift(false, index as usize - 1, c));
                assert_eq!((f32::from(c) * shade_factor_of(true, index)).floor() as u8, gamma_shift(true, index as usize - 1, c));
            }
        }
    }

    /// A map's arrival: a fog map is entered in the full fog (FogHorizontal_InitAll runs FogHorizontal_Main in the one frame until its blend is
    /// in: one call to make the sprites, then 23 updates of 4 calls, eva on the odd ones (12 steps) and evb on the even ones (8 steps), so the
    /// scroll is 93 calls on: 23 and one); any other map has no layer, whatever the map before had.
    #[test]
    fn a_fog_map_is_entered_in_the_full_fog_and_left_at_once() {
        let f = Fog::entered(true);
        assert!(f.shown());
        assert_eq!(((f.blend.eva, f.blend.evb), f.scroll, f.scroll_counter), (FOG_BLEND, 23, 1));
        let mut on = f;
        on.frame(true);
        assert_eq!((on.blend.eva, on.blend.evb), FOG_BLEND, "it stays as it is on the map");
        assert!(!Fog::entered(false).shown());
        assert_eq!(Fog::entered(false), Fog::default());
    }

    /// On the map, `doweather` fades the fog: out by FogHorizontal_Finish (the target set in its first frame, then the 23 updates back, then the
    /// sprites taken away), in by InitVars then FogHorizontal_Main (the sprites and the target in the first frame, then the 23 updates).
    #[test]
    fn a_script_weather_fades_the_fog_out_and_in_on_the_map() {
        let mut f = Fog::entered(true);
        let mut frames = 0;
        while f.shown() {
            f.frame(false);
            frames += 1;
            assert!(frames < 500);
        }
        assert_eq!(frames, 1 + 23 * 4 + 1);
        assert_eq!((f.blend.eva, f.blend.evb), (0, 16));
        f.frame(false);
        assert!(!f.shown());
        // To the fog: the frame the weather changes is the old weather's finish and the fog's InitVars; then Main makes the sprites.
        f.frame(true);
        assert!(!f.shown());
        f.frame(true);
        assert!(f.shown() && (f.blend.eva, f.blend.evb) == (0, 16));
        let mut frames = 0;
        while (f.blend.eva, f.blend.evb) != FOG_BLEND {
            f.frame(true);
            frames += 1;
            assert!(frames < 500);
        }
        assert_eq!(frames, 23 * 4);
    }

    /// TranslateWeatherNum for the four kinds the game has; any other number is an error naming it, and a script weather in force that is
    /// not one of them stops the game rather than showing the header's.
    #[test]
    fn a_weather_number_is_one_of_the_four_or_an_error() {
        assert_eq!([0, 2, 6, 11].map(|k| translate(k).unwrap()), [NONE, SUNNY, FOG, SHADE]);
        for k in [1, 3, 4, 5, 7, 8, 9, 10, 12, 13, 14, 15, 20, 21, 255] {
            assert!(translate(k).unwrap_err().contains(&k.to_string()));
        }
        assert_eq!(current(SHADE, Some(6)), FOG);
        assert!(std::panic::catch_unwind(|| current(SHADE, Some(3)).len()).is_err());
    }

    /// The shader's lattice is the 20 sprites: for every screen pixel, the texel of the sprite that covers it (placed by the callback) is
    /// the texel `fog_texel` names.
    #[test]
    fn the_fog_lattice_is_where_the_twenty_sprites_are() {
        for (pos_x, offset_y) in [(0, 0), (100, 32), (255, 200), (37, -5)] {
            for y in (0..160).step_by(7) {
                for x in (0..240).step_by(5) {
                    let mut found = None;
                    for row in 0..FOG_ROWS {
                        for column in 0..FOG_COLUMNS {
                            let left = fog_left(pos_x, column);
                            let top = fog_top(offset_y, row);
                            if (left..left + 64).contains(&x) && (top..top + 64).contains(&y) {
                                found = Some((x - left, y - top));
                            }
                        }
                    }
                    assert_eq!(found, Some(fog_texel(x, y, pos_x, offset_y)), "({x}, {y}) at {pos_x}, {offset_y}");
                }
            }
        }
    }

    /// The fog layer's places: five columns that wrap together every 320 pixels, rows that wrap at 256, as FogHorizontalSpriteCallback puts them.
    #[test]
    fn the_fog_sprites_wrap_as_the_callback_puts_them() {
        assert_eq!((0..FOG_COLUMNS).map(|c| fog_left(0, c)).collect::<Vec<_>>(), [0, 64, 128, 192, -64]);
        assert_eq!((0..FOG_COLUMNS).map(|c| fog_left(100, c)).collect::<Vec<_>>(), [100, 164, 228, -28, 36]);
        assert_eq!(fog_pos_x(-5., 3), 248.);
        assert_eq!(fog_pos_x(10., 20), 246.);
        // Between two pixels as the player is drawn mid-step: the same byte, the part kept.
        assert_eq!(fog_pos_x(-5.5, 3), 247.5);
        assert_eq!((fog_offset_y(-16.25), fog_offset_y(300.)), (239.75, 44.));
        assert_eq!((0..FOG_ROWS).map(|r| fog_top(0, r)).collect::<Vec<_>>(), [0, 64, 128, -64]);
        assert_eq!((0..FOG_ROWS).map(|r| fog_top(32, r)).collect::<Vec<_>>(), [32, 96, 160, -32]);
        assert_eq!(FOG_BLEND, (12, 8));
    }
}
