"""FireRed's rocks in the sea are drawn (BUG-9f8873ae): each is pictured over four water cells, and stands at their common corner, its foot under the water and its top over it.
usage: python -m pytest test_sea_rocks.py"""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import area_rules  # noqa: E402
import gf2glb  # noqa: E402
import harbour_rules as hr  # noqa: E402
import glb_merge  # noqa: E402
import import_letsgo_field as field  # noqa: E402
import world_fit  # noqa: E402


def sea(*quads):
    """A made-up 6 x 4 sea (metatile 0x12B) with the given (TL x, TL z, metatiles) rocks in it."""
    cells = [0x12B | (1 << 10)] * 24
    for x, z, ids in quads:
        for n, t in enumerate(ids):
            cells[(z + n // 2) * 6 + x + n % 2] = t | (1 << 10)
    return dict(tiles=["WWWWWW"] * 4, cells=cells)


def test_each_rock_is_one_at_the_corner_of_its_four_cells():
    fm = sea((0, 0, (0x110, 0x111, 0x118, 0x119)), (3, 1, (0x1CB, 0x1CC, 0x1D3, 0x1D4)))
    assert area_rules.sea_rocks(fm) == [(0.5, 0.5), (3.5, 1.5)]


def test_open_water_and_a_quarter_alone_are_no_rock():
    assert area_rules.sea_rocks(sea()) == []
    fm = sea((2, 2, (0x119,)))
    assert area_rules.sea_rocks(fm) == []


def test_the_step_writes_one_rock_and_places_it_in_the_water(tmp_path):
    fm = sea((0, 0, (0x212, 0x213, 0x21A, 0x21B)))
    path, places = area_rules.sea_rock_source(fm, -0.25, str(tmp_path / "rock.glb"))
    assert os.path.getsize(path) > 0 and places == [(0.5, -0.25, 0.5, 1.0)]
    import import_letsgo_rooms as rooms
    size, ys = rooms.sea_rock_piece(str(tmp_path / "again.glb"), 1.0, 1.0)
    assert ys[0] <= -0.3 and ys[1] >= 0.25 and size[0] <= 1.0 and size[2] <= 1.0      # foot under the water, top over it
    assert area_rules.sea_rock_source(sea(), -0.25, str(tmp_path / "none.glb")) is None


def test_the_row_names_every_map_with_a_sea_rock():
    """By the rule, never by hand (FR3D_WRITE_ROW=1 writes it)."""
    import game_data
    proto = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
    with open(game_data.data_file("world.json", proto), encoding="utf-8") as f:
        want = sorted(m["id"] for m in json.load(f)["maps"] if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND" and area_rules.sea_rocks(m))
    path = os.path.join(proto, "..", "installer", "recipes", "letsgo_scenery", "the-rocks-in-the-sea-stand.json")
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "the-rocks-in-the-sea-stand", "areas": want, "at": "1.3.2",
                                "changes": "The rocks FireRed draws in the sea stand out of the water", "gains": "the rocks FireRed draws in the sea"}, indent=2) + "\n")
    with open(path, encoding="utf-8") as f:
        assert json.load(f)["areas"] == want


def part(mat, key, w, d, h=0.8):
    """A part as the model read gives it (area_rules.model_parts): its triangles with their materials, no list of vertices or materials of its own."""
    a, b, c, e = (0.0, 0.0, 0.0), (w, h, d), (w, 0.0, 0.0), (0.0, 0.0, d)
    return dict(tris=[(mat, (a, c, b)), (mat, (a, b, e))], key=key)


