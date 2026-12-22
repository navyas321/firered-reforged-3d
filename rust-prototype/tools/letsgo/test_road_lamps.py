"""route17-lamps (BUG-17d24401): FireRed's red street lamps along the Cycling Road are Let's Go's own road light, stood at FireRed's cells.
Made-up map and made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as rooms  # noqa: E402
import road_lamps  # noqa: E402
import world_fit  # noqa: E402


def made_fm(tileset='secondary/celadon_city'):
    cells = [0] * (8 * 3)
    cells[1 * 8 + 1] = 0x333      # a lamp's foot, its head to the east
    cells[1 * 8 + 6] = 0x335      # its mirror, its head to the west
    return dict(tiles=['.' * 8] * 3, cells=cells, tilesets=['primary/general', tileset])


def test_a_lamp_stands_at_each_foot_firered_draws_its_head_over_the_road(tmp_path):
    raw = str(tmp_path / 'raw.glb')      # an arm that reaches west of its post, as Let's Go's road light on the east side does
    rooms._made_parts(raw, [('post', (1, 1, 1, 1), [((-0.1, 0.0, -0.1), (0.1, 2.7, 0.1)), ((-0.75, 2.4, -0.1), (0.0, 2.6, 0.1))])])
    got = road_lamps.scenes(str(tmp_path), 'made', made_fm(), lambda x, z: 0.5, (raw, -1))
    assert [e['path'] for e in got] == ['letsgo/made_lamps.glb']
    pts = [v for _, _, t in world_fit.glb_triangles(str(tmp_path / 'made_lamps.glb'), materials=True) for v in t]
    west = [v for v in pts if v[0] < 4]
    east = [v for v in pts if v[0] >= 4]
    assert (round(min(v[0] for v in west), 2), round(max(v[0] for v in west), 2)) == (0.9, 1.75)
    assert (round(min(v[0] for v in east), 2), round(max(v[0] for v in east), 2)) == (5.25, 6.1)
    assert round(min(v[1] for v in pts), 2) == 0.5 and {round(v[2]) for v in pts} == {1}
    j = road_lamps.read_json(str(tmp_path / 'made_lamps.glb'))
    for m in j['materials']:
        assert m['pbrMetallicRoughness']['baseColorFactor'] == list(road_lamps.RED)
        assert 'baseColorTexture' not in m['pbrMetallicRoughness']


def test_another_towns_tiles_of_the_same_number_are_no_lamp(tmp_path):
    assert road_lamps.lamp_cells(made_fm('secondary/saffron_city')) == []
    assert road_lamps.scenes(str(tmp_path), 'made', made_fm('secondary/saffron_city'), lambda x, z: 0.0, None) == []


def test_one_whole_lamp_is_cut_from_the_row_of_them():
    def box(x0, x1, y0, y1, z, n):
        return dict(group=0, first=n, verts=[(x, y, k) for x in (x0, x1) for y in (y0, y1) for k in (z - 0.1, z + 0.1)])
    wparts = []
    for n, (x, z, way) in enumerate([(8.0, 25.0, 1), (21.0, 25.0, -1), (21.0, 35.0, -1)]):
        wparts += [box(x - 0.2, x + 0.2, 0.0, 0.08, z, 3 * n), box(x - 0.1, x + 0.1, 0.08, 2.6, z, 3 * n + 1), box(x + min(0, way * 0.8), x + max(0, way * 0.8), 2.4, 2.7, z, 3 * n + 2)]
    parts, at, way = road_lamps.one_lamp(wparts)
    assert [p['first'] for p in parts] == [3, 4, 5] and (round(at[0], 2), round(at[1], 2)) == (21.0, 25.0) and way == -1


def test_the_lamp_is_cut_from_its_model_with_every_other_part_left_out(tmp_path, monkeypatch):
    def box(x0, x1, y0, y1, first, mat='roadlight01_area05'):
        return dict(group=0, first=first, mats=[mat], verts=[(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (24.9, 25.1)])
    wparts = [box(20.8, 21.2, 0.0, 0.08, 0), box(20.9, 21.1, 0.08, 2.6, 1), box(20.3, 21.0, 2.4, 2.7, 2), box(3.0, 9.0, 0.0, 1.0, 3, 'grass01')]
    asked = {}
    monkeypatch.setattr(road_lamps.gf2glb, 'convert', lambda tmp, tex, out, **kw: asked.update(kw, out=out))

    class Models:
        def get(self, area, name, root):
            return dict(wparts=wparts, root=(100.0, 200.0, 1.0), tmp='t', texdir='d')
    got = road_lamps.lets_go_road_lamp(Models(), dict(area='a', model='road017_00', root=[100.0, 200.0]), 1.0, str(tmp_path))
    assert got == (asked['out'], -1)
    assert asked['skip_parts'] == {(0, 3)} and tuple(round(v, 2) for v in asked['root'][:2]) == (79.0, 175.0)
