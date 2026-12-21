//! The cries of the screens (AUDIO-CENSUS must-fix 12): FireRed's Summary cries as a Pokemon's page comes up and as the next or previous one is looked at (pokemon_summary_screen.c
//! 5180-5187, PokeSum_TryPlayMonCry: not an egg; the weak cry when ShouldPlayNormalMonCry says so, as at a send-out), and its POKeDEX page cries as it opens, on the next and previous
//! kind, and on START (pokedex_screen.c 1758, 1934, 3303, 3421: PlayCry_NormalNoDucking at CRY_VOLUME_RS). The decisions are plain functions of what the screen shows; the two
//! systems read the screens and ask the sound player.
use bevy::prelude::*;
use firered_native_prototype::sound::CryMode;

/// What the Summary shows: the kind, whether it is an egg, HP, the HP total and the status word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    pub species: u16,
    pub egg: bool,
    pub hp: u16,
    pub max: u16,
    pub status: u32,
}

/// The cry of the Summary this frame, if one is due: when the Summary comes up, and when its Pokemon changes (up or down in the team); not on a change of page, and none for an egg.
/// `last` is the Pokemon (its place in the team) the Summary showed the frame before, None while it was not up.
pub(super) fn summary_cry(last: &mut Option<usize>, up: bool, cursor: usize, shown: Option<Shown>) -> Option<(u16, CryMode)> {
    let _ = (last, up, cursor, shown);
    None
}

/// What the POKeDEX shows: open, the tab (the list, FOUND HERE, AREA), the highlighted place, and the kind there when it is seen or caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) struct DexView {
    pub open: bool,
    pub tab: usize,
    pub cursor: usize,
    pub species: Option<u16>,
}

/// The cry of the POKeDEX this frame, if one is due: when a seen kind's page comes up, when the highlighted kind changes on a page that shows one, and when `replay` (START) asks
/// for it again. FOUND HERE shows no kind and is silent. `last` is what the screen showed the frame before.
pub(super) fn dex_cry(last: &mut Option<DexView>, now: DexView, replay: bool) -> Option<u16> {
    let _ = (last, now, replay);
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIKACHU: u16 = 25;
    fn mon(hp: u16, max: u16, status: u32) -> Option<Shown> {
        Some(Shown { species: PIKACHU, egg: false, hp, max, status })
    }

    /// The Summary comes up: the cry of the Pokemon, the normal one when it is well; the weak one when it is hurt or has a status (the same rule as a send-out).
    #[test]
    fn the_summary_cries_as_it_comes_up_and_weakly_when_the_pokemon_is_hurt() {
        let mut last = None;
        assert_eq!(summary_cry(&mut last, false, 0, mon(20, 20, 0)), None, "not up: nothing");
        assert_eq!(summary_cry(&mut last, true, 0, mon(20, 20, 0)), Some((PIKACHU, CryMode::Normal)));
        let mut last = None;
        assert_eq!(summary_cry(&mut last, true, 0, mon(5, 20, 0)), Some((PIKACHU, CryMode::Weak)), "a red bar");
        let mut last = None;
        assert_eq!(summary_cry(&mut last, true, 0, mon(20, 20, 1 << 3)), Some((PIKACHU, CryMode::Weak)), "a status");
    }

    /// It stays quiet while the same Pokemon is looked at (a page turned, the next frames); another one up or down in the team cries; an egg never does; closing and coming up again cries again.
    #[test]
    fn the_summary_cries_again_for_another_pokemon_and_not_for_the_same_or_an_egg() {
        let mut last = None;
        assert!(summary_cry(&mut last, true, 0, mon(20, 20, 0)).is_some());
        assert_eq!(summary_cry(&mut last, true, 0, mon(20, 20, 0)), None, "the same one, a page turned");
        assert!(summary_cry(&mut last, true, 1, mon(20, 20, 0)).is_some(), "the next one");
        assert_eq!(summary_cry(&mut last, false, 1, None), None);
        assert!(summary_cry(&mut last, true, 1, mon(20, 20, 0)).is_some(), "up again");
        let egg = Some(Shown { species: PIKACHU, egg: true, hp: 10, max: 10, status: 0 });
        assert_eq!(summary_cry(&mut last, true, 2, egg), None, "an egg has no cry");
    }

    /// The POKeDEX: a seen kind's page coming up, the highlighted kind changing, and START each cry; FOUND HERE, an unseen kind and the screen closed are silent.
    #[test]
    fn the_pokedex_cries_for_the_kind_on_its_page_and_again_on_start() {
        let view = |open, tab, cursor, species| DexView { open, tab, cursor, species };
        let mut last = None;
        assert_eq!(dex_cry(&mut last, view(false, 0, 24, Some(25)), false), None);
        assert_eq!(dex_cry(&mut last, view(true, 0, 24, Some(25)), false), Some(25), "the page comes up");
        assert_eq!(dex_cry(&mut last, view(true, 0, 24, Some(25)), false), None, "the same kind");
        assert_eq!(dex_cry(&mut last, view(true, 0, 25, Some(26)), false), Some(26), "the next kind");
        assert_eq!(dex_cry(&mut last, view(true, 0, 26, None), false), None, "a kind not seen has none");
        assert_eq!(dex_cry(&mut last, view(true, 0, 25, Some(26)), true), Some(26), "START asks again");
        assert_eq!(dex_cry(&mut last, view(true, 1, 25, Some(26)), false), None, "FOUND HERE shows no kind");
        assert_eq!(dex_cry(&mut last, view(true, 2, 25, Some(26)), false), Some(26), "AREA is the kind's page again");
    }
}
