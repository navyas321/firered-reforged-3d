//! A part its motion shows and hides, from the block `lg_shows` the maker writes on the part's node (tools/letsgo/char2glb.py
//! part_shows): {motion: [[seconds, shown], ...]}, each key held until the next. GOLEM's plates close over its sockets as it rolls up
//! (BUG-5e1a7c91). A motion that says nothing of the part leaves it as the model stands.
use super::Playback;
use bevy::animation::graph::AnimationNodeType;
use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct PartShows {
    owner: Entity,
    /// Hidden as the model stands where it is (part_hidden).
    hidden: bool,
    clips: Vec<(Handle<AnimationClip>, Vec<(f32, bool)>)>,
}

/// Whether the keys show the part `at` seconds into their motion: the last key reached, the first before any.
fn shown_at(keys: &[(f32, bool)], at: f32) -> bool {
    keys.iter().take_while(|k| k.0 <= at + 1e-4).last().or_else(|| keys.first()).is_none_or(|k| k.1)
}

/// The part of `owner` with these node extras, where a motion of its model shows or hides it; None for any other.
pub(super) fn of(extras: &str, owner: Entity, hidden: bool, gltf: &bevy::gltf::Gltf) -> Option<PartShows> {
    let marks = serde_json::from_str::<serde_json::Value>(extras).ok()?;
    let clips: Vec<_> = marks["lg_shows"]
        .as_object()?
        .iter()
        .filter_map(|(name, keys)| {
            let keys: Vec<(f32, bool)> = serde_json::from_value(keys.clone()).ok()?;
            Some((gltf.named_animations.get(name.as_str())?.clone(), keys))
        })
        .collect();
    (!clips.is_empty()).then_some(PartShows { owner, hidden, clips })
}

/// Each such part shows as the motion its model plays (the heaviest, while two blend) says at its moment.
pub(crate) fn part_shows(
    mut parts: Query<(&PartShows, &mut Visibility)>,
    players: Query<(&AnimationPlayer, &AnimationGraphHandle, &Playback)>,
    graphs: Res<Assets<AnimationGraph>>,
) {
    for (part, mut visibility) in &mut parts {
        let said = players.iter().filter(|(_, _, playback)| playback.owner == part.owner).find_map(|(player, graph, _)| {
            let (node, playing) = player.playing_animations().max_by(|a, b| a.1.weight().total_cmp(&b.1.weight()))?;
            let AnimationNodeType::Clip(clip) = &graphs.get(&graph.0)?.get(*node)?.node_type else { return None };
            part.clips.iter().find(|(of, _)| of == clip).map(|(_, keys)| shown_at(keys, playing.seek_time()))
        });
        visibility.set_if_neq(if said.unwrap_or(!part.hidden) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn a_key_holds_until_the_next() {
        let keys = [(0.0, true), (0.1, false), (5.0, true)];
        assert!(shown_at(&keys, 0.0) && !shown_at(&keys, 0.1) && !shown_at(&keys, 4.9) && shown_at(&keys, 5.0));
    }

    /// GOLEM's plate: hidden as he stands, shown over the socket while the motion that rolls him up plays.
    #[test]
    fn a_part_shows_as_the_motion_that_plays_says_and_else_as_it_stands() {
        let mut world = World::new();
        let mut clips = Assets::<AnimationClip>::default();
        let (rolls, stands) = (clips.add(AnimationClip::default()), clips.add(AnimationClip::default()));
        let (graph, nodes) = AnimationGraph::from_clips([stands, rolls.clone()]);
        let mut graphs = Assets::<AnimationGraph>::default();
        let graph = graphs.add(graph);
        world.insert_resource(graphs);
        let owner = world.spawn_empty().id();
        let part = world.spawn((PartShows { owner, hidden: true, clips: vec![(rolls, vec![(0.0, true), (1.0, false)])] }, Visibility::Hidden)).id();
        let playback = Playback { owner, clips: [nodes[0]; 17], home: [nodes[0]; 2], current: 0, named: Vec::new(), riding: None, phase: 0. };
        let mut player = AnimationPlayer::default();
        player.play(nodes[1]).seek_to(0.5);
        let body = world.spawn((player, AnimationGraphHandle(graph), playback)).id();
        let shown = |world: &mut World| {
            world.run_system_once(part_shows).unwrap();
            *world.get::<Visibility>(part).unwrap()
        };
        assert_eq!(shown(&mut world), Visibility::Inherited);
        world.get_mut::<AnimationPlayer>(body).unwrap().animation_mut(nodes[1]).unwrap().seek_to(1.5);
        assert_eq!(shown(&mut world), Visibility::Hidden);
        let mut player = AnimationPlayer::default();
        player.play(nodes[0]);
        world.entity_mut(body).insert(player);
        assert_eq!(shown(&mut world), Visibility::Hidden, "a motion that says nothing of it");
    }
}
