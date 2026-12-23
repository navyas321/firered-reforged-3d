//! One picture on the card for equal pictures (reports/game-memory-140.md 2). Every made .glb carries its own copy of its pictures and
//! each is read as a picture of its own: the rooms' 2,183 pictures are 345, Saffron's 669 MB are 58. Here a picture is keyed by the
//! hash of its pixels and its shape as it goes to the card (`hash_of`, noted by `letsgo_material::images`); on the card every picture of
//! one key draws from the one texture of the first (`share`), and the copy's own texture is freed. Each keeps its handle and its
//! sampler, so nothing that names a picture changes. Put in after the pictures are prepared and before the materials bind them.
use super::*;
use bevy::render::render_asset::{prepare_assets, RenderAssets};
use bevy::render::texture::GpuImage;
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};
use std::collections::HashMap;
use std::hash::Hash;

/// The key of a picture: its pixels and what gives them their meaning. None: its pixels are not in memory.
pub(super) fn hash_of(image: &Image) -> Option<u128> {
    let data = image.data.as_deref()?;
    let d = &image.texture_descriptor;
    let mut lanes: [u64; 4] = [0x9E37_79B9_7F4A_7C15, 0xC2B2_AE3D_27D4_EB4F, 0x1656_67B1_9E37_79F9, 0x27D4_EB2F_1656_67C5];
    let mix = |lane: u64, word: u64| (lane ^ word).wrapping_mul(0x9FB2_1C65_1E98_DF25).rotate_left(29);
    let mut blocks = data.chunks_exact(32);
    for block in &mut blocks {
        for (lane, word) in lanes.iter_mut().zip(block.chunks_exact(8)) {
            *lane = mix(*lane, u64::from_le_bytes(word.try_into().unwrap_or_default()));
        }
    }
    for &b in blocks.remainder() {
        lanes[0] = mix(lanes[0], u64::from(b) + 1);
    }
    for word in [data.len() as u64, u64::from(d.size.width), u64::from(d.size.height), u64::from(d.size.depth_or_array_layers), u64::from(d.mip_level_count), std::hash::BuildHasher::hash_one(&std::hash::BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default(), d.format)] {
        for lane in &mut lanes {
            *lane = mix(*lane, word);
        }
    }
    Some(u128::from(mix(lanes[0], lanes[1])) << 64 | u128::from(mix(lanes[2], lanes[3])))
}

/// Gives every picture of `present` (those on the card) whose key `known` holds the one value of its key: the first seen (`first`, kept
/// only while some picture present wears the key).
pub(super) fn share<K: Eq + Hash, T: Clone + PartialEq>(known: &HashMap<K, u128>, first: &mut HashMap<u128, T>, mut with: impl FnMut(&K, &mut dyn FnMut(&mut T))) {
    let mut worn = std::collections::HashSet::new();
    for (id, key) in known {
        with(id, &mut |value: &mut T| {
            worn.insert(*key);
            match first.get(key) {
                Some(one) if one != value => *value = one.clone(),
                Some(_) => {}
                None => {
                    first.insert(*key, value.clone());
                }
            }
        });
    }
    first.retain(|key, _| worn.contains(key));
}

/// A texture and its view: what two equal pictures share.
#[derive(Clone)]
struct Held(bevy::render::render_resource::Texture, bevy::render::render_resource::TextureView);
impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        self.0.id() == other.0.id()
    }
}

#[derive(Resource, Default)]
struct Shared {
    known: HashMap<AssetId<Image>, u128>,
    first: HashMap<u128, Held>,
}

/// Takes what `letsgo_material::images` noted and the pictures let go since into the render world.
fn extract(mut main: ResMut<MainWorld>, mut shared: ResMut<Shared>) {
    let mut unused: bevy::ecs::system::SystemState<MessageReader<AssetEvent<Image>>> = bevy::ecs::system::SystemState::new(&mut main);
    for e in unused.get_mut(&mut main).read() {
        if let AssetEvent::Unused { id } = e {
            shared.known.remove(id);
        }
    }
    if let Some(mut noted) = main.get_resource_mut::<letsgo_material::LgImages>() {
        shared.known.extend(noted.noted.drain(..));
    }
}

fn apply(mut shared: ResMut<Shared>, mut pictures: ResMut<RenderAssets<GpuImage>>) {
    let Shared { known, first } = &mut *shared;
    share(known, first, |id, set| {
        if let Some(gpu) = pictures.get_mut(*id) {
            let mut held = Held(gpu.texture.clone(), gpu.texture_view.clone());
            set(&mut held);
            if held.0.id() != gpu.texture.id() {
                (gpu.texture, gpu.texture_view) = (held.0, held.1);
            }
        }
    });
}

pub(super) struct PictureShare;
impl Plugin for PictureShare {
    fn build(&self, _app: &mut App) {}
    fn finish(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<Shared>().add_systems(ExtractSchedule, extract).add_systems(
            Render,
            apply
                .in_set(RenderSystems::PrepareAssets)
                .after(prepare_assets::<GpuImage>)
                .before(bevy::render::erased_render_asset::prepare_erased_assets::<MeshMaterial3d<StandardMaterial>>)
                .before(bevy::render::erased_render_asset::prepare_erased_assets::<MeshMaterial3d<letsgo_material::FieldMaterial>>),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    fn picture(width: u32, data: Vec<u8>) -> Image {
        Image::new(Extent3d { width, height: data.len() as u32 / 4 / width, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
    }

    #[test]
    fn two_files_with_one_picture_draw_from_one_texture() {
        let pixels: Vec<u8> = (0..160u32).map(|i| i as u8).collect();
        let mut other_pixels = pixels.clone();
        other_pixels[97] ^= 1;
        let (a, copy, other, wide) = (picture(4, pixels.clone()), picture(4, pixels.clone()), picture(4, other_pixels), picture(8, pixels));
        assert_eq!(hash_of(&a), hash_of(&copy), "equal pixels, one key");
        assert_ne!(hash_of(&a), hash_of(&other), "one bit apart, another key");
        assert_ne!(hash_of(&a), hash_of(&wide), "the same bytes in another shape, another key");

        // Each picture's own texture on the card, by name; after `share` the copy wears the first one's.
        let known: HashMap<u32, u128> = [(1, hash_of(&a).unwrap()), (2, hash_of(&copy).unwrap()), (3, hash_of(&other).unwrap())].into();
        let mut card: HashMap<u32, u32> = [(1, 10), (2, 20), (3, 30)].into();
        let mut first = HashMap::new();
        let mut run = |known: &HashMap<u32, u128>, card: &mut HashMap<u32, u32>, first: &mut HashMap<u128, u32>| share(known, first, |id, set| if let Some(t) = card.get_mut(id) { set(t) });
        run(&known, &mut card, &mut first);
        assert_eq!(card[&1], card[&2], "one texture for the two");
        assert_eq!(card[&3], 30);
        // Read again (its own texture anew): it takes the shared one again. All gone: nothing is held.
        card.insert(2, 40);
        run(&known, &mut card, &mut first);
        assert_eq!(card[&2], card[&1]);
        card.clear();
        run(&known, &mut card, &mut first);
        assert!(first.is_empty(), "no texture is kept for pictures that are gone");
    }
}
