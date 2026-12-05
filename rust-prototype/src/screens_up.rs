//! C26: ONE answer to "is a menu or a screen up", read by everything in the field that moves on its own (the people's walk, the roaming
//! Pokemon, the game's ticks) and by every battle that starts. A screen is the start menu and the screens it opens (BAG, POKEMON, the card,
//! POKEDEX, the town map), the settings, the PC's boxes, a shop, the Hall of Fame and the title. A battle that starts while one is up
//! (a script's, a Poke Flute woken Snorlax) closes them all first, so the battle never opens with a menu still drawn.
use super::*;

/// Whether a menu or screen was up at the start of this frame.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ScreensUp(pub bool);

/// Which screens are up (the one list `up` reads, so a screen added later is added once).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Open {
    pub settings: bool,
    pub title: bool,
    pub start_menu: bool,
    pub team: bool,
    pub bag: bool,
    pub card: bool,
    pub dex: bool,
    pub boxes: bool,
    pub shop: bool,
    pub fame: bool,
    pub town_map: bool,
    pub hall_of_fame: bool,
}

impl Open {
    pub(super) fn up(self) -> bool {
        self.settings || self.title || self.start_menu || self.team || self.bag || self.card || self.dex || self.boxes || self.shop || self.fame || self.town_map || self.hall_of_fame
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    p: Res<Preferences>,
    menu: Res<start_menu::StartMenu>,
    team: Res<team_screen::Team>,
    bag: Res<bag_screen::BagScreen>,
    card: Res<trainer_card::TrainerCard>,
    (dex, boxes, shop): (Res<pokedex_screen::PokedexScreen>, Res<boxes_screen::BoxesScreen>, Res<shop_screen::ShopScreen>),
    (fame, town_map, hall): (Res<fame_screen::FameScreen>, Res<town_map_screen::TownMapScreen>, Res<hall_of_fame_screen::HallOfFameScreen>),
    mut up: ResMut<ScreensUp>,
) {
    let now = Open {
        settings: p.menu,
        title: p.title,
        start_menu: menu.holds_the_world(),
        team: team.open,
        bag: bag.open,
        card: card.open,
        dex: dex.open,
        boxes: boxes.open,
        shop: shop.shop.open,
        fame: fame.open,
        town_map: town_map.blocks_field(),
        hall_of_fame: hall.blocks_field(),
    }
    .up();
    if up.0 != now {
        up.0 = now;
    }
}

/// A battle has begun with a screen still up: every screen is closed, the battle opens on a clear screen (C26). The BAG's `back_to` of the start menu
/// goes too, so no menu comes back when the battle ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn shut_for_battle(
    battle: Res<battle_screen::Screen>,
    mut p: ResMut<Preferences>,
    mut menu: ResMut<start_menu::StartMenu>,
    mut team: ResMut<team_screen::Team>,
    mut bag: ResMut<bag_screen::BagScreen>,
    mut card: ResMut<trainer_card::TrainerCard>,
    (mut dex, mut boxes, mut shop): (ResMut<pokedex_screen::PokedexScreen>, ResMut<boxes_screen::BoxesScreen>, ResMut<shop_screen::ShopScreen>),
) {
    if !battle.active {
        return;
    }
    if p.menu {
        p.menu = false;
    }
    if menu.holds_the_world() {
        menu.leave_for_field();
    }
    if team.open {
        team.open = false;
    }
    if bag.open {
        bag.open = false;
        bag.just_closed = true;
    }
    if card.open {
        card.open = false;
        card.just_closed = true;
    }
    if dex.open {
        dex.open = false;
    }
    if boxes.open {
        boxes.open = false;
    }
    if shop.shop.open {
        shop.shop.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each screen on its own holds the field; none up leaves it free. One list answers for all of them.
    #[test]
    fn every_screen_holds_the_field_and_none_leaves_it_free() {
        assert!(!Open::default().up());
        let each = [
            Open { settings: true, ..Default::default() },
            Open { start_menu: true, ..Default::default() },
            Open { team: true, ..Default::default() },
            Open { bag: true, ..Default::default() },
            Open { card: true, ..Default::default() },
            Open { dex: true, ..Default::default() },
            Open { boxes: true, ..Default::default() },
            Open { shop: true, ..Default::default() },
            Open { fame: true, ..Default::default() },
            Open { town_map: true, ..Default::default() },
            Open { hall_of_fame: true, ..Default::default() },
            Open { title: true, ..Default::default() },
        ];
        assert!(each.iter().all(|o| o.up()));
    }
}
