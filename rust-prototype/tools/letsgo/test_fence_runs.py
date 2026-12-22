"""safari-cells part 2 (decided 12-21): a fence RUN (all its posts and rails in one line) that holds a sliver of 1 to 7 of a walked cell's 16 samples moves as one piece, at right
angles to its line, by at most 0.25 tile, when that clears the slivers and names no new cell; a run that cannot be cleared stays and says so; no sliver is cut off and no post
moves out of its line. Made-up maps, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_fence_runs.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

GROUND = lambda x, z: 0.0
TILES = ['.......', 'XXXXXXX', '.......']           # the blocked row is row 1 (z 0.5 to 1.5)


def part(key, tris):
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    bbox = (min(xs), max(xs), min(zs), max(zs))
    return dict(key=key, kind='fence', tris=tris, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2), low=0.0)


def rail(key, x0, x1, z, h=0.9):
    tris = []
    for zz in (z - 0.05, z + 0.05):
        tris += [('roadfence01_com', ((x0, 0.0, zz), (x1, 0.0, zz), (x1, h, zz))), ('roadfence01_com', ((x0, 0.0, zz), (x1, h, zz), (x0, h, zz)))]
    return part(key, tris)


def post(key, x, z, h=1.0, r=0.1):
    tris = []
    for (ax, az), (bx, bz) in (((x - r, z - r), (x + r, z - r)), ((x + r, z - r), (x + r, z + r)), ((x + r, z + r), (x - r, z + r)), ((x - r, z + r), (x - r, z - r))):
        tris += [('roadfence01_com', ((ax, 0.0, az), (bx, 0.0, bz), (bx, h, bz))), ('roadfence01_com', ((ax, 0.0, az), (bx, h, bz), (ax, h, az)))]
    return part(key, tris)


def run_at(z):
    """A fence run along the blocked row: a rail from x 1 to 5 and a post at each end, all in one line at z."""
    return [rail((0, 0), 1.0, 5.0, z), post((0, 1), 1.0, z), post((0, 2), 5.0, z)]


def slivers(parts, fm=None):
    fm = fm or dict(tiles=TILES)
    cells = {}
    for p in parts:
        for s in area_rules.standing_samples(p, GROUND):
            c = (s[0] // 4, s[1] // 4)
            if area_rules.walkable(fm, *c):
                cells.setdefault(c, set()).add(s)
    return {c: len(v) for c, v in cells.items()}


OPEN_TILES = ['.......', '.......', '.......']       # nothing FireRed blocks: a rail in the middle of a way
