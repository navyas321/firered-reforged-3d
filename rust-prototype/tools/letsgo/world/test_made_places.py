"""What every made place holds, read from a made world (no game, no picture): FIRERED_MADE_WORLD names its `world` folder, else the reads of it
skip. Each property is also asked of a made-up breach, so that it is known to catch one."""
import glob
import json
import os

import numpy as np
import pytest

import make_zone
import sinnoh_dress
import unseen

WORLD = os.environ.get("FIRERED_MADE_WORLD")
MADE = pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
# the maps with no made place, by design: the Centres' upper floors (D-1543) and the ring of roads round Saffron, which no walk reaches
NO_PLACE = {"saffron_connection"} | {town + "_center_2f" for town in (
    "viridian", "pewter", "route4", "cerulean", "vermilion", "route10", "lavender", "celadon", "fuchsia", "saffron", "cinnabar", "indigo",
    "one_island", "two_island", "three_island", "four_island", "five_island", "six_island", "seven_island")}
OFF_ITS_ROW = 0.1
FINE = 5      # spots a cell side the ground is looked at from above: half cells and corners show


def read(*path):
    with open(os.path.join(*path), encoding="utf-8") as f:
        return json.load(f)


def unfloored(zone, floored, things):
    """(walked cells, shut cells with a thing on them) of a place that nothing floors. `floored`: the cells something is drawn in."""
    cells, wells = zone["cells"], {tuple(w) for w in make_zone.stairwells(zone)}
    walked = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == "."} - wells
    shut = {(x, z) for x, z in things if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == "#"} - wells
    return sorted(walked - set(floored)), sorted(shut - set(floored))


def raster(drawn, x0, z0, width, depth):
    """The spots (FINE a cell side, from the cell (x0, z0)) some face of `drawn` ([(material, triangles)]) covers, seen from above."""
    out = np.zeros((depth * FINE, width * FINE), bool)
    for _, faces in drawn:
        for face in faces:
            a, b, c = p = (face[:, [0, 2]] - (x0, z0)) * FINE - 0.5
            d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            lo = np.maximum(np.floor(p.min(0)).astype(int), 0)
            hi = np.minimum(np.ceil(p.max(0)).astype(int), (width * FINE - 1, depth * FINE - 1))
            if abs(d) < 1e-9 or (lo > hi).any():
                continue
            x, z = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
            s = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (z - c[1])) / d
            t = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (z - c[1])) / d
            inside = np.minimum(np.minimum(s, t), 1 - s - t) >= -1e-6
            out[z[inside], x[inside]] = True
    return out


def left_bare(first, second):
    """{cell: spots of it} the first dress draws and the second leaves open: the sky shows there."""
    points = np.concatenate([faces.reshape(-1, 3) for _, faces in first if len(faces)])
    x0, z0 = (int(v) for v in np.floor(points.min(0))[[0, 2]])
    width, depth = (int(v) for v in np.ceil(points.max(0))[[0, 2]] - (x0, z0))
    out = {}
    for z, x in zip(*np.nonzero(raster(first, x0, z0, width, depth) & ~raster(second, x0, z0, width, depth))):
        cell = int(x) // FINE + x0, int(z) // FINE + z0
        out[cell] = out.get(cell, 0) + 1
    return out


def lost_pieces(first, listed):
    """The pieces of a place's first dress that are no floor and no wall (a flight's steps, an edge, what stands) and are gone with the second on."""
    kept = [json.dumps(p, sort_keys=True) for p in listed]
    lost = []
    for p in first:
        if p.get("dress") in (make_zone.FLOOR, "wall") or p.get("house"):      # (a house on a villa's door makes way for the villa)
            continue
        line = json.dumps(p, sort_keys=True)
        if line in kept:
            kept.remove(line)
        else:
            lost.append(p)
    return lost


def sunk_firs(zone, rows, low_of):
    """[(where, how far)] of the block firs whose foot is off the ground of the row they stand in. A block's fir stands on a corner of cells, both
    cells of its row's wall; `low_of(model)`: the lowest point of the model."""
    walls, cells, heights, out = zone.get("walls") or [], zone["cells"], zone.get("heights"), []
    tree = lambda x, z: 0 <= z < len(walls) and 0 <= x < len(walls[z]) and walls[z][x] == "t" and cells[z][x] == "#"
    for r in rows:
        x, y, z = r["at"]
        if not (r.get("dress") is True and r.get("turn", 0) == 0 and x == int(x) and z == int(z) and len(set(r["scale"])) == 1):
            continue
        x, z = int(x), int(z)
        if not (tree(x - 1, z) and tree(x, z)):
            continue
        ground = min(heights[z][x - 1], heights[z][x]) / 100 if heights else 0.0
        off = y + r["scale"][1] * low_of(r["model"]) - ground
        if abs(off) > OFF_ITS_ROW:
            out.append(((x, z), round(off, 3)))
    return out


def unplaced(ids, layers):
    """The maps of `ids` that no layer of `layers` is the made place of."""
    have = {part.get("firered") for layer in layers for part in (layer, *layer.get("also", ()))}
    return sorted(set(ids) - have)


