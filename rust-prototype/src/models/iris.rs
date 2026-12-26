//! Irises that slide: a two-layer eye's picture composed from its two when a motion moves the iris, from `lg_eye` in the eye material's
//! extras (tools/letsgo/lg_iris.py). The model keeps the ordinary material, so whatever tints, fades or hides a Pokemon goes on
//! working on its eyes: each model wears its own picture, and only that picture's texels change.
use super::{faces::playing_names, Playback};
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{GltfAssetLabel, GltfMaterialExtras};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use std::collections::HashMap;

/// Texels the eye's own coordinates are reached past, as the maker's bake does (char2glb.EYE_MARGIN).
const MARGIN: f32 = 4.;

/// One eye material's `lg_eye`.
#[derive(Debug, Default, Clone, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    /// The eye's picture's own scale, the translate the model's coordinates were written with, and the raw range they cover.
    scale: [f32; 2],
    written: [f32; 2],
    range: [f32; 4],
    layer_scale: [f32; 2],
    layer_translate: [f32; 2],
    /// Let's Go's wraps of the two: 0 repeat, 1 clamp, 2 mirror.
    wrap: [u8; 2],
    layer_wrap: [u8; 2],
    /// The layer lies under the eye picture (SwitchPriority), else over it by its alpha times `lerp`.
    under: bool,
    lerp: f32,
    tint: [f32; 3],
    add: [f32; 3],
    flip_v: bool,
    /// Brilliant Diamond: the sheet's cells stand one under another, `row_h` texels each; a row is (its top texel, how far the layer it was
    /// made with lies from the resting one, u and v). Empty: Let's Go's sheet, stepped by whole cells.
    rows: Vec<[f32; 3]>,
    row_h: usize,
    picture: usize,
    layer: usize,
    clips: HashMap<String, Clip>,
}

#[derive(Debug, Default, Clone, serde::Deserialize)]
struct Clip {
    fps: f32,
    keys: Vec<[f32; 3]>,
}

impl Clip {
    /// The shift held at `frame`: the last key at or before it.
    fn at(&self, frame: f32) -> Vec2 {
        self.keys.iter().take_while(|k| k[0] <= frame).last().map_or(Vec2::ZERO, |k| Vec2::new(k[1], k[2]))
    }
}

/// A picture's texels, four bytes each.
pub(crate) struct Texels<'a> {
    pub data: &'a [u8],
    pub width: usize,
    pub height: usize,
}

/// The first coordinate in [`low`, `high`] that the wrap `mode` brings to `t`.
fn unwrapped(t: f32, mode: u8, low: f32, high: f32) -> Option<f32> {
    if mode == 1 {
        return (t >= low && t <= high).then_some(t);
    }
    (low.floor() as i32 - 1..=high.ceil() as i32)
        .map(|k| if mode == 2 && k.rem_euclid(2) == 1 { (k + 1) as f32 - t } else { k as f32 + t })
        .find(|c| *c >= low - 1e-6 && *c <= high + 1e-6)
}

fn wrapped(c: f32, mode: u8) -> f32 {
    match mode {
        1 => c.clamp(0., 0.999999),
        2 => {
            let f = c.rem_euclid(2.);
            (if f > 1. { 2. - f } else { f }) * 0.999999
        }
        _ => c.rem_euclid(1.),
    }
}

/// The eye's raw coordinate each of `size` texels along one axis shows: through every step of the sheet's `cells` by whole frames,
/// the nearest first.
fn raws(size: usize, cells: i32, scale: f32, written: f32, low: f32, high: f32, mode: u8, flipped: bool) -> Vec<Option<f32>> {
    let mut steps: Vec<i32> = (-cells + 1..cells).collect();
    steps.sort_by_key(|s| s.abs());
    let margin = MARGIN / size as f32;
    (0..size)
        .map(|i| {
            let mut t = (i as f32 + 0.5) / size as f32;
            if flipped {
                t = 1. - t;
            }
            steps.iter().find_map(|step| {
                let by = *step as f32 / cells as f32;
                unwrapped(t, mode, low * scale + written + by - margin, high * scale + written + by + margin).map(|c| (c - written - by) / scale)
            })
        })
        .collect()
}

