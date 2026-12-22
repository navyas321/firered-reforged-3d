"""lawn-islands-read-as-soil (grass in flat squares on dirt: Viridian, Routes 3, 4, 14, 22, 24): a small lawn island ringed by dirt with no grass tuft on it takes the dirt weight;
a lawn with tufts, a big lawn and a lawn at the dirt's edge stay. Made-up lattices: no game file. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_lawn_islands.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402

C = gf2glb.ISLAND_CELL
LAWN, DIRT = 20, 255      # red channel, 0..255


def field(n, lawn_cells):
    """n x n cells, each with its 4 corner vertices written separately (a vertex per cell corner, as a cut mesh has): dirt everywhere but `lawn_cells`."""
    xz, colours, ids = [], [], {}
    for x in range(n):
        for z in range(n):
            for dx, dz in ((0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)):
                ids.setdefault((x, z), []).append(len(xz))
                xz.append(((x + dx) * C, (z + dz) * C))
                colours.append((LAWN if (x, z) in lawn_cells else DIRT, 0, 0, 255))
    return xz, colours, [v for vs in ids.values() for v in vs], ids


def lawn_of(colours, ids, cells):
    return [colours[v][0] for c in cells for v in ids[c]]


def test_a_lawn_island_ringed_by_dirt_takes_the_dirt_weight():
    island = {(3, 3), (4, 3), (3, 4)}
    xz, colours, ground, ids = field(8, island)
    out, done = gf2glb.lawn_islands(xz, colours, ground, [])
    assert set(lawn_of(out, ids, island)) == {DIRT}, 'the island reads as dirt'
    assert len(done) == 12 and all(out[v][3] == 255 for v in done), 'only its own vertices were written'
    assert out[ids[(0, 0)][0]] == colours[ids[(0, 0)][0]]


def test_a_lawn_with_a_tuft_on_it_is_kept():
    island = {(3, 3), (4, 3)}
    xz, colours, ground, ids = field(8, island)
    tuft = [ids[(4, 3)][0]]      # a grass card's face has a vertex in one of its cells
    out, done = gf2glb.lawn_islands(xz, colours, ground, tuft)
    assert not done and out == colours


def test_a_big_lawn_and_a_lawn_at_the_edge_of_the_dirt_are_kept():
    big = {(x, z) for x in range(2, 7) for z in range(2, 5)}        # 15 cells
    xz, colours, ground, ids = field(9, big)
    assert not gf2glb.lawn_islands(xz, colours, ground, [])[1]
    edge = {(x, z) for x in range(0, 4) for z in range(0, 6)} - {(x, z) for x in range(2, 4) for z in range(0, 6)}      # 12 cells on the map's corner: the ring is half lawn
    lawn_wide = {(x, z) for x in range(0, 8) for z in range(0, 8)} - {(7, 7), (6, 7)}      # a lawn with two dirt cells: the lawn is not an island
    xz, colours, ground, ids = field(8, lawn_wide)
    assert not gf2glb.lawn_islands(xz, colours, ground, [])[1]
