//! The field's weather (field_weather.c, the map header's `weather`): what FireRed really uses, and what each kind does here.
//!
//! The census of the pinned FireRed (every map.json header, every `setweather` in the scripts):
//!
//! | kind | maps | what it does |
//! |---|---|---|
//! | WEATHER_NONE | 333 | nothing |
//! | WEATHER_SUNNY | 66 | nothing a player sees (the sun is the game's own light) |
//! | WEATHER_SHADE | 7: Viridian Forest, Pokemon Mansion 1F 2F 3F B1F, Berry Forest, Navel Rock summit | the map is darker (gamma shift 3) |
//! | WEATHER_FOG_HORIZONTAL | 19: Pokemon Tower 3F to 7F, Lost Cave rooms 1 to 14 | a fog drifts across the screen |
//! | rain, sandstorm, ash, hail, thunderstorm | none | no map has them, and no script sets them |
//!
//! `setweather 0 / doweather` is called once, on Navel Rock's summit as HO-OH comes down: it clears the summit's shade.
//! FireRed starts a battle in the weather of the map only for rain and sandstorm (battle_util.c, ABILITYEFFECT_SWITCH_IN_WEATHER, which reads
//! GetCurrentWeather); no map has either, so no battle starts in weather (`battle_weather` is the rule, and the census test proves it never applies).

pub const NONE: &str = "WEATHER_NONE";
pub const SUNNY: &str = "WEATHER_SUNNY";
pub const SHADE: &str = "WEATHER_SHADE";
pub const FOG: &str = "WEATHER_FOG_HORIZONTAL";
/// How much of the map's light stays in the shade: FireRed's shade is the palette's gamma shift 3 of its 19 steps, about this fraction.
pub const SHADE_LIGHT: f32 = 0.78;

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
}
