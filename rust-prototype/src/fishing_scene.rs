//! Fishing in the field (BL-3256): the game's side of `firered_native_prototype::fishing`, which holds FireRed's rules and
//! timing. USE on a rod in the BAG, facing water, closes the BAG and starts a cast here (bag_screen.rs); this runs the cast a
//! game frame at a time (60 a second), shows FireRed's lines in the field's message box, draws a small bobber on the water
//! cell, and starts the wild battle from the map's fishing table.
//!
//! The look: RED turns to the water (CanFish needs him facing it) and stands: his model has an Idle, a Walk and a Run and no
//! motion that fits a cast, so none is invented, and no rod or line either. The bobber is two spheres from the kit's own
//! shapes (red above white); it rides the water and dips at the bite. FireRed's fishing plays no sound of its own (the field
//! calls none between StartFishing and the battle), so none is added.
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
) {
    let scene = &mut *scene;
    if let Some(rod) = scene.start.take() {
        if scene.active.is_none() && !battle.active {
            let facing = s.game.facing;
            let water = s.game.position.offset(facing);
            let ground = scenery.ground(p.letsgo_scenery, &s.game.map, water.0 as f32, water.1 as f32);
            let base = Vec3::new(water.0 as f32, ground + 0.03, water.1 as f32);
            let ring = materials.add(StandardMaterial {
                base_color: Color::srgba(1., 1., 1., 0.),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let ring_mat = ring.clone();
            let bobber = c.spawn((Bobber, Transform::from_translation(base), Visibility::Inherited, GlobalTransform::default())).with_children(|b| {
                // The ring lies flat on the water, a little under the float's height; it is drawn from the bite on.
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
            let has_table = field.encounter_data.encounters.get(&key).is_some_and(|e| e.fishing.is_some());
            scene.active = Some(Active { ring, run: Run::new(rod), rod, has_table, bobber, base, acc: 0., bitten: false, t: 0. });
            scene.phase = Phase::Cast;
            scene.dots = 0;
            scene.casts += 1;
            s.game.script_locked = true;
        }
    }
    let Some(a) = scene.active.as_mut() else { return };
    // The dots wait for no button: no wait mark and no prompt; the line does (the rule of #255).
    field.no_button = !matches!(scene.phase, Phase::OnHook | Phase::NoBite);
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
        // At the bite the float is pulled under and jerks.
        // At the bite the float is pulled under the surface (the water of this pond is flat, so under means below it) and
        // a ring spreads from it, over and over while the line waits.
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
    field.no_button = false;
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
    let picked = field
        .encounter_data
        .encounters
        .get(&key)
        .and_then(|e| e.fishing.as_ref())
        .map(|t| fishing::catch_of(t, rod, &mut || session.state.rng.next16()));
    match (picked, slot) {
        (Some((species, level)), Some(slot)) => {
            field.wild_on_water = true;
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