def test_the_rock_is_found_among_the_parts_of_a_model_as_it_is_read():
    """The parts come from area_rules.model_parts itself: the first import of 1.3.2 stopped all 25 maps with a rock on a test that made its parts in another shape."""
    ring = [(0.0, 0.0, 0.0), (160.0, 0.0, 0.0), (160.0, 80.0, 150.0), (0.0, 0.0, 150.0)]
    faces = [0, 1, 2, 0, 2, 3]
    m = dict(groups=[dict(mesh=0, bone=0), dict(mesh=1, bone=0)], bones=[dict(name="town", parent=-1)], materials=[dict(name="sea_com"), dict(name="area04/searock02_com")],
             meshes=[dict(polys=[dict(material=0, faces=faces)]), dict(polys=[dict(material=1, faces=faces)])])
    parts = area_rules.model_parts(m, (5.0, 7.0, 0.01), False, lambda mesh: (4, {0: ring}))
    assert area_rules.sea_rock_part(parts)["key"] == (1, 0)
    assert area_rules.sea_rock_part(parts[:1]) is None
    xs, ys, zs = zip(*area_rules.rock_verts(area_rules.sea_rock_part(parts)))
    assert (min(xs), max(xs), min(ys), max(ys), min(zs), max(zs)) == pytest.approx((5.0, 6.6, 0.0, 0.8, 7.0, 8.5))


def test_lets_go_s_own_rock_is_the_part_nearest_two_cells_by_two_and_scaled_to_it():
    parts = [part('sea_com', (0, 0), 2.0, 2.0), part('searock02_com', (1, 0), 6.0, 1.0), part('searock02_com', (2, 0), 1.0, 1.1), part('m/searock02_com|x', (3, 0), 1.6, 1.5)]
    assert area_rules.sea_rock_part(parts)['key'] == (3, 0)
    assert area_rules.sea_rock_part(parts[:1]) is None
    fm = sea((0, 0, (0x110, 0x111, 0x118, 0x119)))
    file, places = area_rules.sea_rock_source(fm, -0.5, "unused.glb", ("own.glb", 1.6, 0.8))
    assert file == "own.glb" and places == [(0.5, -0.5 - 0.45 * 0.8 * 1.25, 0.5, 1.25)]


def test_a_quad_one_surfs_on_holds_no_rock():
    fm = sea((0, 0, (0x110, 0x111, 0x118, 0x119)))
    fm["cells"][7] &= 0x3ff      # one of its four is open to the surfer
    assert area_rules.sea_rocks(fm) == []


def sheet_of(path, cells, level):
    """A sea sheet as Let's Go's is: one quad a cell, the water kind's material."""
    g = gf2glb.GLB()
    mi = g.material("sea_com", None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=dict(kind=gf2glb.KIND_WATER, shader="FieldWaterShader01", tex=[], cloud=-1))
    pos, idx = [], []
    for x, z in cells:
        base = len(pos)
        pos += [(x + dx, level, z + dz) for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))]
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    prim = dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), "VEC3"), TEXCOORD_0=g.acc([(0.0, 0.0)] * len(pos), "VEC2")),
                indices=g.acc(idx, "SCALAR", comp=5125, target=34963), material=mi, mode=4)
    g.j["meshes"].append(dict(primitives=[prim]))
    g.j["nodes"].append(dict(name="sea", mesh=0))
    g.j["scenes"][0]["nodes"].append(0)
    g.save(path)


