"""water pass: a map's border faces read its neighbour's ground, and the neighbour's own wet rules raise cells of that file while the pool runs. Which of the two the
map saw depended on the workers' timing. Each map is handed its neighbours' heights as they stood before any map's wet rules."""
import json

import import_letsgo_field as field
import riser_skirt


def heights(y):
    return dict(res=1, width=1, height=1, grid=[[y]], holes=None)


def test_the_border_faces_read_the_neighbour_as_the_step_began(tmp_path, monkeypatch):
    maps = dict(a=dict(id='a'), b=dict(id='b', connections=[dict(map='a', direction='up', offset=0)]))
    json.dump(heights(9.0), open(tmp_path / 'a_height.json', 'w'))      # as a's own wet rules have left it by now
    seen = []
    monkeypatch.setattr(riser_skirt, 'border_faces', lambda fm, grid, res, maps_, made, *rest: seen.append(made['a']['grid']) or [])
    m = type('M', (), dict(grid=[[0.0]], res=1, holes=None))()
    riser_skirt._border_faces_of(str(tmp_path), 'b', maps['b'], m, maps, lambda s: None, {'a': dict(res=1, grid=[[1.0]], holes=None)})
    assert seen == [[[1.0]]]


def test_the_water_pass_hands_each_map_its_neighbours_before_any_wet_rules(tmp_path, monkeypatch):
    maps = {m: dict(id=m, tiles=['.'], connections=[dict(map=n, direction='up', offset=0)]) for m, n in (('a', 'b'), ('b', 'a'))}
    for m in maps:
        json.dump(heights(1.0), open(tmp_path / (m + '_height.json'), 'w'))
    json.dump({m: dict(scenes=[]) for m in maps}, open(tmp_path / 'scenery.json', 'w'))
    for name in ('under_neighbour_buildings', 'over_neighbour_pass', 'one_level_per_body'):
        monkeypatch.setattr(field, name, lambda *a, **k: None)
    monkeypatch.setattr(field, 'world', lambda: maps)
    seen = {}

    def pool(func, units, **how):
        for unit in units:
            json.dump(heights(9.0), open(tmp_path / (unit[1] + '_height.json'), 'w'))      # this map's wet rules raise its ground
            seen[unit[1]] = {n: h['grid'] for n, h in unit[3].items()}
        return [(u[1], [], u[2], 0.0) for u in units]
    monkeypatch.setattr(field.par, 'run_ordered', pool)
    field.water_pass(str(tmp_path), log=lambda s: None)
    assert seen == dict(a=dict(b=[[1.0]]), b=dict(a=[[1.0]]))
