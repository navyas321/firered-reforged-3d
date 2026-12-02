//! Getting on and off a ridden Pokemon (R6, design 0.13.0 RD-2, RD-3, RD-8): the BICYCLE's USE from the BAG and RIDE on a Pokemon's
//! card in the POKéMON screen ask here, and the answer is FireRed's (riding.rs lists the lines it stands on).
//! - The BICYCLE (FieldUseFunc_Bike): where riding is allowed it puts RED on the first Pokemon of the party that can carry him
//!   (a rideable land kind that has not fainted), and the same use gets him off. With no such Pokemon in the party it answers
//!   FireRed's "can't" line: the bicycle's own look is a later step (RD-7), until then it cannot be ridden by itself.
//! - RIDE on a card gets RED on that Pokemon (or off, when he is on it); a fainted Pokemon cannot be ridden (RD-8).
//! - Where riding is not allowed (the map's `allow_cycling`, the tile) the answer is FireRed's gText_OakForbidsUseOfItemHere.
use super::*;
use firered_native_prototype::riding::Mount;

/// What the screens asked for since the last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// RIDE on the card of this party slot.
    Slot(usize),
    /// The BICYCLE, used from the BAG.
    Bicycle,
}

#[derive(Resource, Default)]
pub(super) struct RideAsk(pub Option<Ask>);

/// The Pokemon of the party slot as a mount: the kind's Pokedex number, if it has not fainted and the made files let it carry him on land.
fn mount_of(session: &persistence::Session, catalog: &models::Catalog, slot: usize) -> Option<Mount> {
    let member = session.state.party.get(slot).filter(|m| m.hp > 0)?;
    let dex = session.data.species.get(&member.species).map_or(0, |s| s.dex);
    catalog.land_mount(dex).map(|(_, mount, ..)| mount)
}

/// The answer to an ask, the one rule for the BAG and the card: the same use that got him on gets him off (GetOnOffBike); else he
/// gets on the Pokemon the ask names (the first of the party for the BICYCLE) if it can carry him and riding is allowed here, and
/// otherwise FireRed's refusal line is said. `mount_of(slot)` is what the party's slot can carry him as.
pub(super) fn answer(game: &mut Game, world: &World, slots: usize, mount_of: &dyn Fn(usize) -> Option<Mount>, asked: Ask, refusal: String) {
    if game.mount.is_some() {
        game.mount = None;
        return;
    }
    let mount = match asked {
        Ask::Slot(slot) => mount_of(slot),
        Ask::Bicycle => (0..slots).find_map(mount_of),
    };
    if !mount.is_some_and(|m| game.get_on(world, m)) {
        game.dialogue = Some((String::new(), vec![refusal], 0));
    }
}

