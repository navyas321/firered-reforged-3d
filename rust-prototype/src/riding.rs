//! Riding a Pokemon in the field (design 0.13.0 RD-2 to RD-5, RD-8; step R6): FireRed's bicycle rules for Let's Go's look.
//!
//! FireRed's own lines this stands on (all read at the pinned decomp):
//! - bike.c GetOnOffBike: the BICYCLE (or the RIDE entry) toggles the avatar between on foot and on the bike; the bike song
//!   starts only where Overworld_MusicCanOverrideMapMusic allows (not Victory Road, Route 23, the Indigo Plateau);
//! - item_use.c FieldUseFunc_Bike: allowed only where the map's header says `allow_cycling` (Overworld_IsBikingAllowed) and
//!   the tile does not forbid it (IsBikingDisallowedByPlayer: MB_RUNNING_DISALLOWED); otherwise "OAK: {PLAYER}! This isn't
//!   the time to use that!" (gText_OakForbidsUseOfItemHere);
//! - overworld.c GetAdjustedInitialTransitionFlags: a warp into a map that does not allow cycling puts the player on foot;
//! - bike.c BikeTransition_MoveDirection: the bike moves with PlayerWalkFast (MOVE_SPEED_FAST_2, six ticks a tile), a ledge is
//!   jumped as on foot (PlayerJumpLedge);
//! - wild_encounter.c DoWildEncounterRateTest: the encounter rate is 80 percent while on the bike (encounter.rs `cycling`);
//! - a battle leaves the avatar's flags alone, so he is on the bike again after it: the mount stays set through a battle and
//!   is only not drawn there;
//! - a script's applymovement on the player keeps the bike flags: only some scripts (ForcePlayerOntoBike, surfing, stairs)
//!   change them, so a scripted walk does not get him off here either.
//! The speed a kind moves at comes from the ride-walk speed its pack carries (riding.json's one line, `fast_line_mps`).
use serde::Deserialize;

#[derive(Deserialize)]
struct Rules {
    fast_line_mps: f32,
    bicycle_ticks: u8,
    run_ticks: u8,
    no_song_on: Vec<String>,
}

fn rules() -> &'static Rules {
    static RULES: std::sync::OnceLock<Rules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../riding.json")).expect("riding.json"))
}

/// The Pokemon the player is riding (the avatar's state in FireRed's terms: the bike's flag).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mount {
    /// The kind's species number (FireRed's).
    pub species: u16,
    /// It moves at FireRed's bicycle speed (else at the run's).
    pub fast: bool,
}

impl Mount {
    /// A mount of `species` whose ride-walk speed (metres a second at the size it was made, from the importer) is `speed_mps`.
    pub fn new(species: u16, speed_mps: f32) -> Self {
        Self { species, fast: speed_mps.is_finite() && speed_mps >= rules().fast_line_mps }
    }
    /// Ticks a tile takes: six at the bicycle's speed, eight at the run's.
    pub fn ticks_per_tile(self) -> u8 {
        if self.fast { rules().bicycle_ticks } else { rules().run_ticks }
    }
}

/// The song FireRed plays on the bike may not replace the map's on these maps (Overworld_MusicCanOverrideMapMusic).
pub fn bike_song_allowed(map: &str) -> bool {
    !rules().no_song_on.iter().any(|m| map.starts_with(m.as_str()))
}

/// Whether RED is drawn on his mount: not in a battle (it starts with RED off and the mount away; FireRed's avatar flags are
/// untouched by a battle, so he is on again after it, with no further step).
pub fn rider_shown(mounted: bool, battle_active: bool) -> bool {
    mounted && !battle_active
}

/// The speed line, metres a second (riding.json).
pub fn fast_line_mps() -> f32 {
    rules().fast_line_mps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_line_sorts_kinds_into_firered_s_two_speeds() {
        // Let's Go's own ride-walk speeds: ARCANINE 8.0, MACHAMP 6.0 (on the line), STARMIE 4.2, SNORLAX 4.0.
        assert_eq!(Mount::new(59, 8.0).ticks_per_tile(), 6);
        assert_eq!(Mount::new(68, 6.0).ticks_per_tile(), 6, "at the line is fast");
        assert_eq!(Mount::new(121, 4.2).ticks_per_tile(), 8);
        assert_eq!(Mount::new(143, 4.0).ticks_per_tile(), 8);
        assert_eq!(Mount::new(1, f32::NAN).ticks_per_tile(), 8, "no usable speed: the run's");
        assert!(!bike_song_allowed("route23") && !bike_song_allowed("victory_road_1f") && bike_song_allowed("route1"));
    }
}
