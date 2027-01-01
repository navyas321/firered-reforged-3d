//! The Pokemon that follows you, in the field (design POKEMON-follower-summary-and-moves.md section 4; the rules are follower.rs).
//! `observe` looks at the player each frame (where he is drawn, the pace he goes, the map) and keeps the trail of his way; the Pokemon
//! is drawn where the trail has it (models.rs `Role::Follower`) with Let's Go's own clips and model size. `talk` is A facing it (FP-9).
use super::*;
use firered_native_prototype::follower::{self, Hidden, Scene, Trail};

/// Where the follower is drawn this frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drawn {
    pub at: [f32; 2],
    pub face: [f32; 2],
    pub lift: f32,
    pub gone: f32,
    pub moving: bool,
    /// The size it is drawn at while it goes into or comes out of its ball (1 when it stands out).
    pub pop: f32,
    /// Its ball while it goes in or comes out: (coming out, seconds into the ball's clip), and the ball item (poke_ball) it was caught in.
    pub ball: Option<(bool, f32)>,
    pub item: u16,
}

/// How long the Pokemon stays put away after a script last moved the player (seconds): a scene's steps with pauses between them are one scene.
const SCENE_HOLD: f32 = 0.6;

/// D-582: the Pokemon of the Route 5 Day Care's hand-over, while the man walks it to the door or back (day_care_walk.rs `Escort`). It is
/// drawn through the follower's own model and clips (no new kind of object): `observe` puts it in `Follow` in place of the player's follower.
#[derive(Resource, Default)]
pub(super) struct DayCareScene(Option<Active>);

struct Active {
    escort: firered_native_prototype::day_care_walk::Escort,
    species: u16,
    /// The scene's own script has run (the player was held by it).
    started: bool,
    /// Seconds since the scene was asked for while its script has not held the player yet.
    idle: f32,
}

#[derive(Resource, Default)]
pub(super) struct Follow {
    pub trail: Trail,
    /// The model key of the Pokemon chosen (None: nobody follows under these rules, or nobody is chosen).
    pub key: Option<String>,
    /// The Pokemon that follows is asleep (its status): its model's eyes are shut (D-2017).
    pub asleep: bool,
    /// battle-152-plus-pictures-census: the picture it is drawn as when its look has no model (billboard::follower_file: its look's front
    /// picture, the shiny one when it is shiny), with its frame height in metres. None: it has a model, or no picture is there.
    pub card: Option<(String, f32)>,
    /// Its party slot (D-589: a field move it does is done by this model itself, not by a second one).
    pub slot: Option<usize>,
    /// Why it is not drawn (None: it is).
    pub hidden: Option<Hidden>,
    /// Where and how it is drawn now; None while put away.
    pub drawn: Option<Drawn>,
    /// The pace of the player's step in tiles a second: the pace its walking clip is played at.
    pub pace: Option<f32>,
    /// The player is talking to it: it is turned to him.
    turned: bool,
    head: Option<[f32; 2]>,
    scene: f32,
    /// Smooth following: the heading it is drawn with (eased toward the trail's), and how long since it last moved.
    shown_face: Option<[f32; 2]>,
    still_for: f32,
    /// Going into its ball when a battle starts and out of it when it is over (follower::Pop).
    pop: follower::Pop,
    /// The Pokemon stands beside the player now and fights first: a battle's start has it walk in with no ball (battle_director.rs).
    pub entrance: Option<follower::Entrance>,
}

