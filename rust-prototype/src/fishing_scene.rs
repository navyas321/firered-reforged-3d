//! Fishing in the field (BL-3256): the game's side of `firered_native_prototype::fishing`, which holds FireRed's rules and
//! timing. USE on a rod in the BAG, facing water, closes the BAG and starts a cast here (bag_screen.rs); this runs the cast a
//! game frame at a time (60 a second), shows FireRed's lines in the field's message box, draws a small bobber on the water
//! cell, and starts the wild battle from the map's fishing table.
//!
//! The look: RED turns to the water (CanFish needs him facing it) and stands: his model has an Idle, a Walk and a Run and no
//! motion that fits a cast, so none is invented, and no rod or line either. The bobber is two spheres from the kit's own
//! shapes (red above white); it rides the water and, at the bite, goes under with a ring spreading over the water. FireRed's
//! fishing plays no sound of its own (the field calls none between StartFishing and the battle), so none is added.
//!
//! Cut short from elsewhere: a battle, a script, a load, a warp or the title that comes while a cast is out ends the cast and
//! clears the bobber and the box (`cancel`). While a cast is out nothing else starts a battle over it: the field is locked
//! (the roaming Pokemon freeze with it), and a roaming touch already under way at the moment of the cast keeps the rod from
//! casting (FireRed has no roaming Pokemon; here the touch is a battle that has already begun, so it wins and USE gives
//! Oak's line).
use super::*;
use firered_native_prototype::fishing::{self, Event, Rod, Run};

/// Where the cast stands, for the strip of pictures (roam_smoke.rs, `fish`).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Phase {
    #[default]
    Idle,
    Cast,
    Dots,
    Bite,
    OnHook,
    NoBite,
    Battle,
}

struct Active {
    ring: Handle<StandardMaterial>,
    run: Run,
    rod: Rod,
    has_table: bool,
    bobber: Entity,
    base: Vec3,
    acc: f32,
    bitten: bool,
    t: f32,
    /// Where the cast was made: a load or a warp that moves the player ends it.
    map: String,
    at: Cell,
}

#[derive(Resource, Default)]
pub(super) struct FishingScene {
    /// A rod was used (bag_screen.rs): the cast starts at the next frame.
    pub start: Option<Rod>,
    active: Option<Active>,
    pub phase: Phase,
    pub dots: u32,
    /// Casts started, and battles they led to (for the strip's run).
    pub casts: u32,
    pub battles: u32,
    /// The kind and level of the last fished battle (for the run's check against the old rod's slots).
    pub last_catch: Option<(String, u8)>,
}

impl FishingScene {
    pub fn busy(&self) -> bool {
        self.start.is_some() || self.active.is_some()
    }
}

#[derive(Component)]
pub(super) struct Bobber;

/// The ring that spreads over the water where the float went under.
#[derive(Component)]
pub(super) struct Ring;

/// The keys that dismiss FireRed's text (A or B).
const PRESS: [KeyCode; 4] = [KeyCode::Space, KeyCode::Enter, KeyCode::Backspace, KeyCode::ShiftLeft];

/// What USE on a rod does where the player stands: casts (facing water), or FireRed's refusal; None for an item that is no rod.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RodUse {
    Cast(Rod),
    Refuse,
}

/// FieldUseFunc_Rod (item_use.c 286-295): the rod used facing water casts, anywhere else it is refused; it is also refused while a
/// cast is out or a roaming touch has begun (`blocked`).
pub(super) fn rod_use(data: &firered_native_prototype::core::Data, world: &firered_native_prototype::World, game: &firered_native_prototype::Game, item: u16, blocked: bool) -> Option<RodUse> {
    let rod = Rod::of_item(data, item)?;
    Some(if !blocked && fishing::can_fish_now(world, game) { RodUse::Cast(rod) } else { RodUse::Refuse })
}

