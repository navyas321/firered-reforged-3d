//! D-1014: the story walker plays as a player does when its lead is hurt. In a battle, with the lead under half its HP and a healing item in
//! the bag, it uses the item through the game's own BAG screen (7 opens it, a digit takes the row of the page, the team screen asks who);
//! no shortcut sets an HP. These are the walker's decisions, kept apart from the screens so a made bag and a made Mart list can test them.
use super::battle_screen::BAG_PAGE;

/// An item of the ITEMS pocket as the walker weighs it: its id, its price, and whether it restores HP (a potion, not a revive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Heal {
    pub id: u16,
    pub price: u32,
}

/// The lead needs a healing item now: under half its HP (still up: a fainted lead is the game's own switch, not an item).
pub(super) fn lead_hurt(hp: u16, max: u16) -> bool {
    hp > 0 && u32::from(hp) * 2 < u32::from(max)
}

/// The best of the healing items: the dearest (a dearer potion restores more), the lower id on a tie.
pub(super) fn best_heal(items: &[Heal]) -> Option<Heal> {
    items.iter().copied().max_by_key(|h| (h.price, std::cmp::Reverse(h.id)))
}

/// The digit (0..BAG_PAGE) that takes `item` from the battle BAG's list while the cursor stands on `cursor`: the page the cursor is on shows
/// BAG_PAGE rows (the game's own `BagItem(i)` takes row `i` of that page). None when the item is on another page.
pub(super) fn row_on_page(list: &[(u16, u16)], item: u16, cursor: usize) -> Option<usize> {
    let start = cursor.min(list.len().saturating_sub(1)) / BAG_PAGE * BAG_PAGE;
    let at = list.iter().position(|(id, _)| *id == item)?;
    (at >= start && at < start + BAG_PAGE).then(|| at - start)
}