/// One look at the player, drawn at `head`: the trail takes it. Across a map's edge (a connection between the two maps) the trail is carried
/// over by how far the cell he lands on is from the cell beyond the edge he left from; through a door or stairs it starts again at him.
pub(super) fn look(trail: &mut Trail, world: &World, game: &Game, head: [f32; 2]) {
    let seam = (trail.map() != game.map)
        .then(|| trail.head().filter(|_| world.map(trail.map()).connections.iter().any(|c| c.map == game.map)))
        .flatten()
        .map(|last| [game.position.0 as f32 - (last[0] + game.facing.0 as f32), game.position.1 as f32 - (last[1] + game.facing.1 as f32)]);
    // A door, stairs or warp (another map, no seam, a trail already begun): it stands on the cell behind him, not inside him (BUG-54744fcb).
    if seam.is_none() && trail.map() != game.map && trail.head().is_some() {
        trail.through_door(&game.map, head, [game.facing.0 as f32, game.facing.1 as f32]);
        return;
    }
    // Set down otherwise (a game just loaded, a jump on the same map): a free cell behind him or beside him, never his own.
    if seam.is_none() && trail.jumps(head) {
        let map = world.map(&game.map);
        let free = |x, z| map.terrain_walkable(firered_native_prototype::Cell(x, z)) && !map.water(firered_native_prototype::Cell(x, z));
        let at = follower::set_down(head, [game.facing.0 as f32, game.facing.1 as f32], free);
        trail.seed(&game.map, at, head);
        return;
    }
    trail.observe(&game.map, head, game.motion.as_ref().is_some_and(|m| m.jump), seam);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn observe(
    mut follow: ResMut<Follow>,
    s: Res<Simulation>,
    p: Res<Preferences>,
    time: Res<Time>,
    session: Res<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    catalog: Option<Res<models::Catalog>>,
    mut scene: ResMut<DayCareScene>,
    director: Res<super::battle_director::Director>,
) {
    let follow = &mut *follow;
    let head = [s.displayed.x, s.displayed.z];
    look(&mut follow.trail, &s.world, &s.game, head);
    // A script moving the player (FP-8): it steps aside until he has control again.
    let moved = follow.head.is_some_and(|h| (h[0] - head[0]).hypot(h[1] - head[1]) > 1e-4);
    follow.head = Some(head);
    follow.scene = if s.game.script_locked && moved { SCENE_HOLD } else { (follow.scene - time.delta_secs()).max(0.) };
    let scripted = s.game.script_locked && follow.scene > 0.;
    // The pace of the player's step, the way the player's own clip is chosen (models.rs).
    let grid = s.game.motion.as_ref().filter(|m| m.from != m.to && m.target_map == s.game.map).map(|m| {
        firered_native_prototype::gait::step_pace(((m.to.0 - m.from.0) as f32).hypot((m.to.1 - m.from.1) as f32), u16::from(m.duration))
    });
    follow.pace = if s.free_active && !s.game.script_locked {
        grid.or(Some(s.free.pace))
    } else if grid.is_some() {
        grid
    } else if s.game.script_locked {
        field.actors.player_pace()
    } else {
        None
    };
    // Who follows, by the one rule.
    let party = &session.state.party;
    let rule = session.state.rules().following_pokemon();
    let who = firered_native_prototype::follower::who(party).map(|i| &party[i]);
    follow.slot = firered_native_prototype::follower::who(party).filter(|_| rule);
    follow.asleep = who.is_some_and(|m| firered_native_prototype::sleep_look::asleep(m.status));
    follow.key = who.filter(|_| rule).map(|m| models::species_form_key(&session.data, m.species, m.form));
    let (model, height, stride) = match (&catalog, &follow.key) {
        (Some(c), Some(key)) if p.pokemon_models => (c.has(key), c.height(key), c.stride(key)),
        _ => (false, 0., [0.; 3]),
    };
    // A look with no model is FireRed's picture standing up (the Brilliant Diamond fallback, "Following Pokemon"): the
    // look's own key (an UNOWN's letter, DEOXYS's ATTACK Forme: fr_forms::pokemon_key) and its shiny colours, in its height class.
    follow.card = match (who, &follow.key) {
        (Some(m), Some(key)) if p.pokemon_models && catalog.is_some() && !model => {
            let look = firered_native_prototype::fr_forms::pokemon_key(&session.data, m, key.clone());
            super::billboard::follower_file(super::billboard::exists, &look, m.is_shiny())
                .map(|file| (file, super::billboard::field_frame_m(super::billboard::height_dm(&session.data, key))))
        }
        _ => None,
    };
    let height = follow.card.as_ref().map_or(height, |(_, h)| *h);
    // How far behind it walks: its own size, so no kind overlaps RED (follower::gap_for).
    let gap = match (&catalog, &follow.key) {
        (Some(c), Some(key)) if model => {
            // `size` is written for scenery things only (a Pokemon entry has none), so the drawn envelope (scaled, in the world's
            // units) is the footprint; a kind without one is judged by half its drawn height.
            let s = c.size(key);
            let env = c.turn_envelope(key).map(|e| e.0).or_else(|| (s.x == 0. && s.z == 0.).then(|| c.height(key) / 2.));
            follower::gap_for([s.x, s.y, s.z], env)
        }
        _ => follower::GAP,
    };
    follow.trail.set_gap(gap);
    let view = Scene {
        rule,
        mon: who,
        // It has a look: its model, or its picture.
        model: model || follow.card.is_some(),
        height,
        inside: s.world.map(&s.game.map).inside_building(),
        mount: s.game.mount.map(|m| (m.ticks_per_tile(), stride)),
        scripted,
        battle: battle.active,
    };
    follow.hidden = follower::hidden(&view);
    // Into the ball for a battle and out of it again: what the rules say stands beside the player is asked as if no battle were on.
    let asked = follower::hidden(&Scene { battle: false, ..view });
    let want = asked.is_none().then(|| follow.key.clone()).flatten();
    // The lead that walks into a world battle goes into no ball: it stays as it is while the start's swirl shows the field.
    let walks_in = battle.active && battle.integrated && follow.entrance == Some(follower::Entrance::WalksIn) && (!director.directing() || !director.covered());
    let pop = follow.pop.step(want.as_deref(), battle.active, walks_in, time.delta_secs());
    let item = who.map_or(4, |m| m.poke_ball);
    if !s.game.dialogue.is_some() {
        follow.turned = false;
    }
    let trail = &follow.trail;
    // Its place is water (he surfed here, or a warp set him on the shore): nothing is drawn there, not a shape under the sea.
    let wet = trail.map() == s.game.map && trail.stands_in_water(|x, z| s.world.map(&s.game.map).water(firered_native_prototype::Cell(x, z)));
    follow.drawn = pop.filter(|_| asked.is_none() && !wet).map(|look| {
        let mut face = trail.facing();
        if follow.turned {
            let (at, to) = (trail.at(), head);
            let d = [to[0] - at[0], to[1] - at[1]];
            let len = d[0].hypot(d[1]);
            if len > 1e-3 {
                face = [d[0] / len, d[1] / len];
            }
        }
        // Smooth following: the heading swings (never flips) and the walking clip holds across the half-beat between two steps. A warp (the
        // trail starting again) shows the new heading at once.
        let (face, still_for, moving) = follower::smooth(follow.shown_face, follow.still_for, face, trail.moving(), trail.gone(), time.delta_secs());
        follow.shown_face = Some(face);
        follow.still_for = still_for;
        Drawn { at: trail.at(), face, lift: trail.lift(), gone: trail.gone(), moving, pop: look.size, ball: look.ball, item }
    });
    // Who fights first: the lead Pokemon able to battle, which is what the battle's own first slot is.
    if !battle.active {
        let lead = party.iter().position(|m| m.species != 0 && m.hp > 0 && !m.is_egg);
        // It is "out" when it stands beside the player, or when only its size or the player's mount keeps it from being drawn (too tall for
        // a doorway, too slow for a bicycle): the first in the party walks into the battle whatever its size, never into a ball.
        let out = follow.drawn.is_some_and(|d| d.pop >= 1.) || matches!(asked, Some(Hidden::TooTallIndoors | Hidden::CannotKeepUp));
        follow.entrance = lead.map(|l| follower::entrance(out, follower::who(party), l));
    }
    day_care_scene(follow, &mut scene, &mut field, &s, &session, &time, catalog.as_deref(), p.pokemon_models);
}

/// D-582: the Day Care's scene, one frame: it starts when the field asked for it (`Field::day_care_walk`), draws the Pokemon where the man's
/// escort has it and ends when the scene's script has let the player go.
#[allow(clippy::too_many_arguments)]
fn day_care_scene(follow: &mut Follow, scene: &mut DayCareScene, field: &mut field_screen::Field, s: &Simulation, session: &persistence::Session, time: &Time, catalog: Option<&models::Catalog>, models_on: bool) {
    if let Some((species, leaving, man, seed, door)) = field.day_care_walk.take() {
        let at = |c: firered_native_prototype::Cell| [c.0 as f32, c.1 as f32];
        scene.0 = Some(Active { escort: firered_native_prototype::day_care_walk::Escort::new(&s.game.map, at(man), at(seed), door, leaving), species, started: false, idle: 0. });
    }
    let Some(active) = scene.0.as_mut() else { return };
    if s.game.script_locked {
        active.started = true;
        active.idle = 0.;
    } else if s.game.pending_script.is_none() {
        active.idle += time.delta_secs();
        if active.started || active.idle > 0.75 {
            scene.0 = None;
            return;
        }
    }
    let shown = field.actors.displayed(1).and_then(|(man, _)| active.escort.look(man, time.delta_secs()));
    let key = models::species_form_key(&session.data, active.species, 0);
    follow.key = Some(key.clone());
    // The escorted Pokemon is drawn by its model only: the player's follower's picture is not its.
    follow.card = None;
    follow.hidden = (!models_on || !catalog.is_some_and(|c| c.has(&key))).then_some(firered_native_prototype::follower::Hidden::NoModel);
    follow.drawn = match (shown, follow.hidden) {
        (Some(sh), None) => Some(Drawn { at: sh.at, face: sh.face, lift: 0., gone: 1., moving: sh.moving, pop: 1., ball: None, item: 0 }),
        _ => None,
    };
}

/// A, facing the Pokemon (FP-9): it turns to the player, its cry sounds and one line says how close they are. Nothing else is asked: the
/// press is the player's own A with nobody else on the cell ahead, so a person, a sign or a door there keeps it.
#[allow(clippy::too_many_arguments)]
pub(super) fn talk(
    mut follow: ResMut<Follow>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    team: Res<team_screen::Team>,
    battle: Res<battle_screen::Screen>,
    p: Res<Preferences>,
    mut sound: ResMut<sound_device::SoundPlayer>,
    mut models: Query<&mut super::models::Character>,
) {
    if !s.controls.interact || follow.drawn.is_none() || p.menu || team.open || battle.active {
        return;
    }
    let game = &s.game;
    if game.busy() || game.dialogue.is_some() || game.script_locked || field.active() {
        return;
    }
    let ahead = if s.free_active { s.free.ahead() } else { game.position.offset(game.facing) };
    let pos = if s.free_active { s.free.position } else { [game.position.0 as f32, game.position.1 as f32] };
    let way = if s.free_active { (ahead.0 - pos[0].round() as i32, ahead.1 - pos[1].round() as i32) } else { (game.facing.0, game.facing.1) };
    if !(follower::spoken_to(follow.trail.at(), pos, way) || follower::down_the_lane(follow.trail.at(), pos, way, follow.trail.gap())) || field.actors.occupies(ahead) {
        return;
    }
    let party = &session.state.party;
    let Some(mon) = follower::who(party).map(|i| &party[i]) else { return };
    let name = battle_screen::party_name_of(&session.data, mon);
    sound.sounds.cry(mon.species, firered_native_prototype::sound::CryMode::Normal, 0);
    s.controls.interact = false;
    s.game.dialogue = Some((String::new(), vec![follower::talk_line(&name, mon.friendship)], 0));
    super::models::follower_mood(&mut models, follower::mood_clips(mon.friendship));
    follow.turned = true;
}
