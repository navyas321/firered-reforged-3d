"""SF-14: a building no door places is fitted to its FireRed footprint: shifted up to two cells and scaled along one axis by up to
15%, never cut; a building that no such fit clears is left (None after the limit). Made-up map, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def wall_box(x0, x1, z0, z1, h=1.5):
    """The four standing walls of a box (tiles), each two triangles, as one building part."""
    tris = []
    for (ax, az), (bx, bz) in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
        tris.append(('wall', ((ax, 0.0, az), (bx, 0.0, bz), (bx, h, bz))))
        tris.append(('wall', ((ax, 0.0, az), (bx, h, bz), (ax, h, az))))
    tris.append(('roof', ((x0, h, z0), (x1, h, z0), (x1, h, z1))))
    tris.append(('roof', ((x0, h, z0), (x1, h, z1), (x0, h, z1))))
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(key=(0, 0), kind='building', tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), centre=((x0 + x1) / 2, (z0 + z1) / 2))


def test_sf14_a_building_one_cell_off_its_footprint_is_shifted_onto_it_and_one_too_wide_is_scaled():
    fm = dict(tiles=['........', '..XXX...', '..XXX...', '........', '........'])
    ground = lambda x, z: 0.0
    # Walls drawn one cell east of the blocking footprint (x 2..4 on the map): shifted back, nothing left on a cell one walks on.
    f = area_rules.footprint_fit([wall_box(3.6, 6.6, 0.6, 2.4)], fm, ground)
    assert f is not None and f['before'] > 0 and f['after'] == 0
    assert abs(f['dx']) <= 2 and abs(f['dz']) <= 2 and 0.85 <= f['kx'] <= 1.15 and 0.85 <= f['kz'] <= 1.15
    moved = area_rules.moved_part(wall_box(3.6, 6.6, 0.6, 2.4), f)
    assert moved["bbox"][1] < 5.3 and moved["bbox"][0] >= 1.4
    # A building already on its footprint needs no fit; one twice the size cannot be fitted within 15%: left, with cells over.
    assert area_rules.footprint_fit([wall_box(1.6, 4.4, 0.6, 2.4)], fm, ground) is None
    big = area_rules.footprint_fit([wall_box(-1.0, 7.0, -1.0, 4.0)], fm, ground)
    assert big is not None and big['after'] > 0