/// The eye's sheet with its second picture laid `shift` from its resting place: the maker's own bake (char2glb.eye_layered), so that at
/// no shift it is the picture the model came with.
pub(crate) fn compose(eye: &Texels, layer: &Texels, r: &Record, shift: Vec2) -> Vec<u8> {
    let (w, h) = (eye.width, eye.height);
    let stacked = !r.rows.is_empty();
    let cells_u = if stacked { 1 } else { (r.scale[0].round() as i32).max(1) };
    let cells_v = if stacked { 1 } else { (h / (w / cells_u as usize).max(1)).max(1) as i32 };
    let row_h = if stacked { r.row_h.min(h) } else { h };
    let rows: Vec<[f32; 3]> = if stacked { r.rows.clone() } else { vec![[0.; 3]] };
    let us = raws(w, cells_u, r.scale[0], r.written[0], r.range[0], r.range[2], r.wrap[0], false);
    let vs = raws(row_h, cells_v, r.scale[1], r.written[1], r.range[1], r.range[3], r.wrap[1], r.flip_v);
    let mut out = eye.data.to_vec();
    for (y, v, du, more) in rows.iter().flat_map(|row| vs.iter().enumerate().map(move |(y, v)| (row[0] as usize + y, v, row[1], row[2]))) {
        let Some(v) = v else { continue };
        if y >= h {
            continue;
        }
        // (the shift is said in the model's own V, turned already where the pictures' is)
        let dv = if r.flip_v { -shift.y } else { shift.y };
        let mut lv = wrapped(v * r.layer_scale[1] + r.layer_translate[1] + more + dv, r.layer_wrap[1]);
        if r.flip_v {
            lv = 0.999999 - lv;
        }
        let row = ((lv * layer.height as f32) as usize).min(layer.height - 1);
        for (x, u) in us.iter().enumerate() {
            let Some(u) = u else { continue };
            let lu = wrapped(u * r.layer_scale[0] + r.layer_translate[0] + du + shift.x, r.layer_wrap[0]);
            let from = (row * layer.width + ((lu * layer.width as f32) as usize).min(layer.width - 1)) * 4;
            let at = (y * w + x) * 4;
            let under: [f32; 4] = std::array::from_fn(|i| f32::from(layer.data[from + i]) / 255.);
            let over: [f32; 4] = std::array::from_fn(|i| f32::from(eye.data[at + i]) / 255.);
            let said: [f32; 3] = std::array::from_fn(|i| {
                let tinted = under[i] * r.tint[i];
                if r.add == [1.; 3] || r.add == [0.; 3] { tinted } else { (tinted + r.add[i]).clamp(0., 1.) }
            });
            let (share, alpha) = if r.under { (1. - over[3], 1.) } else { (under[3] * r.lerp, over[3]) };
            for i in 0..3 {
                out[at + i] = ((over[i] * (1. - share) + said[i] * share).clamp(0., 1.) * 255. + 0.5) as u8;
            }
            out[at + 3] = (alpha * 255. + 0.5) as u8;
        }
    }
    // Between two cells each half repeats its own cell's edge row (bdsp_eyes.stack_rows), as composed.
    for pair in r.rows.windows(2) {
        let (from, to) = (pair[0][0] as usize + row_h, (pair[1][0] as usize).min(h));
        if from == 0 || from >= to {
            continue;
        }
        let middle = from + (to - from) / 2;
        for y in from..to {
            let like = if y < middle { from - 1 } else { to };
            if like < h {
                out.copy_within(like * w * 4..(like + 1) * w * 4, y * w * 4);
            }
        }
    }
    out
}

/// An eye of one model: its record, the two pictures, the picture it wears and the shift that one was made at.
#[derive(Component)]
pub(crate) struct IrisPart {
    record: Record,
    eye: Handle<Image>,
    layer: Handle<Image>,
    own: Handle<Image>,
    shown: Vec2,
}

#[derive(Component)]
pub(crate) struct IrisScanned;

fn texels(image: &Image) -> Option<Texels<'_>> {
    let four = matches!(image.texture_descriptor.format, TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb);
    let (width, height) = (image.width() as usize, image.height() as usize);
    let data = image.data.as_deref().filter(|d| four && d.len() >= width * height * 4)?;
    Some(Texels { data: &data[..width * height * 4], width, height })
}

