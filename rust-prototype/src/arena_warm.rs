//! The arena of the place RED walks in is drawn once, unseen, ahead of its first battle, so that the battle does not wait behind
//! its cover for the drawing to be built (MEW's stood about five seconds, BUG-5e1a7c72's hold). One place's arena is held at a
//! time and let go when the place's arena changes; its parts are shown a couple a picture, and only while nothing is being
//! built, so the walk does not hitch.

use super::*;

/// How long another arena must be the place's before it is taken up (a path through grass changes the ground at every step).
const SETTLE_SECS: f32 = 2.;
/// Pictures its parts stand hidden while they are given their materials.
const REVEAL_FROM: u32 = 6;
const MESHES_A_PICTURE: usize = 2;
/// Pictures it stays after its last part is shown.
const PICTURES_AFTER: u32 = 30;
/// Its size before the lens: under one pixel.
const UNSEEN: f32 = 1e-5;

/// The arena scene being drawn: its file, and the pictures counted before and after all of it is shown.
#[derive(Component)]
pub(crate) struct ArenaWarm {
    file: String,
    pictures: u32,
    after: u32,
}

#[derive(Default)]
pub(crate) struct Warmed {
    /// The files of the arena taken up, and those asked for now with how long they have been.
    wanted: Vec<String>,
    asked: Vec<String>,
    since: f32,
    /// The scenes kept in memory for `wanted`, and the files still to be drawn.
    held: Vec<(String, Handle<Scene>)>,
    queue: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn warm_arena(mut c: Commands, screen: Res<battle_screen::Screen>, s: Res<Simulation>, stages: Res<Stages>, p: Res<Preferences>, server: Res<AssetServer>, pipelines: Option<Res<super::super::title_gate::PipelinesIdle>>, time: Res<Time<Real>>, camera: Query<Entity, With<SceneCamera>>, mut roots: Query<(Entity, &mut ArenaWarm)>, children: Query<&Children>, mut parts: Query<&mut Visibility, With<Mesh3d>>, mut state: Local<Warmed>) {
    // (a battle draws its own; one not finished is drawn again after it)
    if screen.active || !enabled(&p, &stages) {
        for (e, warm) in &roots {
            state.held.retain(|(f, _)| *f != warm.file);
            state.queue.push(warm.file.clone());
            c.entity(e).despawn();
        }
        return;
    }
    let map = s.world.maps.iter().find(|m| m.id == s.game.map);
    let cell = map.map_or(0, |map| s.game.position.1 as usize * map.width() + s.game.position.0 as usize);
    let now = place_scenes(&stages, &s.game.map, map, cell, s.game.surf.is_some());
    if now != state.asked {
        state.asked = now.clone();
        state.since = 0.;
    } else {
        state.since += time.delta_secs();
    }
    if now != state.wanted && (state.wanted.is_empty() || state.since >= SETTLE_SECS) {
        state.held.retain(|(f, _)| now.contains(f));
        state.queue = now.iter().filter(|f| !state.held.iter().any(|(h, _)| h == *f)).rev().cloned().collect();
        for (e, warm) in &roots {
            if !now.contains(&warm.file) {
                c.entity(e).despawn();
            }
        }
        state.wanted = now;
    }
    let idle = pipelines.is_none_or(|p| p.0);
    if let Some((e, mut warm)) = roots.iter_mut().next() {
        if children.iter_descendants(e).next().is_some() {
            warm.pictures += 1;
        }
        if warm.pictures >= REVEAL_FROM && idle {
            let hidden: Vec<Entity> = children.iter_descendants(e).filter(|d| parts.get(*d).is_ok_and(|v| *v != Visibility::Visible)).take(MESHES_A_PICTURE).collect();
            if hidden.is_empty() {
                warm.after += 1;
            }
            for part in hidden {
                if let Ok(mut visibility) = parts.get_mut(part) {
                    *visibility = Visibility::Visible;
                }
            }
        }
        let failed = state.held.iter().any(|(f, h)| *f == warm.file && server.load_state(h).is_failed());
        if failed || warm.after >= PICTURES_AFTER && idle {
            c.entity(e).despawn();
        }
    } else if let (Ok(camera), true) = (camera.single(), idle) {
        if let Some(file) = state.queue.pop() {
            let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(file.clone()));
            state.held.push((file.clone(), scene.clone()));
            let at = Transform::from_xyz(0., 0., -1.).with_scale(Vec3::splat(UNSEEN));
            c.spawn((ArenaWarm { file, pictures: 0, after: 0 }, SceneRoot(scene), at, Visibility::Hidden, ChildOf(camera)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-5e1a7c74: the kinds of drawing a room asks for beyond the places outdoors are drawn unseen once, after the arenas.
    #[test]
    fn the_rooms_kinds_are_drawn_once_after_the_arenas() {
        let mut state = Warmed { queue: vec!["arena".into()], ..Default::default() };
        let drawn: Vec<String> = std::iter::from_fn(|| next_file(&mut state, Some("zones"))).collect();
        assert_eq!(drawn.len(), 1 + ROOM_KIT.len(), "{drawn:?}");
        assert_eq!(drawn[0], "arena");
        assert!(ROOM_KIT.iter().all(|file| drawn.contains(&format!("zones/{file}"))));
        assert_eq!(next_file(&mut state, Some("zones")), None, "once in a run of the game");
        assert_eq!(next_file(&mut Warmed::default(), None), None, "no made world: nothing of it");
    }
}
