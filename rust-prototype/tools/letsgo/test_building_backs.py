"""BUILDING-BACKS-1221, the geometry of a back (building_backs.py): made-up host, made-up pieces."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import building_backs as B
from test_cut_over_cells import made_building, read_tris

FACE = (6.0, 3.5)      # a south arrow at (6, 3): the face it walks into
SIDE = 'down'


def host_tris(z0=8.0, z1=11.0):
    """A box: two side walls with a window-like hole (a triangle each), a front wall at z1, a rear wall at z0, x 4..9, y 0..4."""
    t = []
    for z in (z0, z1):
        t += [((4, 0, z), (9, 0, z), (9, 4, z)), ((4, 0, z), (9, 4, z), (4, 4, z))]
    for x in (4, 9):
        t += [((x, 0, z0), (x, 0, z1), (x, 4, z1)), ((x, 0, z0), (x, 4, z1), (x, 4, z0))]
    return t


def moved(tris, dz):
    return [tuple((x, y, z - dz) for x, y, z in tri) for tri in tris]


def back_of(host, face=FACE):
    host_path = made_building(host)

    def piece(m):
        return made_building(moved(host, m))
    return host_path, B.make_back(host_path, face, SIDE, piece)


def test_a_way_in_is_short_when_its_host_ends_more_than_half_a_cell_from_the_face():
    host = made_building(host_tris())
    gap, rear, depth = B.host_extent(host, FACE, SIDE)
    assert (round(gap, 3), round(rear, 3), round(depth, 3)) == (4.5, 8.0, 3.0)
    assert B.is_short(gap)
    near = made_building(host_tris(3.6, 6.6))
    gap2 = B.host_extent(near, FACE, SIDE)[0]
    assert round(gap2, 3) == 0.1 and not B.is_short(gap2)
    assert B.make_back(near, FACE, SIDE, lambda m: 1 / 0)[1] == []      # no piece is made: make_piece is never called


def test_the_back_ends_on_the_face_the_arrow_walks_into():
    _, (gap, pieces) = back_of(host_tris())
    zs = [v[2] for _, p in pieces for t in read_tris(p) for v in t]
    assert abs(min(zs) - 3.5) < 0.02 and max(zs) <= 8.0 + 1e-3


def test_no_piece_of_a_back_is_scaled():
    host = host_tris()
    _, (gap, pieces) = back_of(host)
    xs = {round(v[0], 3) for _, p in pieces for t in read_tris(p) for v in t}
    ys = {round(v[1], 3) for _, p in pieces for t in read_tris(p) for v in t}
    assert xs == {4.0, 9.0} and min(ys) == 0.0 and max(ys) == 4.0      # a cut at the plane makes new points on the walls' diagonals, never off the box


def test_no_piece_lies_in_front_of_the_hosts_rear_wall():
    _, (gap, pieces) = back_of(host_tris())
    assert all(v[2] <= 8.0 + 1e-3 for _, p in pieces for t in read_tris(p) for v in t)


def test_a_gap_longer_than_the_host_takes_a_whole_copy_and_a_slice():
    _, (gap, pieces) = back_of(host_tris())
    assert [round(m, 3) for m, _ in pieces] == [4.5, 1.5]
    assert B.moves(2.0, 3.0) == [2.0]
    host2 = host_tris(5.5, 8.5)      # gap 2.0, depth 3.0
    _, (gap2, pieces2) = back_of(host2)
    assert round(gap2, 3) == 2.0 and len(pieces2) == 1


def test_the_arrows_direction_picks_the_axis_and_the_side_that_is_cut():
    assert B.along('down') == (2, 1) and B.along('up') == (2, -1) and B.along('right') == (0, 1) and B.along('left') == (0, -1)
    west = made_building([((20, 0, 5), (20, 0, 7), (20, 4, 7)), ((26, 0, 5), (26, 0, 7), (26, 4, 7))])      # a gate whose walls stand at x 20..26; an arrow east at x 14 walks into the face at x 14.0
    gap, rear, depth = B.host_extent(west, (14.0, 6.0), 'right')
    assert (round(gap, 3), round(rear, 3), round(depth, 3)) == (6.0, 20.0, 6.0)


def test_the_setup_row_lists_every_outdoor_map_with_an_arrow_way_into_a_room():
    import json
    import register_areas
    import world_fit
    import import_letsgo_field as imp
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'a-way-in-behind-a-building-that-stops-short-has-the-buildings-back.json'), encoding='utf-8'))
    try:
        maps = register_areas.world()
    except Exception:      # no data/world.json
        return
    can = set()
    for mid, fm in maps.items():
        if fm.get('indoor'):
            continue
        try:
            entries = world_fit.entries(fm, maps)
        except Exception:
            continue
        if any(e['kind'] != 'cave' and imp.back_opening(fm, e) for e in entries):
            can.add(mid)
    assert can and can <= set(row['areas']), sorted(can - set(row['areas']))


def _two_arrow_map():
    """A 8 x 6 map: a south arrow warp (0x65) on (3, 3) and (4, 3); the entry's cells are those two."""
    w, h = 8, 6
    behaviours = [0] * (w * h)
    behaviours[3 * w + 3] = behaviours[3 * w + 4] = 0x65
    return dict(tiles=['.' * w] * h, behaviors=behaviours), dict(at=(3.5, 3.0), kind='house', cells=[(3, 3), (4, 3)], map='room')


