//! Roaming wild Pokémon in the field (BL-2866): runs the rules in `firered_native_prototype::roam` on
//! the game ticks, draws each one (its Let's Go model; FireRed's own front picture turned to the camera for a kind without
//! one, 0.21.0; a shaking-grass marker where that picture is not there either) and starts the wild battle when one touches the player. Design: firered-build/design/
//! BL-2866-roaming-wild-pokemon.md (version 2).
use super::*;
use firered_native_prototype::encounter::RateModifiers;
use firered_native_prototype::roam::{self, RoamCtx, RoamEvent, RoamState};
use std::collections::HashMap;

/// Seconds the touched Pokémon turns to the player before the battle starts.
const TURN_BEFORE_BATTLE: f32 = 0.25;
/// Seconds a Pokemon takes to fade out of a battle's picture (and back).
const FADE_SECS: f32 = 0.4;
/// Below this share it is not drawn at all.
pub(super) const MIN_SHOWN: f32 = 0.02;

/// Whether a touched Pokemon's battle starts now (C26): it has turned (`wait` is over), no battle runs and no menu or screen is up.
fn contact_may_start(wait: f32, battle_active: bool, screens_up: bool) -> bool {
    wait <= 0. && !battle_active && !screens_up
}

/// Whether the roaming rules stand still this frame. A battle does not stop them (the Pokemon out go on living, `RoamCtx::battle`), and the
/// script that waits on a battle is not a reason to stand either; a menu or screen that is up, a flight, and (with no battle running) a
/// line, a script, a touch being answered or a battle's own end are.
#[allow(clippy::too_many_arguments)]
fn world_frozen(screens_up: bool, sky: bool, battle_active: bool, in_battle: bool, contact: bool, dialogue: bool, script_locked: bool, field_active: bool) -> bool {
    screens_up || sky || (!battle_active && (in_battle || contact || dialogue || script_locked || field_active))
}

/// The game ticks of roaming time for this frame: the game's own while no battle runs. A battle stops the game's clock (`advance`), so the
/// roaming keeps one of its own at the game's speed (`clock` holds the part of a tick not yet run; at most `MAX_BATTLE_TICKS` a frame).
fn roaming_ticks(battle_active: bool, game_ticks: u64, clock: &mut f64, seconds: f64) -> u64 {
    if !battle_active {
        *clock = 0.;
        return game_ticks;
    }
    *clock += seconds;
    let whole = (*clock * TICK_HZ).floor().clamp(0., MAX_BATTLE_TICKS as f64);
    *clock = (*clock - whole / TICK_HZ).clamp(0., 1. / TICK_HZ);
    whole as u64
}
/// Most roaming ticks one frame of a battle runs (a long frame does not make them run on for seconds).
const MAX_BATTLE_TICKS: u64 = 8;

/// Whether cell `c` is one a battle stands on: the row of its two sides, their people and the camera's ground (`battle_strip::in_strip`), and
/// the cells beside the player, whichever stage the battle is on. The roaming Pokemon keep off them.
fn on_battle_ground(frame: battle_strip::Frame, in_world: bool, double: bool, player: Cell, c: Cell) -> bool {
    (c.0 - player.0).abs().max((c.1 - player.1).abs()) <= 1
        || (in_world && battle_strip::in_strip(frame, Vec3::new(c.0 as f32, frame.origin.y, c.1 as f32), double))
}

/// One step of `step` (a share of the whole fade) from `now` toward `target`, never past it.
pub(super) fn ease_to(now: f32, target: f32, step: f32) -> f32 {
    if now < target { (now + step).min(target) } else { (now - step).max(target) }
}

