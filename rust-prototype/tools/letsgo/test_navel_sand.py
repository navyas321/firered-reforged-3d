"""navel-rock-exterior-133 (BUG-48d7ae15): FireRed's Navel Rock is sand between bare rocks; ours was lawn on the ground and on every rock top. Read from FireRed's
cells (world.json); no game file."""
import register_areas
import stand_in


def test_firereds_sand_tile_is_sand():
    fm = register_areas.world()['navel_rock_exterior']
    assert stand_in.cell_class(fm, 8, 9) == 'sand' and stand_in.cell_class(fm, 6, 3) == 'sand'


def test_a_map_of_bare_rock_wears_rock_on_its_rock_tops():
    world = register_areas.world()
    assert stand_in.bare_rock_tops(world['navel_rock_exterior']) and stand_in.bare_rock_tops(world['mt_ember_exterior'])
    assert not stand_in.bare_rock_tops(world['route3']) and not stand_in.bare_rock_tops(world['two_island'])
    faces = dict(top=[[(0.0, 1.0, 0.0)] * 4])
    pictures, rates = dict(top='grass.png', floor_rock='rock.png'), dict(top=0.5, floor_rock=0.25)
    stand_in.rock_tops(world['navel_rock_exterior'], faces, pictures, rates)
    assert pictures['top'] == 'rock.png' and rates['top'] == 0.25
    pictures, rates = dict(top='grass.png'), dict(top=0.5)
    stand_in.rock_tops(world['navel_rock_exterior'], faces, pictures, rates)
    assert pictures['top'] == 'grass.png', 'a donor with no rock picture keeps its own'