def stood(world, rows):
    """[(material, triangles)] of the pieces `rows`, where they stand."""
    return [(material, unseen.stood(t, row)) for row in rows for material, t in unseen.parts(os.path.join(world, row["model"])) if len(t)]


def dressed(world):
    """(name, zone, floored, things, first, listed, drawn) of every place the second dress draws."""
    for path in sorted(glob.glob(os.path.join(world, "layers", "*.json"))):
        name = os.path.basename(path)[:-5]
        glb, kept = os.path.join(world, "models", name + ".glb"), os.path.join(world, "models", name + ".letsgo.json")
        if not (sinnoh_dress.set_of(world, name) and os.path.isfile(glb) and os.path.isfile(kept)):
            continue
        zone = read(world, "zones", name + ".json")
        listed = read(world, "models", name + ".json")["pieces"]
        first = read(kept)["pieces"]
        drawn = list(unseen.parts(glb)) + stood(world, listed)
        every = {(x, z) for z, r in enumerate(zone["cells"]) for x, c in enumerate(r) if c != " "}
        things = (sinnoh_dress.stood_by(world, name, zone) | sinnoh_dress.floored_by(world, name)) & every
        yield name, zone, set(unseen.tops(drawn, every)), things, first, listed, drawn


@pytest.fixture(scope="module")
def places():
    return list(dressed(WORLD))


@MADE
def test_no_walked_cell_and_no_thing_of_a_dressed_place_is_without_floor(places):
    bad = {name: got for name, zone, floored, things, _, _, _ in places for got in [unfloored(zone, floored, things)] if any(got)}
    assert places and not bad, {name: [c[:6] for c in got] for name, got in bad.items()}


@MADE
def test_the_second_dress_leaves_no_spot_bare_that_the_first_one_draws(places):
    bad = {}
    for name, _, _, _, first, _, drawn in places:
        got = left_bare(stood(WORLD, first), drawn)
        if got:
            bad[name] = (len(got), sorted(got.items())[:6])
    assert places and not bad, bad


@MADE
def test_no_dressed_place_has_lost_a_flight_s_steps(places):
    bad = {name: lost[:4] for name, _, _, _, first, listed, _ in places for lost in [lost_pieces(first, listed)] if lost}
    assert places and not bad, bad


@MADE
def test_every_map_has_a_made_place_but_the_named_ones():
    ids = [m["id"] for m in read(WORLD, "..", "..", "..", "data", "world.json")["maps"]]
    assert set(unplaced(ids, [read(p) for p in glob.glob(os.path.join(WORLD, "layers", "*.json"))])) == NO_PLACE


@MADE
def test_no_block_fir_s_foot_is_off_its_row_s_ground():
    lows = {}

    def low_of(model):
        if model not in lows:
            lows[model] = min(float(t[:, :, 1].min()) for _, t in unseen.parts(os.path.join(WORLD, model)) if len(t))
        return lows[model]

    bad = {}
    for path in sorted(glob.glob(os.path.join(WORLD, "layers", "*.json"))):
        name = os.path.basename(path)[:-5]
        listed = os.path.join(WORLD, "models", name + ".json")
        if os.path.isfile(listed):
            got = sunk_firs(read(WORLD, "zones", name + ".json"), read(listed)["pieces"], low_of)
            if got:
                bad[name] = got[:4]
    assert not bad, bad


def test_a_walked_cell_or_a_thing_with_nothing_drawn_under_it_is_caught():
    zone = dict(zone="summit", kind="cave", cells=["..#"])
    assert unfloored(zone, {(0, 0), (1, 0), (2, 0)}, {(2, 0)}) == ([], [])
    assert unfloored(zone, {(0, 0)}, {(2, 0)}) == ([(1, 0)], [(2, 0)])


def test_half_a_cell_the_second_dress_leaves_open_is_caught():
    face = lambda *points: ("m", np.array([points], float))
    whole = [face((0, 0, 0), (1, 0, 0), (1, 0, 1)), face((0, 0, 0), (1, 0, 1), (0, 0, 1))]
    assert not left_bare(whole, whole)
    assert list(left_bare(whole, whole[:1])) == [(0, 0)]


def test_a_flight_s_step_gone_with_the_second_dress_is_caught():
    step = dict(model="pieces/left.glb", at=[1.5, 1, 1.5], turn=0, scale=[1, 1, 1])
    floor = dict(step, dress=make_zone.FLOOR)
    assert not lost_pieces([floor, step, step], [step, step])
    assert lost_pieces([floor, step, step], [step]) == [step]


def test_a_fir_under_its_row_s_ground_is_caught():
    zone = dict(cells=["##", "##"], walls=["tt", "tt"], heights=[[50, 50], [100, 100]])
    fir = dict(model="fir", at=[1.0, -0.8, 1.0], turn=0, scale=[0.6, 0.6, 0.6], dress=True)
    assert not sunk_firs(zone, [fir], lambda model: 3.0)
    assert sunk_firs(zone, [dict(fir, at=[1.0, -1.3, 1.0])], lambda model: 3.0) == [((1, 1), -0.5)]


def test_a_map_with_no_made_place_is_caught():
    layers = [dict(firered="route21_north", also=[dict(firered="route21_south")]), dict(zone="forest001")]
    assert unplaced(["route21_north", "route21_south", "pallet"], layers) == ["pallet"]
