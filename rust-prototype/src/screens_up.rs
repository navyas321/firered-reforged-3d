//! C26: ONE answer to "is a menu or a screen up", read by everything in the field that moves on its own (the people's walk, the roaming
//! Pokemon, the game's ticks, the day clock) and by every battle that starts. It is the screens' own `blocks_field` (the start menu and the
//! screens it opens, the card, the town map, the Pokedex, the boxes, the Hall of Fame, an evolution or a hatching, the F8 report; each holds the
//! field for the frame it closes in too) with the settings, a shop and the title. A battle that starts with a screen up (a script's, a Poke
//! Flute woken Snorlax) closes them all on its first frame, so it never opens with a menu still drawn.
use super::*;

/// Whether a menu or screen was up at the start of this frame.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ScreensUp(pub bool);

#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    p: Res<Preferences>,
    menu: Res<start_menu::StartMenu>,
    team: Res<team_screen::Team>,
    bag: Res<bag_screen::BagScreen>,
    card: Res<trainer_card::TrainerCard>,
    (dex, boxes, shop): (Res<pokedex_screen::PokedexScreen>, Res<boxes_screen::BoxesScreen>, Res<shop_screen::ShopScreen>),
    (fame, town_map, hall): (Res<fame_screen::FameScreen>, Res<town_map_screen::TownMapScreen>, Res<hall_of_fame_screen::HallOfFameScreen>),
    (evolution, report): (Res<evolution_screen::Evolution>, Res<report::ReportScreen>),
    quest: Res<quest_log_screen::QuestLogScreen>,
    mut up: ResMut<ScreensUp>,
) {
    let now = p.menu
        || p.title
        || menu.holds_the_world()
        || menu.blocks_field()
        || team.blocks_field()
        || bag.blocks_field()
        || card.blocks_field()
        || dex.blocks_field()
        || boxes.blocks_field()
        || shop.shop.open
        || fame.blocks_field()
        || town_map.blocks_field()
        || hall.blocks_field()
        || evolution.blocks_field()
        || report.blocks_field()
        || quest.blocks_field();
    if up.0 != now {
        up.0 = now;
    }
}

/// A battle has begun with a screen still up: every screen is closed on the battle's first frame (not on every frame: the settings may be opened
/// again in a battle, which waits under them). The start menu's way back goes too, so no menu comes back when the battle ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn shut_for_battle(
    battle: Res<battle_screen::Screen>,
    mut was: Local<bool>,
    mut p: ResMut<Preferences>,
    mut menu: ResMut<start_menu::StartMenu>,
    mut team: ResMut<team_screen::Team>,
    mut bag: ResMut<bag_screen::BagScreen>,
    mut card: ResMut<trainer_card::TrainerCard>,
    (mut dex, mut boxes, mut shop): (ResMut<pokedex_screen::PokedexScreen>, ResMut<boxes_screen::BoxesScreen>, ResMut<shop_screen::ShopScreen>),
) {
    let begun = battle.active && !*was;
    *was = battle.active;
    if !begun {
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
    // A pick for the boxes' GIVE ends with the BAG: the boxes would otherwise keep the field waiting for a BAG that never answers.
    bag.pc_give = None;
    boxes.bag_pick = false;
    boxes.want_bag = None;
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
