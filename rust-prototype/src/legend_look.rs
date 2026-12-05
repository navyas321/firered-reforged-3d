//! What Birth Island's rock looks like (0.24.0): the triangle of stones DEOXYS waits in, an upright three-sided stone in the colours
//! SetDeoxysTrianglePalette loads by the touches done (legend::PALETTE), which slides to its next place over FireRed's frames
//! (legend::RockMove) and bursts into shards flung outward when the last touch wakes DEOXYS (FLDEFF_DESTROY_DEOXYS_ROCK). It is made
//! here from plain geometry, not drawn as a ball standing in for it (people-models.json: METEORITE is drawn "with area" by this).
use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use firered_native_prototype::legend as lg;

/// A piece of the stone (its dark side, its middle one or its light faces: PALETTE's order).
#[derive(Component)]
pub(super) struct Stone;
/// A shard of the burst: where it goes, how it turns, and its age in seconds.
#[derive(Component)]
pub(super) struct Shard {
    vel: Vec3,
    spin: Vec3,
    age: f32,
}

/// How long a shard flies, and the pull that brings it down (tiles a second, and a second squared).
const SHARD_LIFE: f32 = 1.3;
const GRAVITY: f32 = 14.;
const SHARDS: usize = 16;

pub(super) struct Art {
    stone: [Handle<Mesh>; 3],
    colours: [Handle<StandardMaterial>; 3],
    shard: Handle<Mesh>,
}

/// A flat-shaded mesh from triangles, each with its own normal.
fn flat(tris: &[([f32; 3], [f32; 3], [f32; 3])]) -> Mesh {
    let (mut pos, mut nrm) = (Vec::new(), Vec::new());
    for (a, b, c) in tris {
        let n = (Vec3::from(*b) - Vec3::from(*a)).cross(Vec3::from(*c) - Vec3::from(*a)).normalize_or_zero();
        pos.extend([*a, *b, *c]);
        nrm.extend([n.to_array(); 3]);
    }
    let n = pos.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32((0..n).collect()))
}

/// The stone: a flat triangle standing upright (a base of one tile and a little less in height, a hand thick), as three meshes by colour:
/// the two faces (light), the left slope with the base (dark) and the right slope (middle).
fn stone() -> [Mesh; 3] {
    let (half, high, thick) = (0.55_f32, 1.0_f32, 0.14_f32);
    let (a, b, c) = ([-half, 0., 0.], [half, 0., 0.], [0., high, 0.]);
    let z = |p: [f32; 3], d: f32| [p[0], p[1], d];
    let (af, bf, cf) = (z(a, thick), z(b, thick), z(c, thick));
    let (ab, bb, cb) = (z(a, -thick), z(b, -thick), z(c, -thick));
    // Wound so each side looks out of the stone.
    let faces = flat(&[(af, bf, cf), (bb, ab, cb)]);
    let left = flat(&[(ab, af, cf), (ab, cf, cb), (ab, bb, bf), (ab, bf, af)]);
    let right = flat(&[(bf, bb, cb), (bf, cb, cf)]);
    [left, right, faces]
}

/// A shard: a small four-sided splinter of the rock.
fn shard() -> Mesh {
    let (top, a, b, c) = ([0., 0.5, 0.], [-0.3, -0.25, 0.25], [0.3, -0.25, 0.25], [0., -0.25, -0.35]);
    flat(&[(top, a, b), (top, b, c), (top, c, a), (a, c, b)])
}

fn colour(rgb: [u8; 3]) -> Color {
    Color::srgb_u8(rgb[0], rgb[1], rgb[2])
}

