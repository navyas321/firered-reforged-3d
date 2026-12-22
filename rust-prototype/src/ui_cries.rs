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
pub(super) fn summary_cry(last: &mut Option<(usize, bool)>, up: bool, select: bool, cursor: usize, shown: Option<Shown>) -> Option<(u16, CryMode)> {
    if !up {
        *last = None;
        return None;
    }
    // A change of Pokemon, or the move select coming up (from a page, or where it is the first thing: an item's question): PokeSum_TryPlayMonCry.
    let before = last.replace((cursor, select));
    if before.is_some_and(|(c, was)| c == cursor && !(select && !was)) {
        return None;
    }
    let s = shown.filter(|s| !s.egg)?;
    Some((s.species, super::battle_director::send_out_cry(s.hp, s.max, s.status)))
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
    let before = last.replace(now);
    // The kind's page: the list's and AREA's (FOUND HERE shows the place, not a kind).
    if !now.open || now.tab == 1 {
        return None;
    }
    let species = now.species?;
    let same_page = before.is_some_and(|b| b.open && b.tab != 1 && b.cursor == now.cursor && b.species == now.species);
    (replay || !same_page).then_some(species)
}

/// Whether the learned-move fanfare is due: it waits for its line to be on the screen (Task_DoLearnedMoveFanfareAfterText: `!IsPartyMenuTextPrinterActive()`), and for the HP bars to
/// stop (the note stays hidden while they run, pokemon_screen.rs).
pub(super) fn fanfare_due(pending: bool, note_shown: bool, bars_running: bool) -> bool {
    pending && note_shown && !bars_running
}

/// The learned-move fanfare, asked once the line that says it is up.
pub(super) fn learned_fanfare(mut team: ResMut<super::team_screen::Team>, screen: Res<super::pokemon_screen::PokemonScreen>) {
    if fanfare_due(team.fanfare_pending, team.note.is_some(), screen.note_hidden()) {
        team.fanfare_pending = false;
        super::sound_device::ask("level.up");
    }
}

/// The Summary's cry: the screen's Pokemon, asked when it comes up or changes.
pub(super) fn summary(team: Res<super::team_screen::Team>, session: Res<super::persistence::Session>, mut sound: ResMut<super::sound_device::SoundPlayer>, mut last: Local<Option<(usize, bool)>>) {
    use super::team_screen::Mode;
    // The screens FireRed's summary is: the pages, the moves' small menu, and the ones that ask which move (an item's or a level's "Forget which move?", FORGET A MOVE, the reminder's).
    let select = matches!(team.mode, Mode::Teach(..) | Mode::Forget(_) | Mode::ForgetAsk(..) | Mode::RememberForget(..));
    let up = team.open && (select || matches!(team.mode, Mode::Summary(_) | Mode::MovesMenu(_)));
    let shown = session.state.party.get(team.cursor).map(|m| Shown { species: m.species, egg: m.is_egg, hp: m.hp, max: m.stats[0], status: m.status });
    if let Some((species, mode)) = summary_cry(&mut last, up, select, team.cursor, shown) {
        sound.sounds.cry(species, mode, 0);
    }
}

