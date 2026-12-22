"""outdoor-things, the road to the League: a statue on its plinth and a short pillar are things of their kind, never rock mounds.
usage: python -m pytest test_league_road.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402
import standing_glb  # noqa: E402

TS = ["primary/general", "secondary/indigo_plateau"]
GRASS, HEAD, BASE, PILLAR = 1, 0x297, 0x29F, 0x2C6
ROW = os.path.join(PROTO, "..", "installer", "recipes", "letsgo_scenery", "the-statues-and-pillars-on-the-way-to-the-league.json")


def road():
    """A made-up map, 3 x 4: a statue's head over its plinth on the left, a short pillar on the right, walked grass round them."""
    cells = [GRASS, GRASS, GRASS, HEAD, GRASS, GRASS, BASE, GRASS, PILLAR, GRASS, GRASS, GRASS]
    tiles = ["...", "X..", "X.X", "..."]
    return dict(tiles=tiles, cells=cells, behaviors=[0] * 12, tilesets=TS, warps=[], stone_metatiles=[HEAD, BASE, PILLAR], signs=[], props=[], connections=[])


def test_each_thing_takes_its_kind_and_no_mound():
    fm = road()
    assert [area_rules.line_kind(fm, *c) for c in ((0, 1), (0, 2), (2, 2))] == ["bare", "statue", "pillar"]
    assert not area_rules.mound_cells(fm) & {(0, 1), (0, 2), (2, 2)}
    cover = [[0.0] * 3 for _ in range(4)]
    fill = area_rules.fill(fm, cover, [], [], mound=area_rules.mound_cells(fm))
    assert sorted((f["cell"], f["source"]["made"]) for f in fill) == [([0, 2], "statue"), ([2, 2], "pillar")]
    assert cover[1][0] == 1.0      # the head's cell: the statue below is all there is


@pytest.mark.parametrize("cell,colour", [((0, 2), [0.5, 0.25, 0.125]), ((2, 2), [0.74, 0.76, 0.80])])      # the thin pillar keeps its own white (BUG-023393bd)
def test_the_step_to_its_end_writes_the_thing_in_its_colour_and_seats_it(cell, colour, tmp_path, monkeypatch):
    fm = road()
    f = next(f for f in area_rules.fill(fm, [[0.0] * 3 for _ in range(4)], [], [], mound=area_rules.mound_cells(fm)) if tuple(f["cell"]) == cell)
    proto = tmp_path / "proto"
    proto.mkdir()
    (proto / "tile-colours.json").write_text(json.dumps({"|".join(TS): {str(BASE): [0.5, 0.25, 0.125], str(PILLAR): [0.75, 0.5, 0.25]}}), encoding="utf-8")
    monkeypatch.setattr(rooms, "PROTO", str(proto))
    out = str(tmp_path / "piece.glb")
    rooms.made_fill(f["source"]["made"], out, fm, f["cell"], models=None)
    path, height = standing_glb.seat_fill(out, (1.0, 1.0, 1.0, 1.0), lambda x, z: 2.0, str(tmp_path / "moved.glb"), held={})
    assert abs(height - 2.0) < 0.01
    with open(path, "rb") as g:
        data = g.read()
    j = json.loads(data[20:20 + int.from_bytes(data[12:16], "little")])
    got = [m["pbrMetallicRoughness"]["baseColorFactor"][:3] for m in j["materials"]]
    assert any(g[0] >= colour[0] * 0.79 and abs(g[1] / g[0] - colour[1] / colour[0]) < 0.02 for g in got), got
    lo, hi = rooms.glb_box(path)
    assert hi[0] - lo[0] <= 1.0 and hi[2] - lo[2] <= 1.0 and 0.4 <= hi[1] <= 2.0      # inside its cell, under a person's height and a half


def test_lets_gos_statue_is_taken_where_its_model_is_there(tmp_path, monkeypatch):
    s = rooms.LETSGO_STATUE
    # a made-up model in the reader's own form, its parts read by world_fit.parts as Models.load reads them: one triangle a mesh, at the place, under the node
    import world_fit
    places = [(s["at"], "road023_2_00_statue01"), ((20.5, 16.83), "road023_2_00_statue01"), (s["at"], "road023_2_00_pillar01")]
    model = dict(bones=[dict(name=name, parent=-1) for _, name in places], materials=[dict(name="stone01")],
                 meshes=[dict(at=at, polys=[dict(material=0, faces=[0, 1, 2])]) for at, _ in places],
                 groups=[dict(mesh=i, bone=i) for i in range(len(places))])

    def decode(mesh):
        x, z = mesh["at"]
        return 3, {0: [(x - 0.1, 0.0, z - 0.1), (x + 0.1, 1.0, z - 0.1), (x, 0.0, z + 0.2)]}
    rec = dict(tmp="m", texdir="t", wparts=world_fit.parts(model, (0.0, 0.0, 1.0), decode))
    assert [(p["group"], p["first"]) for p in rec["wparts"]] == [(0, 0), (1, 0), (2, 0)]
    seen = {}

    class Models:
        def get(self, area, name, root):
            assert (area, name) == (s["area"], s["model"])
            return rec
    monkeypatch.setattr(rooms.gf2glb, "convert", lambda src, tex, out, **kw: seen.update(kw))
    assert rooms.letsgo_statue(str(tmp_path / "s.glb"), Models()) is True
    assert seen["skip_parts"] == {(1, 0), (2, 0)}      # the one statue at its place, nothing else of the model
    assert rooms.letsgo_statue(str(tmp_path / "s.glb"), None) is False


def test_the_row_names_the_maps_with_these_things():
    import game_data
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        maps = json.load(f)["maps"]
    want = sorted(m["id"] for m in maps if not m.get("indoor") and m.get("tilesets", [None, None])[1] == "secondary/indigo_plateau"
                  and any(c == "X" and area_rules.line_kind(m, x, z) for z, row in enumerate(m["tiles"]) for x, c in enumerate(row)))
    with open(ROW, encoding="utf-8") as f:
        assert json.load(f)["areas"] == want
