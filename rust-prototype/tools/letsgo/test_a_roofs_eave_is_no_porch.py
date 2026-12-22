"""mart-roof-floats (BUG-3e281cee): no level between a building's foot and its roof is left without a drawn wall. Viridian's Mart draws its wall in one
mesh and, in the roof's mesh, three rings under the roof that close the gap between them. The Mart stands half a cell wide of its block, so each ring,
one part that goes all round it, stood over a walked cell and was taken off as a porch: from outside the roof floated and trees showed through."""
import pytest

import import_letsgo_field as f

# the Marts', the Centers', the Gyms' and the houses' own materials: (wall, roof). A house names no wall by 'wall'
KINDS = [('bldg_shop_wall01', 'bldg_shop_roof01'), ('bldg_pc_wall01', 'bldg_pc_roof01'), ('bldg_gym_wall02', 'bldg_gym_roof01'),
         ('house03_01_area02', 'house03_03_area02')]


def made(key, material, y0, y1, x0=34.0, x1=38.0, z0=17.0, z1=19.6, kind='building'):
    tris = [(material, [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1)]), (material, [(x0, y0, z0), (x1, y1, z1), (x0, y1, z1)])]
    return dict(key=key, kind=kind, tris=tris, bbox=(x0, x1, z0, z1), centre=((x0 + x1) / 2, (z0 + z1) / 2))


def mart(wall='bldg_shop_wall01', roof='bldg_shop_roof01'):
    """The wall from the floor (3.5) to 5.12, the ring under the roof from there to 5.5, the roof above: the made file's own heights."""
    return [made('wall', wall, 3.5, 5.12), made('ring', roof, 5.12, 5.5), made('roof', roof, 5.5, 5.9),
            made('foot', 'bldg_shop_wall01', 3.5, 4.1, 35.9, 37.1, 19.5, 19.6), made('step', 'bm_step', 3.5, 3.7, 35.5, 36.5, 19.6, 20.4)]


def everything_over_a_walked_cell(monkeypatch):
    class Rules:
        def placed_cells(self, parts, *a, **k):
            return [(38, 18)], 0.0
    monkeypatch.setattr(f, 'area_rules', Rules())


@pytest.mark.parametrize('wall,roof', KINDS)
def test_every_level_from_foot_to_roof_keeps_a_wall_when_each_part_stands_over_a_walked_cell(monkeypatch, wall, roof):
    everything_over_a_walked_cell(monkeypatch)
    parts = mart(wall, roof)
    door = dict(opening='down', bbox=(35.5, 36.5, 18.6, 19.5))
    kept = f.porch_off(parts, {p['key'] for p in parts}, None, None, 1.0, None, None, [], door)
    assert kept == {'wall', 'ring', 'roof', 'foot'}, kept      # the step goes; the wall's own foot, the eave ring and the roof stay
    level = 3.51
    while level < 5.9:
        assert any(p['key'] in kept and min(v[1] for _, t in p['tris'] for v in t) <= level <= max(v[1] for _, t in p['tris'] for v in t) for p in parts), level
        level += 0.05


def test_an_eave_or_a_wall_in_front_of_the_door_is_no_porch():
    floor = 3.5
    assert f.may_be_porch(made('step', 'bm_step', 3.5, 3.7), floor)
    assert f.may_be_porch(made('rail', 'house04', 3.5, 4.5), floor)
    assert not f.may_be_porch(made('ring', 'bldg_shop_roof01', 5.12, 5.5), floor)
    assert not f.may_be_porch(made('canopy', 'house04', 4.6, 4.8), floor)
    assert not f.may_be_porch(made('front', 'bldg_shop_wall01', 3.5, 4.1), floor)