/// The POKeDEX's cry: the highlighted kind's, as its page shows it, and again on the confirm key (FireRed's START).
pub(super) fn dex(
    dex: Res<super::pokedex_screen::PokedexScreen>,
    session: Res<super::persistence::Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mut sound: ResMut<super::sound_device::SoundPlayer>,
    mut last: Local<Option<DexView>>,
) {
    let list = super::pokedex_screen::dex_list(&session.data, session.state.national_pokedex_enabled());
    let species = list.get(dex.cursor).map(|(_, id)| *id).filter(|id| session.state.pokedex.seen(*id) || session.state.pokedex.caught(*id));
    let now = DexView { open: dex.open, tab: dex.tab, cursor: dex.cursor, species };
    if let Some(species) = dex_cry(&mut last, now, dex.open && keys.just_pressed(KeyCode::Enter)) {
        sound.sounds.cry_no_ducking(species);
    }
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
        assert_eq!(summary_cry(&mut last, false, false, 0, mon(20, 20, 0)), None, "not up: nothing");
        assert_eq!(summary_cry(&mut last, true, false, 0, mon(20, 20, 0)), Some((PIKACHU, CryMode::Normal)));
        let mut last = None;
        assert_eq!(summary_cry(&mut last, true, false, 0, mon(5, 20, 0)), Some((PIKACHU, CryMode::Weak)), "a red bar");
        let mut last = None;
        assert_eq!(summary_cry(&mut last, true, false, 0, mon(20, 20, 1 << 3)), Some((PIKACHU, CryMode::Weak)), "a status");
    }

    /// It stays quiet while the same Pokemon is looked at (a page turned, the next frames); another one up or down in the team cries; an egg never does; closing and coming up again cries again.
    #[test]
    fn the_summary_cries_again_for_another_pokemon_and_not_for_the_same_or_an_egg() {
        let mut last = None;
        assert!(summary_cry(&mut last, true, false, 0, mon(20, 20, 0)).is_some());
        assert_eq!(summary_cry(&mut last, true, false, 0, mon(20, 20, 0)), None, "the same one, a page turned");
        assert!(summary_cry(&mut last, true, false, 1, mon(20, 20, 0)).is_some(), "the next one");
        assert_eq!(summary_cry(&mut last, false, false, 1, None), None);
        assert!(summary_cry(&mut last, true, false, 1, mon(20, 20, 0)).is_some(), "up again");
        let egg = Some(Shown { species: PIKACHU, egg: true, hp: 10, max: 10, status: 0 });
        assert_eq!(summary_cry(&mut last, true, false, 2, egg), None, "an egg has no cry");
    }

    /// FireRed's Task_InputHandler_SelectOrForgetMove (pokemon_summary_screen.c 3785-3791): as the move-selecting screen comes up (from the Summary's page, or opened by an item or a level
    /// that asks which move to forget) the Pokemon cries again; staying in it, and backing out of it, do not.
    #[test]
    fn the_summary_cries_as_the_move_select_comes_up_and_not_while_in_it_or_on_leaving_it() {
        let mut last = None;
        assert!(summary_cry(&mut last, true, false, 0, mon(20, 20, 0)).is_some(), "the page");
        assert_eq!(summary_cry(&mut last, true, false, 0, mon(20, 20, 0)), None);
        assert_eq!(summary_cry(&mut last, true, true, 0, mon(20, 20, 0)), Some((PIKACHU, CryMode::Normal)), "the move select comes up");
        assert_eq!(summary_cry(&mut last, true, true, 0, mon(20, 20, 0)), None, "in it");
        assert_eq!(summary_cry(&mut last, true, false, 0, mon(20, 20, 0)), None, "backing out of it");
        assert!(summary_cry(&mut last, true, true, 0, mon(5, 20, 0)).is_some_and(|(_, m)| m == CryMode::Weak), "again, as it is now");
        // An item's question comes up with no page before it.
        let mut last = None;
        assert!(summary_cry(&mut last, true, true, 3, mon(20, 20, 0)).is_some());
    }

    /// The learned-move fanfare is for after its line: not before the line is on the screen, not while the note is hidden under the HP bars, and once.
    #[test]
    fn the_learned_move_fanfare_waits_for_its_line() {
        assert!(!fanfare_due(false, true, false), "nothing pending");
        assert!(!fanfare_due(true, false, false), "the line is not up yet");
        assert!(!fanfare_due(true, true, true), "the note is under the bars");
        assert!(fanfare_due(true, true, false), "the line is up: the fanfare");
    }

    /// The system: the move is learned (the line queued) and nothing is heard; the frame the line is up, MUS_LEVEL_UP is asked for, once.
    #[test]
    fn the_system_asks_for_the_fanfare_when_the_line_is_up_and_only_then() {
        use super::super::sound_device::take_asked_here;
        let mut app = App::new();
        app.init_resource::<super::super::team_screen::Team>().init_resource::<super::super::pokemon_screen::PokemonScreen>().add_systems(Update, learned_fanfare);
        // On this thread, so the sounds the system asks for are this test's own (sound_device::take_asked_here).
        app.edit_schedule(Update, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
        let _ = take_asked_here();
        app.world_mut().resource_mut::<super::super::team_screen::Team>().fanfare_pending = true;
        app.update();
        assert!(take_asked_here().is_empty(), "the line is not up yet: nothing");
        app.world_mut().resource_mut::<super::super::team_screen::Team>().note = Some("GEODUDE learned ROCK TOMB!".into());
        app.update();
        assert_eq!(take_asked_here(), ["level.up"], "the line is up: the fanfare");
        app.update();
        assert!(take_asked_here().is_empty(), "once");
        assert!(!app.world().resource::<super::super::team_screen::Team>().fanfare_pending);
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