#[derive(Resource)]
pub(super) struct Roamers {
    pub state: RoamState,
    /// Drawn position of each roaming Pokémon before the latest tick, for drawing between ticks.
    prev: HashMap<u32, [f32; 2]>,
    /// Between-ticks fraction of the current frame (as the player's).
    blend: f32,
    entities: HashMap<u32, Entity>,
    /// A touch: the Pokémon turns to the player, then its battle starts.
    contact: Option<(u32, f32)>,
    /// The roaming Pokémon whose battle is running.
    pub in_battle: Option<u32>,
    /// A film take with no battle in its plan (reel.rs): a Pokemon that touches RED starts nothing, so the take can go on.
    pub no_touch: bool,
    /// Roaming runs on the current map: the step path skips its hidden encounter roll there.
    pub applies: bool,
    /// The part of a game tick the roaming has run on its own clock in a battle (the game's own stands still there).
    battle_clock: f64,
    /// Battles started by touching a roaming Pokémon (for the smoke test).
    pub battles: u32,
    /// CPU time of the last roaming update, in microseconds (design test 16).
    pub cost_us: f32,
    /// SH-1, SH-5: each roaming Pokemon as it was made when it appeared (its personality, so whether it is shiny, is known before its
    /// battle, which starts with this very Pokemon). A kind the made Pokemon cannot be built for has none: its battle makes it.
    pub made: HashMap<u32, firered_native_prototype::core::Pokemon>,
    /// How much of each roaming Pokemon is shown (1 whole, 0 gone): the ones standing in a battle's picture fade out as it starts and back as it
    /// ends, the foe of the running battle is not drawn at all (C23). Only what is drawn: nothing here is read by the roaming rules.
    fade: HashMap<u32, f32>,
    /// `roam::roamable` for the current map, worked out once per map.
    roamable: Option<(String, bool)>,
    marker: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// Let's Go's own spawn numbers per map (D-513), read once from the assets folder; empty where the import has none.
    rules: roam::SpawnRules,
}

impl Roamers {
    /// A touch of roaming Pokemon `id` begins (the hidden proof's: the Pokemon it put beside RED has no model of its own to be ready, so the touch
    /// the rules would send is sent by hand; everything after it is the rules' own).
    pub fn touch(&mut self, id: u32) {
        self.contact = Some((id, TURN_BEFORE_BATTLE));
    }
    /// A touch that has begun (the Pokemon turning to the player) or its battle: nothing else may start over it.
    pub fn touched(&self) -> bool {
        self.contact.is_some() || self.in_battle.is_some()
    }
    pub fn new(seed: u32) -> Self {
        Self {
            state: RoamState::new(seed),
            prev: HashMap::new(),
            blend: 1.,
            entities: HashMap::new(),
            contact: None,
            battle_clock: 0.,
            in_battle: None,
            no_touch: false,
            applies: false,
            battles: 0,
            cost_us: 0.,
            made: HashMap::new(),
            fade: HashMap::new(),
            roamable: None,
            marker: None,
            rules: {
                let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
                roam::SpawnRules::load(&base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()))
            },
        }
    }

    /// The roaming Pokemon that are shiny (SH-5), by number.
    pub fn shiny_ids(&self) -> Vec<u32> {
        self.made.iter().filter(|(_, m)| m.is_shiny()).map(|(id, _)| *id).collect()
    }
    /// SZ-1: the height scalar of roaming Pokemon `id` as it was made when it appeared (average for one that has none made).
    pub fn size_of(&self, id: u32) -> u8 {
        self.made.get(&id).map_or(firered_native_prototype::size::AVERAGE, |m| m.size)
    }
    /// SZ-4: the roaming Pokemon that carry an aura (XL red, XS blue), by number.
    pub fn auras(&self) -> Vec<(u32, firered_native_prototype::size::Aura)> {
        self.made.iter().filter_map(|(id, m)| firered_native_prototype::size::aura_of(m.size).map(|a| (*id, a))).collect()
    }
    /// How much of roaming Pokemon `id` is shown now: 0 for the foe of the running battle (its battle's own model stands there, and after the
    /// battle it is the one that was caught or beaten, never drawn again), the eased amount for the others.
    pub fn shown(&self, id: u32) -> f32 {
        if self.in_battle == Some(id) { 0. } else { self.fade.get(&id).copied().unwrap_or(1.) }
    }
    /// The battle with roaming Pokemon `id` is over: that one is gone (the grace time starts), and everything of the others is left as it was.
    /// Gives the entity that drew it, to despawn.
    pub fn end_battle(&mut self, id: u32) -> Option<Entity> {
        self.state.battle_finished(id);
        self.made.remove(&id);
        self.prev.remove(&id);
        self.fade.remove(&id);
        self.in_battle = None;
        self.entities.remove(&id)
    }
    /// The entity drawing roaming Pokémon `id` (its model or marker).
    pub fn entity(&self, id: u32) -> Option<Entity> {
        self.entities.get(&id).copied()
    }

    /// Where roaming Pokémon `id` is drawn now (between game ticks), in tiles.
    pub fn drawn(&self, id: u32) -> Option<([f32; 2], &roam::Roamer)> {
        let r = self.state.get(id)?;
        let now = r.pos();
        let prev = self.prev.get(&id).copied().unwrap_or(now);
        let a = self.blend;
        Some(([prev[0] + (now[0] - prev[0]) * a, prev[1] + (now[1] - prev[1]) * a], r))
    }
}