/// Ends a cast from elsewhere: the bobber and the box are cleared; the field is unlocked only when `unlock` (a battle or a
/// script that came from elsewhere owns the lock).
fn cancel(scene: &mut FishingScene, field: &mut field_screen::Field, s: &mut Simulation, c: &mut Commands, unlock: bool) {
    if let Some(a) = scene.active.take() {
        c.entity(a.bobber).despawn();
        s.game.dialogue = None;
        if unlock {
            s.game.script_locked = false;
        }
    }
    field.text_wait = field_screen::TextWait::Button;
    scene.phase = Phase::Idle;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut scene: ResMut<FishingScene>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut battle: ResMut<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    time: Res<Time>,
    p: Res<Preferences>,
    scenery: Res<models::Scenery>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut c: Commands,
    mut bobbers: Query<&mut Transform, (With<Bobber>, Without<Ring>)>,
    mut rings: Query<&mut Transform, With<Ring>>,
    strays: Query<Entity, With<Bobber>>,
    roamers: Res<roaming::Roamers>,
) {
    let scene = &mut *scene;
    if scene.active.is_none() && !battle.active && scene.phase != Phase::Idle {
        scene.phase = Phase::Idle;
    }
    // A cast ended from elsewhere: a battle, a load or a warp that moved the player, the title.
    if scene.active.as_ref().is_some_and(|a| battle.active || p.title || s.game.map != a.map || s.game.position != a.at) {
        let by_battle = battle.active;
        cancel(scene, &mut field, &mut s, &mut c, !by_battle && !p.title);
    }
    // No bobber stays where no cast is out.
    if scene.active.is_none() {
        for e in &strays {
            c.entity(e).despawn();
        }
    }
    if let Some(rod) = scene.start.take() {
        if scene.active.is_none() && !battle.active && !roamers.touched() {
            let facing = s.game.facing;
            let water = s.game.position.offset(facing);
            // BUG-6d255100: on the surface of the water the map draws there, as the surfer (Scenery::stand), never on the bed under it.
            let ground = scenery.stand(p.letsgo_scenery, s.world.map(&s.game.map), water.0 as f32, water.1 as f32);
            let base = Vec3::new(water.0 as f32, ground + 0.03, water.1 as f32);
            let ring = materials.add(StandardMaterial {
                base_color: Color::srgba(1., 1., 1., 0.),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let ring_mat = ring.clone();
            let bobber = c.spawn((Bobber, Transform::from_translation(base), Visibility::Inherited, GlobalTransform::default())).with_children(|b| {
                // The ring lies flat on the water; it is drawn from the bite on.
                b.spawn((
                    Ring,
                    Mesh3d(meshes.add(Annulus::new(0.2, 0.26).mesh().resolution(40))),
                    MeshMaterial3d(ring_mat),
                    Transform::from_xyz(0., 0., 0.).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::ZERO),
                ));
                let red = materials.add(StandardMaterial { base_color: Color::srgb(0.86, 0.12, 0.1), perceptual_roughness: 0.6, ..default() });
                let white = materials.add(StandardMaterial { base_color: Color::srgb(0.95, 0.95, 0.92), perceptual_roughness: 0.6, ..default() });
                b.spawn((Mesh3d(meshes.add(Sphere::new(0.16).mesh().uv(16, 10))), MeshMaterial3d(red), Transform::from_xyz(0., 0.06, 0.)));
                b.spawn((Mesh3d(meshes.add(Sphere::new(0.12).mesh().uv(16, 10))), MeshMaterial3d(white), Transform::from_xyz(0., -0.08, 0.)));
            }).id();
            let key = fishing::table_key(&s.world, &s.game.map);
            // A map with no fishing table, or a table without this rod's group, never bites.
            let has_table = field.encounter_data.encounters.get(&key).and_then(|e| e.fishing.as_ref()).is_some_and(|t| fishing::has_group(t, rod));
            scene.active = Some(Active { ring, run: Run::new(rod), rod, has_table, bobber, base, acc: 0., bitten: false, t: 0., map: s.game.map.clone(), at: s.game.position });
            scene.phase = Phase::Cast;
            scene.dots = 0;
            scene.casts += 1;
            s.game.script_locked = true;
        }
    }
    let Some(a) = scene.active.as_mut() else { return };
    // The dots wait for no button: no wait mark and no prompt; the line does (the rule of #255).
    field.text_wait = if matches!(scene.phase, Phase::OnHook | Phase::NoBite) { field_screen::TextWait::Button } else { field_screen::TextWait::Nothing };
    // The text waits for A or B; nothing else of the field hears the key meanwhile.
    let press = PRESS.iter().any(|k| keys.just_pressed(*k));
    keys.clear();
    let dt = time.delta_secs();
    a.t += dt;
    a.acc += dt * 60.;
    let mut press = press;
    let mut finished = false;
    let mut encounter = false;
    while a.acc >= 1. && !finished && !encounter {
        a.acc -= 1.;
        let mut random = || session.state.rng.next16();
        match a.run.frame(&mut random, a.has_table, press) {
            Some(Event::Cast) => {}
            Some(Event::BoxOpen) => {
                s.game.dialogue = Some((String::new(), vec![" ".into()], 0));
                scene.phase = Phase::Dots;
            }
            Some(Event::Dot(n)) => {
                s.game.dialogue = Some((String::new(), vec![vec!["\u{b7}"; n as usize].join(" ")], 0));
                scene.dots = n;
            }
            Some(Event::Bite) => {
                a.bitten = true;
                scene.phase = Phase::Bite;
            }
            Some(Event::OnHook) => {
                s.game.dialogue = Some((String::new(), vec![fishing::ON_HOOK.into()], 0));
                scene.phase = Phase::OnHook;
            }
            Some(Event::NoBite) => {
                s.game.dialogue = Some((String::new(), vec![fishing::NOT_A_NIBBLE.into()], 0));
                scene.phase = Phase::NoBite;
            }
            Some(Event::Encounter) => encounter = true,
            Some(Event::Done) => finished = true,
            None => {}
        }
        press = false;
    }
    if let Ok(mut t) = bobbers.get_mut(a.bobber) {
        let bob = (a.t * 2.2).sin() * 0.012;
        // At the bite the float is pulled under the surface and a ring spreads from it, over and over while the line waits.
        let dip = if a.bitten { -0.2 + (a.t * 21.).sin() * 0.02 } else { 0. };
        t.translation = a.base + Vec3::Y * (bob + dip);
    }
    if a.bitten {
        let phase = (a.t * 1.3).fract();
        for mut r in &mut rings {
            r.scale = Vec3::splat(0.4 + 2.2 * phase);
        }
        if let Some(m) = materials.get_mut(&a.ring) {
            m.base_color = Color::srgba(1., 1., 1., 0.85 * (1. - phase));
        }
    }
    if !finished && !encounter {
        return;
    }
    let (bobber, rod) = (a.bobber, a.rod);
    scene.active = None;
    field.text_wait = field_screen::TextWait::Button;
    c.entity(bobber).despawn();
    s.game.dialogue = None;
    if finished {
        s.game.script_locked = false;
        scene.phase = Phase::Idle;
        return;
    }
    // The line is dismissed: the battle from the map's fishing table (FishingWildEncounter).
    let key = fishing::table_key(&s.world, &s.game.map);
    let slot = session.state.party.iter().position(|m| m.hp > 0);
    // SV-11: Modern, once Hoenn is linked, the rod's visitors take their share of the draws (visitors.rs).
    let visitors = firered_native_prototype::visitors::of(&session.state, &key, firered_native_prototype::visitors::Way::Rod(rod.rank()));
    let picked = field
        .encounter_data
        .encounters
        .get(&key)
        .and_then(|e| e.fishing.as_ref())
        .and_then(|t| fishing::catch_with(t, rod, visitors, session.state.rules().beyond_kanto(), &mut || session.state.rng.next16()));
    match (picked, slot) {
        (Some((species, level)), Some(slot)) => {
            field.wild_on_water = true;
            scene.last_catch = Some((species.clone(), level));
            match field_screen::begin_wild_battle(&species, level, slot, &mut field, &mut s, &mut session, &mut battle) {
                Ok(()) => {
                    scene.phase = Phase::Battle;
                    scene.battles += 1;
                }
                Err(e) => {
                    session.error = format!("Fishing battle unavailable: {e}");
                    eprintln!("{}", session.error);
                    s.game.script_locked = false;
                    scene.phase = Phase::Idle;
                }
            }
        }
        _ => {
            s.game.script_locked = false;
            scene.phase = Phase::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::{Cell, Game, World, core::Data};

    /// USE on a rod from the BAG, as the BAG decides it, on the game's own data: facing Viridian City's pond it casts, facing land
    /// (or with a cast out, or a roaming touch begun) it is FireRed's refusal, and an item that is no rod is no rod.
    #[test]
    fn use_on_a_rod_casts_facing_water_and_is_refused_anywhere_else() {
        let world = World::load(&firered_native_prototype::game_data("world.json")).expect("world.json");
        let data = Data::source();
        let mut game = Game::new(&world, "viridian");
        game.position = Cell(10, 27);
        game.elevation = 3;
        game.facing = Cell(1, 0);
        let rod = |n: &str, game: &Game, blocked| rod_use(&data, &world, game, data.ids[n], blocked);
        assert_eq!(rod("ITEM_OLD_ROD", &game, false), Some(RodUse::Cast(Rod::Old)));
        assert_eq!(rod("ITEM_GOOD_ROD", &game, false), Some(RodUse::Cast(Rod::Good)));
        assert_eq!(rod("ITEM_SUPER_ROD", &game, false), Some(RodUse::Cast(Rod::Super)));
        assert_eq!(rod("ITEM_OLD_ROD", &game, true), Some(RodUse::Refuse), "a cast is out or a touch has begun");
        assert_eq!(rod("ITEM_POTION", &game, false), None);
        game.facing = Cell(-1, 0);
        assert_eq!(rod("ITEM_OLD_ROD", &game, false), Some(RodUse::Refuse), "facing land");
    }
}