/// The picture at `shift`, as the eye's own would be read; None while either of the two is not at hand.
fn made(images: &Assets<Image>, eye: &Handle<Image>, layer: &Handle<Image>, record: &Record, shift: Vec2) -> Option<Image> {
    let base = images.get(eye)?;
    let data = compose(&texels(base)?, &texels(images.get(layer)?)?, record, shift);
    let mut out = Image::new(base.texture_descriptor.size, base.texture_descriptor.dimension, data, base.texture_descriptor.format, RenderAssetUsages::default());
    out.sampler = base.sampler.clone();
    Some(out)
}

/// Gives every eye that says `lg_eye` a picture and a material of its own, once its two pictures are read.
pub(crate) fn iris_scan(mut c: Commands, parts: Query<(Entity, &GltfMaterialExtras, &MeshMaterial3d<StandardMaterial>), Without<IrisScanned>>,
    server: Res<AssetServer>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>, mut asked: Local<HashMap<Entity, [Handle<Image>; 2]>>) {
    for (part, extras, worn) in &parts {
        let record = extras.value.contains("lg_eye").then(|| serde_json::from_str::<serde_json::Value>(&extras.value).ok()).flatten()
            .and_then(|v| serde_json::from_value::<Record>(v.get("lg_eye")?.clone()).ok());
        let (Some(record), Some(file)) = (record, server.get_path(worn.0.id()).map(|p| p.without_label().into_owned())) else {
            c.entity(part).try_insert(IrisScanned);
            continue;
        };
        let [eye, layer] = asked.entry(part).or_insert_with(|| [record.picture, record.layer].map(|i| server.load(GltfAssetLabel::Texture(i).from_asset(file.clone())))).clone();
        let (Some(own), Some(mut material)) = (made(&images, &eye, &layer, &record, Vec2::ZERO), materials.get(&worn.0).cloned()) else { continue };
        let own = images.add(own);
        material.base_color_texture = Some(own.clone());
        asked.remove(&part);
        c.entity(part).try_insert((IrisScanned, IrisPart { record, eye, layer, own, shown: Vec2::ZERO }, MeshMaterial3d(materials.add(material))));
    }
}

/// Composes `part`'s picture at `shift`, where it is not the one worn. The material is not touched: its tint and its fade stay.
fn show(part: &mut IrisPart, images: &mut Assets<Image>, shift: Vec2) {
    if part.shown == shift {
        return;
    }
    let Some(picture) = made(images, &part.eye, &part.layer, &part.record, shift) else { return };
    if let Some(own) = images.get_mut(&part.own) {
        *own = picture;
        part.shown = shift;
    }
}

