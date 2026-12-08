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

/// What the shade leaves of a surface's displayed colour: the table keeps 208/256 of every channel (`shade_channel(c)` is `c * 208 / 256`).
pub const SHADE_OF_COLOUR: f32 = 208. / 256.;

/// The scene's light that gives surfaces `SHADE_OF_COLOUR` of their displayed colour: the picture is drawn in sRGB (a channel is light to the
/// power of 1/2.2), so the light is the colour's share to the power of 2.2.
pub fn shade_light() -> f32 {
    SHADE_OF_COLOUR.powf(2.2)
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

/// The layer's `fogHScrollPosX`: the camera's sprite offset less the scroll, kept to a byte.
pub fn fog_pos_x(sprite_offset_x: i32, scroll: i32) -> i32 {
    (sprite_offset_x - scroll) & 0xFF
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

/// The weather the map is in now: the header's, unless a script has set another (`weather_set`, `setweather`'s kind: 0 is WEATHER_NONE).
pub fn current(header: &str, weather_set: Option<u16>) -> &str {
    match weather_set {
        Some(0) => NONE,
        _ => header,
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

    /// The shade is field_weather.c's own table: each channel keeps 208/256 (the three subtractions of a sixteenth, in 8.8), and no channel grows.
    #[test]
    fn the_shade_is_the_gamma_table_of_index_three() {
        assert_eq!((0..32).map(shade_channel).collect::<Vec<_>>(), (0..32u32).map(|c| (c * 208 / 256) as u8).collect::<Vec<_>>());
        assert_eq!((shade_channel(31), shade_channel(16), shade_channel(1)), (25, 13, 0));
        assert!((shade_light() - 0.6333).abs() < 0.001, "{}", shade_light());
    }

    /// The fog layer's places: five columns that wrap together every 320 pixels, rows that wrap at 256, as FogHorizontalSpriteCallback puts them.
    #[test]
    fn the_fog_sprites_wrap_as_the_callback_puts_them() {
        assert_eq!((0..FOG_COLUMNS).map(|c| fog_left(0, c)).collect::<Vec<_>>(), [0, 64, 128, 192, -64]);
        assert_eq!((0..FOG_COLUMNS).map(|c| fog_left(100, c)).collect::<Vec<_>>(), [100, 164, 228, -28, 36]);
        assert_eq!(fog_pos_x(-5, 3), 248);
        assert_eq!(fog_pos_x(10, 20), 246);
        assert_eq!((0..FOG_ROWS).map(|r| fog_top(0, r)).collect::<Vec<_>>(), [0, 64, 128, -64]);
        assert_eq!((0..FOG_ROWS).map(|r| fog_top(32, r)).collect::<Vec<_>>(), [32, 96, 160, -32]);
        assert_eq!(FOG_BLEND, (12, 8));
    }
}