pub(super) fn handle(
    mut ask: ResMut<RideAsk>,
    mut sim: ResMut<Simulation>,
    session: Res<persistence::Session>,
    catalog: Res<models::Catalog>,
    mut menu: ResMut<start_menu::StartMenu>,
) {
    let Some(asked) = ask.0.take() else { return };
    menu.forget_back();
    let sim = &mut *sim;
    answer(&mut sim.game, &sim.world, session.state.party.len(), &|slot| mount_of(&session, &catalog, slot), asked, bag_screen::cant_use_line(session.state.player_name()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::{Cell, Input};
    use std::collections::HashMap;

    /// R6, the whole way a player takes it on Route 1 with an ARCANINE in the party (its made-file numbers: rideable, a land rider, a
    /// ride-walk speed of 8.0 m/s), against FireRed's own rules: indoors the BICYCLE's answer is FireRed's line and nothing changes;
    /// on Route 1 it gets RED on ARCANINE, three steps take six ticks each (FireRed's bicycle speed, MOVE_SPEED_FAST_2) where on foot
    /// they take sixteen; a ledge is jumped in 32 as on foot; a battle leaves him on it (drawn off only while it lasts); a warp into a
    /// map that does not allow cycling puts him on foot; the same use gets him off.
    #[test]
    fn riding_follows_firered_s_bicycle_on_route_1() {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let line = bag_screen::cant_use_line("RED");
        let entry = |extra: &str| models::model_from_entry(&serde_json::from_str(&format!(r#"{{"key": "k", "file": "models/k/k.glb", "dex": 59, "rideable": true, "ride_speed": 8.0, "ride_scale": 1.0{extra}}}"#)).unwrap());
        let mut catalog: HashMap<String, models::Model> = HashMap::new();
        catalog.insert("arcanine".into(), entry(""));
        catalog.insert("red".into(), models::model_from_entry(&serde_json::json!({"key": "red", "file": "models/red/red.glb"})));
        // The files make GYARADOS a water rider: not on land.
        catalog.insert("gyarados".into(), models::model_from_entry(&serde_json::json!({"key": "gyarados", "file": "x", "dex": 130, "rideable": true, "ride_medium": "water", "ride_speed": 6.0})));
        let can = |slot: usize| (slot == 0).then(|| models::land_mount_in(&catalog, 59).map(|(_, m, ..)| m)).flatten();
        assert!(models::land_mount_in(&catalog, 130).is_none() && models::land_mount_in(&catalog, 59).is_some());

        // Indoors: FireRed's refusal, no change.
        let mut game = Game::new(&world, "viridian_center");
        answer(&mut game, &world, 1, &can, Ask::Bicycle, line.clone());
        assert!(game.mount.is_none());
        assert_eq!(game.dialogue.as_ref().map(|d| d.1[0].as_str()), Some("OAK: RED! This isn't the time to use that!"));

        // Route 1: on ARCANINE, which moves at the bicycle's speed.
        let route = world.map("route1");
        let width = route.width() as i32;
        let height = (route.encounter_types.len() as i32) / width;
        let walk = |game: &mut Game, steps: i32| -> Option<u64> {
            let (start, facing) = (game.position, game.facing);
            let before = game.ticks;
            for _ in 0..200 {
                game.tick(&world, Input { direction: Some(facing), ..Default::default() });
                if (game.position.1 - start.1).abs() + (game.position.0 - start.0).abs() >= steps && game.motion.is_none() {
                    return Some(game.ticks - before);
                }
            }
            None
        };
        // A cell with three open cells to its south that are no ledge, no grass and no wall: the first walk that goes through.
        let start = (0..height - 4).flat_map(|y| (0..width).map(move |x| Cell(x, y))).find(|c| {
            let mut g = Game::new(&world, "route1");
            g.position = *c;
            g.facing = firered_native_prototype::SOUTH;
            walk(&mut g, 3).is_some() && g.position == Cell(c.0, c.1 + 3)
        }).expect("Route 1 has a straight walk south");
        let fresh = |ride: bool| {
            let mut g = Game::new(&world, "route1");
            g.position = start;
            g.facing = firered_native_prototype::SOUTH;
            if ride {
                answer(&mut g, &world, 1, &can, Ask::Bicycle, line.clone());
            }
            g
        };
        let mut on_foot = fresh(false);
        let mut riding = fresh(true);
        assert!(riding.mount.is_some() && riding.dialogue.is_none(), "RED is on ARCANINE");
        let (foot_ticks, ride_ticks) = (walk(&mut on_foot, 3).unwrap(), walk(&mut riding, 3).unwrap());
        assert_eq!(ride_ticks, 3 * (6 + 1), "three steps at the bicycle's six ticks a tile (and the tick each step starts on)");
        assert_eq!(foot_ticks, 3 * (16 + 1), "the same steps on foot");

        // A ledge is jumped in 32 ticks as on foot.
        let ledge = (1..height - 1).flat_map(|y| (0..width).map(move |x| Cell(x, y))).find(|c| route.behavior(*c) == 0x3b).expect("Route 1 has a south ledge");
        let mut g = fresh(true);
        g.position = Cell(ledge.0, ledge.1 - 1);
        g.facing = firered_native_prototype::SOUTH;
        g.tick(&world, Input { direction: Some(firered_native_prototype::SOUTH), ..Default::default() });
        assert_eq!(g.motion.as_ref().map(|m| (m.duration, m.jump)), Some((32, true)), "a ledge is a jump of 32 ticks");

        // A battle does not change the mount: RED is not drawn on it while it lasts and is again after it.
        assert!(!firered_native_prototype::riding::rider_shown(true, true) && firered_native_prototype::riding::rider_shown(true, false));
        assert!(riding.mount.is_some(), "the mount is set through the battle");

        // A warp into a map that does not allow cycling: on foot at once. The same use gets him off.
        riding.map = "viridian_center".into();
        riding.tick(&world, Input::default());
        assert!(riding.mount.is_none());
        let mut g = fresh(true);
        answer(&mut g, &world, 1, &can, Ask::Bicycle, line);
        assert!(g.mount.is_none() && g.dialogue.is_none(), "the same use gets him off");
    }
}