/// Lays every iris where the playing motion holds it at this moment; at rest where the motion does not move it.
pub(crate) fn iris_play(players: Query<(&AnimationPlayer, &Playback)>, children: Query<&Children>, mut parts: Query<&mut IrisPart>, mut images: ResMut<Assets<Image>>) {
    for (player, pb) in &players {
        let Some(at) = player.animation(pb.clips[pb.current]).map(|a| a.seek_time()) else { continue };
        let names = playing_names(pb);
        for d in children.iter_descendants(pb.owner) {
            let Ok(mut part) = parts.get_mut(d) else { continue };
            let shift = names.iter().find_map(|n| part.record.clips.get(*n)).map_or(Vec2::ZERO, |c| c.at(at * c.fps + 0.001));
            if part.shown != shift {
                show(&mut part, &mut images, shift);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    const N: usize = 8;

    /// An eye picture clear but for its border, and an iris picture black but for one red texel at (2, 2).
    fn pictures() -> (Vec<u8>, Vec<u8>) {
        let mut eye = vec![0u8; N * N * 4];
        let mut layer = vec![0u8; N * N * 4];
        for y in 0..N {
            for x in 0..N {
                if x == 0 || y == 0 || x == N - 1 || y == N - 1 {
                    eye[(y * N + x) * 4..][..4].copy_from_slice(&[255; 4]);
                }
                layer[(y * N + x) * 4..][..4].copy_from_slice(&[if (x, y) == (2, 2) { 255 } else { 0 }, 0, 0, 255]);
            }
        }
        (eye, layer)
    }

    fn record() -> Record {
        serde_json::from_str(r#"{"scale":[1,1],"written":[0,0],"range":[0,0,1,1],"layer_scale":[1,1],"layer_translate":[0,0],"wrap":[1,1],
            "layer_wrap":[1,1],"under":true,"lerp":1,"tint":[1,1,1],"add":[0,0,0],"flip_v":false}"#).expect("a made-up record")
    }

    fn red_at(out: &[u8]) -> Vec<(usize, usize)> {
        (0..N * N).filter(|i| out[i * 4] == 255 && out[i * 4 + 1] == 0).map(|i| (i % N, i / N)).collect()
    }

    #[test]
    fn the_iris_lies_at_rest_where_it_was_baked_and_slides_by_its_shift() {
        let (eye, layer) = pictures();
        let (eye, layer) = (Texels { data: &eye, width: N, height: N }, Texels { data: &layer, width: N, height: N });
        let rest = compose(&eye, &layer, &record(), Vec2::ZERO);
        assert_eq!(red_at(&rest), [(2, 2)]);
        assert_eq!(rest[0..4], [255; 4], "the eye picture covers the iris where it is solid");
        // One texel of eight along the layer's own coordinates: the iris is seen one texel the other way.
        assert_eq!(red_at(&compose(&eye, &layer, &record(), Vec2::new(0.125, 0.))), [(1, 2)]);
    }

    #[test]
    fn a_tinted_and_a_faded_pokemon_s_eyes_take_the_tint_and_the_fade() {
        let (eye, layer) = pictures();
        let picture = |data: Vec<u8>| Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        let mut images = Assets::<Image>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let (eye, layer) = (images.add(picture(eye)), images.add(picture(layer)));
        let own = made(&images, &eye, &layer, &record(), Vec2::ZERO).expect("both pictures are at hand");
        let own = images.add(own);
        let worn = materials.add(StandardMaterial { base_color_texture: Some(own.clone()), ..default() });
        // What tints and fades a Pokemon: a copy of the worn material with a colour and an alpha of its own.
        let mut tinted = materials.get(&worn).expect("worn").clone();
        tinted.base_color = Color::srgba(1., 0., 0., 0.5);
        tinted.alpha_mode = AlphaMode::Blend;
        let tinted = materials.add(tinted);
        let mut part = IrisPart { record: record(), eye, layer, own: own.clone(), shown: Vec2::ZERO };
        let before = images.get(&own).expect("own").data.clone();
        show(&mut part, &mut images, Vec2::new(0.125, 0.));
        assert_ne!(images.get(&own).expect("own").data, before, "the iris moved");
        let now = materials.get(&tinted).expect("tinted");
        assert_eq!((now.base_color, now.base_color_texture.clone()), (Color::srgba(1., 0., 0., 0.5), Some(own)), "the copy shows the moved iris, tinted and faded");
    }

    #[test]
    fn the_iris_systems_run_in_the_game() {
        assert!(include_str!("../main.rs").contains("(models::iris_scan, models::iris_play).chain()"));
    }

    /// Brilliant Diamond's sheet: the cells one under another with rows between them; the iris slides in every cell, and the rows
    /// between stay their neighbour's edge.
    #[test]
    fn a_stacked_sheet_slides_its_iris_in_every_cell() {
        let (eye, layer) = pictures();
        let tall = N * 2 + 2;
        let mut sheet = eye.clone();
        sheet.extend_from_slice(&eye[(N - 1) * N * 4..]);
        sheet.extend_from_slice(&eye[..N * 4]);
        sheet.extend_from_slice(&eye);
        let mut r = record();
        r.rows = vec![[0., 0., 0.], [(N + 2) as f32, 0., 0.]];
        r.row_h = N;
        let got = compose(&Texels { data: &sheet, width: N, height: tall }, &Texels { data: &layer, width: N, height: N }, &r, Vec2::new(0.125, 0.));
        let red: Vec<(usize, usize)> = (0..tall).flat_map(|y| (0..N).map(move |x| (x, y)))
            .filter(|&(x, y)| got[(y * N + x) * 4..][..3] == [255, 0, 0]).collect();
        assert_eq!(red, [(1, 2), (1, N + 2 + 2)]);
        assert_eq!(got[(N * N + 3) * 4..][..4], got[((N - 1) * N + 3) * 4..][..4], "the row under the first cell");
        assert_eq!(got[((N + 1) * N + 3) * 4..][..4], got[((N + 2) * N + 3) * 4..][..4], "the row over the second");
    }
}
