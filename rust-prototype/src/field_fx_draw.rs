//! D-583: draws the effects of the field moves' scenes (field_fx.rs holds the rule): each burst the scene reaches is a set of small unlit
//! pieces placed by `field_fx::piece` every frame at the cell the move works on; they are gone when their life is over.
use super::*;
use firered_native_prototype::field_fx::{self, Kind};

#[derive(Component)]
pub(super) struct FxPiece {
    burst: u32,
    k: u32,
}

struct Live {
    id: u32,
    kind: Kind,
    count: u32,
    centre: Vec3,
    started: f32,
}

#[derive(Resource, Default)]
pub(super) struct FxState {
    live: Vec<Live>,
    serial: u32,
    /// The frame of the scene the last look saw, and whether a flying Pokemon was up (its landing is a burst too).
    last: Option<u32>,
    was_up: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut state: ResMut<FxState>,
    field: Res<field_screen::Field>,
    s: Res<Simulation>,
    session: Res<persistence::Session>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pieces: Query<(Entity, &FxPiece, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut shape: Local<Option<Handle<Mesh>>>,
) {
    let now = time.elapsed_secs();
    let state = &mut *state;
    let shape = shape.get_or_insert_with(|| meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap())).clone();
    let ground = |at: firered_native_prototype::Cell| Vec3::new(at.0 as f32, s.displayed.y, at.1 as f32);
    let mut starts: Vec<(Kind, u32, Vec3)> = Vec::new();
    match field.fx.as_ref() {
        Some(fx) => {
            let frames = fx.frames;
            if let Some(k) = firered_native_prototype::field_move::index_of(&session.data, fx.move_id) {
                let from = state.last.map_or(0, |l| if l > frames { 0 } else { l + 1 });
                for burst in field_fx::effect(k) {
                    if burst.at >= from && burst.at <= frames && burst.kind != Kind::Thump {
                        starts.push((burst.kind, burst.count, ground(fx.target)));
                    }
                }
            }
            // FLY: the landing, when the bird has come down.
            let up = fx.bird.is_some_and(|h| h > 0.05);
            if state.was_up && !up && fx.flying {
                starts.push((Kind::Gust, 14, Vec3::new(s.displayed.x, s.displayed.y, s.displayed.z)));
            }
            state.was_up = up;
            state.last = Some(frames);
        }
        None => {
            if state.was_up {
                starts.push((Kind::Gust, 14, Vec3::new(s.displayed.x, s.displayed.y, s.displayed.z)));
            }
            state.was_up = false;
            state.last = None;
        }
    }
    for (kind, count, centre) in starts {
        state.serial += 1;
        let id = state.serial;
        for k in 0..count {
            let material = materials.add(StandardMaterial { base_color: Color::srgba(1., 1., 1., 0.), unlit: true, alpha_mode: AlphaMode::Blend, fog_enabled: false, ..default() });
            c.spawn((FxPiece { burst: id, k }, Mesh3d(shape.clone()), MeshMaterial3d(material), Transform::from_translation(centre).with_scale(Vec3::ZERO), Visibility::Hidden));
        }
        state.live.push(Live { id, kind, count, centre, started: now });
    }
    state.live.retain(|l| now - l.started <= field_fx::life(l.kind) + 0.05);
    for (entity, tag, mut at, material) in &mut pieces {
        let Some(live) = state.live.iter().find(|l| l.id == tag.burst) else {
            c.entity(entity).despawn();
            continue;
        };
        match field_fx::piece(live.kind, tag.k, live.count, now - live.started) {
            Some(p) => {
                at.translation = live.centre + Vec3::from(p.offset);
                at.scale = if live.kind == Kind::Slash { Vec3::new(p.size * 5., p.size * 0.7, p.size) } else { Vec3::splat(p.size * 2.) };
                if let Some(m) = materials.get_mut(&material.0) {
                    m.base_color = Color::srgba(p.colour[0], p.colour[1], p.colour[2], p.alpha);
                }
                c.entity(entity).try_insert(Visibility::Visible);
            }
            None => {
                c.entity(entity).try_insert(Visibility::Hidden);
            }
        }
    }
}