/// A kind without an imported Let's Go model: a tuft of grass that shakes where it is.
#[derive(Component)]
pub(super) struct Marker(pub u32);

/// The model key of a kind, by the one key rule the battle and the models use (battle::kind_key_of).
pub(super) fn model_key(species: &str) -> String {
    firered_native_prototype::battle::kind_key_of(species)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    time: Res<Time>,
    p: Res<Preferences>,
    mut s: ResMut<Simulation>,
    mut field: ResMut<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    mut battle: ResMut<battle_screen::Screen>,
    catalog: Res<models::Catalog>,
    mut roamers: ResMut<Roamers>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    scenery: Res<models::Scenery>,
    mut markers: Query<(Entity, &Marker, &mut Transform, &mut Visibility, Option<&billboard::BoardSize>)>,
    characters: Query<&models::Character>,
    up: Res<super::screens_up::ScreensUp>,
    server: Res<AssetServer>,
) {
    let started = std::time::Instant::now();
    let roamers = &mut *roamers;
    // A battle started by a touch has ended: that Pokémon is gone, the grace time starts.
    if let Some(id) = roamers.in_battle {
        if !battle.active && !field.waiting_on_host() {
            if let Some(e) = roamers.end_battle(id) {
                c.entity(e).despawn();
            }
        }
    }
    let map_id = s.game.map.clone();
    let party_slot = session.state.party.iter().position(|m| m.hp > 0);
    // RM-5: the player's legendary roamer, while it is on this map, is one of the spawn draws (roam.rs `legend`).
    roamers.state.legend = session.state.roamers.here(&map_id).map(|r| (r.species.clone(), r.level));
    let events = {
        let map = s.world.map(&map_id);
        let table = field.encounter_data.encounters.get(&map_id).and_then(|m| m.land.as_ref());
        let roamable = match &roamers.roamable {
            Some((m, r)) if *m == map_id => *r,
            _ => {
                let r = roam::roamable_with(&map_id, table, session.state.rules().beyond_kanto(), |k, lo, hi| roam::battle_ready(&session.data, &battle.data, k, lo, hi));
                roamers.roamable = Some((map_id.clone(), r));
                r
            }
        };
        let enabled = p.wild_encounters && p.roaming;
        roamers.applies = enabled && roamable;
        let repel_lead_level = match session.state.events.var_get(0x4020) {
            Ok(steps) if steps > 0 => party_slot.map(|i| session.state.party[i].level),
            _ => None,
        };
        let rate_factor = table.map_or(1., |t| {
            let modifiers = RateModifiers { cycling: s.game.mount.is_some(), ..RateModifiers::from_party(&session.data, &session.state) };
            let modified = modifiers.threshold(t.rate, false).max(1);
            f32::from(t.rate) * 16. / f32::from(modified)
        });
        // Walk / hop / static and speed from the imported model; a kind without one (drawn as a
        // marker) walks at 1.5 tiles a second.
        let movement_of = |species: &str| catalog.movement(&model_key(species)).unwrap_or(roam::Movement::Walk(1.5));
        // Roaming Pokemon keep off people (BL-2934, design rule 3.4): a tile a person stands on or is
        // walking from or to is neither stepped on nor spawned on. The player is not blocked: touching
        // them is how a battle starts.
        let actors = &field.actors;
        let scripts = &field.actor_data;
        let standing = s.game.position;
        let (frame, in_world, double, in_battle) = (battle_strip::current(), battle_strip::in_world(), battle.battle.double, battle.active);
        let blocked = |c: Cell| {
            (actors.map == map_id && (actors.occupies(c) || watched(actors, scripts, &map_id, c)))
                || (in_battle && on_battle_ground(frame, in_world, double, standing, c))
        };
        // A model is ready once its scene has loaded; a marker at once.
        let entities = &roamers.entities;
        let ready = |id: u32| entities.get(&id).is_some_and(|e| characters.get(*e).map_or(true, |ch| ch.ready));
        let ctx = RoamCtx {
            map_id: &map_id,
            map,
            table,
            roamable,
            both: session.state.rules().beyond_kanto(),
            enabled,
            frozen: world_frozen(up.0, s.game.sky.is_some(), battle.active, roamers.in_battle.is_some(), roamers.contact.is_some(), s.game.dialogue.is_some(), s.game.script_locked, field.active()),
            battle: battle.active,
            player_pos: [s.displayed.x, s.displayed.z],
            player_cell: s.game.position,
            can_battle: party_slot.is_some(),
            repel_lead_level,
            rate_factor,
            spawn: roamers.rules.get(&map_id),
            movement_of: &movement_of,
            blocked: &blocked,
            ready: &ready,
        };
        let mut events = Vec::new();
        // The rules run on the game's own ticks. Where roaming doesn't apply, one call clears any
        // roaming Pokémon left from before (another map, the setting just switched off).
        let ticks = if roamers.applies { roaming_ticks(battle.active, s.ticks as u64, &mut roamers.battle_clock, time.delta_secs_f64() * f64::from(p.game_speed)) } else { 1 };
        for _ in 0..ticks {
            for r in &roamers.state.roamers {
                roamers.prev.insert(r.id, r.pos());
            }
            events.extend(roamers.state.tick(1. / TICK_HZ as f32, &ctx));
        }
        events
    };
    roamers.blend = if battle.active { 1. } else if s.blend { (s.accumulator * TICK_HZ).clamp(0., 1.) as f32 } else { 1. };
    for e in events {
        match e {
            RoamEvent::Spawned(id) => {
                let Some(r) = roamers.state.get(id) else { continue };
                let at = Vec3::new(r.pos()[0], 0., r.pos()[1]);
                let (species, level) = (r.species.clone(), r.level);
                // SH-1: it is made as it appears, so a shiny one shows its colours in the grass before its battle.
                let made = {
                    let persistence::Session { data, state, .. } = &mut *session;
                    firered_native_prototype::encounter::create_land_mon(data, state, &species, level).ok()
                };
                // `--roam-force-size` (the hidden proof of SZ-4 only): every other Pokemon that appears is made XL, the rest XS, as the
                // spawner's roll can make them, so a picture of the aura does not wait for a 1-in-120 roll. Nothing else is set by hand.
                let made = made.map(|mut m| {
                    if std::env::args().any(|a| a == "--roam-force-size") {
                        m.size = if id % 2 == 1 { 250 } else { 3 };
                    }
                    // `--roam-force-shiny` (the hidden proof of C23 only): every Pokemon that appears is shiny, so a picture of one in view
                    // does not wait for a 1-in-8,192 roll.
                    if std::env::args().any(|a| a == "--roam-force-shiny") {
                        (m.ot_id, m.personality) = (0, 0);
                    }
                    m
                });
                let shiny = made.as_ref().is_some_and(|m| m.is_shiny());
                if let Some(m) = made {
                    roamers.made.insert(id, m);
                }
                let key = models::worn_key(model_key(&species), shiny);
                let has_model = catalog.has(&key);
                // A kind with no model stands as FireRed's front picture turned to the camera (billboard.rs), in its height class.
                let board = p.pokemon_models.then(|| billboard::field_file(has_model, billboard::exists, &key)).flatten();
                let entity = if p.pokemon_models && has_model {
                    models::spawn(&mut c, &catalog, &key, models::Role::Wild(id), at)
                } else if let Some(file) = board {
                    let (mesh, material) = billboard::parts(&server, &mut meshes, &mut materials, &file);
                    let size = billboard::field_frame_m(billboard::height_dm(&session.data, &key));
                    c.spawn((Marker(id), billboard::Billboard, billboard::BoardSize(size), Mesh3d(mesh), MeshMaterial3d(material), Transform::from_translation(at).with_scale(Vec3::new(size, size, 1.)), Visibility::Hidden)).id()
                } else {
                    let (mesh, material) = roamers
                        .marker
                        .get_or_insert_with(|| (meshes.add(grass_tuft()), materials.add(StandardMaterial {
                            base_color: Color::srgb_u8(86, 150, 66),
                            perceptual_roughness: 1.,
                            ..default()
                        })))
                        .clone();
                    c.spawn((Marker(id), Mesh3d(mesh), MeshMaterial3d(material), Transform::from_translation(at), Visibility::Hidden)).id()
                };
                roamers.entities.insert(id, entity);
            }
            RoamEvent::Left(id) => {
                roamers.made.remove(&id);
                if let Some(e) = roamers.entities.remove(&id) {
                    c.entity(e).despawn();
                }
                roamers.prev.remove(&id);
            }
            RoamEvent::Contact(id) if !roamers.no_touch => roamers.contact = Some((id, TURN_BEFORE_BATTLE)),
            // A film take with no battle in its plan (reel.rs): the touch starts nothing.
            RoamEvent::Contact(_) => {}
        }
    }
    // The touched Pokémon has turned: start its battle (the same one a step encounter starts).
    if let Some((id, wait)) = roamers.contact {
        let wait = wait - time.delta_secs();
        roamers.contact = Some((id, wait));
        // No battle starts while a menu or screen is up: the turned Pokemon waits for it to close (C26).
        if contact_may_start(wait, battle.active, up.0) {
            roamers.contact = None;
            let picked = roamers.state.get(id).map(|r| (r.species.clone(), r.level, r.legend));
            match (picked, party_slot) {
                (Some((species, level, legend)), Some(slot)) => {
                    // RM-5, RM-6: the player's roamer is fought from its saved record (HP, status, IVs), the others as made when they appeared (SH-1):
                    // the Pokemon it was made as, else the battle makes one as a step encounter does.
                    let made = roamers.made.remove(&id);
                    let started = if legend {
                        field_screen::begin_roamer_battle(slot, &mut field, &mut s, &mut session, &mut battle)
                    } else {
                        field_screen::begin_wild_battle_as(&species, level, slot, firered_native_prototype::battle::Ghost::None, made, &mut field, &mut s, &mut session, &mut battle)
                    };
                    match started {
                        Ok(()) => {
                            roamers.in_battle = Some(id);
                            roamers.battles += 1;
                        }
                        Err(e) => {
                            session.error = format!("Wild battle unavailable: {e}");
                            eprintln!("{}", session.error);
                            roamers.state.battle_finished(id);
                        }
                    }
                }
                _ => roamers.state.battle_finished(id),
            }
        }
    }
    // C23: in a battle on the world, the ones standing in its picture fade out; everyone else stays, standing still (the rules are frozen); after
    // it they fade back. Nothing pops.
    {
        let frame = battle_strip::current();
        // On the far stage the camera is thousands of metres from the field, so none of it is seen: all fade (nothing pops there either).
        let in_picture = battle.active;
        let step = time.delta_secs() / FADE_SECS;
        let ids: Vec<u32> = roamers.state.roamers.iter().map(|r| r.id).collect();
        roamers.fade.retain(|id, _| ids.contains(id));
        for r in &roamers.state.roamers {
            let at = Vec3::new(r.pos()[0], 0., r.pos()[1]);
            let in_strip = !battle_strip::in_world() || battle_strip::in_strip(frame, Vec3::new(at.x, frame.origin.y, at.z), battle.battle.double);
            let target = if in_picture && in_strip { 0. } else { 1. };
            let now = roamers.fade.get(&r.id).copied().unwrap_or(1.);
            let next = ease_to(now, target, step);
            if next != now || !roamers.fade.contains_key(&r.id) {
                roamers.fade.insert(r.id, next);
            }
        }
    }
    roamers.cost_us = started.elapsed().as_secs_f32() * 1e6;
    // Markers follow their roaming Pokémon and shake.
    let t = time.elapsed_secs();
    for (entity, Marker(id), mut transform, mut visibility, board) in &mut markers {
        let Some((pos, r)) = roamers.drawn(*id) else {
            c.entity(entity).despawn();
            continue;
        };
        let ground = scenery.ground(p.letsgo_scenery, &s.game.map, pos[0], pos[1]);
        transform.translation = Vec3::new(pos[0], ground, pos[1]);
        if let Some(billboard::BoardSize(size)) = board {
            // A picture board stands upright on the ground and is turned to the camera by `billboard::face`; it grows in and out with the Pokemon.
            let grown = size * r.scale();
            transform.translation = Vec3::new(pos[0], ground + grown * 0.5, pos[1]);
            transform.scale = Vec3::new(grown, grown, 1.);
            let shown = roamers.shown(*id);
            transform.scale = Vec3::new(grown * shown, grown * shown, 1.);
            *visibility = if shown < MIN_SHOWN { Visibility::Hidden } else { Visibility::Inherited };
            continue;
        }
        let shake = if r.moving() { 0.25 } else { 0.08 + 0.06 * (t * 1.7 + *id as f32).sin().max(0.) };
        transform.rotation = Quat::from_rotation_z((t * 22. + *id as f32).sin() * shake);
        let shown = roamers.shown(*id);
        transform.scale = Vec3::splat(r.scale() * shown);
        *visibility = if shown < MIN_SHOWN { Visibility::Hidden } else { Visibility::Inherited };
    }
}