@pytest.mark.parametrize("own", [False, True], ids=["the made rock", "Let's Go's own rock"])
@pytest.mark.parametrize("tiles", [["..........", "WWWWWWWWWW", "WWWWWWWWWW", "WWWWWWWWWW", "WWWWWWWWWW", "WWWWWWWWWW"], ["..........", "..WWWWWW..", "..WWWWWW..", "..WWWWWW..", "..WWWWWW..", ".........."]], ids=["a sea", "a pond"])
def test_the_wet_step_run_to_its_end_leaves_the_rock_whole(tmp_path, tiles, own):
    """W5, the water cover, the submerged and stray-land cuts and hung_layers run over the fills file too: a rock in the sea is not land, so none of it is taken."""
    out = str(tmp_path)
    w, h = len(tiles[0]), len(tiles)
    cells = [0x12B | (1 << 10)] * (w * h)
    for n, t in enumerate((0x110, 0x111, 0x118, 0x119)):
        cells[(2 + n // 2) * w + 4 + n % 2] = t | (1 << 10)
    fm = dict(tiles=tiles, cells=cells, id="t")
    level = -0.5
    if own:
        lump = str(tmp_path / "own.glb")
        import import_letsgo_rooms as rooms
        rooms._made_parts(lump, [("searock02_com|rock", (0.5, 0.5, 0.5, 1.0), [((-0.8, 0.0, -0.8), (0.8, 0.9, 0.8))])])
        source = area_rules.sea_rock_source(fm, level, "unused", (lump, 1.6, 0.9))
    else:
        source = area_rules.sea_rock_source(fm, level, str(tmp_path / "made.glb"))
    fills = os.path.join(out, "t_fills.glb")
    glb_merge.merge([source], fills)
    before = sorted(world_fit.glb_triangles(fills), key=repr)
    assert max(v[1] for _, t in before for v in t) > level + 0.2, "it stands out of the water"
    # the map as the step meets it: a sea sheet over every water cell and, over all of it, ground of the model's that stands above the water (which the step cuts)
    grid = [[0.0] * (w + 1) for _ in range(h + 1)]
    wet = [(x, z) for z, row in enumerate(tiles) for x, c in enumerate(row) if c == "W"]
    sheet_of(os.path.join(out, "sea.glb"), wet, level)
    hr.write_walk(os.path.join(out, "ground.glb"), [((x, z), "grass01_com") for z in range(h) for x in range(w)], {}, [], grid, 1)
    json.dump(dict(res=1, width=w, height=h, grid=grid, ponds=[], buildings=[], sea_level=level), open(os.path.join(out, "t_height.json"), "w"))
    scenes = [dict(path="letsgo/ground.glb", sha256="old"), dict(path="letsgo/sea.glb", sha256="old"), dict(path="letsgo/t_fills.glb", sha256="old", fills=True)]
    json.dump({"t": dict(scenes=scenes)}, open(os.path.join(out, "scenery.json"), "w"))
    ground = len(world_fit.glb_triangles(os.path.join(out, "ground.glb")))
    field.pool_world({"t": fm})
    try:
        field.wet_unit_made((out, "t", json.load(open(os.path.join(out, "scenery.json")))["t"]))
    finally:
        field.pool_world(None)
    assert len(world_fit.glb_triangles(os.path.join(out, "ground.glb"))) != ground, "the step did cut: the ground over the water"
    assert sorted(world_fit.glb_triangles(fills), key=repr) == before, "the rock, its foot under the water too, is as it was placed"


def test_the_cut_rock_is_the_one_of_the_folder_it_lies_in(tmp_path, monkeypatch):
    """The cut file lies in the work folder of the process that cut it: another folder, or a folder emptied since, gets its own cut."""
    class Models:
        def __init__(self, work):
            self.work = str(work)

        def get(self, *a):
            return dict(wparts=[dict(group=0, first=0)], root=(0.0, 0.0), tmp="m", texdir="t")

        def aparts(self, rec):
            return []

    monkeypatch.setattr(field, "plan", lambda: {"m": [dict(model="town006_00", area="a", root=(0, 0))]})
    monkeypatch.setattr(area_rules, "sea_rock_part", lambda parts: dict(key=(0, 0), tris=[("searock02_com", ((0.0, 0.0, 0.0), (1.6, 0.8, 1.5), (1.6, 0.0, 0.0)))]))
    monkeypatch.setattr(field.gf2glb, "convert", lambda src, tex, out, **k: open(out, "wb").write(b"rock"))
    monkeypatch.setattr(field, "_SEA_ROCK", {})
    one, two = tmp_path / "part0", tmp_path / "part1"
    one.mkdir()
    two.mkdir()
    first = field.lets_go_sea_rock(Models(one), str(one))
    assert field.lets_go_sea_rock(Models(two), str(two))[0].startswith(str(two)), "not the other folder's file"
    assert field.lets_go_sea_rock(Models(one), str(one)) == first
    os.remove(first[0])
    assert os.path.exists(field.lets_go_sea_rock(Models(one), str(one))[0]), "cut again when its folder was emptied"