pub(super) fn update(
    mut c: Commands,
    s: Res<Simulation>,
    p: Res<Preferences>,
    field: Res<field_screen::Field>,
    session: Res<persistence::Session>,
    scenery: Res<models::Scenery>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut art: Local<Option<Art>>,
    mut burst_seen: Local<bool>,
    mut stones: Query<(Entity, &mut Transform, &mut Visibility), (With<Stone>, Without<Shard>)>,
    mut shards: Query<(Entity, &mut Shard, &mut Transform), Without<Stone>>,
) {
    if s.game.map != "birth_island_exterior" {
        for (e, ..) in &stones {
            c.entity(e).despawn();
        }
        for (e, ..) in &shards {
            c.entity(e).despawn();
        }
        *burst_seen = false;
        return;
    }
    let num = usize::from(session.state.events.var_get(lg::VAR_NUM).unwrap_or(0)).min(10);
    let art = art.get_or_insert_with(|| {
        let [left, right, faces] = stone();
        Art {
            stone: [meshes.add(left), meshes.add(right), meshes.add(faces)],
            colours: std::array::from_fn(|i| materials.add(StandardMaterial { base_color: colour(lg::PALETTE[0][i]), perceptual_roughness: 0.95, reflectance: 0.1, ..default() })),
            shard: meshes.add(shard()),
        }
    });
    // The colours SetDeoxysTrianglePalette loads for the touches done.
    for (i, handle) in art.colours.iter().enumerate() {
        if let Some(m) = materials.get_mut(handle) {
            m.base_color = colour(lg::PALETTE[num][i]);
        }
    }
    if stones.is_empty() {
        for i in 0..3 {
            c.spawn((Stone, Mesh3d(art.stone[i].clone()), MeshMaterial3d(art.colours[i].clone()), Transform::default(), Visibility::Hidden));
        }
    }
    // Where it stands (its object's place, which the slide moves from its old place to the new one) and that it is there at all.
    let place = field.actors.displayed(lg::LOCALID_ROCK).map(|(at, _)| {
        let slid = field.legend.rock.map_or((0., 0.), |r| r.offset());
        (at[0] + slid.0, at[1] + slid.1)
    });
    for (_, mut t, mut v) in &mut stones {
        match place {
            Some((x, z)) => {
                t.translation = Vec3::new(x, scenery.ground(p.letsgo_scenery, &s.game.map, x, z), z);
                *v = Visibility::Inherited;
            }
            None => *v = Visibility::Hidden,
        }
    }
    // The burst: when the rock is broken (the frame it is hidden at) the shards fly outward from where it stood, each its own way.
    match field.legend.burst {
        Some(frame) if frame >= lg::BURST_FRAME && !*burst_seen => {
            *burst_seen = true;
            let at = field.actors.actors.iter().find(|a| a.object.local_id == lg::LOCALID_ROCK).map(|a| (a.at.0 as f32, a.at.1 as f32));
            if let Some((x, z)) = at {
                let ground = scenery.ground(p.letsgo_scenery, &s.game.map, x, z);
                for i in 0..SHARDS {
                    let angle = i as f32 * 2.399;
                    let out = 1.6 + (i % 3) as f32 * 0.8;
                    let vel = Vec3::new(angle.cos() * out, 4. + (i % 4) as f32 * 0.9, angle.sin() * out);
                    let size = 0.12 + (i % 5) as f32 * 0.03;
                    c.spawn((
                        Shard { vel, spin: Vec3::new(5. + i as f32, 7. - i as f32 * 0.5, 3. + (i % 3) as f32), age: 0. },
                        Mesh3d(art.shard.clone()),
                        MeshMaterial3d(art.colours[i % 3].clone()),
                        Transform::from_translation(Vec3::new(x, ground + 0.5, z)).with_scale(Vec3::splat(size * 2.)),
                    ));
                }
            }
        }
        None => *burst_seen = false,
        _ => {}
    }
    let dt = time.delta_secs();
    for (e, mut shard, mut t) in &mut shards {
        shard.age += dt;
        if shard.age > SHARD_LIFE {
            c.entity(e).despawn();
            continue;
        }
        shard.vel.y -= GRAVITY * dt;
        t.translation += shard.vel * dt;
        t.rotate(Quat::from_euler(EulerRot::XYZ, shard.spin.x * dt, shard.spin.y * dt, shard.spin.z * dt));
    }
}
