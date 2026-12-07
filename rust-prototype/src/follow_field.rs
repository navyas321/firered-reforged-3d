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
    /// How far out of its ball it is (0 in, 1 out): it grows out of its ball and shrinks back, never blinks.
    pub scale: f32,
}

#[derive(Resource, Default)]
pub(super) struct Follow {
    pub trail: Trail,
    /// The model key of the Pokemon chosen (None: nobody follows under these rules, or nobody is chosen).
    pub key: Option<String>,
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
    was_locked: bool,
    /// How far out of its ball it is, and where and how it was drawn last (kept while it goes back in).
    out: f32,
    last: Option<Drawn>,
    /// The Pokemon stands beside the player now and fights first: a battle's start has it walk in with no ball.
    pub entrance: Option<follower::Entrance>,
    /// What was last logged as the reason it is put away.
    logged: Option<Option<Hidden>>,
    /// Smooth following: the heading it is drawn with (eased toward the trail's), and how long since it last moved.
    shown_face: Option<[f32; 2]>,
    still_for: f32,
}

/// One look at the player, drawn at `head`: the trail takes it. Across a map's edge (a connection between the two maps) the trail is carried
/// over by how far the cell he lands on is from the cell beyond the edge he left from; through a door or stairs it starts again at him.
pub(super) fn look(trail: &mut Trail, world: &World, game: &Game, head: [f32; 2]) {
    let seam = (trail.map() != game.map)
        .then(|| trail.head().filter(|_| world.map(trail.map()).connections.iter().any(|c| c.map == game.map)))
        .flatten()
        .map(|last| [game.position.0 as f32 - (last[0] + game.facing.0 as f32), game.position.1 as f32 - (last[1] + game.facing.1 as f32)]);
    trail.observe(&game.map, head, game.motion.as_ref().is_some_and(|m| m.jump), seam);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn observe(
    mut follow: ResMut<Follow>,
    s: Res<Simulation>,
    p: Res<Preferences>,
    time: Res<Time>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    catalog: Option<Res<models::Catalog>>,
) {
    let follow = &mut *follow;
    let head = [s.displayed.x, s.displayed.z];
    look(&mut follow.trail, &s.world, &s.game, head);
    // A script moving the player (FP-8): it steps aside until he has control again.
    let moved = follow.head.is_some_and(|h| (h[0] - head[0]).hypot(h[1] - head[1]) > 1e-4);
    follow.head = Some(head);
    let (scripted, hold) = follower::scene_hold(s.game.script_locked, follow.was_locked, moved, follow.scene, time.delta_secs());
    follow.scene = hold;
    follow.was_locked = s.game.script_locked;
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
    follow.key = who.filter(|_| rule).map(|m| models::species_form_key(&session.data, m.species, m.form));
    let (model, height, stride) = match (&catalog, &follow.key) {
        (Some(c), Some(key)) if p.pokemon_models => (c.has(key), c.height(key), c.stride(key)),
        _ => (false, 0., [0.; 3]),
    };
    let scene = Scene {
        rule,
        mon: who,
        model,
        height,
        inside: s.world.map(&s.game.map).inside_building(),
        mount: s.game.mount.map(|m| (m.ticks_per_tile(), stride)),
        scripted,
        // A battle's swirl and white-out are drawn over the field: the lead stands there until the white, so it never blinks out at the start;
        // any other goes back into its ball as the battle begins.
        battle: follower::battle_hides(battle.active, battle.integrated, director.directing(), director.player.over_field, follow.entrance == Some(follower::Entrance::Recalled)),
    };
    follow.hidden = follower::hidden(&scene);
    if follow.logged != Some(follow.hidden) {
        follow.logged = Some(follow.hidden);
        eprintln!("[follow] put away: {:?} (script locked {}, battle {})", follow.hidden, s.game.script_locked, battle.active);
    }
    // It comes out of its ball and goes back into it over BALL_SECS; its look is kept while it shrinks.
    follow.out = follower::out_of_ball(follow.out, follow.hidden.is_none(), time.delta_secs());
    // Who fights first: the lead Pokemon able to battle, which is what the battle's own first slot is.
    let lead = party.iter().position(|m| m.species != 0 && m.hp > 0 && !m.is_egg);
    let following = follower::who(party);
    if !battle.active {
        follow.entrance = lead.map(|l| follower::entrance(follow.drawn.is_some() && follow.out >= 1., following, l));
    }
    if !s.game.dialogue.is_some() {
        follow.turned = false;
    }
    let trail = &follow.trail;
    follow.drawn = follow.hidden.is_none().then(|| {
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
        Drawn { at: trail.at(), face, lift: trail.lift(), gone: trail.gone(), moving, scale: 1. }
    });
    if follow.drawn.is_some() {
        follow.last = follow.drawn;
    } else if follow.out > 0. && follow.key.is_some() {
        // Going back into its ball: it stays where it stood, shrinking.
        follow.drawn = follow.last;
    }
    let out = follow.out;
    if let Some(d) = follow.drawn.as_mut() {
        d.scale = out;
        if out < 1. {
            d.moving = false;
        }
    }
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
) {
    if !s.controls.interact || follow.drawn.is_none() || p.menu || team.open || battle.active {
        return;
    }
    let game = &s.game;
    if game.busy() || game.dialogue.is_some() || game.script_locked || s.free_active || field.active() {
        return;
    }
    let ahead = game.position.offset(game.facing);
    let at = follow.trail.at();
    if (at[0].round() as i32, at[1].round() as i32) != (ahead.0, ahead.1) || field.actors.occupies(ahead) {
        return;
    }
    let party = &session.state.party;
    let Some(mon) = follower::who(party).map(|i| &party[i]) else { return };
    let name = battle_screen::party_name_of(&session.data, mon);
    sound.sounds.cry(mon.species, firered_native_prototype::sound::CryMode::Normal, 0);
    s.controls.interact = false;
    s.game.dialogue = Some((String::new(), vec![follower::talk_line(&name, mon.friendship)], 0));
    follow.turned = true;
}