/// What a Mart visit buys: the dearest healing item it sells that the money pays for at least once, as many as bring the bag to `want` of
/// healing items (the ones already held count). None when the bag already holds `want`, or nothing sold is affordable.
pub(super) fn buy_plan(sells: &[Heal], money: u32, held: u32, want: u32) -> Option<(u16, u32)> {
    let missing = want.checked_sub(held).filter(|m| *m > 0)?;
    let best = best_heal(&sells.iter().copied().filter(|h| h.price > 0 && h.price <= money).collect::<Vec<_>>())?;
    Some((best.id, missing.min(money / best.price)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const POTION: Heal = Heal { id: 13, price: 300 };
    const SUPER: Heal = Heal { id: 22, price: 700 };
    const HYPER: Heal = Heal { id: 21, price: 1200 };

    /// P10 second League: 27,000 at the Plateau's Mart buys nine FULL RESTORE (3000) toward the League's want of 12, where the story's want of 5 stopped at five.
    #[test]
    fn the_leagues_want_buys_nine_full_restores_with_27000() {
        const FULL_RESTORE: Heal = Heal { id: 19, price: 3000 };
        const MAX_POTION: Heal = Heal { id: 20, price: 2500 };
        let sold = [MAX_POTION, FULL_RESTORE];
        assert_eq!(buy_plan(&sold, 27000, 0, super::super::story_buy::LEAGUE_WANT), Some((19, 9)));
        assert_eq!(buy_plan(&sold, 27000, 0, super::super::story_buy::WANT), Some((19, 5)));
    }

    /// D-1014: under half the HP is hurt; exactly half is not; a fainted lead (HP 0) is not an item's business.
    #[test]
    fn the_lead_is_hurt_under_half_its_hp_and_still_up() {
        assert!(lead_hurt(25, 52));
        assert!(!lead_hurt(26, 52));
        assert!(!lead_hurt(52, 52));
        assert!(!lead_hurt(0, 52));
    }

    /// D-1014: of the healing items in the bag the dearest is used; none in the bag is no item.
    #[test]
    fn the_dearest_healing_item_is_the_one_used() {
        assert_eq!(best_heal(&[POTION, HYPER, SUPER]), Some(HYPER));
        assert_eq!(best_heal(&[POTION]), Some(POTION));
        assert_eq!(best_heal(&[]), None);
        assert_eq!(best_heal(&[Heal { id: 9, price: 300 }, Heal { id: 4, price: 300 }]), Some(Heal { id: 4, price: 300 }));
    }

    /// D-1014: the row digit is the item's place on the page the BAG's cursor is on; an item on another page is not reachable by a digit.
    #[test]
    fn the_item_is_taken_by_its_row_of_the_page_the_cursor_is_on() {
        let list: Vec<(u16, u16)> = (1..=9).map(|i| (i * 10, 1)).collect();
        assert_eq!(row_on_page(&list, 10, 0), Some(0));
        assert_eq!(row_on_page(&list, 60, 0), Some(5));
        assert_eq!(row_on_page(&list, 70, 0), None, "row 7 is on the second page");
        assert_eq!(row_on_page(&list, 70, 6), Some(0), "with the cursor on the second page");
        assert_eq!(row_on_page(&list, 10, 6), None);
        assert_eq!(row_on_page(&list, 99, 0), None);
    }

    /// D-1014: a Mart visit buys the dearest healing item the money pays for, up to five held; five held buy nothing; no money buys nothing.
    #[test]
    fn the_mart_visit_buys_the_best_affordable_item_up_to_five() {
        let sold = [POTION, SUPER, HYPER];
        assert_eq!(buy_plan(&sold, 10000, 0, 5), Some((21, 5)));
        assert_eq!(buy_plan(&sold, 10000, 3, 5), Some((21, 2)));
        assert_eq!(buy_plan(&sold, 10000, 5, 5), None);
        assert_eq!(buy_plan(&sold, 2000, 0, 5), Some((21, 1)), "money for one HYPER: 1200 buys one");
        assert_eq!(buy_plan(&sold, 1000, 0, 5), Some((22, 1)), "HYPER is out of reach, SUPER is the best the money pays for");
        assert_eq!(buy_plan(&sold, 299, 0, 5), None);
        assert_eq!(buy_plan(&[], 5000, 0, 5), None);
    }

    /// story-heal-act-stalls-at-the-move-menu (K05.3, 12-10: the lead at 24/52 with 5 SUPER POTIONs stood 7000+ frames at the move menu, the BAG
    /// never used): the walker's own presses (story_smoke.rs, the battle branch: every 20 frames; at a multiple of 40 the BAG key while the lead
    /// is hurt and a healing item is carried; the BAG's pocket and row; the team chooser's row), played through the game's real battle controls,
    /// from a move menu with its buttons up, heal the lead and leave no BAG or chooser open.
    #[test]
    fn the_walkers_presses_heal_a_hurt_lead_through_the_real_battle_screen() {
        use bevy::prelude::*;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let path = firered_native_prototype::TestPath::new(format!("fr3d-heal-act-{}.json", firered_native_prototype::test_run_id()));
        let mut s = super::super::persistence::Session::open_with_seed(path.to_path_buf(), false, &mut game, &world, 7);
        super::super::slice_start::give(&mut s, 0).unwrap();
        let super_potion = s.data.ids["ITEM_SUPER_POTION"];
        {
            let super::super::persistence::Session { data, state, .. } = &mut s;
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, super_potion, 5));
        }
        let mut screen = super::super::battle_screen::Screen::new(true);
        screen.integrated = true;
        screen.battle = firered_native_prototype::battle::Battle::new(&screen.data, 5);
        screen.battle.begin().unwrap();
        let max = screen.battle.mons[0].stats[0];
        screen.battle.mons[0].hp = max * 24 / 52;
        let hurt = screen.battle.mons[0].hp;
        assert!(lead_hurt(hurt, max), "the lead is under half its HP");
        let mut director = super::super::battle_director::Director::default();
        director.buttons_up();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(screen)
            .insert_resource(super::super::Preferences::load(Default::default()))
            .insert_resource(director)
            .insert_resource(s)
            .insert_resource(ButtonInput::<KeyCode>::default());
        app.add_systems(Update, super::super::battle_screen::controls);
        let mut trace = Vec::new();
        let mut healed = false;
        for frames in (0..400u32).step_by(20) {
            let (key, hp) = {
                let screen = app.world().resource::<super::super::battle_screen::Screen>();
                let session = app.world().resource::<super::super::persistence::Session>();
                let lead = &screen.battle.mons[0];
                let rows = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
                let key = if let (Some(open), None) = (&screen.bag, &screen.team) {
                    let list = super::super::battle_screen::battle_items(session, 0);
                    match best_heal(&super::super::story_smoke::bag_heals(session, &list)) {
                        None => KeyCode::Escape,
                        Some(_) if open.pocket != 0 => KeyCode::ArrowRight,
                        Some(h) => match row_on_page(&list, h.id, open.cursor()) {
                            Some(row) => rows[row],
                            None => KeyCode::ArrowDown,
                        },
                    }
                } else if let Some(pick) = &screen.team {
                    match pick.item {
                        Some(_) => rows[screen.party_slot],
                        None => rows[(frames / 20 % 6) as usize],
                    }
                } else if frames % 40 == 0 {
                    if screen.battle.winner.is_none() && lead_hurt(lead.hp, lead.stats[0]) && !super::super::story_smoke::bag_heals(session, &super::super::battle_screen::battle_items(session, 0)).is_empty() {
                        KeyCode::Digit7
                    } else {
                        KeyCode::Digit1
                    }
                } else {
                    KeyCode::Space
                };
                (key, lead.hp)
            };
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(key);
            keys.clear();
            let screen = app.world().resource::<super::super::battle_screen::Screen>();
            trace.push(format!("frame {frames}: {key:?} (lead hp {hp}) -> bag {:?}, team {}, lead hp {}", screen.bag.as_ref().map(|b| (b.pocket, b.cursor())), screen.team.is_some(), screen.battle.mons[0].hp));
            if screen.battle.mons[0].hp > hurt {
                healed = true;
                break;
            }
        }
        let screen = app.world().resource::<super::super::battle_screen::Screen>();
        assert!(healed, "the lead was never healed:\n{}", trace.join("\n"));
        assert!(screen.bag.is_none() && screen.team.is_none(), "no BAG or chooser is left open:\n{}", trace.join("\n"));
    }

    /// BUG-6e35eef6 (round 127, Trainer Tower 6F): the lead under half its HP, a bag with a MAX REVIVE (4000, the dearest "healing" item) and
    /// HYPER POTIONs. A revive does nothing for a Pokemon that stands ("It won't have any effect."), so the walker chose it for ever from the
    /// BAG and the battle stood 7200 frames. The healing items it may choose from are the ones that do something for the lead.
    #[test]
    fn a_revive_is_no_healing_item_for_a_lead_that_stands() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let path = firered_native_prototype::TestPath::new(format!("fr3d-revive-{}.json", firered_native_prototype::test_run_id()));
        let mut s = super::super::persistence::Session::open_with_seed(path.to_path_buf(), false, &mut game, &world, 7);
        super::super::slice_start::give(&mut s, 0).unwrap();
        let (revive, hyper) = (s.data.ids["ITEM_MAX_REVIVE"], s.data.ids["ITEM_HYPER_POTION"]);
        {
            let super::super::persistence::Session { data, state, .. } = &mut s;
            let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
            assert!(bag.add(data, events, revive, 5) && bag.add(data, events, hyper, 5));
        }
        let list = super::super::battle_screen::battle_items(&s, 0);
        let mut lead = s.state.party[0].clone();
        lead.hp = lead.stats[0] / 3;
        let all = super::super::story_smoke::bag_heals(&s, &list);
        // pre-P10 (heals_living) already leaves every revive out of the HP items the walker weighs, so the dearest is the HYPER POTION for a lead that
        // stands, and a revive is never chosen for a fainted lead either (the game's own switch handles a fainted lead).
        assert_eq!(best_heal(&all).map(|h| h.id), Some(hyper), "a revive is no HP item the walker weighs: {all:?}");
        let usable = super::super::story_smoke::battle_heals(&s, &list, &lead);
        assert_eq!(best_heal(&usable).map(|h| h.id), Some(hyper), "for a lead that stands the choice is the HYPER POTION: {usable:?}");
        lead.hp = 0;
        assert!(!super::super::story_smoke::battle_heals(&s, &list, &lead).iter().any(|h| h.id == revive), "a fainted lead is the game's own switch, not an item");
    }
}
