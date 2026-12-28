use super::tests::five_frames_of_pallet_shaped;
use super::*;

/// A made place under a roof of rock is lit as a room is, evenly, whether FireRed calls it a room or a cave: a cave or a Tanoby
/// chamber kept the open day's split (a strong sun, little even light), and who stood in it was pale on one side.
#[test]
fn a_cave_s_light_is_split_as_a_room_s_is() {
    use crate::{daynight_scene, presentation};
    let lights = |kind: &'static str, indoor: bool| {
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), move |map, world| {
            map.map_type = kind.into();
            map.indoor = indoor;
            map.laid_sky = Some(kind == "MAP_TYPE_TOWN");      // (the fixture kept its own sky)
            assert_eq!(map.closed_over(), kind != "MAP_TYPE_TOWN", "the fixture's own roof: {kind}");
            std::fs::create_dir_all(world.join("zones")).unwrap();
            std::fs::write(world.join("zones").join("pallet.json"), "{}").unwrap();
        });
        app.insert_resource(daynight_scene::Indoors(true));
        app.init_resource::<ZoneSun>().init_resource::<ZoneFog>().init_resource::<daynight_scene::LightDim>().init_resource::<daynight_scene::Indoors>().add_systems(PostUpdate, (zone_sun, daynight_scene::shine).chain());
        app.update();
        let w = app.world_mut();
        let sun = w.query_filtered::<&DirectionalLight, With<presentation::SceneSun>>().single(w).unwrap().illuminance;
        (sun, w.resource::<AmbientLight>().brightness)
    };
    let room = lights("MAP_TYPE_INDOOR", true);
    let open = lights("MAP_TYPE_TOWN", false);
    assert!(room.1 > open.1, "a room's light is the even one: {room:?} against {open:?}");
    assert_eq!(lights("MAP_TYPE_UNDERGROUND", false), room, "a cave under its rock");
}