def test_an_opening_two_arrows_wide_is_centred_between_them():
    import import_letsgo_field as imp
    fm, e = _two_arrow_map()
    o = imp.back_opening(fm, e)
    assert o['side'] == 'down' and o['cells'] == [(3, 3), (4, 3)]
    assert o['face'] == (3.5, 3.5)      # the middle of the two arrows' faces: one frame, both cells walk into it
    one = dict(e, cells=[(3, 3)])
    assert imp.back_opening(fm, one)['face'] == (3.0, 3.5) and imp.back_opening(fm, one)['cells'] == [(3, 3)]


def test_the_back_and_its_host_are_one_box():
    import world_fit
    host = host_tris()
    _, (gap, pieces) = back_of(host)
    mats = [((), 'house01_com', t) for t in host] + [((), 'house01_com', t) for _, p in pieces for t in read_tris(p)]
    mats = [(a, b, tuple(tri)) for a, b, tri in mats]
    boxes = world_fit.building_boxes(mats)
    assert len(boxes) == 1 and boxes[0][2] <= 3.55 and boxes[0][3] >= 10.99 and boxes[0][4] == 4.0      # one box z 3.5..11.0 with the host's top


def test_a_way_in_with_no_host_takes_the_building_of_the_rooms_other_way_in():
    """Structure only (the importer needs the game's files to run): the donor is looked for among the other maps' own entries that lead to the same room, taken whole at
    scale 1 with its rear wall on the face, its door and sign left out, nothing made when there is none."""
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "def make_donor_of(e_o, o_):" in src
    assert "e2['map'] != e_o['map']" in src and "door_d['opening'] != side_o" in src
    assert "scale=1.0, dy=dy_d, src=src_d, dst=o_['face'], axis=None" in src
    assert "donor_glb = make_donor_of(e_o, o_)" in src


def _donor_body():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    i = src.index('    def make_donor_of(e_o, o_):')
    return src[i:src.index('    def make_back_of(', i)]


def test_the_donor_is_never_read_from_a_manifest_another_map_wrote():
    """The donor's building comes from the world table, the plan and Let's Go's files (paired_doors), not from the entry another map's import wrote to scenery.json:
    that file does not hold Fuchsia's entry on a first install, or when the maps are made side by side, and holds the old one on an update."""
    body = _donor_body()
    assert 'scenery.json' not in body.split('"""', 2)[2] and "held[" not in body and "held =" not in body
    assert 'paired_doors(models, maps, mid2)' in body