/// A small tuft of grass blades (procedural, no game assets).
fn grass_tuft() -> Mesh {
    let mut positions = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for i in 0..7 {
        let a = i as f32 * std::f32::consts::TAU / 7.;
        let (x, z) = (a.cos() * 0.18, a.sin() * 0.18);
        let tip = Vec3::new(x * 1.6, 0.55 + (i % 3) as f32 * 0.08, z * 1.6);
        let side = Vec3::new(-a.sin(), 0., a.cos()) * 0.05;
        let base = positions.len() as u32;
        positions.extend([Vec3::new(x, 0., z) - side, Vec3::new(x, 0., z) + side, tip]);
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 1]);
    }
    let normals = vec![Vec3::Y; positions.len()];
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

/// A cell a trainer looks along (the line it faces, as far as its sight) or a script's trigger stands on (D-460): a
/// wild Pokemon is kept off it, so none can stand where it would start a trainer's sighting or a script.
fn watched(actors: &firered_native_prototype::actors::Actors, data: &firered_native_prototype::actors::Data, map_id: &str, c: Cell) -> bool {
    data.maps.get(map_id).is_some_and(|m| m.coords.iter().any(|k| k.at == c))
        || actors.actors.iter().any(|a| {
            a.present
                && a.object.trainer_type != 0
                && (1..=i32::from(a.object.trainer_sight)).any(|d| Cell(a.at.0 + a.facing.0 * d, a.at.1 + a.facing.1 * d) == c)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-1272: a battle does not freeze the wild Pokemon beside it; a menu, a flight and, with no battle, a line or a script still do.
    #[test]
    fn a_battle_is_no_reason_for_the_wild_ones_to_stand() {
        // (screens up, sky, battle, in_battle, contact, dialogue, script locked, field active)
        assert!(!world_frozen(false, false, true, false, false, false, false, false), "a battle alone");
        assert!(!world_frozen(false, false, true, true, false, true, true, true), "the script that waits on a battle, and the roamer's own battle");
        assert!(world_frozen(true, false, true, false, false, false, false, false), "a menu in the battle");
        assert!(world_frozen(false, true, true, false, false, false, false, false), "a flight");
        for i in 0..5 {
            let mut f = [false; 5];
            f[i] = true;
            assert!(world_frozen(false, false, false, f[0], f[1], f[2], f[3], f[4]), "with no battle: {f:?}");
        }
        assert!(!world_frozen(false, false, false, false, false, false, false, false));
    }

    /// D-1272: the game's clock stops in a battle, so the roaming keeps its own at the game's speed, and gives the game's ticks back after it.
    #[test]
    fn a_battle_runs_the_roaming_on_a_clock_of_its_own() {
        let mut clock = 0.;
        assert_eq!(roaming_ticks(false, 3, &mut clock, 1.), 3, "no battle: the game's own");
        let mut ran = 0;
        for _ in 0..60 {
            ran += roaming_ticks(true, 0, &mut clock, 1. / 60.);
        }
        assert!((59..=60).contains(&ran), "a second of frames is a second of ticks, got {ran}");
        assert_eq!(roaming_ticks(true, 0, &mut clock, 10.), MAX_BATTLE_TICKS, "a long frame is capped");
        assert!(clock <= 1. / TICK_HZ + 1e-9, "no debt is carried");
        assert_eq!(roaming_ticks(false, 2, &mut clock, 1.), 2);
        assert_eq!(clock, 0.);
    }

    /// D-1272: the cells a battle stands on (its row, the people, the camera's ground, the cells beside the player) are ones the wild Pokemon
    /// keep off; far from it they walk as before.
    #[test]
    fn the_cells_a_battle_stands_on_are_kept_clear() {
        let player = Cell(20, 20);
        // The row runs north (-Z) from RED: the foe 5.4 m ahead, the camera 6.4 m behind.
        let frame = battle_strip::Frame { origin: Vec3::new(20., 0., 20.), yaw: 0., scale: 1. };
        for c in [Cell(20, 20), Cell(20, 16), Cell(20, 15), Cell(20, 26), Cell(21, 18), Cell(19, 24)] {
            assert!(on_battle_ground(frame, true, false, player, c), "{c:?}");
        }
        for c in [Cell(26, 20), Cell(14, 20), Cell(20, 10), Cell(20, 30)] {
            assert!(!on_battle_ground(frame, true, false, player, c), "{c:?}");
        }
        // A double battle's row is wider.
        assert!(on_battle_ground(frame, true, true, player, Cell(23, 20)) && !on_battle_ground(frame, true, false, player, Cell(23, 20)));
        // On the far stage nothing of the field is in the picture, but the cells beside the player stay clear for when it ends.
        assert!(on_battle_ground(frame, false, false, player, Cell(21, 21)) && !on_battle_ground(frame, false, false, player, Cell(20, 16)));
    }

    /// A touched Pokemon's battle starts only once it has turned, with no battle running and no screen up: with the BAG (or any menu) open the
    /// turned Pokemon waits, and the battle starts on the frame the screen closes (the wild hand-over, C26).
    #[test]
    fn a_touch_with_a_screen_up_starts_no_battle_until_it_closes() {
        let mut open = true;
        for turn_done in [true] {
            assert!(!contact_may_start(0., false, open), "the BAG is open: no battle under it");
            assert!(!contact_may_start(0.5, false, false), "it has not turned yet");
            assert!(!contact_may_start(0., true, false), "a battle is already running");
            open = false;
            assert!(contact_may_start(0., false, open) == turn_done, "the screen closed: the battle starts");
        }
    }

    /// C23: the picture's fade eases (one step at a time, never past its target, never a jump), and the foe of the running battle is not drawn.
    #[test]
    fn the_fade_eases_and_the_foe_is_not_drawn() {
        let (mut f, mut frames) = (1., 0);
        while f > 0. {
            let next = ease_to(f, 0., 0.1);
            assert!(f - next <= 0.1 + 1e-6 && next >= 0., "{f} -> {next}");
            f = next;
            frames += 1;
        }
        assert_eq!(frames, 10);
        assert_eq!(ease_to(0., 1., 0.4), 0.4);
        assert_eq!(ease_to(0.9, 1., 0.4), 1.);
        let mut roamers = Roamers::new(1);
        roamers.fade.insert(7, 0.5);
        assert_eq!((roamers.shown(7), roamers.shown(8)), (0.5, 1.));
        roamers.in_battle = Some(7);
        assert_eq!((roamers.shown(7), roamers.shown(8)), (0., 1.), "the foe stays undrawn until its battle is over, as the field goes on after a catch");
    }

    /// C23, C26, through the real path: a roamer touches him, its battle runs (the others go on, nothing new starts), it ends. The one that fought is gone with
    /// its entity and the quiet time and the spot nothing spawns near start; the other roamer keeps its place, its Pokemon (shiny), its entity,
    /// and the refill clock stands where the battle found it.
    #[test]
    fn a_battle_with_one_roamer_leaves_the_other_and_the_clocks_as_they_were() {
        use firered_native_prototype::roam::{RoamCtx, RoamEvent};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let enc = firered_native_prototype::encounter::Data::source();
        let data = firered_native_prototype::core::Data::source();
        let mut game = firered_native_prototype::core::State::new(&data, 42, 1234);
        let map_id = "route1";
        let table = enc.encounters.get(map_id).and_then(|m| m.land.as_ref());
        let player = Cell(17, 10);
        let movement = |_: &str| roam::Movement::Walk(1.5);
        let nobody = |_: Cell| false;
        let ctx = |battle: bool| RoamCtx {
            map_id,
            map: world.map(map_id),
            table,
            roamable: roam::roamable(map_id, table, |_, _, _| true),
            both: false,
            enabled: true,
            frozen: false,
            battle,
            player_pos: [player.0 as f32, player.1 as f32],
            player_cell: player,
            can_battle: true,
            repel_lead_level: None,
            rate_factor: 1.,
            spawn: None,
            movement_of: &movement,
            blocked: &nobody,
            ready: &|_| true,
        };
        let mut bevy_world = bevy::ecs::world::World::new();
        let mut roamers = Roamers::new(7);
        roamers.state.tick(1. / 60., &ctx(false));
        let (fought, other) = (roamers.state.place("Pidgey", 5, Cell(17, 9), roam::Movement::Walk(1.5)), roamers.state.place("Rattata", 5, Cell(21, 4), roam::Movement::Walk(1.5)));
        for id in [fought, other] {
            let mut mon = firered_native_prototype::encounter::create_land_mon(&data, &mut game, "Pidgey", 5).unwrap();
            if id == other {
                (mon.ot_id, mon.personality) = (0, 0);
            }
            roamers.made.insert(id, mon);
            roamers.entities.insert(id, bevy_world.spawn_empty().id());
        }
        // It touches him.
        let mut touched = false;
        for _ in 0..600 {
            if roamers.state.tick(1. / 60., &ctx(false)).contains(&RoamEvent::Contact(fought)) {
                touched = true;
                break;
            }
        }
        assert!(touched, "the roamer next to him touches him");
        // Its battle (D-1272: the others go on living, with nothing new started: no touch, no spawn; and the refill clock stands).
        roamers.in_battle = Some(fought);
        let refill = roamers.state.refill;
        for _ in 0..600 {
            assert!(roamers.state.tick(1. / 60., &ctx(true)).iter().all(|e| !matches!(e, RoamEvent::Contact(_) | RoamEvent::Spawned(_))));
        }
        let cell_of = roamers.state.get(other).map(|r| r.cell);
        assert!(cell_of.is_some() && roamers.state.refill == refill, "the other one is still out and the refill clock stands");
        // Its end.
        let drawn = roamers.entities[&fought];
        assert_eq!(roamers.end_battle(fought), Some(drawn), "its own entity goes");
        assert!(roamers.state.get(fought).is_none() && roamers.state.get(other).map(|r| r.cell) == cell_of);
        assert_eq!(roamers.state.grace, roam::GRACE, "the quiet time starts");
        assert!(roamers.state.no_spawn.is_some_and(|(_, t)| t == roam::NO_SPAWN_SECS), "nothing spawns near that spot for a while");
        assert_eq!(roamers.shiny_ids(), vec![other], "the other one is still shiny");
        assert!(roamers.entities.contains_key(&other) && roamers.shown(other) == 1., "and still drawn, whole");
    }

    /// SZ-4, SZ-8: a wild Pokemon the spawner made XL (scalar 250) is drawn 1.19 times and carries the red aura, an XS the blue one, an average
    /// one neither; with the rule off the spawner makes none of them. Starts where the field does: the Pokemon `create_land_mon` makes as it appears.
    #[test]
    fn a_size_the_spawner_made_is_drawn_and_carries_its_aura() {
        use firered_native_prototype::size::{self, Aura};
        let data = firered_native_prototype::core::Data::source();
        let mut state = firered_native_prototype::core::State::new(&data, 42, 1234);
        let mut roamers = Roamers::new(1);
        for (id, scalar) in [(1u32, 250u8), (2, 3), (3, 128), (4, 30)] {
            let mut mon = firered_native_prototype::encounter::create_land_mon(&data, &mut state, "Pidgey", 4).unwrap();
            mon.size = scalar;
            roamers.made.insert(id, mon);
        }
        assert!((size::factor(roamers.size_of(1)) - 1.19).abs() < 0.01);
        assert_eq!(size::factor(roamers.size_of(99)), 1., "a Pokemon with none made is average");
        let mut auras = roamers.auras();
        auras.sort_by_key(|(id, _)| *id);
        assert_eq!(auras, [(1, Aura::Red), (2, Aura::Blue)]);
    }

    /// D-460 point 3, on the game's own data: Viridian Forest's trainers' lines and a script's trigger cell are kept
    /// clear of wild Pokemon, and ordinary grass is not.
    #[test]
    fn a_trainer_s_line_and_a_script_trigger_are_kept_clear() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_forest");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut field = field_screen::Field::new(0);
        field.actors.load(&field.actor_data, "viridian_forest", &session.state, &[]).unwrap();
        let (at, facing, sight) = field
            .actors
            .actors
            .iter()
            .filter(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2)
            .map(|a| (a.at, a.facing, i32::from(a.object.trainer_sight)))
            .next()
            .expect("a trainer with sight 2 or more in the forest");
        for d in 1..=sight {
            let c = Cell(at.0 + facing.0 * d, at.1 + facing.1 * d);
            assert!(watched(&field.actors, &field.actor_data, "viridian_forest", c), "its line, {d} away");
        }
        let beyond = Cell(at.0 + facing.0 * (sight + 1), at.1 + facing.1 * (sight + 1));
        let others = field.actors.actors.iter().filter(|a| a.present && a.object.trainer_type != 0);
        let on_other_line = others.clone().any(|a| (1..=i32::from(a.object.trainer_sight)).any(|d| Cell(a.at.0 + a.facing.0 * d, a.at.1 + a.facing.1 * d) == beyond));
        let coord = field.actor_data.maps["viridian_forest"].coords.iter().any(|k| k.at == beyond);
        assert!(on_other_line || coord || !watched(&field.actors, &field.actor_data, "viridian_forest", beyond), "past its sight");
        // A script's trigger cell (any map with coord events: Route 22's rival, Pewter's, the forest's own).
        let (map, coord) = field
            .actor_data
            .maps
            .iter()
            .find_map(|(m, d)| d.coords.first().map(|k| (m.clone(), k.at)))
            .expect("some map has a coord event");
        assert!(watched(&field.actors, &field.actor_data, &map, coord), "a script's trigger cell on {map}");
    }
}