def test_the_donors_building_is_the_same_whatever_scenery_json_holds(tmp_path, monkeypatch):
    """No scenery.json, one that lacks Fuchsia, one whose Fuchsia entry is out of date: the pairing is the same each time, and no manifest is opened."""
    import builtins
    import json
    import world_fit
    import import_letsgo_field as imp
    row = dict(map='fuchsia', area='area02', model='town008_00', cave=False, band=[0, 8, 0, 6], root=[0.0, 0.0])
    fm = dict(tiles=['.' * 8] * 6, connections=[])
    maps = {'fuchsia': fm}
    entry = dict(at=(3.0, 2.0), kind='house', cells=[(3, 2)], map='room')

    class Rec(dict):
        pass

    class Models:
        cache = {}

        def get(self, area, name, root, lane=None, log=print):
            return Rec(wparts=['parts'], doors=[], name=name, root=root)

        def lighten(self, rec):
            pass

    monkeypatch.setattr(imp, 'plan', lambda: {'fuchsia': [row]})
    monkeypatch.setattr(imp, 'instance_doors', lambda *a, **k: [])
    monkeypatch.setattr(world_fit, 'entries', lambda fm_, maps_: [entry])
    monkeypatch.setattr(world_fit, 'fit_moves', lambda parts, fm_, maps_, mid, log, entry_list=None, **k: (None, dict(paired=[(dict(node='safari_door'), entry['at'])] if entry_list else [])))
    real_open = builtins.open

    def guarded(path, *a, **k):
        assert 'scenery.json' not in str(path), 'a manifest was opened: %s' % path
        return real_open(path, *a, **k)
    monkeypatch.setattr(builtins, 'open', guarded)
    got = []
    for held in (None, {'other': {}}, {'fuchsia': {'fit': {'buildings': [dict(tile=[3.0, 2.0], own=True, model='old_model', door='old_door')]}}}):
        if held is not None:
            real_open(str(tmp_path / 'scenery.json'), 'w').write(json.dumps(held))
        got.append(imp.paired_doors(Models(), maps, 'fuchsia'))
    assert got[0] == {(3.0, 2.0): (row, 'safari_door')}
    assert got[0] == got[1] == got[2]


def test_a_dark_pocket_never_stands_in_front_of_a_host_that_stops_short_and_got_no_back():
    """standing-slabs (Route 16's east gate (27,13)): the host's wall is 1.30 off the face, the back could not be made (walked cells under it): the frame and the dark
    pocket would stand alone in front of nothing, a black slab on the way. With a back made, or a host at the face, the pocket stands."""
    path_gap = 1.3
    assert B.opening_wanted(path_gap, back_made=False) is False
    assert B.opening_wanted(path_gap, back_made=True) is True
    assert B.opening_wanted(0.04, back_made=False) is True


def test_a_host_beside_the_way_ins_row_is_no_host():
    """route16-black-panels (BUG-23a37e5d): the south way in took the north gate house, rows 3 to 9, as its host and hung a frame and a dark inside at row 13."""
    path = made_building([((21.0, 0.0, 3.0), (25.5, 3.0, 3.0), (25.5, 0.0, 9.0))])
    assert B.spans(path, (26.5, 6.0), 'left')
    assert not B.spans(path, (26.5, 13.0), 'left')


def test_a_way_in_two_arrow_cells_wide_takes_one_doorway_frame_on_each_cell():
    """celadon-condo-safari-entrance (the Safari Zone centre's way out: south arrows on (25,30) and (26,30)): the kit's frame is one cell wide (0.98), the cut wall and the dark
    pocket are two cells wide, so one frame at the middle (x 25.5) left 0.5 of raw cut wall and pocket beside it. Each arrow cell takes a frame on its own face; one cell, or a
    frame as wide as the way, keeps the one at the middle."""
    face_of = lambda c: (c[0], c[1] + 0.5)
    middle = (25.5, 30.5)
    assert B.frame_faces([(25, 30), (26, 30)], middle, 0.98, face_of) == [(25, 30.5), (26, 30.5)]
    assert B.frame_faces([(26, 30)], (26, 30.5), 0.98, face_of) == [(26, 30.5)]
    assert B.frame_faces([(25, 30), (26, 30)], middle, 2.0, face_of) == [middle]
    assert B.frame_faces([(25, 30), (26, 30), (27, 30)], (26, 30.5), 0.98, face_of) == [(25, 30.5), (26, 30.5), (27, 30.5)]
